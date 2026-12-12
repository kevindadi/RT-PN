import { useMemo, useState } from "react";
import { AlertTriangle, ArrowRight, Cpu, GitBranch, Play } from "lucide-react";

import { recommendedPresetsForArch, type QuickPresetId } from "./binary/hardwareProfile";
import { CodeStage } from "./CodeStage";
import { useI18n } from "./i18n/context";
import { TermHelp } from "./i18n/TermHelp";
import { Mermaid } from "./Mermaid";
import type { BinaryFunctionRow, ElfWorkflow } from "./types";

const text = (value: unknown): string => (typeof value === "string" ? value : "");
const numeric = (value: unknown): number | null =>
  typeof value === "number" && Number.isFinite(value) ? value : null;
const record = (value: unknown): Record<string, unknown> | null =>
  value !== null && typeof value === "object" && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : null;

const formatCycles = (row: BinaryFunctionRow): string => {
  if (row.cycles_max === null && row.cycles_min === null) return "-";
  const min = row.cycles_min === null ? "-" : row.cycles_min.toFixed(1);
  const max = row.cycles_max === null ? "-" : row.cycles_max.toFixed(1);
  return min === max ? `${max} cy` : `${min}..${max} cy`;
};

const ELF_MERMAID_LIMIT = 400_000;
const ELF_TEXT_LIMIT = 1_500_000;

