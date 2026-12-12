import { useState } from "react";
import {
  AlertCircle,
  ArrowDown,
  ArrowUp,
  Cpu,
  ExternalLink,
  Lock,
  Plus,
  Trash2,
  X,
} from "lucide-react";
import { SegmentEditor } from "./SegmentEditor";
import { TermHelp } from "../i18n/TermHelp";
import {
  normalizeTaskSegments,
  type DependencySpec,
  type ModelDiagnostic,
  type SystemModel,
  type TaskKind,
  type TaskSpec,
} from "../model/systemModel";
import { diagnosticsForTask, policyCapabilities } from "../model/validate";

const TASK_KINDS: Array<{ id: TaskKind; label: string }> = [
  { id: "periodic", label: "Periodic" },
  { id: "sporadic", label: "Sporadic (MIT)" },
  { id: "aperiodic", label: "Aperiodic (event/dep)" },
  { id: "normal", label: "Normal (one-shot)" },
  { id: "interrupt", label: "Interrupt (ISR)" },
];

export interface TaskRunMetric {
  wcrt?: number | null;
  deadline?: number;
  slack?: number | null;
  verdict?: string;
  deadline_missed?: boolean;
  wcrt_exact?: boolean;
}

export function TaskInspector({
  model,
  activePolicy,
  task,
  selectedEdge,
  diagnostics,
  computedPriority,
  runMetric,
  disabled,
  onUpdateTask,
  onRenameTask,
  onDeleteTask,
  onUpsertLock,
  onUpdateEdge,
  onDeleteEdge,
  onJumpToElfCfg,
  onClose,
}: {
  model: SystemModel;
  activePolicy: string;
  task: TaskSpec | null;
  selectedEdge?: DependencySpec | null;
  diagnostics: ModelDiagnostic[];
  computedPriority?: number;
  runMetric?: TaskRunMetric;
  disabled?: boolean;
  onUpdateTask: (taskId: string, updater: (prev: TaskSpec) => TaskSpec) => void;
  onRenameTask: (oldId: string, newId: string) => void;
  onDeleteTask: (taskId: string) => void;
  onUpsertLock: (id: string) => void;
  onUpdateEdge?: (edgeId: string, patch: Partial<DependencySpec>) => void;
  onDeleteEdge?: (edgeId: string) => void;
  onJumpToElfCfg?: (selector: string) => void;
  onClose?: () => void;
}) {
  const [nameDraft, setNameDraft] = useState<string | null>(null);
  const [newLockName, setNewLockName] = useState("");
  const caps = policyCapabilities(activePolicy);
  const unitLabel = model.timeUnit === "cycles" ? "cycles" : model.timeUnit;

  if (selectedEdge && !task) {
    return (
      <aside className="tm-inspector" aria-label="Dependency inspector">
        <header className="tm-inspector-head">
          <div>
            <span className="sem-eyebrow">DEPENDENCY</span>
            <h3>{selectedEdge.id}</h3>
          </div>
          {onClose && (
            <button type="button" className="wb-button wb-icon" onClick={onClose} aria-label="Close inspector">
              <X size={16} />
            </button>
          )}
        </header>
        <div className="tm-inspector-body">
          <section className="tm-inspector-group">
            <h4>Edge semantics</h4>
            <label className="tm-field">
              <span>Kind</span>
              <select
                disabled={disabled}
                value={selectedEdge.kind}
                onChange={(e) =>
                  onUpdateEdge?.(selectedEdge.id, {
                    kind: e.target.value as DependencySpec["kind"],
                  })
                }
              >
                <option value="seq">Sequential (A -&gt; B)</option>
                <option value="fork">AND Fork (A -&gt; {"{B, C}"})</option>
                <option value="join">AND Join ({"{A, B}"} -&gt; C)</option>
                <option value="alt">XOR Branch (A -&gt; B | C)</option>
              </select>
            </label>
            <div className="tm-kv">
              <span>Sources</span>
              <b className="mono">{selectedEdge.sources.join(", ")}</b>
            </div>
            <div className="tm-kv">
              <span>Targets</span>
              <b className="mono">{selectedEdge.targets.join(", ")}</b>
            </div>
            {selectedEdge.kind === "seq" && (
              <label className="tm-field">
                <span>Transfer delay (optional min,max)</span>
                <input
                  disabled={disabled}
                  placeholder="0,0"
                  value={selectedEdge.label ?? ""}
                  onChange={(e) =>
                    onUpdateEdge?.(selectedEdge.id, {
                      label: e.target.value.trim() || undefined,
                    })
                  }
                />
              </label>
            )}
            {onDeleteEdge && (
              <button
                type="button"
                className="wb-button tm-danger-btn"
                disabled={disabled}
                onClick={() => onDeleteEdge(selectedEdge.id)}
              >
                <Trash2 size={14} /> Remove dependency
              </button>
            )}
          </section>
        </div>
      </aside>
    );
  }

  if (!task) {
    return (
      <aside className="tm-inspector tm-inspector-empty" aria-label="Task inspector">
        <Cpu size={22} />
        <p>Select a task row or graph node to edit its timing, core placement, locks, and provenance.</p>
      </aside>
    );
  }

  const taskDiags = diagnosticsForTask(diagnostics, task.id);
  const currentIdDraft = nameDraft ?? task.id;
  const placementMode =
    task.placement.allowed === "any"
      ? "any"
      : Array.isArray(task.placement.allowed) && task.placement.allowed.length > 1
        ? "set"
        : "fixed";

  const addLockToTask = (raw: string) => {
    const clean = raw.trim();
    if (!clean) return;
    const normalized =
      clean.startsWith("mutex") || clean.startsWith("spin") ? clean : `mutex_${clean}`;
    onUpsertLock(normalized);
    onUpdateTask(task.id, (prev) =>
      prev.locks.includes(normalized)
        ? prev
        : normalizeTaskSegments({ ...prev, locks: [...prev.locks, normalized] }),
    );
    setNewLockName("");
  };

  const moveLock = (index: number, delta: -1 | 1) => {
    const target = index + delta;
    if (target < 0 || target >= task.locks.length) return;
    onUpdateTask(task.id, (prev) => {
      const nextLocks = [...prev.locks];
      const [moved] = nextLocks.splice(index, 1);
      nextLocks.splice(target, 0, moved);
      return normalizeTaskSegments({ ...prev, locks: nextLocks });
    });
  };

  const removeLockFromTask = (lockId: string) => {
    onUpdateTask(task.id, (prev) =>
      normalizeTaskSegments({
        ...prev,
        locks: prev.locks.filter((item) => item !== lockId),
      }),
    );
  };

  const toggleAllowedCore = (coreIdx: number) => {
    onUpdateTask(task.id, (prev) => {
      const current = Array.isArray(prev.placement.allowed)
        ? prev.placement.allowed
        : [prev.placement.core ?? 0];
      const exists = current.includes(coreIdx);
      const next = exists
        ? current.filter((c) => c !== coreIdx)
        : [...current, coreIdx].sort((a, b) => a - b);
      if (next.length === 0) return prev;
      return {
        ...prev,
        placement: {
          core: next.includes(prev.placement.core ?? -1) ? prev.placement.core : next[0],
          allowed: next.length > 1 ? next : undefined,
        },
      };
    });
  };

  return (
    <aside className="tm-inspector" aria-label={`Task inspector: ${task.id}`}>
      <header className="tm-inspector-head">
        <div>
          <span className="sem-eyebrow">TASK INSPECTOR</span>
          <h3>{task.id}</h3>
        </div>
        <div className="wb-actions">
          <button
            type="button"
            className="wb-button wb-icon"
            title="Delete task"
            aria-label={`Delete task ${task.id}`}
            disabled={disabled}
            onClick={() => onDeleteTask(task.id)}
          >
            <Trash2 size={15} />
          </button>
          {onClose && (
            <button type="button" className="wb-button wb-icon" onClick={onClose} aria-label="Close inspector">
              <X size={16} />
            </button>
          )}
        </div>
      </header>

      <div className="tm-inspector-body">
        {taskDiags.length > 0 && (
          <section className="tm-diag-list" aria-label="Task diagnostics">
            {taskDiags.map((diag, idx) => (
              <div key={`${diag.code}-${idx}`} className={`tm-diag-item tm-diag-${diag.severity}`}>
                <AlertCircle size={13} />
                <div>
                  <strong>{diag.code}</strong>: {diag.message}
                  {diag.fix && <small>Fix: {diag.fix}</small>}
                </div>
              </div>
            ))}
          </section>
        )}

        {runMetric && (
          <section className="tm-inspector-group tm-metric-strip">
            <h4>Latest verification</h4>
            <div className="tm-metric-cells">
              <div>
                <span>WCRT</span>
                <b>{runMetric.wcrt ?? "-"}</b>
              </div>
              <div>
                <span>Slack</span>
                <b className={runMetric.deadline_missed ? "wb-error-text" : ""}>
                  {runMetric.slack ?? "-"}
                </b>
              </div>
              <div>
                <span>Verdict</span>
                <b className={runMetric.deadline_missed ? "wb-error-text" : ""}>
                  {runMetric.deadline_missed ? "MISSED" : runMetric.verdict || "OK"}
                </b>
              </div>
            </div>
          </section>
        )}

        <section className="tm-inspector-group">
          <h4>Identity &amp; kind</h4>
          <div className="tm-two-col">
            <label className="tm-field">
              <span>Task ID</span>
              <input
                disabled={disabled}
                value={currentIdDraft}
                onChange={(e) => setNameDraft(e.target.value)}
                onBlur={() => {
                  if (nameDraft !== null && nameDraft.trim() && nameDraft.trim() !== task.id) {
                    onRenameTask(task.id, nameDraft.trim());
                  }
                  setNameDraft(null);
                }}
                onKeyDown={(e) => {
                  if (e.key === "Enter") (e.target as HTMLInputElement).blur();
                }}
              />
            </label>
            <label className="tm-field">
              <span>Task kind</span>
              <select
                disabled={disabled}
                value={task.kind}
                onChange={(e) => {
                  const nextKind = e.target.value as TaskKind;
                  onUpdateTask(task.id, (prev) => ({
                    ...prev,
                    kind: nextKind,
                    activation: {
                      ...prev.activation,
                      period:
                        nextKind === "periodic"
                          ? prev.activation.period ?? 100
                          : undefined,
                      mit:
                        nextKind === "sporadic"
                          ? prev.activation.mit ?? 100
                          : undefined,
                    },
                  }));
                }}
              >
                {TASK_KINDS.map((k) => (
                  <option key={k.id} value={k.id}>
                    {k.label}
                  </option>
                ))}
              </select>
            </label>
          </div>
          {task.irq && (task.irq.irqNumber !== undefined || task.irq.vector !== undefined) && (
            <p className="tm-field-hint">
              ISR metadata: vector {task.irq.vector ?? "-"}, IRQ {task.irq.irqNumber ?? "-"}
            </p>
          )}
        </section>

        <section className="tm-inspector-group">
          <h4>Activation &amp; deadline ({unitLabel})</h4>
          <div className="tm-two-col">
            {task.kind === "periodic" && (
              <label className="tm-field">
                <span>Period</span>
                <input
                  type="number"
                  min={1}
                  disabled={disabled}
                  value={task.activation.period ?? ""}
                  placeholder="e.g. 100"
                  onChange={(e) => {
                    const val = e.target.value === "" ? undefined : Number(e.target.value);
                    onUpdateTask(task.id, (prev) => ({
                      ...prev,
                      activation: { ...prev.activation, period: val },
                    }));
                  }}
                />
              </label>
            )}
            {task.kind === "sporadic" && (
              <label className="tm-field">
                <span>Min inter-arrival (MIT)</span>
                <input
                  type="number"
                  min={1}
                  disabled={disabled}
                  value={task.activation.mit ?? ""}
                  onChange={(e) => {
                    const val = e.target.value === "" ? undefined : Number(e.target.value);
                    onUpdateTask(task.id, (prev) => ({
                      ...prev,
                      activation: { ...prev.activation, mit: val },
                    }));
                  }}
                />
              </label>
            )}
            <label className="tm-field">
              <span>
                Relative deadline{" "}
                {task.kind === "periodic" && task.activation.period && (
                  <button
                    type="button"
                    className="tm-link-btn"
                    disabled={disabled}
                    onClick={() =>
                      onUpdateTask(task.id, (prev) => ({
                        ...prev,
                        deadline: prev.activation.period,
                      }))
                    }
                  >
                    (= period)
                  </button>
                )}
              </span>
              <input
                type="number"
                min={0}
                disabled={disabled}
                placeholder={task.kind === "periodic" ? "Implicit (= period)" : "Optional"}
                value={task.deadline ?? ""}
                onChange={(e) => {
                  const val = e.target.value === "" ? undefined : Number(e.target.value);
                  onUpdateTask(task.id, (prev) => ({ ...prev, deadline: val }));
                }}
              />
            </label>
          </div>
          <div className="tm-two-col" style={{ marginTop: 8 }}>
            {(task.kind === "periodic" || task.kind === "sporadic") && (
              <>
                <label className="tm-field">
                  <span>Release offset</span>
                  <input
                    type="number"
                    min={0}
                    disabled={disabled}
                    placeholder="0"
                    value={task.activation.offset ?? ""}
                    onChange={(e) => {
                      const val = e.target.value === "" ? undefined : Number(e.target.value);
                      onUpdateTask(task.id, (prev) => ({
                        ...prev,
                        activation: { ...prev.activation, offset: val },
                      }));
                    }}
                  />
                </label>
                <label className="tm-field">
                  <span>Release jitter</span>
                  <input
                    type="number"
                    min={0}
                    disabled={disabled}
                    placeholder="0"
                    value={task.activation.jitter ?? ""}
                    onChange={(e) => {
                      const val = e.target.value === "" ? undefined : Number(e.target.value);
                      onUpdateTask(task.id, (prev) => ({
                        ...prev,
                        activation: { ...prev.activation, jitter: val },
                      }));
                    }}
                  />
                </label>
              </>
            )}
            <label className="tm-field">
              <span>Task preemption</span>
              <select
                disabled={disabled}
                value={
                  task.preemptible === true
                    ? "true"
                    : task.preemptible === false
                      ? "false"
                      : "auto"
                }
                onChange={(e) => {
                  const val =
                    e.target.value === "true"
                      ? true
                      : e.target.value === "false"
                        ? false
                        : undefined;
                  onUpdateTask(task.id, (prev) => ({ ...prev, preemptible: val }));
                }}
              >
                <option value="auto">Default (policy)</option>
                <option value="true">Preemptible (T_S)</option>
                <option value="false">Non-preemptive (T_NS)</option>
              </select>
            </label>
            <label className="tm-field">
              <span>Incoming join policy</span>
              <select
                disabled={disabled}
                value={task.joinPolicy ?? "or"}
                onChange={(e) =>
                  onUpdateTask(task.id, (prev) => ({
                    ...prev,
                    joinPolicy: e.target.value as "or" | "and",
                  }))
                }
              >
                <option value="or">OR (any predecessor)</option>
                <option value="and">AND (all predecessors)</option>
              </select>
            </label>
          </div>
          <div className="tm-check-row">
            <label>
              <input
                type="checkbox"
                disabled={disabled}
                checked={task.activation.start}
                onChange={(e) =>
                  onUpdateTask(task.id, (prev) => ({
                    ...prev,
                    activation: { ...prev.activation, start: e.target.checked },
                  }))
                }
              />
              <span>Release initial job at t=0 (start)</span>
            </label>
            <label>
              <input
                type="checkbox"
                disabled={disabled}
                checked={task.activation.end}
                onChange={(e) =>
                  onUpdateTask(task.id, (prev) => ({
                    ...prev,
                    activation: { ...prev.activation, end: e.target.checked },
                  }))
                }
              />
              <span>Mark as sink completion (end)</span>
            </label>
          </div>
        </section>

        <section className="tm-inspector-group">
          <h4>Placement &amp; priority</h4>
          <div className="tm-two-col">
            <label className="tm-field">
              <span>Placement mode</span>
              <select
                disabled={disabled}
                value={placementMode}
                onChange={(e) => {
                  const mode = e.target.value;
                  onUpdateTask(task.id, (prev) => {
                    if (mode === "any") {
                      return { ...prev, placement: { core: 0, allowed: "any" } };
                    }
                    if (mode === "set") {
                      const all = Array.from({ length: Math.min(model.cores, 4) }, (_, i) => i);
                      return {
                        ...prev,
                        placement: {
                          core: prev.placement.core ?? 0,
                          allowed: all.length > 1 ? all : [0],
                        },
                      };
                    }
                    return {
                      ...prev,
                      placement: { core: prev.placement.core ?? 0, allowed: undefined },
                    };
                  });
                }}
              >
                <option value="fixed">Pinned core</option>
                <option value="set">Candidate core set</option>
                <option value="any">Any core (ptpn allocate)</option>
              </select>
            </label>

            {placementMode !== "any" && (
              <label className="tm-field">
                <span>Assigned core</span>
                <select
                  disabled={disabled}
                  value={task.placement.core ?? ""}
                  onChange={(e) => {
                    const val = e.target.value === "" ? undefined : Number(e.target.value);
                    onUpdateTask(task.id, (prev) => ({
                      ...prev,
                      placement: { ...prev.placement, core: val },
                    }));
                  }}
                >
                  {task.placement.core === undefined && (
                    <option value="">Default (core 0)</option>
                  )}
                  {Array.from({ length: model.cores }, (_, i) => (
                    <option key={i} value={i}>
                      Core {i}
                    </option>
                  ))}
                </select>
              </label>
            )}
          </div>

          {placementMode === "set" && (
            <div className="tm-core-chips" role="group" aria-label="Allowed cores">
              {Array.from({ length: model.cores }, (_, i) => {
                const active =
                  Array.isArray(task.placement.allowed) &&
                  task.placement.allowed.includes(i);
                return (
                  <button
                    type="button"
                    key={i}
                    disabled={disabled}
                    className={`tm-chip ${active ? "tm-chip-active" : ""}`}
                    onClick={() => toggleAllowedCore(i)}
                  >
                    c{i}
                  </button>
                );
              })}
            </div>
          )}

          <label className="tm-field">
            <span>
              Scheduling priority{" "}
              {caps.ignoresPriority && <em className="tm-muted-tag">(policy-managed)</em>}
            </span>
            {caps.ignoresPriority ? (
              <input
                disabled
                value={
                  computedPriority !== undefined
                    ? `Computed: ${computedPriority} (${activePolicy.toUpperCase()})`
                    : `Managed by ${activePolicy.toUpperCase()}`
                }
              />
            ) : (
              <input
                type="number"
                disabled={disabled}
                placeholder="Default 100"
                value={task.priority ?? ""}
                onChange={(e) => {
                  const val = e.target.value === "" ? undefined : Number(e.target.value);
                  onUpdateTask(task.id, (prev) => ({ ...prev, priority: val }));
                }}
              />
            )}
          </label>
          <p className="tm-field-hint">{caps.priorityNote}</p>
        </section>

        <section className="tm-inspector-group">
          <h4>
            Locks &amp; critical sections <TermHelp term="segments_2l1" />
          </h4>
          {caps.forbidsLocks && (
            <p className="tm-field-warn">
              Policy {activePolicy.toUpperCase()} forbids locks. Switch to fixed / PIP / PCP / SRP to model lock contention.
            </p>
          )}
          <div className="tm-lock-list">
            {task.locks.map((lockId, idx) => (
              <div key={lockId} className="tm-lock-pill">
                <Lock size={12} />
                <span className="mono">{lockId}</span>
                <small>{lockId.startsWith("spin") ? "spin" : "mutex"}</small>
                <div className="tm-lock-actions">
                  <button
                    type="button"
                    aria-label={`Move ${lockId} outer`}
                    disabled={disabled || idx === 0}
                    onClick={() => moveLock(idx, -1)}
                  >
                    <ArrowUp size={12} />
                  </button>
                  <button
                    type="button"
                    aria-label={`Move ${lockId} inner`}
                    disabled={disabled || idx === task.locks.length - 1}
                    onClick={() => moveLock(idx, 1)}
                  >
                    <ArrowDown size={12} />
                  </button>
                  <button
                    type="button"
                    aria-label={`Remove ${lockId}`}
                    disabled={disabled}
                    onClick={() => removeLockFromTask(lockId)}
                  >
                    <X size={12} />
                  </button>
                </div>
              </div>
            ))}
            {task.locks.length === 0 && (
              <span className="tm-field-hint">No locks held (1 execution segment).</span>
            )}
          </div>

          <div className="tm-lock-adder">
            <input
              list="tm-known-locks"
              disabled={disabled || caps.forbidsLocks}
              placeholder="mutex_bus or spin_irq"
              value={newLockName}
              onChange={(e) => setNewLockName(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  addLockToTask(newLockName);
                }
              }}
            />
            <datalist id="tm-known-locks">
              {model.locks.map((l) => (
                <option key={l.id} value={l.id} />
              ))}
            </datalist>
            <button
              type="button"
              className="wb-button"
              disabled={disabled || caps.forbidsLocks || !newLockName.trim()}
              onClick={() => addLockToTask(newLockName)}
            >
              <Plus size={14} /> Add lock
            </button>
          </div>

          <SegmentEditor
            task={task}
            timeUnit={model.timeUnit}
            deterministicOnly={caps.requiresDeterministicSegments}
            disabled={disabled}
            onChangeSegments={(segments) =>
              onUpdateTask(task.id, (prev) => ({
                ...prev,
                segments,
                timing:
                  prev.timing.kind === "pending" &&
                  segments.every((s) => s.min !== null && s.max !== null)
                    ? { kind: "manual", provenance: "measured", method: "user-filled" }
                    : prev.timing,
              }))
            }
            onSwitchToManualSplit={
              task.timing.kind === "elf2tdg" && task.timing.split === "whole"
                ? () =>
                    onUpdateTask(task.id, (prev) =>
                      prev.timing.kind === "elf2tdg"
                        ? { ...prev, timing: { ...prev.timing, split: "manual" } }
                        : prev,
                    )
                : undefined
            }
          />
        </section>

        <section className="tm-inspector-group">
          <h4>Timing source &amp; provenance</h4>
          <label className="tm-field">
            <span>Source mode</span>
            <select
              disabled={disabled}
              value={
                task.timing.kind === "elf2tdg"
                  ? "elf2tdg"
                  : task.timing.kind === "pending"
                    ? "pending"
                    : `manual:${task.timing.provenance}`
              }
              onChange={(e) => {
                const val = e.target.value;
                onUpdateTask(task.id, (prev) => {
                  if (val === "pending") {
                    return normalizeTaskSegments({
                      ...prev,
                      segments: prev.segments.map((s) => ({ ...s, min: null, max: null })),
                      timing: { kind: "pending", runs: 10, timeout: 2 },
                    });
                  }
                  if (val.startsWith("manual:")) {
                    const provenance = val.split(":")[1] as
                      | "model"
                      | "estimated"
                      | "certified"
                      | "measured";
                    return normalizeTaskSegments({
                      ...prev,
                      segments: prev.segments.map((s) => ({
                        ...s,
                        min: s.min ?? 1,
                        max: s.max ?? 1,
                      })),
                      timing: { kind: "manual", provenance },
                    });
                  }
                  return prev;
                });
              }}
            >
              <option value="manual:estimated">Manual - Estimated</option>
              <option value="manual:measured">Manual - Measured</option>
              <option value="manual:certified">Manual - Certified bound</option>
              <option value="manual:model">Manual - Model default</option>
              <option value="pending">Pending (RTSL measured by llm)</option>
              {task.timing.kind === "elf2tdg" && (
                <option value="elf2tdg">ELF Static Analysis (elf2tdg)</option>
              )}
            </select>
          </label>

          {task.timing.kind === "manual" && (
            <label className="tm-field">
              <span>Provenance method / note</span>
              <input
                disabled={disabled}
                placeholder="e.g. datasheet, oscilloscope, aiT"
                value={task.timing.method ?? ""}
                onChange={(e) =>
                  onUpdateTask(task.id, (prev) =>
                    prev.timing.kind === "manual"
                      ? {
                          ...prev,
                          timing: { ...prev.timing, method: e.target.value || undefined },
                        }
                      : prev,
                  )
                }
              />
            </label>
          )}

          {task.timing.kind === "elf2tdg" && (
            <div className="tm-elf-card">
              <div className="tm-kv">
                <span>Root</span>
                <b className="mono">{task.timing.root}</b>
              </div>
              <div className="tm-kv">
                <span>Local cycles</span>
                <b className="mono">
                  {task.timing.bcetCycles !== undefined
                    ? `${Math.floor(task.timing.bcetCycles)}..${Math.ceil(task.timing.wcetCycles)} cy`
                    : `${Math.ceil(task.timing.wcetCycles)} cy`}
                </b>
              </div>
              {task.timing.frequencyHz && (
                <div className="tm-kv">
                  <span>Wall time</span>
                  <b className="mono">
                    {((task.timing.wcetCycles / task.timing.frequencyHz) * 1e6).toFixed(2)} us
                  </b>
                </div>
              )}
              <div className="tm-kv">
                <span>Bound status</span>
                <b className={`tm-status-${task.timing.status}`}>{task.timing.status}</b>
              </div>
              {onJumpToElfCfg && (
                <button
                  type="button"
                  className="wb-button wb-quiet tm-mini-btn"
                  onClick={() => onJumpToElfCfg(task.timing.kind === "elf2tdg" ? task.timing.root : task.id)}
                >
                  Inspect function CFG <ExternalLink size={13} />
                </button>
              )}
            </div>
          )}
        </section>
      </div>
    </aside>
  );
}
