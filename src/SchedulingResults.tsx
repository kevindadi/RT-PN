import { Fragment, useState } from "react";
import { ArrowRight, ChevronDown, ChevronRight, CircleAlert, CircleCheck, Clock3, Play } from "lucide-react";

import type { AnalysisPayload } from "./types";

export interface TraceStepItem {
  transition: string;
  duration: number;
}

export interface NonCompletionCert {
  initial_state?: number;
  cycle_duration?: number;
  prefix?: Array<{ transition_id?: number; transition?: string; delay?: number }>;
  cycle?: Array<{ transition_id?: number; transition?: string; delay?: number }>;
}

export interface WcrtDecomposition {
  available?: boolean;
  completed?: boolean;
  recovery_cost_param?: number;
  total_response?: number;
  initial_queue?: number;
  service_time?: number;
  interruption_time?: number;
  recovery_time?: number;
  spin_wait?: number;
  lock_wait?: number;
  inter_segment_wait?: number;
  other_wait?: number;
  first_dispatch_time?: number;
  first_dispatch_to_completion?: number;
  true_resumptions?: number;
  preemption_episodes?: number;
  events?: Array<{
    step_index?: number;
    transition?: string;
    category?: string;
    t_start?: number;
    t_end?: number;
    duration?: number;
  }>;
}

export interface SuspensionSummary {
  evaluated?: boolean;
  has_threshold?: boolean;
  threshold?: number | null;
  max_continuous_ub?: number | string | null;
  max_continuous_lb?: number | null;
  verdict?: string;
  verdict_reason?: string;
}

export interface TaskMetricRow {
  name?: string;
  core?: number;
  deadline?: number;
  wcrt?: number | null;
  wcrt_lb?: number | null;
  bcrt?: number | null;
  wcrt_exact?: boolean;
  wcrt_capped?: boolean;
  wcrt_evidence?: string;
  worst_spin_wait?: number | null;
  slack?: number | null;
  observed?: boolean;
  verdict?: string;
  deadline_missed?: boolean;
  worst_case_trace?: TraceStepItem[];
  wcrt_decomposition?: WcrtDecomposition;
  suspension?: SuspensionSummary;
  non_completion_certificate?: NonCompletionCert;
}

export interface ChainMetricRow {
  id?: string;
  tasks?: string[];
  observed?: boolean;
  bcrt?: number | null;
  wcrt?: number | null;
  wcrt_lb?: number | null;
  wcrt_exact?: boolean;
  deadline?: number | null;
  slack?: number | null;
  verdict?: string;
  deadline_missed?: boolean;
  worst_case_trace?: TraceStepItem[];
  non_completion_certificate?: NonCompletionCert;
}

export interface SchedulingMetrics {
  schedulable?: boolean | null;
  schedulability?: string;
  exact?: boolean;
  truncated?: boolean;
  lowering_ms?: number;
  exploration_ms?: number;
  metrics_ms?: number;
  peak_clock_dim?: number;
  peak_memory_kb?: number;
  recovery_cost?: number;
  horizon?: { truncated?: boolean; deadlock_analysis_certified?: boolean };
  deadlock_states?: number[];
  tasks?: TaskMetricRow[];
  chains?: ChainMetricRow[];
}

export interface ReplayWitness {
  id: string;
  label: string;
  kind: "deadlock" | "wcrt" | "chain" | "non-completion";
  steps: Array<{ transition: string; duration: number; phase?: "prefix" | "cycle" }>;
  cycleDuration?: number;
}

