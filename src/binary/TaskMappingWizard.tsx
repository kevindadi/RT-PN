import { useEffect, useState } from "react";
import { AlertTriangle, ArrowRight, Cpu, Lock, RefreshCw } from "lucide-react";
import { binarySystemModel } from "../api";
import { useI18n } from "../i18n/context";
import { TermHelp } from "../i18n/TermHelp";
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

type BridgeInputUnit = "ms" | "us" | "cycles";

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
  periodCycles: number | null;
  deadlineCycles: number | null;
  bcetCycles?: number;
  wcetCycles: number;
  status: "bounded" | "partial" | "unbounded" | "unknown";
  confidence: string;
  irqNumber?: number;
  vectorNumber?: number;
  locksText: string;
}

function cyclesToInputString(
  cycles: number | null,
  unit: BridgeInputUnit,
  freqHz: number,
): string {
  if (cycles === null || cycles <= 0) return "";
  if (unit === "cycles" || freqHz <= 0) return String(Math.round(cycles));
  if (unit === "ms") {
    const ms = (cycles / freqHz) * 1_000;
    return Number(ms.toFixed(4)).toString();
  }
  const us = (cycles / freqHz) * 1_000_000;
  return Number(us.toFixed(2)).toString();
}

function inputStringToCycles(
  raw: string,
  unit: BridgeInputUnit,
  freqHz: number,
): number | null {
  const trimmed = raw.trim();
  if (!trimmed) return null;
  const val = Number(trimmed);
  if (!Number.isFinite(val) || val <= 0) return null;
  if (unit === "cycles" || freqHz <= 0) return Math.max(1, Math.round(val));
  if (unit === "ms") return Math.max(1, Math.round((val / 1_000) * freqHz));
  return Math.max(1, Math.round((val / 1_000_000) * freqHz));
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
  const { m, s } = useI18n();
  const [candidates, setCandidates] = useState<ElfSystemCandidates | null>(null);
  const [rows, setRows] = useState<DraftRow[]>([]);
  const [depEnabled, setDepEnabled] = useState<Record<number, boolean>>({});
  const [systemCores, setSystemCores] = useState(2);
  const [inputUnit, setInputUnit] = useState<BridgeInputUnit>("ms");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  const [refreshNote, setRefreshNote] = useState("");

  const cfgArtifact = binary.artifacts.find((p) => p.endsWith(".cfg.json")) ?? "";
  const freqHz = candidates?.frequencyHz ?? 0;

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
        const hz = res.frequencyHz ?? 0;
        setInputUnit(hz > 0 ? "ms" : "cycles");
        const defaultCycles = hz > 0 ? Math.round(hz * 0.01) : 100_000;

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
              periodCycles: cand.suggestedKind === "periodic" ? defaultCycles : null,
              deadlineCycles: cand.suggestedKind === "periodic" ? defaultCycles : null,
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
          initialDeps[idx] = Boolean(
            dep.fromTask && dep.toTask && dep.fromTask !== dep.toTask,
          );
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
        .map((item) => item.trim())
        .filter(Boolean)
        .map((item) =>
          item.startsWith("mutex") || item.startsWith("spin") ? item : `mutex_${item}`,
        );
      for (const lockId of locks) {
        lockMap.set(lockId, {
          id: lockId,
          kind: lockId.startsWith("spin") ? "spin" : "mutex",
        });
      }
      const lo = Math.max(0, Math.floor(row.bcetCycles ?? row.wcetCycles));
      const hi = Math.max(lo, Math.ceil(row.wcetCycles));

      return {
        id: row.taskId.trim(),
        kind: row.kind,
        activation: {
          period:
            row.kind === "periodic" && row.periodCycles && row.periodCycles > 0
              ? row.periodCycles
              : undefined,
          start: true,
          end: true,
        },
        deadline:
          row.deadlineCycles && row.deadlineCycles > 0 ? row.deadlineCycles : undefined,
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
        <h2>{s.elfSub.bridgeExtracting}</h2>
      </div>
    );
  }

  const hasBoundElfTasks = Boolean(
    existingModel?.tasks.some((t) => t.timing.kind === "elf2tdg"),
  );
  const hasLockedRows = rows.some((r) => r.included && r.locksText.trim().length > 0);
  const hasUnboundedRows = rows.some(
    (r) => r.included && r.status !== "bounded" && r.status !== "partial",
  );

  const effectiveUnit: BridgeInputUnit = freqHz > 0 ? inputUnit : "cycles";
  const unitShort = effectiveUnit === "cycles" ? "cy" : effectiveUnit;

  const statusLabel = (st: DraftRow["status"]) => {
    if (st === "bounded") return m.elf.statusBounded;
    if (st === "partial") return m.elf.statusPartial;
    if (st === "unbounded") return m.elf.statusUnbounded;
    return m.elf.statusUnknown;
  };

  return (
    <div className="wb-document">
      <section className="wb-notice">
        <Cpu size={22} />
        <div>
          <h2>{m.elf.bridgeBannerTitle}</h2>
          <p>{m.elf.bridgeBannerDesc}</p>
        </div>
        <div className="wb-actions">
          {hasBoundElfTasks && candidates && (
            <button
              type="button"
              className="wb-button"
              onClick={() => {
                onRefreshModelTimings(candidates, `elf-${Date.now()}`);
                setRefreshNote(m.elf.bridgeRefreshedNote);
              }}
            >
              <RefreshCw size={14} /> {m.elf.bridgeRefreshBtn}
            </button>
          )}
          <button
            type="button"
            className="wb-button wb-primary"
            disabled={!candidates || rows.every((r) => !r.included)}
            onClick={buildPromotedModel}
          >
            {m.elf.bridgeBuildBtn} <ArrowRight size={15} />
          </button>
        </div>
      </section>

      {error && (
        <p className="wb-error-text" role="alert">
          {error}
        </p>
      )}
      {refreshNote && (
        <p className="wb-muted" role="status">
          {refreshNote}
        </p>
      )}

      {hasUnboundedRows && (
        <section className="wb-notice wb-notice-warning">
          <AlertTriangle size={19} />
          <div>
            <h2>{m.elf.bridgeUnboundedWarnTitle}</h2>
            <p>{m.elf.bridgeUnboundedWarnDesc}</p>
          </div>
          <button type="button" className="wb-button" onClick={onOpenConfig}>
            {m.elf.timingEditHardwareBtn}
          </button>
        </section>
      )}

      {hasLockedRows && (
        <section className="wb-notice wb-notice-warning">
          <Lock size={19} />
          <div>
            <h2>
              {m.elf.bridgeLockSplitWarnTitle} <TermHelp term="lock_split_whole" />
            </h2>
            <p>{m.elf.bridgeLockSplitWarnDesc}</p>
          </div>
        </section>
      )}

      <section className="wb-panel">
        <div className="wb-panel-heading">
          <h2>
            {m.elf.bridgeRootsHeading} ({rows.length})
          </h2>
          <div className="wb-actions">
            {freqHz > 0 && (
              <label className="tm-inline-toggle">
                <span>{m.elf.bridgeInputUnitLabel}:</span>
                <select
                  value={effectiveUnit}
                  onChange={(e) => setInputUnit(e.target.value as BridgeInputUnit)}
                >
                  <option value="ms">{m.elf.bridgeUnitMs}</option>
                  <option value="us">{m.elf.bridgeUnitUs}</option>
                  <option value="cycles">{m.elf.bridgeUnitCycles}</option>
                </select>
              </label>
            )}
            <label className="tm-inline-toggle">
              <span>{m.elf.bridgeTargetCoresLabel}</span>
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
        </div>

        <p className="wb-muted">
          {freqHz > 0
            ? m.elf.bridgeFreqUnitHint
                .replace("{mhz}", (freqHz / 1e6).toFixed(1))
                .replace("{unit}", unitShort)
            : m.elf.bridgeNoFreqUnitHint}
        </p>

        <div className="wb-table-scroll">
          <table className="tm-grid">
            <thead>
              <tr>
                <th>{s.elfSub.bridgeColUse}</th>
                <th>{s.elfSub.bridgeColTask}</th>
                <th>{s.elfSub.bridgeColRootKind}</th>
                <th>{s.elfSub.bridgeColCycles}</th>
                <th>
                  {s.elfSub.bridgeColStatus} <TermHelp term="root_status" />
                </th>
                <th>{s.elfSub.bridgeColModelKind}</th>
                <th>{s.elfSub.bridgeColCore}</th>
                <th>{s.elfSub.bridgeColPrio}</th>
                <th>
                  {s.elfSub.bridgeColPeriod} ({unitShort})
                </th>
                <th>
                  {s.elfSub.bridgeColDeadline} ({unitShort})
                </th>
                <th>{s.elfSub.bridgeColLocks}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row, idx) => (
                <tr
                  key={`${row.functionId}-${idx}`}
                  className={row.included ? "" : "tm-row-dim"}
                >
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
                    {freqHz > 0 && (
                      <small className="tm-dim mono" style={{ display: "block" }}>
                        ~{((row.wcetCycles / freqHz) * 1e6).toFixed(1)} us
                      </small>
                    )}
                  </td>
                  <td>
                    <span className={`tm-status-badge tm-status-${row.status}`}>
                      {statusLabel(row.status)}
                    </span>
                  </td>
                  <td>
                    <select
                      value={row.kind}
                      onChange={(e) =>
                        updateRow(idx, { kind: e.target.value as TaskKind })
                      }
                    >
                      <option value="periodic">{s.elfSub.bridgeKindPeriodic}</option>
                      <option value="aperiodic">{s.elfSub.bridgeKindAperiodic}</option>
                      <option value="normal">{s.elfSub.bridgeKindNormal}</option>
                      <option value="interrupt">{s.elfSub.bridgeKindInterrupt}</option>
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
                      onChange={(e) =>
                        updateRow(idx, { priority: Number(e.target.value) || 100 })
                      }
                    />
                  </td>
                  <td>
                    {row.kind === "periodic" ? (
                      <div>
                        <input
                          type="number"
                          min={0}
                          step="any"
                          className="tm-cell-input mono"
                          value={cyclesToInputString(
                            row.periodCycles,
                            effectiveUnit,
                            freqHz,
                          )}
                          onChange={(e) =>
                            updateRow(idx, {
                              periodCycles: inputStringToCycles(
                                e.target.value,
                                effectiveUnit,
                                freqHz,
                              ),
                            })
                          }
                        />
                        {effectiveUnit !== "cycles" && row.periodCycles && (
                          <small className="tm-dim mono" style={{ display: "block" }}>
                            {row.periodCycles.toLocaleString("en-US")} cy
                          </small>
                        )}
                      </div>
                    ) : (
                      <span className="tm-dim">-</span>
                    )}
                  </td>
                  <td>
                    <div>
                      <input
                        type="number"
                        min={0}
                        step="any"
                        className="tm-cell-input mono"
                        value={cyclesToInputString(
                          row.deadlineCycles,
                          effectiveUnit,
                          freqHz,
                        )}
                        onChange={(e) =>
                          updateRow(idx, {
                            deadlineCycles: inputStringToCycles(
                              e.target.value,
                              effectiveUnit,
                              freqHz,
                            ),
                          })
                        }
                      />
                      {effectiveUnit !== "cycles" && row.deadlineCycles && (
                        <small className="tm-dim mono" style={{ display: "block" }}>
                          {row.deadlineCycles.toLocaleString("en-US")} cy
                        </small>
                      )}
                    </div>
                  </td>
                  <td>
                    <input
                      className="tm-cell-input mono"
                      placeholder="spi_bus, can_tx..."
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
          <h2>
            {m.elf.bridgeDepsHeading} ({candidates.dependencies.length})
          </h2>
          <p className="wb-muted">{m.elf.bridgeDepsDesc}</p>
          <div className="wb-table-scroll">
            <table className="wb-table">
              <thead>
                <tr>
                  <th>{s.elfSub.bridgeDepImport}</th>
                  <th>{s.elfSub.bridgeDepKind}</th>
                  <th>{s.elfSub.bridgeDepFrom}</th>
                  <th>{s.elfSub.bridgeDepTo}</th>
                  <th>{s.elfSub.bridgeDepApi}</th>
                  <th>{s.elfSub.bridgeDepConf}</th>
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
