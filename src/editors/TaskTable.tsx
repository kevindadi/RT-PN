import { useMemo, useState } from "react";
import { AlertCircle, AlertTriangle, CheckCircle2, Lock, Plus, Trash2 } from "lucide-react";
import {
  formatSegmentsSummary,
  type ModelDiagnostic,
  type SystemModel,
  type TaskKind,
  type TaskSpec,
} from "../model/systemModel";
import { diagnosticsForTask, highestSeverity, policyCapabilities } from "../model/validate";
import { TermHelp } from "../i18n/TermHelp";
import type { TaskRunMetric } from "./TaskInspector";

type SortKey = "id" | "core" | "priority" | "period" | "deadline" | "wcrt";

export function TaskTable({
  model,
  activePolicy,
  selectedTaskId,
  diagnostics,
  computedPriorities,
  runMetrics,
  disabled,
  onSelectTask,
  onAddTask,
  onUpdateTask,
  onBatchUpdateTasks,
  onDeleteTasks,
}: {
  model: SystemModel;
  activePolicy: string;
  selectedTaskId: string | null;
  diagnostics: ModelDiagnostic[];
  computedPriorities: Record<string, number>;
  runMetrics: Record<string, TaskRunMetric>;
  disabled?: boolean;
  onSelectTask: (taskId: string) => void;
  onAddTask: () => void;
  onUpdateTask: (taskId: string, updater: (prev: TaskSpec) => TaskSpec) => void;
  onBatchUpdateTasks: (taskIds: string[], updater: (prev: TaskSpec) => TaskSpec) => void;
  onDeleteTasks: (taskIds: string[]) => void;
}) {
  const [query, setQuery] = useState("");
  const [coreFilter, setCoreFilter] = useState<string>("all");
  const [onlyIssues, setOnlyIssues] = useState(false);
  const [sortBy, setSortBy] = useState<SortKey>("id");
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [batchCore, setBatchCore] = useState("0");
  const [batchPrio, setBatchPrio] = useState("100");

  const caps = policyCapabilities(activePolicy);
  const unitLabel = model.timeUnit === "cycles" ? "cy" : model.timeUnit;

  const filteredTasks = useMemo(() => {
    const needle = query.trim().toLowerCase();
    const list = model.tasks.filter((task) => {
      if (coreFilter === "any" && task.placement.allowed !== "any") return false;
      if (
        coreFilter !== "all" &&
        coreFilter !== "any" &&
        (task.placement.core ?? 0) !== Number(coreFilter)
      ) {
        return false;
      }
      if (onlyIssues && diagnosticsForTask(diagnostics, task.id).length === 0) {
        return false;
      }
      if (!needle) return true;
      return (
        task.id.toLowerCase().includes(needle) ||
        task.kind.toLowerCase().includes(needle) ||
        task.locks.some((l) => l.toLowerCase().includes(needle))
      );
    });

    return [...list].sort((a, b) => {
      switch (sortBy) {
        case "core":
          return (a.placement.core ?? 0) - (b.placement.core ?? 0) || a.id.localeCompare(b.id);
        case "priority": {
          const pa = computedPriorities[a.id] ?? a.priority ?? 100;
          const pb = computedPriorities[b.id] ?? b.priority ?? 100;
          return pb - pa || a.id.localeCompare(b.id);
        }
        case "period":
          return (a.activation.period ?? Infinity) - (b.activation.period ?? Infinity);
        case "deadline":
          return (a.deadline ?? Infinity) - (b.deadline ?? Infinity);
        case "wcrt":
          return (runMetrics[b.id]?.wcrt ?? -1) - (runMetrics[a.id]?.wcrt ?? -1);
        default:
          return a.id.localeCompare(b.id);
      }
    });
  }, [model.tasks, query, coreFilter, onlyIssues, diagnostics, sortBy, computedPriorities, runMetrics]);

  const activeSelection = useMemo(() => {
    const valid = new Set(model.tasks.map((t) => t.id));
    return selectedIds.filter((id) => valid.has(id));
  }, [model.tasks, selectedIds]);

  const toggleSelectAll = (checked: boolean) => {
    setSelectedIds(checked ? filteredTasks.map((t) => t.id) : []);
  };

  const toggleRow = (id: string, checked: boolean) => {
    setSelectedIds((prev) =>
      checked ? Array.from(new Set([...prev, id])) : prev.filter((item) => item !== id),
    );
  };

  const cellClass = (taskId: string, field: string) => {
    const sev = highestSeverity(diagnosticsForTask(diagnostics, taskId, field));
    return sev ? `tm-cell-${sev}` : "";
  };

  return (
    <div className="tm-table-wrap">
      <div className="tm-toolbar">
        <input
          type="search"
          className="tm-search"
          placeholder="Filter tasks or locks..."
          aria-label="Filter tasks or locks"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
        <select
          aria-label="Filter by core"
          value={coreFilter}
          onChange={(e) => setCoreFilter(e.target.value)}
        >
          <option value="all">All cores ({model.cores})</option>
          {Array.from({ length: model.cores }, (_, i) => (
            <option key={i} value={String(i)}>
              Core {i}
            </option>
          ))}
          <option value="any">core any</option>
        </select>
        <select
          aria-label="Sort tasks by"
          value={sortBy}
          onChange={(e) => setSortBy(e.target.value as SortKey)}
        >
          <option value="id">Sort: Task ID</option>
          <option value="core">Sort: Core</option>
          <option value="priority">Sort: Priority (high first)</option>
          <option value="period">Sort: Period</option>
          <option value="deadline">Sort: Deadline</option>
          <option value="wcrt">Sort: Latest WCRT</option>
        </select>
        <label className="tm-inline-toggle">
          <input
            type="checkbox"
            checked={onlyIssues}
            onChange={(e) => setOnlyIssues(e.target.checked)}
          />
          <span>Issues only</span>
        </label>
        <div className="tm-toolbar-right">
          <button
            type="button"
            className="wb-button wb-primary"
            disabled={disabled}
            onClick={onAddTask}
          >
            <Plus size={15} /> Add task
          </button>
        </div>
      </div>

      {activeSelection.length > 0 && (
        <div className="tm-batch-bar" role="region" aria-label="Batch task actions">
          <strong>{activeSelection.length} selected</strong>
          <div className="tm-batch-group">
            <select value={batchCore} onChange={(e) => setBatchCore(e.target.value)}>
              {Array.from({ length: model.cores }, (_, i) => (
                <option key={i} value={String(i)}>
                  Core {i}
                </option>
              ))}
              <option value="any">core any</option>
            </select>
            <button
              type="button"
              className="wb-button"
              disabled={disabled}
              onClick={() =>
                onBatchUpdateTasks(activeSelection, (task) =>
                  batchCore === "any"
                    ? { ...task, placement: { core: 0, allowed: "any" } }
                    : { ...task, placement: { core: Number(batchCore), allowed: undefined } },
                )
              }
            >
              Assign core
            </button>
          </div>
          {!caps.ignoresPriority && (
            <div className="tm-batch-group">
              <input
                type="number"
                className="tm-small-num"
                value={batchPrio}
                onChange={(e) => setBatchPrio(e.target.value)}
              />
              <button
                type="button"
                className="wb-button"
                disabled={disabled}
                onClick={() => {
                  const p = Number(batchPrio);
                  if (Number.isFinite(p)) {
                    onBatchUpdateTasks(activeSelection, (task) => ({
                      ...task,
                      priority: Math.round(p),
                    }));
                  }
                }}
              >
                Set priority
              </button>
            </div>
          )}
          <button
            type="button"
            className="wb-button"
            disabled={disabled}
            onClick={() =>
              onBatchUpdateTasks(activeSelection, (task) =>
                task.activation.period
                  ? { ...task, deadline: task.activation.period }
                  : task,
              )
            }
          >
            Deadline = Period
          </button>
          <button
            type="button"
            className="wb-button tm-danger-btn"
            disabled={disabled}
            onClick={() => {
              onDeleteTasks(activeSelection);
              setSelectedIds([]);
            }}
          >
            <Trash2 size={14} /> Delete
          </button>
        </div>
      )}

      <div className="wb-table-scroll tm-grid-scroll">
        <table className="tm-grid">
          <thead>
            <tr>
              <th className="tm-col-check">
                <input
                  type="checkbox"
                  aria-label="Select all visible tasks"
                  checked={
                    filteredTasks.length > 0 &&
                    filteredTasks.every((t) => activeSelection.includes(t.id))
                  }
                  onChange={(e) => toggleSelectAll(e.target.checked)}
                />
              </th>
              <th>Task</th>
              <th>Kind</th>
              <th>Core</th>
              <th>Priority</th>
              <th>Period ({unitLabel})</th>
              <th>Deadline ({unitLabel})</th>
              <th>Locks</th>
              <th>Exec ({unitLabel})</th>
              <th>Source</th>
              <th>
                WCRT / Slack <TermHelp term="wcrt" />
              </th>
            </tr>
          </thead>
          <tbody>
            {filteredTasks.map((task) => {
              const selected = task.id === selectedTaskId;
              const checked = activeSelection.includes(task.id);
              const rowDiags = diagnosticsForTask(diagnostics, task.id);
              const rowSev = highestSeverity(rowDiags);
              const metric = runMetrics[task.id];
              const computedPrio = computedPriorities[task.id];

              return (
                <tr
                  key={task.id}
                  className={[
                    selected ? "tm-row-selected" : "",
                    metric?.deadline_missed ? "tm-row-missed" : "",
                  ]
                    .filter(Boolean)
                    .join(" ")}
                  onClick={() => onSelectTask(task.id)}
                >
                  <td className="tm-col-check" onClick={(e) => e.stopPropagation()}>
                    <input
                      type="checkbox"
                      aria-label={`Select ${task.id}`}
                      checked={checked}
                      onChange={(e) => toggleRow(task.id, e.target.checked)}
                    />
                  </td>
                  <td className={cellClass(task.id, "id")}>
                    <div className="tm-task-cell">
                      {rowSev === "error" ? (
                        <AlertCircle size={14} className="tm-icon-error" />
                      ) : rowSev === "warning" ? (
                        <AlertTriangle size={14} className="tm-icon-warn" />
                      ) : (
                        <CheckCircle2 size={13} className="tm-icon-ok" />
                      )}
                      <strong className="mono">{task.id}</strong>
                      {task.activation.start && <span className="tm-mini-pill">start</span>}
                    </div>
                  </td>
                  <td className={cellClass(task.id, "kind")} onClick={(e) => e.stopPropagation()}>
                    <select
                      aria-label={`${task.id} kind`}
                      disabled={disabled}
                      value={task.kind}
                      onChange={(e) => {
                        const nextKind = e.target.value as TaskKind;
                        onSelectTask(task.id);
                        onUpdateTask(task.id, (prev) => ({
                          ...prev,
                          kind: nextKind,
                          activation: {
                            ...prev.activation,
                            period:
                              nextKind === "periodic"
                                ? prev.activation.period ?? 100
                                : undefined,
                          },
                        }));
                      }}
                    >
                      <option value="periodic">periodic</option>
                      <option value="aperiodic">aperiodic</option>
                      <option value="normal">normal</option>
                      <option value="interrupt">interrupt</option>
                      <option value="sporadic">sporadic</option>
                    </select>
                  </td>
                  <td className={cellClass(task.id, "core")} onClick={(e) => e.stopPropagation()}>
                    <select
                      aria-label={`${task.id} core`}
                      disabled={disabled}
                      value={
                        task.placement.allowed === "any"
                          ? "any"
                          : String(task.placement.core ?? 0)
                      }
                      onChange={(e) => {
                        const val = e.target.value;
                        onSelectTask(task.id);
                        onUpdateTask(task.id, (prev) =>
                          val === "any"
                            ? { ...prev, placement: { core: 0, allowed: "any" } }
                            : {
                                ...prev,
                                placement: {
                                  core: Number(val),
                                  allowed: Array.isArray(prev.placement.allowed)
                                    ? prev.placement.allowed
                                    : undefined,
                                },
                              },
                        );
                      }}
                    >
                      {Array.from({ length: model.cores }, (_, i) => (
                        <option key={i} value={String(i)}>
                          c{i}
                          {task.placement.core === undefined && i === 0 ? " (def)" : ""}
                        </option>
                      ))}
                      <option value="any">any</option>
                    </select>
                  </td>
                  <td onClick={(e) => e.stopPropagation()}>
                    {caps.ignoresPriority ? (
                      <span className="tm-auto-prio mono" title={caps.priorityNote}>
                        {computedPrio !== undefined ? `auto:${computedPrio}` : activePolicy.toUpperCase()}
                      </span>
                    ) : (
                      <input
                        type="number"
                        className="tm-cell-input mono"
                        aria-label={`${task.id} priority`}
                        disabled={disabled}
                        placeholder="100"
                        value={task.priority ?? ""}
                        onChange={(e) => {
                          const val = e.target.value === "" ? undefined : Number(e.target.value);
                          onUpdateTask(task.id, (prev) => ({ ...prev, priority: val }));
                        }}
                      />
                    )}
                  </td>
                  <td className={cellClass(task.id, "period")} onClick={(e) => e.stopPropagation()}>
                    {task.kind === "periodic" ? (
                      <input
                        type="number"
                        min={1}
                        className="tm-cell-input mono"
                        aria-label={`${task.id} period`}
                        disabled={disabled}
                        placeholder="req"
                        value={task.activation.period ?? ""}
                        onChange={(e) => {
                          const val = e.target.value === "" ? undefined : Number(e.target.value);
                          onUpdateTask(task.id, (prev) => ({
                            ...prev,
                            activation: { ...prev.activation, period: val },
                          }));
                        }}
                      />
                    ) : (
                      <span className="tm-dim">-</span>
                    )}
                  </td>
                  <td className={cellClass(task.id, "deadline")} onClick={(e) => e.stopPropagation()}>
                    <input
                      type="number"
                      min={0}
                      className="tm-cell-input mono"
                      aria-label={`${task.id} deadline`}
                      disabled={disabled}
                      placeholder={task.kind === "periodic" ? "=per" : "-"}
                      value={task.deadline ?? ""}
                      onChange={(e) => {
                        const val = e.target.value === "" ? undefined : Number(e.target.value);
                        onUpdateTask(task.id, (prev) => ({ ...prev, deadline: val }));
                      }}
                    />
                  </td>
                  <td className={cellClass(task.id, "locks")}>
                    {task.locks.length > 0 ? (
                      <span className="tm-locks-summary mono">
                        <Lock size={11} /> {task.locks.join(", ")}
                      </span>
                    ) : (
                      <span className="tm-dim">-</span>
                    )}
                  </td>
                  <td className={cellClass(task.id, "segments")}>
                    <span
                      className={`mono ${
                        task.segments.some((s) => s.min === null || s.max === null)
                          ? "wb-warning"
                          : ""
                      }`}
                    >
                      {formatSegmentsSummary(task, model.timeUnit)}
                    </span>
                  </td>
                  <td className={cellClass(task.id, "timing")}>
                    <span className={`tm-prov-badge tm-prov-${task.timing.kind}`}>
                      {task.timing.kind === "elf2tdg"
                        ? `elf:${task.timing.status}`
                        : task.timing.kind === "pending"
                          ? "pending"
                          : task.timing.provenance}
                    </span>
                  </td>
                  <td>
                    {metric && typeof metric.wcrt === "number" ? (
                      <span className={`mono ${metric.deadline_missed ? "wb-error-text" : ""}`}>
                        {metric.wcrt}
                        {typeof metric.slack === "number" ? ` (s:${metric.slack})` : ""}
                      </span>
                    ) : (
                      <span className="tm-dim">-</span>
                    )}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
        {filteredTasks.length === 0 && (
          <p className="wb-muted" style={{ padding: "14px 4px" }}>
            No tasks match the current filter.
          </p>
        )}
      </div>
    </div>
  );
}
