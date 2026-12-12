import { useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { AlertTriangle, ArrowRight, CheckCircle2, Cpu, Play } from "lucide-react";

import { writeTextFile } from "./api";
import { BinaryCompare } from "./BinaryCompare";
import { useI18n } from "./i18n/context";
import { TermHelp } from "./i18n/TermHelp";
import type { BinaryOptions, BinaryProfile, ElfWorkflow } from "./types";

const record = (value: unknown): Record<string, unknown> | null =>
  value !== null && typeof value === "object" && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : null;

const str = (value: unknown): string => (typeof value === "string" ? value : "");
const num = (value: unknown): number | null =>
  typeof value === "number" && Number.isFinite(value) ? value : null;
const fmtNumber = (value: unknown, digits = 0): string => {
  const number = num(value);
  if (number === null) return "-";
  return digits > 0
    ? number.toLocaleString("en-US", {
        minimumFractionDigits: digits,
        maximumFractionDigits: digits,
      })
    : Math.round(number).toLocaleString("en-US");
};

function formatPhysicalTime(nsVal: unknown): string {
  const ns = num(nsVal);
  if (ns === null || ns <= 0) return "-";
  if (ns >= 1_000_000) return `${(ns / 1_000_000).toFixed(3)} ms`;
  if (ns >= 1_000) return `${(ns / 1_000).toFixed(2)} us`;
  return `${ns.toFixed(1)} ns`;
}

function CaveatList({ items }: { items: string[] }) {
  if (items.length === 0) return null;
  return (
    <ul className="analysis-caveats">
      {items.map((item) => (
        <li key={item}>{item}</li>
      ))}
    </ul>
  );
}

export function BinaryAnalysisView({
  binary,
  options,
  profiles,
  busy,
  onOpenPath,
  onOpenConfig,
  onOpenCfg,
  onOpenMapping,
  onQuickEnableWcet,
}: {
  binary: ElfWorkflow;
  options: BinaryOptions;
  profiles?: BinaryProfile[];
  busy?: boolean;
  onOpenPath: (selector: string, path: string[]) => void;
  onOpenConfig: () => void;
  onOpenCfg: () => void;
  onOpenMapping?: () => void;
  onQuickEnableWcet?: () => void;
}) {
  const { m, s } = useI18n();
  const analysis = binary.analysis;
  const model = record(analysis?.model) ?? {};
  const profile = record(analysis?.profile) ?? {};
  const analysisCaveats = Array.isArray(analysis?.caveats) ? analysis!.caveats : [];
  const wcet = record(analysis?.wcet);
  const icache = record(analysis?.cache);
  const dcache = record(analysis?.data_cache);
  const memory = record(analysis?.data_memory);
  const branch = record(analysis?.branch_prediction);
  const multicore = record(analysis?.multicore);
  const sysModel = record(analysis?.system_model);
  const wcetRoots = Array.isArray(wcet?.roots)
    ? (wcet!.roots as Array<Record<string, unknown>>)
    : [];

  const profileId = str(profile.board_profile_id);
  const profileSha = str(profile.board_profile_sha256);
  const profileSource = str(profile.board_profile_source);
  const pipeline = str(profile.board_profile_pipeline);

  const domains = Array.isArray(binary.timing?.frequency_domains)
    ? (binary.timing.frequency_domains as unknown[])
    : [];
  const frequency = num(wcet?.frequency_hz) ?? num(record(domains[0])?.hz);
  const runCpu = str(model.id);

  const [exportNote, setExportNote] = useState("");
  const [selectedTab, setTab] = useState("summary");

  const tabs = [
    { id: "summary", label: m.elf.timingTabs.summary, available: true },
    { id: "wcet", label: m.elf.timingTabs.wcet, available: Boolean(wcet) },
    { id: "cache", label: m.elf.timingTabs.cache, available: Boolean(icache || dcache) },
    { id: "memory", label: m.elf.timingTabs.memory, available: Boolean(memory) },
    { id: "branch", label: m.elf.timingTabs.branch, available: Boolean(branch) },
    { id: "pipeline", label: m.elf.timingTabs.pipeline, available: Boolean(pipeline) },
    { id: "multicore", label: m.elf.timingTabs.multicore, available: Boolean(multicore) },
    { id: "system", label: m.elf.timingTabs.system, available: Boolean(sysModel) },
    { id: "compare", label: m.elf.timingTabs.compare, available: Boolean(profiles?.length) },
  ].filter((item) => item.available);

  const tab = tabs.some((item) => item.id === selectedTab) ? selectedTab : "summary";

  const statusBadge = (rawStatus: string) => {
    switch (rawStatus) {
      case "bounded":
        return (
          <span className="tm-status-badge tm-status-bounded" title={m.elf.statusBoundedHint}>
            {m.elf.statusBounded}
          </span>
        );
      case "partial":
        return (
          <span className="tm-status-badge tm-status-partial" title={m.elf.statusPartialHint}>
            {m.elf.statusPartial}
          </span>
        );
      case "unbounded":
        return (
          <span className="tm-status-badge tm-status-unbounded" title={m.elf.statusUnboundedHint}>
            {m.elf.statusUnbounded}
          </span>
        );
      default:
        return <span className="tm-status-badge">{rawStatus || m.elf.statusUnknown}</span>;
    }
  };

  const reproduceCommand = [
    "elf2tdg --view cfg --format json",
    options.cpu ? `--cpu ${options.cpu}` : "",
    options.board_profile ? `--board-profile "${options.board_profile}"` : "",
    options.freq ? `--freq ${options.freq}` : "",
    options.path_analysis ? `--path-analysis ${options.path_analysis}` : "",
    ...(options.flowfacts ?? []).map((ff) => `--flowfacts "${ff}"`),
    options.require_safe ? "--require-safe" : "",
    `"${binary.elf_path}"`,
  ]
    .filter(Boolean)
    .join(" ");

  const reportText = () => {
    const lines = [
      `# Binary timing report - ${binary.elf_path.split(/[\\/]/).pop()}`,
      "",
      `- image: ${str(binary.image.path)}`,
      `- arch: ${str(binary.image.arch)} | entry ${str(binary.image.entry)}`,
      `- functions: ${binary.functions} | blocks: ${binary.blocks} | calls: ${binary.calls}`,
      `- timing model: ${runCpu || "none"} (${str(model.determinism)})`,
      `- board profile: ${profileId || "none"}`,
      profileSha ? `- profile sha256: ${profileSha}` : "",
      profileSource ? `- profile source: ${profileSource}` : "",
      "",
      "## Reproduce",
      "",
      "```sh",
      reproduceCommand,
      "```",
      "",
    ];
    if (wcet) {
      lines.push(
        "## Entry-Point WCET",
        "",
        "| root | kind | status | cycles | time |",
        "| --- | --- | --- | ---: | ---: |",
        ...wcetRoots.map(
          (root) =>
            `| ${str(root.name)} | ${str(root.kind)} | ${str(root.status)} | ${fmtNumber(root.cycles, 1)} | ${formatPhysicalTime(root.time_ns)} |`,
        ),
        "",
      );
    }
    lines.push("## Caveats", "", ...analysisCaveats.map((caveat) => `- ${caveat}`), "");
    return lines.join("\n");
  };

  const exportReport = async (format: "md" | "json") => {
    setExportNote("");
    try {
      const target = await save({
        defaultPath: `${binary.elf_path.split(/[\\/]/).pop() ?? "binary"}.timing.${format}`,
        filters: [
          { name: format === "md" ? "Timing report" : "Timing JSON", extensions: [format] },
        ],
      });
      if (!target) return;
      const contents =
        format === "md"
          ? reportText()
          : JSON.stringify(
              {
                image: binary.image,
                timing: binary.timing,
                analysis,
                reproduce: reproduceCommand,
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
    <div className="bin-analysis wb-document">
      {/* Smart Actionable Status Banner */}
      {!runCpu ? (
        <section className="wb-notice wb-notice-warning">
          <AlertTriangle size={22} aria-hidden="true" />
          <div>
            <h2>{m.elf.timingNoModelBannerTitle}</h2>
            <p>{m.elf.quickSetupDesc}</p>
          </div>
          <div className="wb-actions">
            <button type="button" className="wb-button" onClick={onOpenCfg}>
              {m.elf.overviewCards.goToCfgBtn}
            </button>
            <button type="button" className="wb-button wb-primary" onClick={onOpenConfig}>
              {m.elf.overviewCards.noTimingModelAction} <ArrowRight size={15} />
            </button>
          </div>
        </section>
      ) : !wcet ? (
        <section className="wb-notice wb-notice-warning">
          <Cpu size={22} aria-hidden="true" />
          <div>
            <h2>{m.elf.timingNoWcetBannerTitle}</h2>
            <p>{m.elf.timingNoWcetBannerDesc}</p>
          </div>
          <div className="wb-actions">
            {onQuickEnableWcet && (
              <button
                type="button"
                className="wb-button wb-primary"
                disabled={busy}
                onClick={onQuickEnableWcet}
              >
                <Play size={14} /> {m.elf.timingEnableWcetQuickBtn}
              </button>
            )}
            <button type="button" className="wb-button" onClick={onOpenConfig}>
              {m.elf.timingEditHardwareBtn}
            </button>
          </div>
        </section>
      ) : (
        <section className="wb-notice wb-notice-success">
          <CheckCircle2 size={22} aria-hidden="true" />
          <div>
            <h2>{m.elf.timingReadyBannerTitle}</h2>
            <p className="mono">
              {runCpu}
              {frequency !== null ? ` @ ${(frequency / 1_000_000).toFixed(1)} MHz` : ""}
              {profileId ? ` | ${profileId}` : ""}
            </p>
          </div>
          <div className="wb-actions">
            <button type="button" className="wb-button" onClick={onOpenConfig}>
              {m.elf.timingEditHardwareBtn}
            </button>
            {onOpenMapping && (
              <button type="button" className="wb-button wb-primary" onClick={onOpenMapping}>
                {m.elf.timingBridgeCtaBtn} <ArrowRight size={15} />
              </button>
            )}
          </div>
        </section>
      )}

      <div className="wb-analysis-actions">
        <nav className="wb-subnav wb-subnav-inline" aria-label="Timing result views">
          {tabs.map((item) => (
            <button
              key={item.id}
              type="button"
              aria-current={tab === item.id ? "page" : undefined}
              onClick={() => setTab(item.id)}
            >
              {item.label}
            </button>
          ))}
        </nav>
        <details className="wb-menu">
          <summary className="wb-button">{m.common.export}</summary>
          <div className="wb-menu-content">
            <button type="button" onClick={() => void exportReport("md")}>
              {m.common.exportMd}
            </button>
            <button type="button" onClick={() => void exportReport("json")}>
              {m.common.exportJson}
            </button>
          </div>
        </details>
      </div>
      {exportNote && <p className="wb-muted">{exportNote}</p>}

      {tab === "summary" && (
        <>
          <dl className="wb-facts">
            <div>
              <dt>{m.elf.overviewCards.functionsCount}</dt>
              <dd>{binary.functions.toLocaleString("en-US")}</dd>
            </div>
            <div>
              <dt>{s.elfSub.ovTotalInsn}</dt>
              <dd>{binary.coverage?.total_instructions?.toLocaleString("en-US") ?? "-"}</dd>
            </div>
            <div>
              <dt>
                {s.elfSub.ovUnknownCount} <TermHelp term="unknown_mnemonics" />
              </dt>
              <dd
                className={
                  (binary.coverage?.unknown_mnemonics ?? 0) > 0 ? "wb-error-text" : undefined
                }
              >
                {binary.coverage?.unknown_mnemonics?.toLocaleString("en-US") ?? "-"}
              </dd>
            </div>
            <div>
              <dt>
                {m.elf.overviewCards.rootsCount} <TermHelp term="execution_roots" />
              </dt>
              <dd>{wcetRoots.length || binary.roots.length}</dd>
            </div>
          </dl>

          {wcetRoots.length > 0 && (
            <section className="wb-panel">
              <div className="wb-panel-heading">
                <h2>
                  {m.elf.entryWcetTableTitle} <TermHelp term="wcet" />
                </h2>
                <button
                  type="button"
                  className="wb-button wb-quiet"
                  onClick={() => setTab("wcet")}
                >
                  {m.elf.timingTabs.wcet} <ArrowRight size={15} />
                </button>
              </div>
              <div className="wb-table-scroll">
                <table className="wb-table">
                  <thead>
                    <tr>
                      <th>{m.elf.entryCol}</th>
                      <th>{m.elf.kindCol}</th>
                      <th>
                        {m.elf.statusCol} <TermHelp term="root_status" />
                      </th>
                      <th>{m.elf.cyclesCol}</th>
                      <th>{m.elf.physTimeCol}</th>
                      <th>{m.elf.evidenceCol}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {wcetRoots.map((root, index) => (
                      <tr key={`${str(root.function)}-${index}`}>
                        <th scope="row" className="mono">
                          {str(root.name) || str(root.function) || "-"}
                        </th>
                        <td>
                          <span className="tm-mini-pill">{str(root.kind) || "root"}</span>
                        </td>
                        <td>{statusBadge(str(root.status))}</td>
                        <td className="mono">{fmtNumber(root.cycles, 1)} cy</td>
                        <td className="mono">{formatPhysicalTime(root.time_ns)}</td>
                        <td>
                          {Array.isArray(root.path) && root.path.length > 0 ? (
                            <button
                              type="button"
                              className="wb-button wb-quiet tm-mini-btn"
                              onClick={() =>
                                onOpenPath(
                                  str(root.function).replace(/^fn:/, "") || str(root.name),
                                  root.path as string[],
                                )
                              }
                            >
                              {m.elf.viewWorstPathBtn} ({root.path.length}) <ArrowRight size={13} />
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

          {analysisCaveats.length > 0 && (
            <details className="wb-panel wb-disclosure">
              <summary>{m.elf.caveatsDisclosureTitle}</summary>
              <CaveatList items={analysisCaveats} />
            </details>
          )}
        </>
      )}

      {tab === "wcet" && wcet && (
        <section className="wb-panel">
          <div className="wb-panel-heading">
            <h2>
              {m.elf.timingTabs.wcet} <TermHelp term="longest_path" />
            </h2>
          </div>
          <dl className="wb-facts" style={{ marginBottom: 14 }}>
            <div>
              <dt>Solver</dt>
              <dd className="mono">{str(wcet.model) || "longest-path"}</dd>
            </div>
            <div>
              <dt>{m.elf.statusBounded}</dt>
              <dd>{fmtNumber(wcet.functions_analyzed)}</dd>
            </div>
            <div>
              <dt>{m.elf.statusPartial}</dt>
              <dd>{fmtNumber(wcet.functions_partial)}</dd>
            </div>
            <div>
              <dt>{m.elf.statusUnbounded}</dt>
              <dd>{fmtNumber(wcet.functions_unbounded)}</dd>
            </div>
            <div>
              <dt>{m.elf.defaultLoopBoundLabel}</dt>
              <dd>{fmtNumber(wcet.default_loop_bound)}</dd>
            </div>
          </dl>
          <div className="wb-table-scroll">
            <table className="wb-table">
              <thead>
                <tr>
                  <th>{m.elf.entryCol}</th>
                  <th>{m.elf.kindCol}</th>
                  <th>{m.elf.statusCol}</th>
                  <th>{m.elf.cyclesCol}</th>
                  <th>{m.elf.physTimeCol}</th>
                  <th>{m.elf.evidenceCol}</th>
                </tr>
              </thead>
              <tbody>
                {wcetRoots.map((root, index) => (
                  <tr key={`${str(root.function)}-${index}`}>
                    <th scope="row" className="mono">
                      {str(root.name) || "-"}
                    </th>
                    <td>{str(root.kind)}</td>
                    <td>{statusBadge(str(root.status))}</td>
                    <td className="mono">{fmtNumber(root.cycles, 1)} cy</td>
                    <td className="mono">{formatPhysicalTime(root.time_ns)}</td>
                    <td>
                      {Array.isArray(root.path) && root.path.length > 0 ? (
                        <button
                          type="button"
                          className="wb-button wb-quiet tm-mini-btn"
                          onClick={() => {
                            const selector =
                              str(root.function).replace(/^fn:/, "") || str(root.name);
                            onOpenPath(selector, root.path as string[]);
                          }}
                        >
                          {m.elf.viewWorstPathBtn} ({root.path.length})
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
          <CaveatList items={Array.isArray(wcet.caveats) ? (wcet.caveats as string[]) : []} />
        </section>
      )}

      {tab === "cache" && (
        <div className="analysis-grid">
          {icache && (
            <section className="wb-panel">
              <h2>
                I-Cache <TermHelp term="icache" />
              </h2>
              <dl className="wb-facts">
                <div>
                  <dt>{s.elfSub.cacheSizeWays}</dt>
                  <dd className="mono">
                    {fmtNumber(icache.size)} B / {fmtNumber(icache.ways)}-way
                  </dd>
                </div>
                <div>
                  <dt>{s.elfSub.cacheMissPenalty}</dt>
                  <dd className="mono">{fmtNumber(icache.miss_penalty)} cy</dd>
                </div>
                <div>
                  <dt>{s.elfSub.cacheBlocksAnalyzed}</dt>
                  <dd>{fmtNumber(icache.blocks_analyzed)}</dd>
                </div>
                <div>
                  <dt>{s.elfSub.cacheBlocksFallback}</dt>
                  <dd>{fmtNumber(icache.blocks_fallback)}</dd>
                </div>
                {num(icache.blocks_analyzed) && num(icache.blocks_analyzed)! > 0 && (
                  <div>
                    <dt>{s.elfSub.cacheHitCoverage}</dt>
                    <dd>
                      {(
                        (1 -
                          (num(icache.blocks_fallback) ?? 0) / num(icache.blocks_analyzed)!) *
                        100
                      ).toFixed(1)}
                      %
                    </dd>
                  </div>
                )}
              </dl>
              <CaveatList
                items={Array.isArray(icache.caveats) ? (icache.caveats as string[]) : []}
              />
            </section>
          )}
          {dcache && (
            <section className="wb-panel">
              <h2>
                D-Cache <TermHelp term="dcache" />
              </h2>
              <dl className="wb-facts">
                <div>
                  <dt>{s.elfSub.cacheSizeWays}</dt>
                  <dd className="mono">{fmtNumber(dcache.size)} B</dd>
                </div>
                <div>
                  <dt>{s.elfSub.cacheMissPenalty}</dt>
                  <dd className="mono">{fmtNumber(dcache.miss_penalty)} cy</dd>
                </div>
                <div>
                  <dt>{s.elfSub.dcacheAccesses}</dt>
                  <dd>{fmtNumber(dcache.memory_accesses)}</dd>
                </div>
                <div>
                  <dt>{s.elfSub.dcacheResolved}</dt>
                  <dd>{fmtNumber(dcache.resolved_memory_accesses)}</dd>
                </div>
                <div>
                  <dt>{s.elfSub.dcacheLineAccesses}</dt>
                  <dd>{fmtNumber(dcache.line_accesses)}</dd>
                </div>
              </dl>
              <CaveatList
                items={Array.isArray(dcache.caveats) ? (dcache.caveats as string[]) : []}
              />
            </section>
          )}
        </div>
      )}

      {tab === "memory" && memory && (
        <section className="wb-panel">
          <h2>
            {m.elf.timingTabs.memory} <TermHelp term="wait_states" />
          </h2>
          <dl className="wb-facts">
            <div>
              <dt>{s.elfSub.memAccesses}</dt>
              <dd>{fmtNumber(memory.accesses)}</dd>
            </div>
            <div>
              <dt>{s.elfSub.memMapped}</dt>
              <dd>{fmtNumber(memory.mapped_accesses)}</dd>
            </div>
            <div>
              <dt>{s.elfSub.memUnmapped}</dt>
              <dd>{fmtNumber(memory.unmapped_accesses)}</dd>
            </div>
            <div>
              <dt>{s.elfSub.memTotalWait}</dt>
              <dd className="mono">{fmtNumber(memory.wait_cycles)} cy</dd>
            </div>
          </dl>
          <CaveatList items={Array.isArray(memory.caveats) ? (memory.caveats as string[]) : []} />
        </section>
      )}

      {tab === "branch" && branch && (
        <section className="wb-panel">
          <h2>
            {m.elf.timingTabs.branch} <TermHelp term="branch_prediction" />
          </h2>
          <dl className="wb-facts">
            <div>
              <dt>{s.elfSub.branchModel}</dt>
              <dd className="mono">{str(branch.model)}</dd>
            </div>
            <div>
              <dt>{s.elfSub.branchCount}</dt>
              <dd>{fmtNumber(branch.branches_analyzed)}</dd>
            </div>
            <div>
              <dt>{s.elfSub.branchFallback}</dt>
              <dd>{fmtNumber(branch.branches_fallback)}</dd>
            </div>
            <div>
              <dt>{s.elfSub.branchPenalty}</dt>
              <dd className="mono">{fmtNumber(branch.mispredict_penalty)} cy</dd>
            </div>
          </dl>
          <CaveatList items={Array.isArray(branch.caveats) ? (branch.caveats as string[]) : []} />
        </section>
      )}

      {tab === "pipeline" && pipeline && (
        <section className="wb-panel">
          <h2>{m.elf.timingTabs.pipeline}</h2>
          <dl className="wb-facts" style={{ marginBottom: 12 }}>
            <div>
              <dt>Issue width</dt>
              <dd className="mono">{str(profile.board_profile_pipeline_issue_width) || "1"}</dd>
            </div>
            <div>
              <dt>Overrides</dt>
              <dd className="mono">
                {str(profile.board_profile_pipeline_instruction_overrides) || "0"}
              </dd>
            </div>
          </dl>
          <button type="button" className="wb-button" onClick={onOpenCfg}>
            {m.elf.overviewCards.goToCfgBtn} <ArrowRight size={15} />
          </button>
        </section>
      )}

      {tab === "multicore" && multicore && (
        <section className="wb-panel">
          <h2>
            {m.elf.timingTabs.multicore} <TermHelp term="multicore_interference" />
          </h2>
          <dl className="wb-facts">
            <div>
              <dt>{s.elfSub.mcCores}</dt>
              <dd>{fmtNumber(multicore.cores)}</dd>
            </div>
            <div>
              <dt>{s.elfSub.mcAnalyzedCore}</dt>
              <dd>c{fmtNumber(multicore.core_id)}</dd>
            </div>
            <div>
              <dt>{s.elfSub.mcExtraCycles}</dt>
              <dd className="mono">{fmtNumber(multicore.interference_cycles)} cy</dd>
            </div>
          </dl>
          <CaveatList
            items={Array.isArray(multicore.caveats) ? (multicore.caveats as string[]) : []}
          />
        </section>
      )}

      {tab === "system" && sysModel && (
        <section className="wb-panel">
          <h2>
            {m.elf.timingTabs.system} <TermHelp term="layered_system" />
          </h2>
          <dl className="wb-facts" style={{ marginBottom: 12 }}>
            <div>
              <dt>{s.elfSub.mcCores}</dt>
              <dd>{fmtNumber(sysModel.cores)}</dd>
            </div>
            <div>
              <dt>Tasks</dt>
              <dd>{fmtNumber(record(sysModel.bound)?.tasks)}</dd>
            </div>
            <div>
              <dt>{m.elf.statusCol}</dt>
              <dd>{str(record(sysModel.bound)?.status)}</dd>
            </div>
            <div>
              <dt>{m.elf.cyclesCol}</dt>
              <dd className="mono">{fmtNumber(record(sysModel.bound)?.cycles, 1)} cy</dd>
            </div>
          </dl>
          {onOpenMapping && (
            <button type="button" className="wb-button wb-primary" onClick={onOpenMapping}>
              {m.elf.timingBridgeCtaBtn} <ArrowRight size={15} />
            </button>
          )}
          <CaveatList
            items={Array.isArray(sysModel.caveats) ? (sysModel.caveats as string[]) : []}
          />
        </section>
      )}

      {tab === "compare" && profiles && (
        <BinaryCompare
          elfPath={binary.elf_path}
          profiles={profiles}
          cpu={options.cpu ?? ""}
          freq={options.freq ?? ""}
          defaultProfile={options.board_profile ?? ""}
        />
      )}
    </div>
  );
}