export function BinaryOverview({
  binary,
  busy,
  onQuickPresetRun,
  onOpenHardwareSetup,
  onOpenFunctions,
  onOpenTimingResults,
  onSelectFunction,
  onSelectSelector,
}: {
  binary: ElfWorkflow;
  busy?: boolean;
  onQuickPresetRun: (presetId: QuickPresetId) => void;
  onOpenHardwareSetup: () => void;
  onOpenFunctions: () => void;
  onOpenTimingResults: () => void;
  onSelectFunction: (row: BinaryFunctionRow) => void;
  onSelectSelector?: (selector: string) => void;
}) {
  const { m, s } = useI18n();
  const timing = binary.timing as Record<string, unknown>;
  const image = binary.image;
  const models = Array.isArray(timing.models)
    ? (timing.models as Array<Record<string, unknown>>)
    : [];
  const domains = Array.isArray(timing.frequency_domains)
    ? (timing.frequency_domains as Array<Record<string, unknown>>)
    : [];
  const hot = useMemo(
    () =>
      [...binary.function_rows]
        .sort(
          (left, right) =>
            (right.cycles_max ?? -1) - (left.cycles_max ?? -1) ||
            (right.size ?? 0) - (left.size ?? 0),
        )
        .slice(0, 10),
    [binary.function_rows],
  );

  const model = models[0] ?? {};
  const firstDomain = domains[0] ?? {};
  const arch = text(image.arch);
  const activeCpu = text(model.id);
  const hz = numeric(firstDomain.hz);
  const profileRec = record(binary.analysis?.profile) ?? {};
  const profileId = text(profileRec.board_profile_id);
  const presets = recommendedPresetsForArch(arch);
  const oc = m.elf.overviewCards;

  return (
    <div className="wb-document">
      {/* Inline Quick Target Hardware Banner whenever no CPU timing model is active */}
      {!activeCpu && (
        <section className="wb-notice wb-notice-warning">
          <Cpu size={22} aria-hidden="true" />
          <div>
            <h2>{m.elf.quickSetupTitle}</h2>
            <p>{m.elf.quickSetupDesc}</p>
          </div>
          <div className="wb-actions">
            {presets[0] && (
              <button
                type="button"
                className="wb-button wb-primary"
                disabled={busy}
                onClick={() => onQuickPresetRun(presets[0])}
              >
                <Play size={14} /> {m.elf.presetCards[presets[0]].title}
              </button>
            )}
            <button
              type="button"
              className="wb-button"
              disabled={busy}
              onClick={onOpenHardwareSetup}
            >
              {m.elf.customizeHardwareBtn}
            </button>
          </div>
        </section>
      )}

      {image.has_debug_info !== true && (
        <section className="wb-inline-hint">
          <AlertTriangle size={15} />
          <span>{oc.noDebugWarn}</span>
        </section>
      )}

      <div className="bin-cards">
        <section className="wb-panel bin-overview-card">
          <div className="sem-eyebrow">{oc.imageEyebrow}</div>
          <h3 className="bin-card-title">{binary.elf_path.split(/[\\/]/).pop() ?? "ELF"}</h3>
          <div className="bin-facts">
            <div>
              <span>{oc.arch}</span>
              <b className="mono">{arch || "-"}</b>
            </div>
            <div>
              <span>{oc.entry}</span>
              <b className="mono">{text(image.entry) || "-"}</b>
            </div>
            <div>
              <span>{oc.elfType}</span>
              <b>{text(image.elf_type) || "-"}</b>
            </div>
            <div>
              <span>{oc.symbols}</span>
              <b>{image.has_symbols === true ? oc.yes : oc.no}</b>
            </div>
            <div>
              <span>{oc.debugInfo}</span>
              <b>{image.has_debug_info === true ? oc.yes : oc.no}</b>
            </div>
            <div>
              <span>{oc.fileSize}</span>
              <b className="mono">{(binary.file_size / 1024).toFixed(1)} KB</b>
            </div>
          </div>
        </section>

        <section className="wb-panel bin-overview-card">
          <div className="sem-eyebrow">
            {oc.timingEyebrow} <TermHelp term="board_profile" />
          </div>
          <h3 className="bin-card-title">{activeCpu || oc.noTimingModelTitle}</h3>
          <div className="bin-facts">
            <div>
              <span>{oc.core}</span>
              <b className="mono">{text(model.core) || activeCpu || "-"}</b>
            </div>
            <div>
              <span>{oc.frequency}</span>
              <b className="mono">
                {hz !== null ? `${(hz / 1_000_000).toFixed(1)} MHz` : "-"}
              </b>
            </div>
            <div>
              <span>{oc.boardProfile}</span>
              <b className="mono">{profileId || oc.builtinTableOnly}</b>
            </div>
            {hz !== null && (
              <div>
                <span>1 ms =</span>
                <b className="mono">{Math.round(hz / 1000).toLocaleString("en-US")} cy</b>
              </div>
            )}
          </div>
          {!activeCpu && (
            <div style={{ marginTop: 10 }}>
              <button type="button" className="wb-button" onClick={onOpenHardwareSetup}>
                {oc.noTimingModelAction} <ArrowRight size={14} />
              </button>
            </div>
          )}
        </section>

        <section className="wb-panel bin-overview-card">
          <div className="sem-eyebrow">{oc.structureEyebrow}</div>
          <div className="bin-stat-grid">
            <button type="button" className="bin-stat-tile" onClick={onOpenFunctions}>
              <b>{binary.functions}</b>
              <small>{oc.functionsCount}</small>
            </button>
            <div className="bin-stat-tile is-static">
              <b>{binary.blocks}</b>
              <small>{oc.blocksCount}</small>
            </div>
            <div className="bin-stat-tile is-static">
              <b>{binary.calls}</b>
              <small>{oc.callsCount}</small>
            </div>
            <div className="bin-stat-tile is-static">
              <b>{binary.roots.length}</b>
              <small>{oc.rootsCount}</small>
            </div>
            <div className="bin-stat-tile is-static">
              <b>{binary.concurrency.length}</b>
              <small>{oc.concurrencyCount}</small>
            </div>
            <div className="bin-stat-tile is-static">
              <b>{binary.diagnostics}</b>
              <small>{oc.diagnosticsCount}</small>
            </div>
          </div>
        </section>
      </div>

      {/* Recovered Execution Roots Table (Previously hidden on Overview!) */}
      {binary.roots.length > 0 && (
        <section className="wb-panel">
          <div className="wb-panel-heading">
            <div>
              <h2>
                {oc.rootsPanelTitle} ({binary.roots.length}) <TermHelp term="execution_roots" />
              </h2>
              <p className="wb-muted">{oc.rootsPanelDesc}</p>
            </div>
            <button type="button" className="wb-button wb-primary" onClick={onOpenTimingResults}>
              {oc.goToStep3Btn} <ArrowRight size={15} />
            </button>
          </div>
          <div className="wb-table-scroll">
            <table className="wb-table">
              <thead>
                <tr>
                  <th>{s.elfSub.rootColName}</th>
                  <th>{s.elfSub.rootColKind}</th>
                  <th>{s.elfSub.rootColAddr}</th>
                  <th>{s.elfSub.rootColConfidence}</th>
                  <th>{s.elfSub.rootColAction}</th>
                </tr>
              </thead>
              <tbody>
                {binary.roots.map((root, idx) => {
                  const rName = text(root.name) || text(root.function) || `root_${idx}`;
                  const rFn = text(root.function).replace(/^fn:/, "") || text(root.address) || rName;
                  return (
                    <tr key={`${rName}-${idx}`}>
                      <th scope="row" className="mono">
                        {rName}
                      </th>
                      <td>
                        <span className="tm-mini-pill">{text(root.kind) || "root"}</span>
                      </td>
                      <td className="mono">{text(root.address) || rFn}</td>
                      <td>{text(root.confidence) || "-"}</td>
                      <td>
                        {onSelectSelector && (
                          <button
                            type="button"
                            className="wb-button wb-quiet tm-mini-btn"
                            onClick={() => onSelectSelector(rFn)}
                          >
                            <GitBranch size={13} /> {oc.goToCfgBtn}
                          </button>
                        )}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </section>
      )}

      {/* Recovered Concurrency & RTOS Lock Call Sites */}
      {binary.concurrency.length > 0 && (
        <details className="wb-panel wb-disclosure">
          <summary>
            {oc.concurrencyPanelTitle} ({binary.concurrency.length})
          </summary>
          <div className="wb-table-scroll" style={{ marginTop: 10 }}>
            <table className="wb-table">
              <thead>
                <tr>
                  <th>{s.elfSub.concColKind}</th>
                  <th>{s.elfSub.concColApi}</th>
                  <th>{s.elfSub.concColSite}</th>
                  <th>{s.elfSub.concColTarget}</th>
                </tr>
              </thead>
              <tbody>
                {binary.concurrency.slice(0, 50).map((site, idx) => {
                  const op = record(site.operation) ?? {};
                  return (
                    <tr key={idx}>
                      <td>
                        <span className="tm-mini-pill">
                          {text(op.kind) || text(site.kind) || "concurrency"}
                        </span>
                      </td>
                      <td className="mono">{text(site.api) || text(site.runtime) || "-"}</td>
                      <td className="mono">{text(site.site) || text(site.function) || "-"}</td>
                      <td className="mono">
                        {text(op.entry) || text(op.resource) || text(site.target) || "-"}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </details>
      )}

      {/* Heaviest Single Basic Blocks (Explicitly Disambiguated from Whole-Function WCET) */}
      <section className="wb-panel">
        <div className="wb-panel-heading">
          <div>
            <h2>
              {oc.hotBlocksTitle} <TermHelp term="max_block_cycles" />
            </h2>
            <p className="wb-muted">{oc.hotBlocksSubtitle}</p>
          </div>
        </div>
        <div className="wb-table-scroll">
          <table className="wb-table">
            <thead>
              <tr>
                <th>{s.elfSub.fnColName}</th>
                <th>{s.elfSub.fnColAddr}</th>
                <th>{s.elfSub.fnColKind}</th>
                <th>{s.elfSub.fnColSize}</th>
                <th>{s.elfSub.fnColBlocks}</th>
                <th>{m.elf.maxBlockCyclesCol}</th>
                <th>{s.elfSub.fnColAction}</th>
              </tr>
            </thead>
            <tbody>
              {hot.map((row) => (
                <tr key={row.id ?? row.address ?? row.name}>
                  <th scope="row">
                    <button
                      type="button"
                      className="tm-link-btn mono"
                      onClick={() => onSelectFunction(row)}
                    >
                      {row.name || row.address || "Unnamed"}
                    </button>
                  </th>
                  <td className="mono">{row.address ?? "-"}</td>
                  <td>{row.kind ?? "-"}</td>
                  <td className="mono">{row.size ?? "-"}</td>
                  <td className="mono">{row.blocks}</td>
                  <td className="mono">{formatCycles(row)}</td>
                  <td>
                    <button
                      type="button"
                      className="wb-button wb-quiet tm-mini-btn"
                      onClick={() => onSelectFunction(row)}
                    >
                      <GitBranch size={13} /> {m.elf.functionsOpenCfgBtn}
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>
    </div>
  );
}

export function BinaryElfLayout({ binary }: { binary: ElfWorkflow }) {
  const { m } = useI18n();
  const hasMermaid = Boolean(
    binary.elf_mermaid && binary.elf_mermaid.length <= ELF_MERMAID_LIMIT,
  );
  const [tab, setTab] = useState<"diagram" | "text">(hasMermaid ? "diagram" : "text");

  const truncatedText =
    binary.elf_view.length > ELF_TEXT_LIMIT
      ? `${binary.elf_view.slice(0, ELF_TEXT_LIMIT)}\n\nFull layout: ${binary.artifacts_dir}`
      : binary.elf_view;

  return (
    <div className="wb-document">
      <div className="wb-analysis-actions">
        <nav className="wb-subnav wb-subnav-inline" aria-label="ELF layout views">
          {hasMermaid && (
            <button
              type="button"
              aria-current={tab === "diagram" ? "page" : undefined}
              onClick={() => setTab("diagram")}
            >
              {m.elf.elfSectionRenderedTab}
            </button>
          )}
          <button
            type="button"
            aria-current={tab === "text" ? "page" : undefined}
            onClick={() => setTab("text")}
          >
            {m.elf.elfSectionTextTab}
          </button>
        </nav>
      </div>

      {!hasMermaid && binary.elf_mermaid && (
        <p className="wb-muted">{m.elf.elfSectionLargeHint}</p>
      )}

      {tab === "diagram" && hasMermaid ? (
        <div className="wb-panel wb-inline-diagram">
          <Mermaid chart={binary.elf_mermaid} />
        </div>
      ) : (
        <CodeStage doc={truncatedText} stageKey="binary-elf" />
      )}
    </div>
  );
}

export function BinaryFunctions({
  binary,
  onSelect,
}: {
  binary: ElfWorkflow;
  onSelect: (row: BinaryFunctionRow) => void;
}) {
  const { m, s } = useI18n();
  const [query, setQuery] = useState("");
  const [kind, setKind] = useState("all");
  const kinds = useMemo(() => {
    const values = new Set<string>();
    for (const row of binary.function_rows) {
      if (row.kind) values.add(row.kind);
    }
    return ["all", ...[...values].sort()];
  }, [binary.function_rows]);

  const rows = useMemo(() => {
    const needle = query.trim().toLowerCase();
    return binary.function_rows.filter((row) => {
      if (kind !== "all" && row.kind !== kind) return false;
      if (!needle) return true;
      return (
        (row.name ?? "").toLowerCase().includes(needle) ||
        (row.demangled_name ?? "").toLowerCase().includes(needle) ||
        (row.address ?? "").toLowerCase().includes(needle)
      );
    });
  }, [binary.function_rows, kind, query]);

  return (
    <div className="wb-document">
      <div className="tm-toolbar">
        <input
          type="search"
          className="tm-search"
          aria-label={m.elf.functionsSearchPlaceholder}
          placeholder={m.elf.functionsSearchPlaceholder}
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
        <select
          aria-label={s.elfSub.fnColKind}
          value={kind}
          onChange={(event) => setKind(event.target.value)}
        >
          {kinds.map((value) => (
            <option key={value} value={value}>
              {value === "all" ? m.elf.functionsAllKinds : value}
            </option>
          ))}
        </select>
        <span className="wb-muted mono">
          {rows.length} / {binary.function_rows.length}
        </span>
      </div>

      <div className="wb-panel">
        <div className="wb-table-scroll">
          <table className="wb-table">
            <thead>
              <tr>
                <th>{s.elfSub.fnColName}</th>
                <th>{s.elfSub.fnColAddr}</th>
                <th>{s.elfSub.fnColKind}</th>
                <th>{s.elfSub.fnColSize}</th>
                <th>{s.elfSub.fnColBlocks}</th>
                <th>{s.elfSub.fnColCalls}</th>
                <th>
                  {m.elf.maxBlockCyclesCol} <TermHelp term="max_block_cycles" />
                </th>
                <th>{s.elfSub.fnColAction}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => (
                <tr key={row.id ?? row.address ?? row.name}>
                  <th scope="row">
                    <button
                      type="button"
                      className="tm-link-btn mono"
                      onClick={() => onSelect(row)}
                    >
                      {row.name || row.address || "Unnamed"}
                    </button>
                  </th>
                  <td className="mono">{row.address ?? "-"}</td>
                  <td>
                    <span className="tm-mini-pill">{row.kind ?? "fn"}</span>
                  </td>
                  <td className="mono">{row.size ?? "-"}</td>
                  <td className="mono">{row.blocks}</td>
                  <td className="mono">{row.calls}</td>
                  <td className="mono">{formatCycles(row)}</td>
                  <td>
                    <button
                      type="button"
                      className="wb-button wb-quiet tm-mini-btn"
                      onClick={() => onSelect(row)}
                    >
                      <GitBranch size={13} /> {m.elf.functionsOpenCfgBtn}
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          {rows.length === 0 && <p className="wb-muted">{s.elfSub.fnEmptyMatch}</p>}
        </div>
      </div>
    </div>
  );
}
