import { useEffect, useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { Play } from "lucide-react";

import { analyzeElf, writeTextFile } from "./api";
import { useI18n } from "./i18n/context";
import type { BinaryProfile, ElfWorkflow } from "./types";

const str = (value: unknown): string => (typeof value === "string" ? value : "");
const num = (value: unknown): number | null =>
  typeof value === "number" && Number.isFinite(value) ? value : null;
const record = (value: unknown): Record<string, unknown> | null =>
  value !== null && typeof value === "object" && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : null;
const show = (value: number | null, digits = 1): string =>
  value === null ? "-" : digits > 0 ? value.toFixed(digits) : String(Math.round(value));

interface RootWcet {
  status: string;
  cycles: number | null;
  time: number | null;
}

interface ProfileSummary {
  label: string;
  path: string;
  model: string;
  determinism: string;
  functions: number;
  blocks: number;
  wcet: {
    analyzed: number;
    partial: number;
    unbounded: number;
    roots: Record<string, RootWcet>;
  } | null;
  icache: { blocks: number; fallback: number; size: number } | null;
  dcache: { accesses: number; resolved: number; lines: number } | null;
  memory: { accesses: number; mapped: number; wait: number } | null;
  branch: { analyzed: number; fallback: number; penalty: number } | null;
}

function summarize(label: string, path: string, payload: ElfWorkflow): ProfileSummary {
  const analysis = payload.analysis;
  const model = record(analysis?.model) ?? {};
  const wcet = record(analysis?.wcet);
  const icache = record(analysis?.cache);
  const dcache = record(analysis?.data_cache);
  const memory = record(analysis?.data_memory);
  const branch = record(analysis?.branch_prediction);
  const roots: Record<string, RootWcet> = {};
  if (Array.isArray(wcet?.roots)) {
    for (const root of wcet!.roots as Array<Record<string, unknown>>) {
      const key = str(root.name) || str(root.function);
      if (!key) continue;
      roots[key] = {
        status: str(root.status) || "unknown",
        cycles: num(root.cycles),
        time: num(root.time_ns),
      };
    }
  }
  return {
    label,
    path,
    model: str(model.id),
    determinism: str(model.determinism),
    functions: payload.functions,
    blocks: payload.blocks,
    wcet: wcet
      ? {
          analyzed: num(wcet.functions_analyzed) ?? 0,
          partial: num(wcet.functions_partial) ?? 0,
          unbounded: num(wcet.functions_unbounded) ?? 0,
          roots,
        }
      : null,
    icache: icache
      ? {
          blocks: num(icache.blocks_analyzed) ?? 0,
          fallback: num(icache.blocks_fallback) ?? 0,
          size: num(icache.size) ?? 0,
        }
      : null,
    dcache: dcache
      ? {
          accesses: num(dcache.memory_accesses) ?? 0,
          resolved: num(dcache.resolved_memory_accesses) ?? 0,
          lines: num(dcache.line_accesses) ?? 0,
        }
      : null,
    memory: memory
      ? {
          accesses: num(memory.accesses) ?? 0,
          mapped: num(memory.mapped_accesses) ?? 0,
          wait: num(memory.wait_cycles) ?? 0,
        }
      : null,
    branch: branch
      ? {
          analyzed: num(branch.branches_analyzed) ?? 0,
          fallback: num(branch.branches_fallback) ?? 0,
          penalty: num(branch.mispredict_penalty) ?? 0,
        }
      : null,
  };
}

export function BinaryCompare({
  elfPath,
  profiles,
  cpu,
  freq,
  defaultProfile,
}: {
  elfPath: string;
  profiles: BinaryProfile[];
  cpu: string;
  freq: string;
  defaultProfile: string;
}) {
  const { m, s } = useI18n();
  const fallbackA = defaultProfile || profiles[0]?.path || "";
  const [profileA, setProfileA] = useState(fallbackA);
  const [profileB, setProfileB] = useState(
    profiles.find((profile) => profile.path !== fallbackA)?.path ?? "",
  );
  const [running, setRunning] = useState(false);
  const [error, setError] = useState("");
  const [summaryA, setSummaryA] = useState<ProfileSummary | null>(null);
  const [summaryB, setSummaryB] = useState<ProfileSummary | null>(null);
  const [exportNote, setExportNote] = useState("");

  useEffect(() => {
    if (!profileA) {
      const next = defaultProfile || profiles[0]?.path || "";
      if (next) setProfileA(next);
    }
    if (!profileB) {
      const preferred = defaultProfile || profiles[0]?.path || "";
      const next = profiles.find((profile) => profile.path !== preferred)?.path ?? "";
      if (next) setProfileB(next);
    }
  }, [defaultProfile, profiles, profileA, profileB]);

  const profileName = (path: string): string => {
    if (!path) return s.elfSub.compareNoProfile;
    return (
      profiles.find((profile) => profile.path === path)?.name ??
      path.split(/[\\/]/).pop() ??
      "profile"
    );
  };

  const optionsFor = (profilePath: string) => {
    const matched = profiles.find((p) => p.path === profilePath);
    return {
      cpu: matched?.cpu || cpu || undefined,
      freq: freq || undefined,
      board_profile: profilePath || undefined,
    };
  };

  const runComparison = async () => {
    if (!elfPath || profileA === profileB) return;
    setRunning(true);
    setError("");
    setSummaryA(null);
    setSummaryB(null);
    try {
      const [a, b] = await Promise.all([
        analyzeElf(elfPath, optionsFor(profileA)),
        analyzeElf(elfPath, optionsFor(profileB)),
      ]);
      setSummaryA(summarize(profileName(profileA), profileA, a));
      setSummaryB(summarize(profileName(profileB), profileB, b));
    } catch (reason) {
      setError(String(reason));
    } finally {
      setRunning(false);
    }
  };

  const roots = Object.keys({
    ...(summaryA?.wcet?.roots ?? {}),
    ...(summaryB?.wcet?.roots ?? {}),
  }).sort();

  const counterRows: Array<[string, (sum: ProfileSummary) => string]> = [
    ["CPU model", (sum) => sum.model || "-"],
    ["Functions / Blocks", (sum) => `${sum.functions} / ${sum.blocks}`],
    [
      "WCET (bounded / loop-capped / unbounded)",
      (sum) =>
        sum.wcet
          ? `${sum.wcet.analyzed} / ${sum.wcet.partial} / ${sum.wcet.unbounded}`
          : "-",
    ],
    [
      "I-Cache (blocks / fallback)",
      (sum) => (sum.icache ? `${sum.icache.blocks} / ${sum.icache.fallback}` : "-"),
    ],
    [
      "D-Cache (accesses / resolved / lines)",
      (sum) =>
        sum.dcache ? `${sum.dcache.accesses} / ${sum.dcache.resolved} / ${sum.dcache.lines}` : "-",
    ],
    [
      "Memory (accesses / mapped / wait cy)",
      (sum) => (sum.memory ? `${sum.memory.accesses} / ${sum.memory.mapped} / ${sum.memory.wait}` : "-"),
    ],
    [
      "Branches (analyzed / fallback / penalty)",
      (sum) =>
        sum.branch
          ? `${sum.branch.analyzed} / ${sum.branch.fallback} / ${sum.branch.penalty} cy`
          : "-",
    ],
  ];

  const wcetRows = () => {
    if (!summaryA || !summaryB) return [];
    return roots.map((root) => {
      const a = summaryA.wcet?.roots[root];
      const b = summaryB.wcet?.roots[root];
      const delta =
        a?.cycles !== undefined &&
        a?.cycles !== null &&
        b?.cycles !== undefined &&
        b?.cycles !== null
          ? b.cycles - a.cycles
          : null;
      return { root, a, b, delta };
    });
  };

  const exportComparison = async (format: "md" | "json") => {
    if (!summaryA || !summaryB) return;
    setExportNote("");
    try {
      const base = (elfPath.split(/[\\/]/).pop() ?? "binary").replace(/\.[^.]+$/, "");
      const target = await save({
        defaultPath: `${base}.profile-compare.${format}`,
        filters: [
          {
            name: format === "md" ? "Comparison report" : "Comparison JSON",
            extensions: [format],
          },
        ],
      });
      if (!target) return;
      const rows = wcetRows();
      const contents =
        format === "md"
          ? [
              `# Binary profile comparison - ${base}`,
              "",
              `- ELF: ${elfPath}`,
              `- profile A: ${profileName(profileA)} (${profileA || "none"})`,
              `- profile B: ${profileName(profileB)} (${profileB || "none"})`,
              "",
              "## Metrics",
              "",
              "| metric | A | B |",
              "| --- | --- | --- |",
              ...counterRows.map(
                ([label, value]) => `| ${label} | ${value(summaryA)} | ${value(summaryB)} |`,
              ),
              "",
              "## WCET roots",
              "",
              "| root | A status | A cycles | B status | B cycles | Delta cycles (B-A) |",
              "| --- | --- | ---: | --- | ---: | ---: |",
              ...rows.map(
                (row) =>
                  `| ${row.root} | ${row.a?.status ?? "-"} | ${show(row.a?.cycles ?? null)} | ${row.b?.status ?? "-"} | ${show(row.b?.cycles ?? null)} | ${row.delta === null ? "-" : `${row.delta > 0 ? "+" : ""}${row.delta.toFixed(1)}`} |`,
              ),
              "",
            ].join("\n")
          : JSON.stringify(
              {
                elf: elfPath,
                profileA: { name: profileName(profileA), path: profileA },
                profileB: { name: profileName(profileB), path: profileB },
                wcet: rows,
              },
              null,
              2,
            );
      await writeTextFile(target, contents);
      setExportNote(target);
    } catch (reason) {
      setExportNote(String(reason));
    }
  };

  return (
    <section className="wb-panel">
      <div className="wb-panel-heading">
        <div>
          <h2>{s.elfSub.compareHeading}</h2>
          <p className="wb-muted">{s.elfSub.compareDesc}</p>
        </div>
        <div className="wb-actions">
          <button
            type="button"
            className="wb-button wb-primary"
            disabled={running || profileA === profileB}
            onClick={() => void runComparison()}
          >
            <Play size={14} /> {running ? s.elfSub.compareRunningBtn : s.elfSub.compareRunBtn}
          </button>
          {summaryA && summaryB && (
            <>
              <button type="button" className="wb-button" onClick={() => void exportComparison("md")}>
                {m.common.exportMd}
              </button>
              <button type="button" className="wb-button" onClick={() => void exportComparison("json")}>
                {m.common.exportJson}
              </button>
            </>
          )}
        </div>
      </div>

      {exportNote && <p className="wb-muted">{exportNote}</p>}

      <fieldset className="wb-fields wb-fields-two" disabled={running}>
        <label>
          <span>{s.elfSub.compareProfileA}</span>
          <select value={profileA} onChange={(e) => setProfileA(e.target.value)}>
            <option value="">{s.elfSub.compareNoProfile}</option>
            {defaultProfile && !profiles.some((p) => p.path === defaultProfile) && (
              <option value={defaultProfile}>{defaultProfile.split(/[\\/]/).pop()}</option>
            )}
            {profiles.map((prof) => (
              <option key={prof.path} value={prof.path}>
                {prof.name} {prof.cpu ? `(${prof.cpu})` : ""}
              </option>
            ))}
          </select>
        </label>
        <label>
          <span>{s.elfSub.compareProfileB}</span>
          <select value={profileB} onChange={(e) => setProfileB(e.target.value)}>
            <option value="">{s.elfSub.compareNoProfile}</option>
            {defaultProfile && !profiles.some((p) => p.path === defaultProfile) && (
              <option value={defaultProfile}>{defaultProfile.split(/[\\/]/).pop()}</option>
            )}
            {profiles.map((prof) => (
              <option key={prof.path} value={prof.path}>
                {prof.name} {prof.cpu ? `(${prof.cpu})` : ""}
              </option>
            ))}
          </select>
        </label>
      </fieldset>

      {error && <p className="wb-error-text">{error}</p>}

      {summaryA && summaryB && (
        <>
          <div className="wb-table-scroll" style={{ marginTop: 14 }}>
            <table className="wb-table">
              <thead>
                <tr>
                  <th>Metric</th>
                  <th>A | {summaryA.label}</th>
                  <th>B | {summaryB.label}</th>
                </tr>
              </thead>
              <tbody>
                {counterRows.map(([label, value]) => (
                  <tr key={label}>
                    <td>{label}</td>
                    <td className="mono">{value(summaryA)}</td>
                    <td className="mono">{value(summaryB)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <div className="wb-table-scroll" style={{ marginTop: 14 }}>
            <table className="wb-table">
              <thead>
                <tr>
                  <th>{m.elf.entryCol}</th>
                  <th>A {m.elf.statusCol}</th>
                  <th>A (cy)</th>
                  <th>B {m.elf.statusCol}</th>
                  <th>B (cy)</th>
                  <th>Delta (B - A)</th>
                </tr>
              </thead>
              <tbody>
                {roots.map((root) => {
                  const a = summaryA.wcet?.roots[root];
                  const b = summaryB.wcet?.roots[root];
                  const delta =
                    a?.cycles !== null &&
                    a?.cycles !== undefined &&
                    b?.cycles !== null &&
                    b?.cycles !== undefined
                      ? b.cycles - a.cycles
                      : null;
                  return (
                    <tr key={root}>
                      <th scope="row" className="mono">
                        {root}
                      </th>
                      <td>{a?.status ?? "-"}</td>
                      <td className="mono">{show(a?.cycles ?? null)}</td>
                      <td>{b?.status ?? "-"}</td>
                      <td className="mono">{show(b?.cycles ?? null)}</td>
                      <td
                        className={`mono ${
                          delta === null
                            ? ""
                            : delta > 0
                              ? "wb-error-text"
                              : delta < 0
                                ? "bin-delta-good"
                                : ""
                        }`}
                      >
                        {delta === null ? "-" : `${delta > 0 ? "+" : ""}${delta.toFixed(1)} cy`}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </>
      )}
    </section>
  );
}