export function collectReplayWitnesses(payload: AnalysisPayload | null): ReplayWitness[] {
  if (!payload) return [];
  const metrics = schedulingMetrics(payload);
  const witnesses: ReplayWitness[] = [];

  for (const task of metrics.tasks ?? []) {
    if (!task.name) continue;
    if (task.worst_case_trace && task.worst_case_trace.length > 0) {
      witnesses.push({
        id: `wcrt:${task.name}`,
        label: `WCRT trace: ${task.name}`,
        kind: "wcrt",
        steps: task.worst_case_trace.map((s) => ({
          transition: s.transition,
          duration: s.duration,
        })),
      });
    }
    const cert = task.non_completion_certificate;
    if (cert && ((cert.prefix?.length ?? 0) > 0 || (cert.cycle?.length ?? 0) > 0)) {
      witnesses.push({
        id: `noncomp:${task.name}`,
        label: `Periodic non-completion: ${task.name}`,
        kind: "non-completion",
        cycleDuration: cert.cycle_duration,
        steps: [
          ...(cert.prefix ?? []).map((s) => ({
            transition: s.transition ?? "step",
            duration: s.delay ?? 0,
            phase: "prefix" as const,
          })),
          ...(cert.cycle ?? []).map((s) => ({
            transition: s.transition ?? "step",
            duration: s.delay ?? 0,
            phase: "cycle" as const,
          })),
        ],
      });
    }
  }

  for (const chain of metrics.chains ?? []) {
    if (!chain.id) continue;
    if (chain.worst_case_trace && chain.worst_case_trace.length > 0) {
      witnesses.push({
        id: `chain:${chain.id}`,
        label: `Chain WCRT: ${chain.id}`,
        kind: "chain",
        steps: chain.worst_case_trace.map((s) => ({
          transition: s.transition,
          duration: s.duration,
        })),
      });
    }
  }
  return witnesses;
}

export function schedulingMetrics(payload: AnalysisPayload | null): SchedulingMetrics {
  return (payload?.result.metrics ?? {}) as SchedulingMetrics;
}

export function schedulingOutcome(payload: AnalysisPayload) {
  const { result } = payload;
  const metrics = schedulingMetrics(payload);
  const partial = Boolean(result.partial || metrics.truncated || metrics.horizon?.truncated);
  const deadlocks = Array.isArray(metrics.deadlock_states) ? metrics.deadlock_states.length : 0;
  const certified =
    result.ok &&
    (result.scg.valid || metrics.exact === true) &&
    !partial &&
    metrics.exact === true &&
    metrics.horizon?.deadlock_analysis_certified !== false &&
    Array.isArray(metrics.deadlock_states);
  return { metrics, partial, deadlocks, certified };
}

const number = (value: number | null | undefined) =>
  typeof value === "number" && Number.isFinite(value)
    ? value.toLocaleString("en-US", { maximumFractionDigits: 3 })
    : "-";

function DecompositionCard({ dec }: { dec: WcrtDecomposition }) {
  const total = Math.max(dec.total_response ?? 0, 1);
  const segments = [
    { key: "Q (Queue)", value: dec.initial_queue ?? 0, color: "#7dd3fc" },
    { key: "C (Service)", value: dec.service_time ?? 0, color: "#7be3ce" },
    { key: "Preempt/Int", value: dec.interruption_time ?? 0, color: "#f3ca85" },
    { key: "Recovery", value: dec.recovery_time ?? 0, color: "#f9a8d4" },
    { key: "Spin wait", value: dec.spin_wait ?? 0, color: "#fca5a5" },
    { key: "Lock/Other wait", value: (dec.lock_wait ?? 0) + (dec.inter_segment_wait ?? 0) + (dec.other_wait ?? 0), color: "#bcb4ff" },
  ].filter((s) => s.value > 0);

  return (
    <div className="wb-decomp-card">
      <div className="wb-decomp-head">
        <strong>R = Q + C + S Decomposition</strong>
        <span className="mono">
          total {number(dec.total_response)} · preemptions {dec.preemption_episodes ?? 0}
        </span>
      </div>
      {segments.length > 0 && (
        <div className="wb-decomp-bar" aria-label="WCRT breakdown">
          {segments.map((seg) => (
            <div
              key={seg.key}
              title={`${seg.key}: ${number(seg.value)}`}
              style={{
                width: `${Math.max(2, (seg.value / total) * 100)}%`,
                background: seg.color,
              }}
            />
          ))}
        </div>
      )}
      <div className="wb-decomp-legend">
        {segments.map((seg) => (
          <span key={seg.key}>
            <i style={{ background: seg.color }} /> {seg.key}: <b className="mono">{number(seg.value)}</b>
          </span>
        ))}
      </div>
    </div>
  );
}

