import { useEffect, useMemo, useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { Activity, Download, GitCompare, Pause, Play, RotateCcw, SkipBack, SkipForward } from "lucide-react";

import { writeTextFile } from "./api";
import { useI18n } from "./i18n/context";
import { TermHelp } from "./i18n/TermHelp";
import { buildReplayHtml, type ReplayExport } from "./replayExport";
import type { ReplayWitness } from "./SchedulingResults";
import type { StateGraph, TraceStep } from "./types";

export interface ReplayTask {
  name?: string;
  wcrt?: number | null;
  deadline?: number;
  deadline_missed?: boolean;
}

function GanttSync({
  tasks,
  elapsed,
  policy,
}: {
  tasks: ReplayTask[];
  elapsed: number;
  policy?: string;
}) {
  if (tasks.length === 0) return null;
  const scale = Math.max(
    1,
    ...tasks.map((task) => Math.max(task.wcrt ?? 0, task.deadline ?? 0)),
  );
  const cursor = Math.min(100, (elapsed / scale) * 100);
  return (
    <section className="replay-gantt">
      <div className="replay-gantt-head">
        <span className="sem-eyebrow">WCRT ENVELOPE | PLAYHEAD</span>
        <span className="mono replay-gantt-time">t = {elapsed}</span>
        {policy && <span className="faint replay-gantt-policy">{policy}</span>}
      </div>
      <div className="replay-gantt-body">
        {tasks.map((task) => {
          const wcrt = task.wcrt ?? 0;
          const deadline = task.deadline ?? 0;
          const missed = task.deadline_missed ?? (deadline > 0 && wcrt > deadline);
          const active = elapsed > 0 && elapsed <= wcrt;
          return (
            <div className="replay-gantt-row" key={task.name ?? "task"}>
              <span className="replay-gantt-name">{task.name ?? "task"}</span>
              <div className={`replay-gantt-track ${active ? "active" : ""}`}>
                <div
                  className={`replay-gantt-bar ${missed ? "missed" : ""}`}
                  style={{ width: `${Math.min(100, (wcrt / scale) * 100)}%` }}
                />
                {deadline > 0 && (
                  <div
                    className="replay-gantt-deadline"
                    title="deadline"
                    style={{ left: `${Math.min(100, (deadline / scale) * 100)}%` }}
                  />
                )}
                <div className="replay-gantt-cursor" style={{ left: `${cursor}%` }} />
              </div>
              <span className="replay-gantt-value">
                {deadline > 0 ? `${wcrt} / ${deadline}` : wcrt}
              </span>
            </div>
          );
        })}
      </div>
    </section>
  );
}

interface ReplayStep {
  state: string;
  transition: string;
  marking: string;
  active: string;
  suspended: string;
  elapsed: string;
}

function parseMarking(text: string): Array<{ name: string; tokens: number }> {
  const inner = text.trim().replace(/^\[/, "").replace(/\]$/, "").trim();
  if (!inner || inner === "empty") return [];
  const counts = new Map<string, number>();
  for (const entry of inner
    .split(",")
    .map((part) => part.trim())
    .filter(Boolean)) {
    const match = entry.match(/^(.*?)(?:\((\d+)\))?$/);
    const name = (match?.[1] ?? entry).trim();
    const tokens = match?.[2] ? Number(match[2]) : 1;
    if (!name) continue;
    counts.set(name, (counts.get(name) ?? 0) + tokens);
  }
  return [...counts.entries()].map(([name, tokens]) => ({ name, tokens }));
}

function parseEntries(text: string): string[] {
  if (!text || text.trim() === "(none)") return [];
  const entries: string[] = [];
  let depth = 0;
  let current = "";
  for (const character of text) {
    if (character === "(") depth += 1;
    if (character === ")") depth -= 1;
    if (character === "," && depth === 0) {
      if (current.trim()) entries.push(current.trim());
      current = "";
      continue;
    }
    current += character;
  }
  if (current.trim()) entries.push(current.trim());
  return entries;
}

function traceToSteps(trace: TraceStep[]): ReplayStep[] {
  return trace.map((step) => ({
    state: step.state,
    transition: step.transition,
    marking: step.marking,
    active: step.active,
    suspended: "",
    elapsed: step.elapsed,
  }));
}

function shortestPath(scg: StateGraph, targetPosition: number): ReplayStep[] | null {
  const count = scg.nodes.length;
  if (count === 0) return null;
  const startPosition = Math.max(
    scg.nodes.findIndex((node) => node.index === 0),
    0,
  );
  const target = Math.min(Math.max(targetPosition, 0), count - 1);
  const adjacency: Array<Array<{ to: number; label: string }>> = Array.from(
    { length: count },
    () => [],
  );
  for (const edge of scg.edges) {
    if (edge.from < count && edge.to < count) {
      adjacency[edge.from].push({ to: edge.to, label: edge.label });
    }
  }
  const parent: Array<{ from: number; label: string } | null> = Array(count).fill(null);
  const visited = Array(count).fill(false);
  const queue: number[] = [startPosition];
  visited[startPosition] = true;
  while (queue.length > 0) {
    const current = queue.shift() as number;
    if (current === target) break;
    for (const edge of adjacency[current]) {
      if (!visited[edge.to]) {
        visited[edge.to] = true;
        parent[edge.to] = { from: current, label: edge.label };
        queue.push(edge.to);
      }
    }
  }
  if (!visited[target]) return null;
  const path: number[] = [];
  let cursor = target;
  while (true) {
    path.push(cursor);
    if (cursor === startPosition) break;
    const previous = parent[cursor];
    if (!previous) return null;
    cursor = previous.from;
  }
  path.reverse();
  return path.map((position, offset) => {
    const node = scg.nodes[position];
    return {
      state: node.id,
      transition: offset === 0 ? "" : (parent[position]?.label ?? ""),
      marking: node.marking,
      active: node.active,
      suspended: node.suspended,
      elapsed: node.elapsed,
    };
  });
}

function witnessToSteps(witness: ReplayWitness): ReplayStep[] {
  let elapsed = 0;
  return witness.steps.map((step, idx) => {
    elapsed += Number(step.duration) || 0;
    const tag = step.phase ? `${step.phase} | ` : "";
    return {
      state: `step ${idx + 1}`,
      transition: `${tag}${step.transition} (+${step.duration})`,
      marking: `[${witness.kind}${witness.cycleDuration !== undefined ? `, cycle=${witness.cycleDuration}` : ""}]`,
      active: step.transition,
      suspended: "",
      elapsed: String(elapsed),
    };
  });
}

export function ScgReplay({
  scg,
  trace,
  witnesses,
  initialWitnessId,
  modelLabel,
  policy,
  tie,
  tasks,
  onCompare,
}: {
  scg: StateGraph;
  trace: TraceStep[] | null;
  witnesses?: ReplayWitness[];
  initialWitnessId?: string | null;
  modelLabel?: string;
  policy?: string;
  tie?: string;
  tasks?: ReplayTask[];
  onCompare?: () => void;
}) {
  const { m, s } = useI18n();
  const hasDeadlockTrace = Boolean(trace && trace.length > 0);
  const allWitnesses = witnesses ?? [];
  const defaultModeId =
    initialWitnessId && allWitnesses.some((w) => w.id === initialWitnessId)
      ? initialWitnessId
      : hasDeadlockTrace
        ? "__deadlock__"
        : scg.valid
          ? "__scg__"
          : (allWitnesses[0]?.id ?? "__scg__");

  const [modeId, setModeId] = useState(defaultModeId);
  const [target, setTarget] = useState(Math.max(scg.nodes.length - 1, 0));
  const [index, setIndex] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [speed, setSpeed] = useState(1);
  const [exporting, setExporting] = useState(false);
  const [exportNote, setExportNote] = useState("");

  useEffect(() => {
    setTarget(Math.max(scg.nodes.length - 1, 0));
  }, [scg]);

  useEffect(() => {
    if (initialWitnessId && allWitnesses.some((w) => w.id === initialWitnessId)) {
      setModeId(initialWitnessId);
    } else if (hasDeadlockTrace) {
      setModeId("__deadlock__");
    } else if (scg.valid) {
      setModeId("__scg__");
    } else if (allWitnesses.length > 0) {
      setModeId(allWitnesses[0].id);
    }
  }, [initialWitnessId, hasDeadlockTrace, scg.valid, allWitnesses.length]);

  const activeWitness = allWitnesses.find((w) => w.id === modeId);

  const steps = useMemo<ReplayStep[]>(() => {
    if (modeId === "__deadlock__" && hasDeadlockTrace && trace) return traceToSteps(trace);
    if (activeWitness) return witnessToSteps(activeWitness);
    return shortestPath(scg, target) ?? [];
  }, [activeWitness, hasDeadlockTrace, modeId, scg, target, trace]);

  useEffect(() => {
    setIndex(0);
    setPlaying(false);
  }, [steps]);

  useEffect(() => {
    if (!playing || steps.length === 0) return;
    if (index >= steps.length - 1) {
      setPlaying(false);
      return;
    }
    const timer = window.setTimeout(
      () => setIndex((current) => Math.min(current + 1, steps.length - 1)),
      900 / speed,
    );
    return () => window.clearTimeout(timer);
  }, [playing, index, steps.length, speed]);

  if (steps.length === 0) {
    return (
      <div className="replay-empty">
        <div className="sem-eyebrow">SCG REPLAY</div>
        <p>No transition path is available for this state-class graph.</p>
      </div>
    );
  }

  const current = steps[index];
  const notches = parseMarking(current.marking);
  const previous = index > 0 ? parseMarking(steps[index - 1].marking) : [];
  const previousCounts = new Map(previous.map((place) => [place.name, place.tokens]));
  const active = parseEntries(current.active);
  const suspended = parseEntries(current.suspended);
  const last = steps.length - 1;
  const isDeadlockEnd = modeId === "__deadlock__" && index === last;

  const semanticSummary = (() => {
    if (isDeadlockEnd) return s.ptpnSub.replayDeadlockReachedEvent;
    if (!current.transition) return s.ptpnSub.replayInitialEvent;
    const tr = current.transition;
    const lower = tr.toLowerCase();
    if (lower.includes("acq") || lower.includes("lock_in") || lower.includes("take")) {
      return s.ptpnSub.replayEventLockAcquire.replace("{tr}", tr);
    }
    if (lower.includes("rel") || lower.includes("unlock") || lower.includes("give")) {
      return s.ptpnSub.replayEventLockRelease.replace("{tr}", tr);
    }
    if (lower.includes("done") || lower.includes("end") || lower.includes("fin") || lower.includes("comp")) {
      return s.ptpnSub.replayEventTaskFinish.replace("{tr}", tr);
    }
    if (lower.includes("start") || lower.includes("exec") || lower.includes("disp") || lower.includes("seg")) {
      return s.ptpnSub.replayEventTaskStart.replace("{tr}", tr);
    }
    return s.ptpnSub.replayEventStepGeneric
      .replace("{tr}", tr)
      .replace("{t}", current.elapsed || "0");
  })();

  const replayPayload = (): ReplayExport => ({
    version: 1,
    model: modelLabel || "model",
    policy: policy || "unknown",
    tie: tie || "fifo",
    mode: activeWitness
      ? activeWitness.label
      : hasDeadlockTrace && modeId === "__deadlock__"
        ? "deadlock counterexample"
        : "shortest path",
    generatedAt: new Date().toISOString(),
    stepCount: steps.length,
    steps: steps.map((step) => ({
      state: step.state,
      transition: step.transition,
      marking: step.marking,
      active: step.active,
      suspended: step.suspended,
      elapsed: step.elapsed,
    })),
  });

  const exportReplay = async (format: "html" | "json") => {
    setExporting(true);
    setExportNote("");
    try {
      const payload = replayPayload();
      const base =
        (modelLabel || "replay")
          .replace(/[^A-Za-z0-9._-]+/g, "_")
          .replace(/^_+|_+$/g, "") || "replay";
      const targetPath = await save({
        defaultPath: `${base}.replay.${format}`,
        filters: [
          {
            name: format === "html" ? "Self-contained replay" : "Replay JSON",
            extensions: [format],
          },
        ],
      });
      if (!targetPath) return;
      await writeTextFile(
        targetPath,
        format === "html" ? buildReplayHtml(payload) : JSON.stringify(payload, null, 2),
      );
      setExportNote(targetPath);
    } catch (reason) {
      setExportNote(String(reason));
    } finally {
      setExporting(false);
    }
  };

  return (
    <div className="wb-document">
      <section className="wb-panel">
        <div className="wb-panel-heading">
          <div className="wb-badge-row">
            <span className="sem-badge">
              {activeWitness
                ? activeWitness.label
                : hasDeadlockTrace && modeId === "__deadlock__"
                  ? "Deadlock counterexample"
                  : "SCG shortest path"}
            </span>
            <span className="sem-badge mono">
              {index + 1} / {steps.length}
            </span>
            <span className="sem-badge mono">t = {current.elapsed || "0"}</span>
          </div>
          <div className="wb-actions">
            <button
              type="button"
              className="wb-button"
              disabled={exporting}
              onClick={() => void exportReplay("html")}
            >
              <Download size={14} /> {s.ptpnSub.replayExportHtmlBtn}
            </button>
            <button
              type="button"
              className="wb-button"
              disabled={exporting}
              onClick={() => void exportReplay("json")}
            >
              {s.ptpnSub.replayExportJsonBtn}
            </button>
            {onCompare && (
              <button type="button" className="wb-button wb-primary" onClick={onCompare}>
                <GitCompare size={14} /> {s.ptpnSub.replayComparePoliciesBtn}
              </button>
            )}
          </div>
        </div>
        {exportNote && <p className="wb-muted">{exportNote}</p>}

        {/* Transport & Source Controls */}
        <div className="replay-controls" style={{ marginTop: 10 }}>
          <button
            type="button"
            className="wb-button tm-mini-btn"
            onClick={() => {
              setIndex(0);
              setPlaying(false);
            }}
          >
            <RotateCcw size={13} /> {s.ptpnSub.replayResetBtn}
          </button>
          <button
            type="button"
            className="wb-button tm-mini-btn"
            disabled={index === 0}
            onClick={() => {
              setPlaying(false);
              setIndex((cur) => Math.max(0, cur - 1));
            }}
          >
            <SkipBack size={13} /> {s.ptpnSub.replayPrevBtn}
          </button>
          <button
            type="button"
            className="wb-button wb-primary tm-mini-btn"
            onClick={() => setPlaying((cur) => !cur)}
          >
            {playing ? <Pause size={13} /> : <Play size={13} />}
            {playing ? s.ptpnSub.replayPauseBtn : s.ptpnSub.replayPlayBtn}
          </button>
          <button
            type="button"
            className="wb-button tm-mini-btn"
            disabled={index === last}
            onClick={() => {
              setPlaying(false);
              setIndex((cur) => Math.min(last, cur + 1));
            }}
          >
            <SkipForward size={13} /> {s.ptpnSub.replayNextBtn}
          </button>

          <input
            className="replay-range"
            type="range"
            min={0}
            max={last}
            value={index}
            onChange={(event) => {
              setPlaying(false);
              setIndex(Number(event.target.value));
            }}
          />

          <select
            className="replay-select"
            value={speed}
            onChange={(event) => setSpeed(Number(event.target.value))}
          >
            <option value={0.5}>0.5x</option>
            <option value={1}>1x</option>
            <option value={2}>2x</option>
          </select>

          {(hasDeadlockTrace || allWitnesses.length > 0) && (
            <select
              className="replay-select"
              value={modeId}
              onChange={(event) => {
                setPlaying(false);
                setModeId(event.target.value);
              }}
            >
              {hasDeadlockTrace && (
                <option value="__deadlock__">Deadlock counterexample</option>
              )}
              {allWitnesses.map((w) => (
                <option key={w.id} value={w.id}>
                  {w.label}
                </option>
              ))}
              {scg.valid && <option value="__scg__">SCG shortest path</option>}
            </select>
          )}

          {modeId === "__scg__" && scg.valid && (
            <select
              className="replay-select"
              value={target}
              onChange={(event) => setTarget(Number(event.target.value))}
            >
              {scg.nodes.map((node, position) => (
                <option key={node.id} value={position}>
                  {node.id} | {node.marking}
                </option>
              ))}
            </select>
          )}
        </div>

        {/* Human-Readable Physical Event Banner */}
        <div
          className={`wb-semantic-event-bar ${isDeadlockEnd ? "is-deadlock" : ""}`}
          role="status"
        >
          <Activity size={17} />
          <div>
            <small>{m.ptpn.replaySemanticEventLabel}</small>
            <strong>{semanticSummary}</strong>
          </div>
        </div>

        <GanttSync
          tasks={tasks ?? []}
          elapsed={Number(current.elapsed) || 0}
          policy={policy}
        />

        <div className="replay-stage">
          <section className="replay-panel">
            <h3>
              MARKING | M <TermHelp term="ptpn" />
            </h3>
            <div className="replay-marking">
              {notches.length === 0 && <div className="faint">[empty]</div>}
              {notches.map((place) => {
                const wasMarked = (previousCounts.get(place.name) ?? 0) > 0;
                return (
                  <div
                    className={`replay-place ${wasMarked ? "" : "added"}`}
                    key={place.name}
                  >
                    <span className="replay-place-name">{place.name}</span>
                    <span className="replay-tokens">
                      {Array.from(
                        { length: Math.min(place.tokens, 6) },
                        (_, slot) => (
                          <i className="replay-token" key={slot} />
                        ),
                      )}
                      {place.tokens > 6 && <em>+{place.tokens - 6}</em>}
                    </span>
                    <span className="replay-count">x{place.tokens}</span>
                  </div>
                );
              })}
            </div>
          </section>

          <section className="replay-panel">
            <h3>
              SELECTED ACTIVE SET | E_pri <TermHelp term="state_classes" />
            </h3>
            <div className="replay-chips">
              {active.length === 0 && <div className="faint">(none)</div>}
              {active.map((entry) => (
                <span className="replay-chip" key={entry}>
                  {entry}
                </span>
              ))}
            </div>
            {suspended.length > 0 && (
              <>
                <h3 className="replay-subhead">SUSPENDED</h3>
                <div className="replay-chips">
                  {suspended.map((entry) => (
                    <span className="replay-chip suspended" key={entry}>
                      {entry}
                    </span>
                  ))}
                </div>
              </>
            )}
            <div className="replay-meta">
              <div>
                <span className="sem-eyebrow">fired</span>
                <span className="math">{current.transition || "(initial state)"}</span>
              </div>
              <div>
                <span className="sem-eyebrow">elapsed</span>
                <span className="math">t = {current.elapsed || "0"}</span>
              </div>
              <div>
                <span className="sem-eyebrow">state class</span>
                <span className="math">{current.state}</span>
              </div>
            </div>
          </section>
        </div>

        <div className="replay-timeline">
          {steps.map((step, position) => (
            <button
              key={`${step.state}-${position}`}
              type="button"
              className={`replay-step ${position === index ? "active" : ""} ${
                position < index ? "past" : ""
              }`}
              onClick={() => {
                setPlaying(false);
                setIndex(position);
              }}
              title={step.transition || "initial state"}
            >
              <span>{step.state}</span>
              <small>{step.transition || "init"}</small>
            </button>
          ))}
        </div>
      </section>
    </div>
  );
}
