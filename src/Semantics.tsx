import { useEffect, useState } from "react";
import { CheckCircle2, Play, RefreshCw } from "lucide-react";

import { useI18n } from "./i18n/context";
import { TermHelp } from "./i18n/TermHelp";
import { Mermaid } from "./Mermaid";
import type { SweepEntry } from "./types";

export interface SchedulingPolicy {
  id: string;
  label: string;
  family: string;
  orderRule: string;
  clocks: string;
  extraState: string[];
  firing: string[];
  locks: string;
  restrictions: string;
  tieSensitive: boolean;
}

export const SCHEDULING_POLICIES: SchedulingPolicy[] = [
  {
    id: "fixed",
    label: "Fixed priority",
    family: "static priority",
    orderRule: "E_pri = { t  in  E_struct | priority(t) is maximal }",
    clocks: "x0, h_t (execution), w_t (suspension; projected out by default)",
    extraState: [],
    firing: [
      "Native fixed-priority analysis with resume-style preemption.",
      "Equal priorities are resolved by the tie mode (fifo or arbitrary).",
    ],
    locks:
      "mutex critical sections may suspend: h_t is frozen, w_t runs; spin critical sections are non-suspendable.",
    restrictions: "one in-flight job per task.",
    tieSensitive: true,
  },
  {
    id: "fixed_prior_with_resume",
    label: "Fixed priority | resume preemption",
    family: "static priority",
    orderRule: "E_pri = { t  in  E_struct | priority(t) is maximal }",
    clocks: "x0, h_t, w_t (suspension projected out by default)",
    extraState: [],
    firing: [
      "Engine-native preemption: a higher-priority enabled transition preempts the running one.",
      "The preempted execution clock h_t is frozen and resumed without losing work.",
    ],
    locks: "mutex owners may suspend; PIP/PCP/SRP-style inheritance applies only when the lock protocol is selected.",
    restrictions: "one in-flight job per task; recommended for native analysis.",
    tieSensitive: true,
  },
  {
    id: "fixed_prior_with_restart",
    label: "Fixed priority | restart preemption",
    family: "static priority",
    orderRule: "E_pri = { t  in  E_struct | priority(t) is maximal }",
    clocks: "x0, h_t (reset on preemption)",
    extraState: [],
    firing: [
      "Structural restart preemption: the preempted segment is discarded and re-executed from its start.",
      "The lowering emits an explicit restart structure, so no frozen clock is kept.",
    ],
    locks: "restart applies to the preempted execution segment, not across a held mutex.",
    restrictions: "one in-flight job per task.",
    tieSensitive: true,
  },
  {
    id: "rm",
    label: "Rate monotonic (RM)",
    family: "static priority (derived)",
    orderRule: "priority(t) = ordered by period p_t (shorter p_t -> higher priority)",
    clocks: "x0, h_t, w_t",
    extraState: [],
    firing: [
      "Priorities are recomputed from task periods at lowering; resume-style fixed-priority firing.",
      "The model's declared priority field is ignored.",
    ],
    locks: "fixed-priority suspension semantics.",
    restrictions: "periodic or start-bound tasks carry the period used by the assignment.",
    tieSensitive: true,
  },
  {
    id: "dm",
    label: "Deadline monotonic (DM)",
    family: "static priority (derived)",
    orderRule: "priority(t) = ordered by relative deadline D_t (shorter D_t -> higher priority)",
    clocks: "x0, h_t, w_t",
    extraState: [],
    firing: [
      "Priorities are recomputed from relative deadlines at lowering; resume-style fixed-priority firing.",
      "The model's declared priority field is ignored.",
    ],
    locks: "fixed-priority suspension semantics.",
    restrictions: "every task needs a deadline for the assignment.",
    tieSensitive: true,
  },
  {
    id: "pip",
    label: "Priority inheritance (PIP)",
    family: "static priority + lock protocol",
    orderRule: "effective priority(t) = max(own priority, max priority of tasks blocked by t)",
    clocks: "x0, h_t, w_t",
    extraState: ["lock ownership L(m) subset T derived from the marking"],
    firing: [
      "Lock owners inherit the priority of blocked higher-priority tasks; E_pri is computed from effective priorities.",
      "Firing re-derives ownership and the effective priorities of the new state class.",
    ],
    locks: "mutex only; spin sections stay non-suspendable. Requires task_place_capacity = 1.",
    restrictions: "one in-flight job per task.",
    tieSensitive: true,
  },
  {
    id: "pcp",
    label: "Priority ceiling (PCP)",
    family: "static priority + lock protocol",
    orderRule: "admission: priority(t) > system ceiling Gamma; effective priority = max(own, inherited)",
    clocks: "x0, h_t, w_t",
    extraState: ["static lock ceilings", "system ceiling Gamma = max ceiling of locked resources"],
    firing: [
      "Ceiling-based admission gates which structurally enabled transitions may acquire locks.",
      "Prevents chained blocking and single-core mutex deadlocks.",
    ],
    locks: "mutex only, task_place_capacity = 1, one in-flight job per task.",
    restrictions: "classical protocol is uniprocessor; multi-core support is guarded.",
    tieSensitive: true,
  },
  {
    id: "srp",
    label: "Stack resource policy (SRP)",
    family: "static priority + lock protocol",
    orderRule: "start gate: fire only if priority(t) > Gamma; no runtime priority inheritance needed",
    clocks: "x0, h_t, w_t",
    extraState: ["static lock ceilings", "global system ceiling Gamma"],
    firing: [
      "Preemption admission is gated at job start by the global system ceiling.",
      "Guarantees deadlock freedom and at-most-one critical-section block on a core.",
    ],
    locks: "mutex only, task_place_capacity = 1, one in-flight job per task.",
    restrictions: "classical protocol is uniprocessor; multi-core support is guarded.",
    tieSensitive: true,
  },
  {
    id: "edf",
    label: "Earliest deadline first (EDF)",
    family: "dynamic priority (job-clock)",
    orderRule: "E_pri = { t  in  E_struct | absolute deadline d_t is minimal among released jobs }",
    clocks: "x0, r_i (per-job release), h_t, w_t",
    extraState: ["one in-flight job per task", "per-job release clock r_i"],
    firing: [
      "Time elapse observes r_i; firing dispatches the job with the earliest absolute deadline.",
      "Tied deadlines are enumerated as separate scheduling branches.",
    ],
    locks: "unsupported: EDF models must not use locks.",
    restrictions:
      "statically partitioned multi-core: cores_per_cpu = 1, one in-flight job/task, no locks, no dependency-driven releases.",
    tieSensitive: true,
  },
  {
    id: "fifo",
    label: "FIFO (arrival order)",
    family: "dynamic priority (job-clock)",
    orderRule: "E_pri = { t  in  E_struct | r_t is minimal (earliest release) }",
    clocks: "x0, r_i (per-job release), h_t, w_t",
    extraState: ["per-job release clock r_i"],
    firing: [
      "Non-preemptive FIFO: arrival-order branches per core; running job holds the core until completion.",
      "Time elapse and firing are ordered by release clocks.",
    ],
    locks: "unsupported: FIFO models must not use locks.",
    restrictions:
      "statically partitioned multi-core: cores_per_cpu = 1, one in-flight job/task, no locks or dependency-driven releases.",
    tieSensitive: true,
  },
  {
    id: "llf",
    label: "Least laxity first (event-driven LLF)",
    family: "dynamic priority (laxity clock)",
    orderRule: "E_pri = { t  in  E_struct | laxity chi_t = D_t - now - remaining_work_t is minimal }",
    clocks: "x0, chi_i (laxity), h_t; deterministic segments only",
    extraState: ["laxity clocks chi_i", "deterministic (zero-width) execution segments"],
    firing: [
      "Event-driven LLF: priority is recomputed from the laxity clock at each discrete event.",
      "Segments must be deterministic (min == max).",
    ],
    locks: "unsupported: LLF models must not use locks.",
    restrictions:
      "statically partitioned multi-core, one in-flight job/task, no locks or dependencies; deterministic segments required.",
    tieSensitive: true,
  },
];

