import { useState } from "react";
import { Check, Cpu, Link2, Lock, Plus, Sparkles, Trash2 } from "lucide-react";
import { SCHEDULING_POLICIES } from "../Semantics";
import { TermHelp } from "../i18n/TermHelp";
import {
  normalizeTaskSegments,
  taskExecutionRange,
  type ChainSpec,
  type LockSpec,
  type SystemModel,
  type TaskSpec,
  type TimeUnit,
} from "../model/systemModel";
import type { AllocationReport } from "../types";

export function ResourceMatrix({
  model,
  allocation,
  allocateBusy,
  disabled,
  onUpdateSystem,
  onUpdateTask,
  onUpsertLock,
  onDeleteLock,
  onSelectTask,
  onRunAllocation,
  onAdoptAllocation,
}: {
  model: SystemModel;
  allocation: AllocationReport | null;
  allocateBusy: boolean;
  disabled?: boolean;
  onUpdateSystem: (
    patch: Partial<
      Pick<
        SystemModel,
        | "name"
        | "cores"
        | "coresPerCpu"
        | "timeUnit"
        | "policy"
        | "taskPlaceCapacity"
        | "corePolicies"
        | "chains"
      >
    >,
  ) => void;
  onUpdateTask: (taskId: string, updater: (prev: TaskSpec) => TaskSpec) => void;
  onUpsertLock: (lock: LockSpec) => void;
  onDeleteLock: (lockId: string) => void;
  onSelectTask: (taskId: string) => void;
  onRunAllocation: () => void;
  onAdoptAllocation: (assignment: Array<{ task: string; core: number }>) => void;
}) {
  const [lockInput, setLockInput] = useState("");
  const [lockKind, setLockKind] = useState<"mutex" | "spin">("mutex");
  const [chainIdInput, setChainIdInput] = useState("");
  const [chainTasksInput, setChainTasksInput] = useState("");
  const [chainDeadlineInput, setChainDeadlineInput] = useState("");

  const addLock = () => {
    const raw = lockInput.trim();
    if (!raw) return;
    const id = raw;
    onUpsertLock({ id, kind: lockKind });
    setLockInput("");
  };

  const addChain = () => {
    const id = chainIdInput.trim();
    const tasks = chainTasksInput
      .split(/[\s,->]+/)
      .map((s) => s.trim())
      .filter(Boolean);
    if (!id || tasks.length === 0) return;
    const dlRaw = chainDeadlineInput.trim();
    const dl = dlRaw === "" ? undefined : Number(dlRaw);
    const nextChain: ChainSpec = {
      id,
      tasks,
      ...(dl !== undefined && Number.isFinite(dl) && dl >= 0 ? { deadline: dl } : {}),
    };
    const existing = model.chains ?? [];
    const nextChains = existing.some((c) => c.id === id)
      ? existing.map((c) => (c.id === id ? nextChain : c))
      : [...existing, nextChain];
    onUpdateSystem({ chains: nextChains });
    setChainIdInput("");
    setChainTasksInput("");
    setChainDeadlineInput("");
  };

  const deleteChain = (id: string) => {
    onUpdateSystem({
      chains: (model.chains ?? []).filter((c) => c.id !== id),
    });
  };

  const parseCandidate = (entry: Record<string, unknown> | null | undefined) => {
    const raw = (entry?.assignment ?? []) as Array<{ task?: string; core?: number }>;
    return raw
      .filter((item): item is { task: string; core: number } =>
        typeof item.task === "string" && typeof item.core === "number",
      );
  };

  const allocReport = (allocation?.report ?? {}) as Record<string, unknown>;
  const allocSearch = (allocReport.search ?? {}) as Record<string, unknown>;
  const allocBest = allocReport.best as Record<string, unknown> | null | undefined;
  const allocPareto = (allocReport.pareto ?? []) as Array<Record<string, unknown>>;

  return (
    <div className="wb-document">
      <section className="wb-panel">
        <h2>System &amp; architecture settings</h2>
        <p className="wb-muted">
          Model-level hardware topology, base time unit, and default scheduling policy stored in the project.
        </p>
        <fieldset className="wb-fields" disabled={disabled}>
          <label>
            <span>System name</span>
            <input
              value={model.name}
              onChange={(e) => onUpdateSystem({ name: e.target.value })}
            />
          </label>
          <label>
            <span>Real CPU cores (num_cpus)</span>
            <input
              type="number"
              min={1}
              max={64}
              value={model.cores}
              onChange={(e) =>
                onUpdateSystem({ cores: Math.max(1, Math.min(64, Number(e.target.value) || 1)) })
              }
            />
          </label>
          <label>
            <span>Time unit</span>
            <select
              value={model.timeUnit}
              onChange={(e) => onUpdateSystem({ timeUnit: e.target.value as TimeUnit })}
            >
              <option value="ms">Milliseconds (ms)</option>
              <option value="s">Seconds (s)</option>
              <option value="us">Microseconds (us - TDG tick)</option>
              <option value="cycles">CPU cycles (TDG tick)</option>
            </select>
          </label>
          <label>
            <span>Model default policy</span>
            <select
              value={model.policy}
              onChange={(e) => onUpdateSystem({ policy: e.target.value })}
            >
              {SCHEDULING_POLICIES.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.label}
                </option>
              ))}
            </select>
          </label>
          <label>
            <span>Per-core capacity (cores_per_cpu)</span>
            <input
              type="number"
              min={1}
              max={16}
              value={model.coresPerCpu}
              onChange={(e) =>
                onUpdateSystem({ coresPerCpu: Math.max(1, Number(e.target.value) || 1) })
              }
            />
          </label>
          <label>
            <span>Task-chain capacity</span>
            <input
              type="number"
              min={1}
              max={8}
              value={model.taskPlaceCapacity}
              onChange={(e) =>
                onUpdateSystem({ taskPlaceCapacity: Math.max(1, Number(e.target.value) || 1) })
              }
            />
          </label>
        </fieldset>
      </section>

      <section className="wb-panel">
        <div className="wb-panel-heading">
          <div>
            <h2>
              Core allocation lanes <TermHelp term="core_allocation" />
            </h2>
            <p className="wb-muted">
              Periodic utilization uses sum(WCET / period) per core. Click Explore Allocations to search candidate domains (`core any` or sets) and adopt an optimal assignment.
            </p>
          </div>
          <button
            type="button"
            className="wb-button wb-primary"
            disabled={disabled || allocateBusy || model.tasks.length === 0}
            onClick={onRunAllocation}
          >
            <Sparkles size={15} /> {allocateBusy ? "Searching..." : "Explore allocations"}
          </button>
        </div>

        <div className="tm-core-lanes">
          {Array.from({ length: model.cores }, (_, coreIdx) => {
            const pinned = model.tasks.filter(
              (t) => t.placement.allowed !== "any" && (t.placement.core ?? 0) === coreIdx,
            );
            let utilization = 0;
            for (const t of pinned) {
              const range = taskExecutionRange(t);
              if (t.kind === "periodic" && t.activation.period && range.max !== null) {
                utilization += range.max / t.activation.period;
              }
            }
            const utilPct = Math.round(utilization * 100);

            return (
              <div key={coreIdx} className="tm-core-lane">
                <div className="tm-core-lane-head">
                  <strong>
                    <Cpu size={14} /> Core {coreIdx}
                  </strong>
                  <span className={utilPct > 100 ? "wb-error-text mono" : "mono"}>
                    {utilPct}% load
                  </span>
                </div>
                <select
                  className="tm-core-policy-select"
                  aria-label={`Core ${coreIdx} scheduling policy override`}
                  disabled={disabled}
                  value={model.corePolicies?.[String(coreIdx)] ?? ""}
                  onChange={(e) => {
                    const next = { ...(model.corePolicies ?? {}) };
                    if (e.target.value) {
                      next[String(coreIdx)] = e.target.value;
                    } else {
                      delete next[String(coreIdx)];
                    }
                    onUpdateSystem({ corePolicies: next });
                  }}
                >
                  <option value="">Policy: default ({model.policy})</option>
                  {SCHEDULING_POLICIES.map((p) => (
                    <option key={p.id} value={p.id}>
                      Core {coreIdx}: {p.label}
                    </option>
                  ))}
                </select>
                <div className="tm-util-bar">
                  <div
                    className={`tm-util-fill ${utilPct > 100 ? "tm-util-over" : ""}`}
                    style={{ width: `${Math.min(100, utilPct)}%` }}
                  />
                </div>
                <div className="tm-lane-tasks">
                  {pinned.map((task) => (
                    <div key={task.id} className="tm-lane-card">
                      <button
                        type="button"
                        className="tm-lane-name mono"
                        onClick={() => onSelectTask(task.id)}
                      >
                        {task.id}
                      </button>
                      <select
                        aria-label={`Move ${task.id} to core`}
                        disabled={disabled}
                        value={coreIdx}
                        onChange={(e) => {
                          const val = e.target.value;
                          onUpdateTask(task.id, (prev) =>
                            val === "any"
                              ? { ...prev, placement: { core: 0, allowed: "any" } }
                              : { ...prev, placement: { ...prev.placement, core: Number(val) } },
                          );
                        }}
                      >
                        {Array.from({ length: model.cores }, (_, c) => (
                          <option key={c} value={c}>
                            c{c}
                          </option>
                        ))}
                        <option value="any">any</option>
                      </select>
                    </div>
                  ))}
                  {pinned.length === 0 && <span className="tm-dim">Idle core</span>}
                </div>
              </div>
            );
          })}
        </div>

        {model.tasks.some((t) => t.placement.allowed === "any") && (
          <div className="tm-unpinned-strip">
            <strong>Unpinned (`core any`):</strong>
            {model.tasks
              .filter((t) => t.placement.allowed === "any")
              .map((t) => (
                <button
                  key={t.id}
                  type="button"
                  className="tm-chip tm-chip-active mono"
                  onClick={() => onSelectTask(t.id)}
                >
                  {t.id}
                </button>
              ))}
          </div>
        )}

        {allocation && (
          <div className="tm-alloc-results">
            <div className="tm-section-subhead">
              <span>
                Search summary: {String(allocSearch.strategy ?? "exhaustive")} | evaluated{" "}
                {String(allocSearch.evaluated ?? "-")} / domain{" "}
                {String(allocSearch.domain_size ?? "-")} | feasible{" "}
                {String(allocSearch.feasible_count ?? "-")}
              </span>
            </div>
            {allocBest && (
              <div className="tm-alloc-best">
                <div className="mono">
                  <strong>Best candidate:</strong>{" "}
                  {parseCandidate(allocBest)
                    .map((a) => `${a.task}->c${a.core}`)
                    .join("  ")}{" "}
                  | max WCRT {String(allocBest.max_wcrt ?? "-")}
                </div>
                <button
                  type="button"
                  className="wb-button wb-primary"
                  disabled={disabled}
                  onClick={() => onAdoptAllocation(parseCandidate(allocBest))}
                >
                  <Check size={14} /> Adopt best assignment
                </button>
              </div>
            )}
            {allocPareto.length > 0 && (
              <table className="wb-table">
                <thead>
                  <tr>
                    <th>Pareto assignment</th>
                    <th>Max WCRT</th>
                    <th>Max core load</th>
                    <th>Deadlocks</th>
                    <th>States</th>
                    <th>Action</th>
                  </tr>
                </thead>
                <tbody>
                  {allocPareto.map((row, idx) => {
                    const candidate = parseCandidate(row);
                    return (
                      <tr key={idx}>
                        <td className="mono">
                          {candidate.map((a) => `${a.task}->c${a.core}`).join(" ")}
                        </td>
                        <td>{String(row.max_wcrt ?? "-")}</td>
                        <td>{String(row.max_core_load ?? "-")}</td>
                        <td>{String(row.deadlock_states ?? "-")}</td>
                        <td>{String(row.states ?? "-")}</td>
                        <td>
                          <button
                            type="button"
                            className="wb-button wb-quiet tm-mini-btn"
                            disabled={disabled}
                            onClick={() => onAdoptAllocation(candidate)}
                          >
                            Adopt
                          </button>
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            )}
          </div>
        )}
      </section>

      <section className="wb-panel">
        <h2>Shared synchronization locks &amp; ceilings</h2>
        <p className="wb-muted">
          Mutex locks suspend on preemption (PIP/PCP/SRP); spin locks hold the CPU across critical sections. Ceiling shows max base priority for PCP/SRP.
        </p>
        <div className="tm-toolbar" style={{ marginTop: 10 }}>
          <select
            disabled={disabled}
            value={lockKind}
            onChange={(e) => setLockKind(e.target.value as "mutex" | "spin")}
          >
            <option value="mutex">mutex_*</option>
            <option value="spin">spin_*</option>
          </select>
          <input
            disabled={disabled}
            placeholder="Lock name, e.g. spi_bus"
            value={lockInput}
            onChange={(e) => setLockInput(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                addLock();
              }
            }}
          />
          <button
            type="button"
            className="wb-button"
            disabled={disabled || !lockInput.trim()}
            onClick={addLock}
          >
            <Plus size={14} /> Declare lock
          </button>
        </div>

        {model.locks.length > 0 ? (
          <div className="wb-table-scroll">
            <table className="wb-table">
              <thead>
                <tr>
                  <th>Lock</th>
                  <th>Type</th>
                  <th>Priority ceiling</th>
                  {model.tasks.map((t) => (
                    <th key={t.id} className="mono">
                      {t.id}
                    </th>
                  ))}
                  <th />
                </tr>
              </thead>
              <tbody>
                {model.locks.map((lock) => {
                  const contenders = model.tasks.filter((t) => t.locks.includes(lock.id));
                  const ceiling =
                    contenders.length > 0
                      ? Math.max(...contenders.map((t) => t.priority ?? 100))
                      : null;
                  return (
                    <tr key={lock.id}>
                      <th scope="row" className="mono">
                        <Lock size={12} /> {lock.id}
                      </th>
                      <td>{lock.kind}</td>
                      <td className="mono">{ceiling !== null ? ceiling : "-"}</td>
                      {model.tasks.map((task) => {
                        const checked = task.locks.includes(lock.id);
                        return (
                          <td key={task.id}>
                            <input
                              type="checkbox"
                              aria-label={`${task.id} uses ${lock.id}`}
                              disabled={disabled}
                              checked={checked}
                              onChange={(e) =>
                                onUpdateTask(task.id, (prev) =>
                                  normalizeTaskSegments({
                                    ...prev,
                                    locks: e.target.checked
                                      ? [...prev.locks, lock.id]
                                      : prev.locks.filter((id) => id !== lock.id),
                                  }),
                                )
                              }
                            />
                          </td>
                        );
                      })}
                      <td>
                        <button
                          type="button"
                          className="wb-button wb-icon"
                          aria-label={`Delete lock ${lock.id}`}
                          disabled={disabled}
                          onClick={() => onDeleteLock(lock.id)}
                        >
                          <Trash2 size={14} />
                        </button>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        ) : (
          <p className="wb-muted" style={{ marginTop: 10 }}>
            No shared locks declared yet.
          </p>
        )}
      </section>

      <section className="wb-panel">
        <h2>End-to-end chains (v2.0)</h2>
        <p className="wb-muted">
          Track multi-task end-to-end latency and optional chain deadline verification across precedence/EDF paths.
        </p>
        <div className="tm-toolbar" style={{ marginTop: 10 }}>
          <input
            disabled={disabled}
            placeholder="Chain ID, e.g. e2e_ctrl"
            value={chainIdInput}
            onChange={(e) => setChainIdInput(e.target.value)}
          />
          <input
            disabled={disabled}
            list="tm-chain-task-ids"
            placeholder="Tasks in order, e.g. sensor, fusion, display"
            value={chainTasksInput}
            onChange={(e) => setChainTasksInput(e.target.value)}
          />
          <datalist id="tm-chain-task-ids">
            {model.tasks.map((t) => (
              <option key={t.id} value={t.id} />
            ))}
          </datalist>
          <input
            type="number"
            min={0}
            disabled={disabled}
            placeholder="Deadline (optional)"
            value={chainDeadlineInput}
            onChange={(e) => setChainDeadlineInput(e.target.value)}
          />
          <button
            type="button"
            className="wb-button"
            disabled={disabled || !chainIdInput.trim() || !chainTasksInput.trim()}
            onClick={addChain}
          >
            <Plus size={14} /> Add chain
          </button>
        </div>

        {(model.chains?.length ?? 0) > 0 ? (
          <div className="wb-table-scroll">
            <table className="wb-table">
              <thead>
                <tr>
                  <th>Chain</th>
                  <th>Task sequence</th>
                  <th>Deadline</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {(model.chains ?? []).map((chain) => (
                  <tr key={chain.id}>
                    <th scope="row" className="mono">
                      <Link2 size={12} /> {chain.id}
                    </th>
                    <td className="mono">{chain.tasks.join(" -> ")}</td>
                    <td className="mono">{chain.deadline !== undefined ? chain.deadline : "-"}</td>
                    <td>
                      <button
                        type="button"
                        className="wb-button wb-icon"
                        aria-label={`Delete chain ${chain.id}`}
                        disabled={disabled}
                        onClick={() => deleteChain(chain.id)}
                      >
                        <Trash2 size={14} />
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : (
          <p className="wb-muted" style={{ marginTop: 10 }}>
            No end-to-end chains declared yet.
          </p>
        )}
      </section>
    </div>
  );
}