export function SchedulingResults({
  payload,
  onReplay,
  onReplayWitness,
  onStateSpace,
  onConfigure,
  onSelectTask,
}: {
  payload: AnalysisPayload;
  onReplay: () => void;
  onReplayWitness?: (witnessId: string) => void;
  onStateSpace: () => void;
  onConfigure: () => void;
  onSelectTask?: (taskName: string) => void;
}) {
  const { result } = payload;
  const { metrics, partial, deadlocks, certified } = schedulingOutcome(payload);
  const [expandedTask, setExpandedTask] = useState<string | null>(null);

  if (!result.ok) {
    return (
      <div className="wb-document">
        <section className="wb-notice wb-notice-warning">
          <CircleAlert aria-hidden="true" size={21} />
          <div>
            <h2>{result.canceled ? "Verification canceled" : "Verification could not finish"}</h2>
            <pre>{result.error}</pre>
          </div>
        </section>
      </div>
    );
  }

  const hasTrace = Boolean(payload.deadlock_trace?.length);
  const witnesses = collectReplayWitnesses(payload);
  const headline = hasTrace || (certified && deadlocks > 0)
    ? "Reachable deadlock found"
    : metrics.schedulable === false
      ? "Unschedulable (deadline miss or deadlock)"
      : certified && metrics.schedulable === true
        ? "Schedulable & deadlock-free"
        : certified
          ? "No reachable deadlock found"
          : "Verification status inconclusive";
  const description = hasTrace
    ? "Follow the transition sequence from the initial state to a deadlock."
    : certified
      ? `Exploration completed with ${number(result.scg.nodes.length || (metrics as { states?: number }).states || 0)} state classes.`
      : deadlocks > 0
        ? "The explored graph contains candidate deadlock states. No counterexample could be reconstructed."
        : "Review the bounds and diagnostics before drawing conclusions.";
  const Icon = hasTrace || !certified || deadlocks > 0 || metrics.schedulable === false ? CircleAlert : CircleCheck;
  const noticeTone =
    hasTrace || (certified && deadlocks > 0) || metrics.schedulable === false
      ? "danger"
      : certified
        ? "success"
        : "warning";
  const deadlineMisses = metrics.tasks?.filter((task) => task.deadline_missed).length;
  const { task_count: taskCount, known_core: knownCore, known_priority: knownPriority } = payload.docs;
  const incompleteInputs = taskCount > 0 && (knownCore < taskCount || knownPriority < taskCount);

  return (
    <div className="wb-document">
      <section className={`wb-notice wb-notice-${noticeTone}`}>
        <Icon size={22} aria-hidden="true" />
        <div><h2>{headline}</h2><p>{description}</p></div>
        {hasTrace
          ? <button className="wb-button" onClick={onReplay}>Replay counterexample <ArrowRight size={15} /></button>
          : witnesses.length > 0 && onReplayWitness
            ? <button className="wb-button" onClick={() => onReplayWitness(witnesses[0].id)}>Replay witness trace <ArrowRight size={15} /></button>
            : result.scg.nodes.length > 0 && <button className="wb-button" onClick={onStateSpace}>View state space <ArrowRight size={15} /></button>}
      </section>
      {partial && (
        <section className="wb-notice wb-notice-warning">
          <Clock3 size={20} aria-hidden="true" />
          <div><h2>Exploration incomplete</h2><p>Search limits stopped this run. Review the scope and timing bounds before drawing conclusions.</p></div>
          <button className="wb-button" onClick={onConfigure}>Review configuration</button>
        </section>
      )}
      {incompleteInputs && (
        <details className="wb-panel wb-disclosure">
          <summary>Review task assignment assumptions</summary>
          <p className="wb-muted">The input specifies a core for {knownCore} of {taskCount} tasks and a priority for {knownPriority} of {taskCount} tasks.</p>
          <pre className="wb-assumptions">{payload.docs.assumptions}</pre>
        </details>
      )}
      <dl className="wb-facts">
        <div><dt>State classes</dt><dd>{number(result.scg.nodes.length)}</dd></div>
        <div><dt>Proven deadline misses</dt><dd>{number(deadlineMisses)}</dd></div>
        <div><dt>Analysis duration</dt><dd>{number(result.elapsed_ms)} <small>ms</small></dd></div>
        {metrics.peak_clock_dim !== undefined && (
          <div><dt>Peak clocks / RSS</dt><dd>{number(metrics.peak_clock_dim)} <small>/ {number(metrics.peak_memory_kb)} KB</small></dd></div>
        )}
      </dl>

      <section className="wb-panel">
        <h2>Task timing</h2>
        <p className="wb-muted">
          Worst-case response time (WCRT) and deadline slack in model time units.
          {onSelectTask ? " Click a task name to edit it, or expand Details for R=Q+C+S decomposition and traces." : ""}
        </p>
        {metrics.tasks?.length ? (
          <div className="wb-table-scroll">
            <table className="wb-table">
              <thead>
                <tr>
                  <th>Task</th>
                  <th>Core</th>
                  <th>BCRT</th>
                  <th>WCRT [lb, ub]</th>
                  <th>Deadline</th>
                  <th>Slack</th>
                  <th>Status</th>
                  <th>Details</th>
                </tr>
              </thead>
              <tbody>
                {metrics.tasks.map((task, index) => {
                  const key = `${task.name ?? "task"}-${index}`;
                  const hasDetail = Boolean(
                    task.wcrt_decomposition?.available ||
                    task.suspension?.evaluated ||
                    (task.worst_case_trace && task.worst_case_trace.length > 0) ||
                    task.non_completion_certificate ||
                    (task.worst_spin_wait ?? 0) > 0,
                  );
                  const isExpanded = expandedTask === key;
                  return (
                    <Fragment key={key}>
                      <tr className={task.deadline_missed ? "tm-row-missed" : undefined}>
                        <th scope="row" className="mono">
                          {onSelectTask && task.name ? (
                            <button
                              type="button"
                              className="tm-link-btn mono"
                              onClick={() => onSelectTask(task.name!)}
                            >
                              {task.name}
                            </button>
                          ) : (
                            task.name ?? "Unnamed task"
                          )}
                        </th>
                        <td>{number(task.core)}</td>
                        <td className="mono">{task.observed === false ? "-" : number(task.bcrt)}</td>
                        <td>
                          {task.observed === false
                            ? "Unobserved"
                            : typeof task.wcrt === "number"
                              ? (
                                <>
                                  {task.wcrt_lb != null && task.wcrt_lb !== task.wcrt
                                    ? `[${number(task.wcrt_lb)}, ${number(task.wcrt)}]`
                                    : number(task.wcrt)}{" "}
                                  <small>{task.wcrt_capped ? "Capped" : task.wcrt_exact ? "Exact" : "Bound"}</small>
                                </>
                              )
                              : task.wcrt_lb != null
                                ? `>= ${number(task.wcrt_lb)}`
                                : "-"}
                        </td>
                        <td>{task.deadline && task.deadline > 0 ? number(task.deadline) : "-"}</td>
                        <td>{task.observed === false ? "-" : number(task.slack)}</td>
                        <td className={task.deadline_missed ? "wb-error-text" : undefined}>
                          {task.deadline_missed ? "Missed" : task.verdict?.replace(/_/g, " ") || "-"}
                        </td>
                        <td>
                          {hasDetail ? (
                            <button
                              type="button"
                              className="wb-button wb-quiet tm-mini-btn"
                              onClick={() => setExpandedTask(isExpanded ? null : key)}
                            >
                              {isExpanded ? <ChevronDown size={13} /> : <ChevronRight size={13} />}
                              {isExpanded ? "Hide" : "Inspect"}
                            </button>
                          ) : (
                            <span className="wb-muted mono">{task.wcrt_evidence || "-"}</span>
                          )}
                        </td>
                      </tr>
                      {isExpanded && (
                        <tr key={`${key}-detail`} className="wb-detail-row">
                          <td colSpan={8}>
                            <div className="wb-task-detail">
                              <div className="wb-badge-row">
                                {task.wcrt_evidence && <span className="sem-badge">{task.wcrt_evidence}</span>}
                                {(task.worst_spin_wait ?? 0) > 0 && (
                                  <span className="sem-badge">spin wait: {number(task.worst_spin_wait)}</span>
                                )}
                                {task.worst_case_trace && task.worst_case_trace.length > 0 && onReplayWitness && task.name && (
                                  <button
                                    type="button"
                                    className="wb-button wb-quiet tm-mini-btn"
                                    onClick={() => onReplayWitness(`wcrt:${task.name}`)}
                                  >
                                    <Play size={12} /> Replay WCRT trace ({task.worst_case_trace.length} steps)
                                  </button>
                                )}
                                {task.non_completion_certificate && onReplayWitness && task.name && (
                                  <button
                                    type="button"
                                    className="wb-button wb-quiet tm-mini-btn"
                                    onClick={() => onReplayWitness(`noncomp:${task.name}`)}
                                  >
                                    <Play size={12} /> Replay periodic non-completion
                                  </button>
                                )}
                              </div>
                              {task.wcrt_decomposition?.available && (
                                <DecompositionCard dec={task.wcrt_decomposition} />
                              )}
                              {task.suspension?.evaluated && (
                                <div className="wb-susp-card">
                                  <strong>Continuous suspension ({task.suspension.verdict ?? "evaluated"})</strong>
                                  <span className="mono">
                                    bounds [{number(task.suspension.max_continuous_lb)},{" "}
                                    {typeof task.suspension.max_continuous_ub === "number"
                                      ? number(task.suspension.max_continuous_ub)
                                      : String(task.suspension.max_continuous_ub ?? "-")}]
                                    {task.suspension.has_threshold && task.suspension.threshold != null
                                      ? ` | threshold > ${number(task.suspension.threshold)}`
                                      : ""}
                                  </span>
                                  {task.suspension.verdict_reason && (
                                    <small className="wb-muted">{task.suspension.verdict_reason}</small>
                                  )}
                                </div>
                              )}
                            </div>
                          </td>
                        </tr>
                      )}
                    </Fragment>
                  );
                })}
              </tbody>
            </table>
          </div>
        ) : <p className="wb-muted">This run returned no per-task timing results.</p>}
      </section>

      {metrics.chains && metrics.chains.length > 0 && (
        <section className="wb-panel">
          <h2>End-to-end chains</h2>
          <p className="wb-muted">Aggregate chain latency bounds certified across task sequences.</p>
          <div className="wb-table-scroll">
            <table className="wb-table">
              <thead>
                <tr>
                  <th>Chain</th>
                  <th>Tasks</th>
                  <th>BCRT</th>
                  <th>WCRT</th>
                  <th>Deadline</th>
                  <th>Slack</th>
                  <th>Status</th>
                  <th>Trace</th>
                </tr>
              </thead>
              <tbody>
                {metrics.chains.map((chain, idx) => (
                  <tr key={`${chain.id}-${idx}`} className={chain.deadline_missed ? "tm-row-missed" : undefined}>
                    <th scope="row" className="mono">{chain.id ?? "-"}</th>
                    <td className="mono">{(chain.tasks ?? []).join(" -> ")}</td>
                    <td className="mono">{number(chain.bcrt)}</td>
                    <td className="mono">
                      {number(chain.wcrt)} {chain.wcrt_exact ? <small>Exact</small> : ""}
                    </td>
                    <td className="mono">{chain.deadline && chain.deadline > 0 ? number(chain.deadline) : "-"}</td>
                    <td className="mono">{number(chain.slack)}</td>
                    <td className={chain.deadline_missed ? "wb-error-text" : undefined}>
                      {chain.deadline_missed ? "Missed" : chain.verdict?.replace(/_/g, " ") || "-"}
                    </td>
                    <td>
                      {chain.worst_case_trace && chain.worst_case_trace.length > 0 && onReplayWitness && chain.id ? (
                        <button
                          type="button"
                          className="wb-button wb-quiet tm-mini-btn"
                          onClick={() => onReplayWitness(`chain:${chain.id}`)}
                        >
                          <Play size={12} /> Replay
                        </button>
                      ) : (
                        "-"
                      )}
                    </td>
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
