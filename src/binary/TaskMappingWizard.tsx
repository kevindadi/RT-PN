import { useEffect, useState } from "react";
import { AlertTriangle, ArrowRight, Cpu, Lock, RefreshCw } from "lucide-react";
import { binarySystemModel } from "../api";
import {
  normalizeSystemModel,
  type DependencySpec,
  type ElfSystemCandidates,
  type LockSpec,
  type SystemModel,
  type TaskKind,
  type TaskSpec,
} from "../model/systemModel";
import type { ElfWorkflow } from "../types";

interface DraftRow {
  included: boolean;
  taskId: string;
  rootName: string;
  functionId: string;
  address: string;
  rootKind: string;
  kind: TaskKind;
  core: number;
  priority: number;
  period: string;
  deadline: string;
  bcetCycles?: number;
  wcetCycles: number;
  status: "bounded" | "partial" | "unbounded" | "unknown";
  confidence: string;
  irqNumber?: number;
  vectorNumber?: number;
  locksText: string;
}

export function TaskMappingWizard({
  binary,
  existingModel,
  onPromoteModel,
  onRefreshModelTimings,
  onOpenConfig,
}: {
  binary: ElfWorkflow;
  existingModel: SystemModel | null;
  onPromoteModel: (model: SystemModel) => void;
  onRefreshModelTimings: (candidates: ElfSystemCandidates, runId: string) => void;
  onOpenConfig: () => void;
}) {
  const [candidates, setCandidates] = useState<ElfSystemCandidates | null>(null);
  const [rows, setRows] = useState<DraftRow[]>([]);
  const [depEnabled, setDepEnabled] = useState<Record<number, boolean>>({});
  const [systemCores, setSystemCores] = useState(2);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  const [refreshNote, setRefreshNote] = useState("");

  const cfgArtifact = binary.artifacts.find((p) => p.endsWith(".cfg.json")) ?? "";

  useEffect(() => {
    if (!cfgArtifact) {
      setError("No saved .cfg.json artifact found. Run firmware timing analysis first.");
      return;
    }
    let alive = true;
    setLoading(true);
    setError("");
    binarySystemModel(cfgArtifact, binary.elf_path)
      .then((res) => {
        if (!alive) return;
        setCandidates(res);
        setSystemCores(Math.max(1, res.cores));
        const freq = res.frequencyHz ?? 0;
        const defaultPeriodCycles = freq > 0 ? String(Math.round(freq * 0.01)) : "100000";

        setRows(
          res.tasks.map((cand) => {
            const locks = Array.from(
              new Set(cand.lockEvents.map((ev) => ev.suggestedLock)),
            );
            return {
              included: cand.includedByDefault,
              taskId: cand.id,
              rootName: cand.name,
              functionId: cand.functionId,
              address: cand.address,
              rootKind: cand.rootKind,
              kind: cand.suggestedKind,
              core: cand.coreId,
              priority: cand.rootKind === "isr" ? 140 : 100,
              period: cand.suggestedKind === "periodic" ? defaultPeriodCycles : "",
              deadline: cand.suggestedKind === "periodic" ? defaultPeriodCycles : "",
              bcetCycles: cand.bcetCycles ?? undefined,
              wcetCycles: cand.wcetCycles,
              status: cand.status,
              confidence: cand.confidence,
              irqNumber: cand.irqNumber ?? undefined,
              vectorNumber: cand.vectorNumber ?? undefined,
              locksText: locks.join(", "),
            };
          }),
        );

        const initialDeps: Record<number, boolean> = {};
        res.dependencies.forEach((dep, idx) => {
          initialDeps[idx] = Boolean(dep.fromTask && dep.toTask && dep.fromTask !== dep.toTask);
        });
        setDepEnabled(initialDeps);
      })
      .catch((reason) => {
        if (alive) setError(String(reason));
      })
      .finally(() => {
        if (alive) setLoading(false);
      });
    return () => {
      alive = false;
    };
  }, [cfgArtifact, binary.elf_path]);

  const updateRow = (index: number, patch: Partial<DraftRow>) => {
    setRows((prev) => prev.map((r, i) => (i === index ? { ...r, ...patch } : r)));
  };

  const buildPromotedModel = () => {
    if (!candidates) return;
    const activeRows = rows.filter((r) => r.included && r.taskId.trim().length > 0);
    if (activeRows.length === 0) {
      setError("Select at least one execution root to build a task model.");
      return;
    }

    const runId = `elf-${Date.now()}`;
    const lockMap = new Map<string, LockSpec>();
    const fnToTaskId = new Map<string, string>();

    const tasks: TaskSpec[] = activeRows.map((row) => {
      fnToTaskId.set(row.functionId, row.taskId.trim());
      const locks = row.locksText
        .split(/[\s,;]+/)
        .map((s) => s.trim())
        .filter(Boolean)
        .map((s) => (s.startsWith("mutex") || s.startsWith("spin") ? s : `mutex_${s}`));
      for (const lockId of locks) {
        lockMap.set(lockId, {
          id: lockId,
          kind: lockId.startsWith("spin") ? "spin" : "mutex",
        });
      }
      const periodNum = row.period.trim() ? Number(row.period) : undefined;
      const deadlineNum = row.deadline.trim() ? Number(row.deadline) : undefined;
      const lo = Math.max(0, Math.floor(row.bcetCycles ?? row.wcetCycles));
      const hi = Math.max(lo, Math.ceil(row.wcetCycles));

      return {
        id: row.taskId.trim(),
        kind: row.kind,
        activation: {
          period: row.kind === "periodic" && periodNum && periodNum > 0 ? periodNum : undefined,
          start: true,
          end: true,
        },
        deadline: deadlineNum && deadlineNum > 0 ? deadlineNum : undefined,
        priority: row.priority,
        placement: { core: Math.max(0, Math.min(systemCores - 1, row.core)) },
        locks,
        segments: [{ min: lo, max: hi, label: "exec" }],
        timing: {
          kind: "elf2tdg",
          runId,
          elfPath: binary.elf_path,
          root: row.rootName,
          functionId: row.functionId,
          bcetCycles: row.bcetCycles,
          wcetCycles: row.wcetCycles,
          frequencyHz: candidates.frequencyHz ?? undefined,
          status: row.status,
          split: "whole",
          artifactSha256: candidates.profileSha256 ?? undefined,
        },
        irq:
          row.irqNumber !== undefined || row.vectorNumber !== undefined
            ? { irqNumber: row.irqNumber, vector: row.vectorNumber }
            : undefined,
      };
    });

    // Map enabled concurrency dependencies
    const includedIds = new Set(tasks.map((t) => t.id));
    const groupedFork = new Map<string, string[]>();
    const edges: DependencySpec[] = [];
    let edgeSeq = 1;

    candidates.dependencies.forEach((dep, idx) => {
      if (!depEnabled[idx]) return;
      const src =
        fnToTaskId.get(dep.fromFunction) ??
        (dep.fromTask && includedIds.has(dep.fromTask) ? dep.fromTask : undefined);
      const dst =
        fnToTaskId.get(dep.toFunction) ??
        (dep.toTask && includedIds.has(dep.toTask) ? dep.toTask : undefined);
      if (!src || !dst || src === dst) return;
      const list = groupedFork.get(src) ?? [];
      if (!list.includes(dst)) list.push(dst);
      groupedFork.set(src, list);
    });

    for (const [src, dsts] of groupedFork.entries()) {
      edges.push({
        id: `dep_${edgeSeq++}`,
        kind: dsts.length > 1 ? "fork" : "seq",
        sources: [src],
        targets: dsts,
      });
    }

    const stem =
      (binary.elf_path.split(/[\\/]/).pop() ?? "firmware").replace(/\.[^.]+$/, "") ||
      "firmware";

    const model = normalizeSystemModel({
      name: `${stem}_system`,
      cores: Math.max(1, systemCores),
      coresPerCpu: 1,
      timeUnit: "cycles",
      policy: lockMap.size > 0 ? "pip" : "fixed_prior_with_resume",
      taskPlaceCapacity: 1,
      tasks,
      locks: Array.from(lockMap.values()),
      edges,
      interrupts: [],
      origin: {
        kind: "elf",
        path: binary.elf_path,
        sha256: candidates.profileSha256 ?? undefined,
      },
    });
    onPromoteModel(model);
  };

  if (loading) {
    return (
      <div className="wb-empty" role="status">
        <RefreshCw size={22} className="spin" />
        <h2>Extracting execution roots and concurrency sites...</h2>
      </div>
    );
  }

  const hasBoundElfTasks = Boolean(
    existingModel?.tasks.some((t) => t.timing.kind === "elf2tdg"),
  );
  const hasLockedRows = rows.some((r) => r.included && r.locksText.trim().length > 0);
  const hasUnboundedRows = rows.some((r) => r.included && r.status !== "bounded");

  return (
    <div className="wb-document">
      <section className="wb-notice">
        <Cpu size={21} />
        <div>
          <h2>Bridge ELF local timing into a PTPN task model (cycles)</h2>
          <p>
            elf2tdg recovers execution roots, local cycle bounds, RTOS lock call sites, and spawn edges.
            Supply system-level attributes (cores, priorities, periods/deadlines in <strong>cycles</strong>, and global lock names) to verify scheduling and deadlocks in PTPN.
          </p>
        </div>
        <div className="wb-actions">
          {hasBoundElfTasks && candidates && (
            <button
              type="button"
              className="wb-button"
              onClick={() => {
                onRefreshModelTimings(candidates, `elf-${Date.now()}`);
                setRefreshNote("Refreshed ELF cycle bounds in the active task model without overwriting periods or priorities.");
              }}
            >
              <RefreshCw size={14} /> Refresh existing model timings
            </button>
          )}
          <button
            type="button"
            className="wb-button wb-primary"
            disabled={!candidates || rows.every((r) => !r.included)}
            onClick={buildPromotedModel}
          >
            Build task model &amp; edit <ArrowRight size={15} />
          </button>
        </div>
      </section>

      {error && <p className="wb-error-text" role="alert">{error}</p>}
      {refreshNote && <p className="wb-muted" role="status">{refreshNote}</p>}

      {hasUnboundedRows && (
        <section className="wb-notice wb-notice-warning">
          <AlertTriangle size={19} />
          <div>
            <h2>Some selected roots do not have a bounded WCET yet</h2>
            <p>
              Enable a <code>[wcet]</code> board profile or loop bounds in Configuration for tighter local cycle bounds. Static block sums are used as fallback estimates.
            </p>
          </div>
          <button type="button" className="wb-button" onClick={onOpenConfig}>
            Configure hardware &amp; WCET
          </button>
        </section>
      )}

      {hasLockedRows && (
        <section className="wb-notice wb-notice-warning">
          <Lock size={19} />
          <div>
            <h2>Unsplit lock timing warning (split: whole)</h2>
            <p>
              elf2tdg detects lock call sites without splitting pre / critical / post cycle bounds yet. Promoted locked tasks remain analyzable with a warning; critical-section duration starts at 0 cycles unless refined manually in the Task Inspector.
            </p>
          </div>
        </section>
      )}

      <section className="wb-panel">
        <div className="wb-panel-heading">
          <h2>Execution roots ({rows.length})</h2>
          <label className="tm-inline-toggle">
            <span>Total CPU cores in target system:</span>
            <input
              type="number"
              min={1}
              max={64}
              className="tm-small-num"
              value={systemCores}
              onChange={(e) => setSystemCores(Math.max(1, Number(e.target.value) || 1))}
            />
          </label>
        </div>
        {candidates?.frequencyHz ? (
          <p className="wb-muted">
            Core clock {(candidates.frequencyHz / 1e6).toFixed(1)} MHz: 1 ms ={" "}
            {Math.round(candidates.frequencyHz / 1000).toLocaleString("en-US")} cycles, 100 us ={" "}
            {Math.round(candidates.frequencyHz / 10_000).toLocaleString("en-US")} cycles.
          </p>
        ) : (
          <p className="wb-muted">
            Time unit is CPU cycles. Enter periods and relative deadlines in cycles.
          </p>
        )}

        <div className="wb-table-scroll">
          <table className="tm-grid">
            <thead>
              <tr>
                <th>Use</th>
                <th>Task ID</th>
                <th>Root kind</th>
                <th>Local cycles</th>
                <th>Status</th>
                <th>Model kind</th>
                <th>Core</th>
                <th>Priority</th>
                <th>Period (cy)</th>
                <th>Deadline (cy)</th>
                <th>Global locks (mutex_*/spin_*)</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row, idx) => (
                <tr key={`${row.functionId}-${idx}`} className={row.included ? "" : "tm-row-dim"}>
                  <td>
                    <input
                      type="checkbox"
                      aria-label={`Include ${row.taskId}`}
                      checked={row.included}
                      onChange={(e) => updateRow(idx, { included: e.target.checked })}
                    />
                  </td>
                  <td>
                    <input
                      className="tm-cell-input mono"
                      value={row.taskId}
                      onChange={(e) => updateRow(idx, { taskId: e.target.value })}
                    />
                    <small className="tm-dim mono" style={{ display: "block" }}>
                      {row.address}
                    </small>
                  </td>
                  <td>
                    <span className="tm-mini-pill">{row.rootKind}</span>
                    {row.irqNumber !== undefined && (
                      <small className="mono"> IRQ {row.irqNumber}</small>
                    )}
                  </td>
                  <td className="mono">
                    {row.bcetCycles !== undefined
                      ? `${Math.floor(row.bcetCycles)}..${Math.ceil(row.wcetCycles)}`
                      : Math.ceil(row.wcetCycles)}
                  </td>
                  <td>
                    <span className={`tm-status-${row.status}`}>{row.status}</span>
                  </td>
                  <td>
                    <select
                      value={row.kind}
                      onChange={(e) => updateRow(idx, { kind: e.target.value as TaskKind })}
                    >
                      <option value="periodic">periodic</option>
                      <option value="aperiodic">aperiodic</option>
                      <option value="normal">normal</option>
                      <option value="interrupt">interrupt</option>
                    </select>
                  </td>
                  <td>
                    <select
                      value={row.core}
                      onChange={(e) => updateRow(idx, { core: Number(e.target.value) })}
                    >
                      {Array.from({ length: systemCores }, (_, c) => (
                        <option key={c} value={c}>
                          c{c}
                        </option>
                      ))}
                    </select>
                  </td>
                  <td>
                    <input
                      type="number"
                      className="tm-cell-input mono"
                      value={row.priority}
                      onChange={(e) => updateRow(idx, { priority: Number(e.target.value) || 100 })}
                    />
                  </td>
                  <td>
                    {row.kind === "periodic" ? (
                      <input
                        type="number"
                        min={1}
                        className="tm-cell-input mono"
                        value={row.period}
                        onChange={(e) => updateRow(idx, { period: e.target.value })}
                      />
                    ) : (
                      <span className="tm-dim">-</span>
                    )}
                  </td>
                  <td>
                    <input
                      type="number"
                      min={0}
                      className="tm-cell-input mono"
                      value={row.deadline}
                      onChange={(e) => updateRow(idx, { deadline: e.target.value })}
                    />
                  </td>
                  <td>
                    <input
                      className="tm-cell-input mono"
                      placeholder="mutex_1, ..."
                      value={row.locksText}
                      onChange={(e) => updateRow(idx, { locksText: e.target.value })}
                    />
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>

      {candidates && candidates.dependencies.length > 0 && (
        <section className="wb-panel">
          <h2>Recovered concurrency dependencies ({candidates.dependencies.length})</h2>
          <p className="wb-muted">
            Confirm which recovered spawn / join / callback edges should become task dependencies.
          </p>
          <div className="wb-table-scroll">
            <table className="wb-table">
              <thead>
                <tr>
                  <th>Import</th>
                  <th>Kind</th>
                  <th>From</th>
                  <th>To</th>
                  <th>Runtime API</th>
                  <th>Confidence</th>
                </tr>
              </thead>
              <tbody>
                {candidates.dependencies.map((dep, idx) => (
                  <tr key={idx}>
                    <td>
                      <input
                        type="checkbox"
                        checked={Boolean(depEnabled[idx])}
                        disabled={!dep.fromTask || !dep.toTask}
                        onChange={(e) =>
                          setDepEnabled((prev) => ({ ...prev, [idx]: e.target.checked }))
                        }
                      />
                    </td>
                    <td>{dep.kind}</td>
                    <td className="mono">{dep.fromTask || dep.fromFunction}</td>
                    <td className="mono">{dep.toTask || dep.toFunction}</td>
                    <td className="mono">{dep.api || "-"}</td>
                    <td>{dep.confidence}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>
      )}
    </div>
  );
}