export function policyById(id: string): SchedulingPolicy {
  return SCHEDULING_POLICIES.find((policy) => policy.id === id) ?? SCHEDULING_POLICIES[1];
}

const diagramLabel = (value: string): string =>
  value.replace(/"/g, "'").replace(/\s+/g, " ").trim();

function stateChart(policy: SchedulingPolicy): string {
  const extra = policy.extraState
    .map((item, index) => `  X${index}["${diagramLabel(item)}"]\n  S -.-> X${index}`)
    .join("\n");
  return `flowchart TB
  S["state class<br/><b>S = (M, Z, E_struct, E_pri, Susp)</b>"]
  S --> M["<b>M</b> | marking<br/>place tokens"]
  S --> Z["<b>Z</b> | DBM clock zone<br/>canonical difference bounds"]
  S --> ES["<b>E_struct</b> | structurally enabled"]
  S --> EP["<b>E_pri</b> | selected active set<br/>${diagramLabel(policy.orderRule)}"]
  S --> SUS["<b>Susp</b> | suspended transitions<br/>frozen execution clocks"]
  Z --> CLK["clocks<br/>${diagramLabel(policy.clocks)}"]
${extra}
  classDef core fill:#12314f,stroke:#4fa3ff,stroke-width:2px,color:#e6f1ff
  classDef part fill:#0f2138,stroke:#2b537d,color:#cfe6ff
  class S core
  class M,Z,ES,EP,SUS,CLK part`;
}

function firingChart(policy: SchedulingPolicy): string {
  return `flowchart LR
  A["state class S"] -->|"time elapse dt >= 0"| B["S' = S ^ dt"]
  B -->|"structural enabling"| C{"E_struct"}
  C -->|"priority filter"| D["<b>E_pri</b><br/>${diagramLabel(policy.orderRule)}"]
  D -->|"fire t  in  E_pri"| E["M' = M - *t + t*"]
  E -->|"canonicalize Z"| F["state class S''"]
  F -->|"branch on each admissible E_pri / tie order"| A
  classDef hot fill:#12314f,stroke:#4fa3ff,stroke-width:2px,color:#e6f1ff
  class D hot`;
}

const PHASES = [
  "time elapse",
  "structural enabling (E_struct)",
  "priority filter (E_pri)",
  "fire transition",
  "canonicalize zone",
];

function SemanticsAnimation({ policy }: { policy: SchedulingPolicy }) {
  const [phase, setPhase] = useState(0);
  useEffect(() => {
    const timer = window.setInterval(() => {
      setPhase((current) => (current + 1) % PHASES.length);
    }, 1800);
    return () => window.clearInterval(timer);
  }, []);
  useEffect(() => setPhase(0), [policy.id]);

  const enabled = phase >= 1;
  const filtered = phase >= 2;
  const fired = phase >= 3;
  const canonical = phase >= 4;

  return (
    <section className="sem-anim">
      <div className="sem-anim-head">
        <span className="sem-eyebrow">LIVE FIRING RULE</span>
        <span className="sem-phase">
          <i className={`sem-dot ${enabled ? "on" : ""}`} />
          {PHASES[phase]}
        </span>
      </div>
      <div className="sem-net">
        <div className={`sem-place ${enabled ? "lit" : ""}`}>
          <span className="sem-place-name">p_ready</span>
          {!fired && <span className="sem-token" />}
        </div>
        <div className="sem-arrow" />
        <div className={`sem-transition ${enabled ? "E_struct" : ""} ${filtered ? "E_pri" : ""}`}>
          <span>t_exec</span>
          <small>{policy.family.includes("dynamic") ? "clock key" : "priority"}</small>
        </div>
        <div className="sem-arrow" />
        <div className={`sem-place ${fired ? "lit" : ""}`}>
          <span className="sem-place-name">p_run</span>
          {fired && <span className="sem-token running" />}
        </div>
        <div className="sem-arrow" />
        <div className={`sem-transition ${canonical ? "canon" : ""}`}>
          <span>t_done</span>
          <small>fire</small>
        </div>
        <div className="sem-arrow" />
        <div className={`sem-place ${canonical ? "lit" : ""}`}>
          <span className="sem-place-name">p_done</span>
          {canonical && <span className="sem-token done" />}
        </div>
      </div>
      <div className="sem-anim-meta">
        <div>
          <span className="sem-eyebrow">E_pri rule</span>
          <span className="math sem-rule-inline">{policy.orderRule}</span>
        </div>
        <div>
          <span className="sem-eyebrow">clocks</span>
          <span className="math sem-rule-inline">{policy.clocks}</span>
        </div>
      </div>
      <div className="sem-zone" data-canonical={canonical || undefined}>
        <span>Z</span>
        <span className="math">{"x0 - x0 <= 0 | h_t in [l, u] | r_i <= D_i"}</span>
      </div>
    </section>
  );
}

export function SemanticsStage({
  policy,
  tie,
  describeText,
  describeBusy,
  onRefreshDescription,
  sweep,
  sweepBusy,
  sweepProgress,
  sweepBudget,
  canSweep,
  onRunSweep,
  onAdoptPolicy,
}: {
  policy: SchedulingPolicy;
  tie: string;
  describeText: string;
  describeBusy: boolean;
  onRefreshDescription: () => void;
  sweep: SweepEntry[];
  sweepBusy: boolean;
  sweepProgress: { done: number; total: number };
  sweepBudget: { maxStates: number; timeoutSecs: number };
  canSweep: boolean;
  onRunSweep: () => void;
  onAdoptPolicy?: (policyId: string) => void;
}) {
  const { s } = useI18n();

  return (
    <div className="wb-document">
      {/* 1. Hero Multi-Policy Benchmark (Promoted from bottom to top!) */}
      <section className="wb-panel">
        <div className="wb-panel-heading">
          <div>
            <h2>
              {s.ptpnSub.sweepCardTitle} <TermHelp term="scheduling_policy" />
            </h2>
            <p className="wb-muted">
              {s.ptpnSub.sweepCardDesc} (tie={tie}, limit={sweepBudget.maxStates.toLocaleString("en-US")}{" "}
              states / {sweepBudget.timeoutSecs || "inf"}s)
            </p>
          </div>
          <button
            type="button"
            className="wb-button wb-primary"
            disabled={!canSweep || sweepBusy}
            onClick={onRunSweep}
          >
            {sweepBusy ? <RefreshCw size={14} className="spin" /> : <Play size={14} />}
            {sweepBusy
              ? `${s.ptpnSub.sweepRunningBtn} ${sweepProgress.done}/${sweepProgress.total}`
              : s.ptpnSub.sweepRunBtn}
          </button>
        </div>

        {sweep.length > 0 && (
          <div className="wb-table-scroll">
            <table className="wb-table">
              <thead>
                <tr>
                  <th>{s.ptpnSub.sweepColPolicy}</th>
                  <th>{s.ptpnSub.sweepColStatus}</th>
                  <th>{s.ptpnSub.sweepColMaxWcrt}</th>
                  <th>{s.ptpnSub.sweepColStates}</th>
                  <th>{s.ptpnSub.sweepColDeadlocks}</th>
                  <th>{s.ptpnSub.sweepColElapsed}</th>
                  {onAdoptPolicy && <th>{s.ptpnSub.sweepColAction}</th>}
                </tr>
              </thead>
              <tbody>
                {sweep.map((entry) => {
                  const isCurrent = entry.policy === policy.id;
                  return (
                    <tr key={entry.policy} title={entry.error || undefined}>
                      <th scope="row">
                        <strong>{entry.label}</strong>{" "}
                        <small className="mono wb-muted">({entry.policy})</small>
                      </th>
                      <td>
                        <span
                          className={`tm-status-badge ${
                            entry.status === "OK"
                              ? "tm-status-bounded"
                              : entry.status === "PARTIAL"
                                ? "tm-status-partial"
                                : "tm-status-unbounded"
                          }`}
                        >
                          {entry.status}
                        </span>
                      </td>
                      <td className="mono">{entry.maxWcrt ?? "-"}</td>
                      <td className="mono">{entry.states.toLocaleString("en-US")}</td>
                      <td
                        className={`mono ${entry.deadlocks > 0 ? "wb-error-text" : ""}`}
                      >
                        {entry.deadlocks}
                      </td>
                      <td className="mono">{entry.elapsedMs} ms</td>
                      {onAdoptPolicy && (
                        <td>
                          {isCurrent ? (
                            <span className="wb-step-badge wb-step-badge-ok">
                              <CheckCircle2 size={12} /> {s.ptpnSub.sweepActiveBadge}
                            </span>
                          ) : (
                            <button
                              type="button"
                              className="wb-button wb-quiet tm-mini-btn"
                              onClick={() => onAdoptPolicy(entry.policy)}
                            >
                              {s.ptpnSub.sweepAdoptBtn}
                            </button>
                          )}
                        </td>
                      )}
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </section>

      {/* 2. Effective Priority & Lock Nesting Restatement (`ptpn inspect`) */}
      <section className="wb-panel">
        <div className="wb-panel-heading">
          <h2>{s.ptpnSub.describeModelTitle}</h2>
          <button
            type="button"
            className="wb-button"
            disabled={describeBusy}
            onClick={onRefreshDescription}
          >
            <RefreshCw size={14} className={describeBusy ? "spin" : undefined} />{" "}
            {s.ptpnSub.describeModelBtn}
          </button>
        </div>
        {describeText && <pre className="wb-assumptions mono">{describeText}</pre>}
      </section>

      {/* 3. Formal Mathematical Semantics & Mermaid Diagrams */}
      <details className="wb-panel wb-disclosure" open>
        <summary>
          {s.ptpnSub.semanticsTheoryDisclosure} ({policy.label})
        </summary>
        <div className="semantics" style={{ marginTop: 14 }}>
          <div className="sem-notes">
            <article className="sem-note">
              <h3>PREEMPTION &amp; LOCKS</h3>
              <p>{policy.locks}</p>
              <p className="sem-note-mono">{policy.clocks}</p>
            </article>
            <article className="sem-note">
              <h3>FIRING RULES</h3>
              <ul>
                {policy.firing.map((item) => (
                  <li key={item}>{item}</li>
                ))}
              </ul>
            </article>
            <article className="sem-note">
              <h3>ENGINE CONSTRAINTS</h3>
              <p>{policy.restrictions}</p>
            </article>
          </div>

          <SemanticsAnimation policy={policy} />

          <section className="sem-diagram">
            <div className="sem-diagram-head">
              <div className="sem-eyebrow">STATE-CLASS STRUCTURE</div>
              <h3>S = (M, Z, E_struct, E_pri, Susp)</h3>
            </div>
            <Mermaid chart={stateChart(policy)} />
          </section>

          <section className="sem-diagram">
            <div className="sem-diagram-head">
              <div className="sem-eyebrow">FIRING TRANSITION FLOW</div>
              <h3>Elapse -&gt; Structural Enabling -&gt; Priority Filter -&gt; Fire -&gt; Canonicalize</h3>
            </div>
            <Mermaid chart={firingChart(policy)} />
          </section>
        </div>
      </details>
    </div>
  );
}
