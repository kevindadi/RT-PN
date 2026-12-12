import { useEffect, useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { CheckCircle2, Cpu, Download, Play, Plus, Sparkles, Trash2 } from "lucide-react";

import { binaryListPasses, writeTextFile } from "./api";
import {
  applyQuickPreset,
  buildHardwareProfileToml,
  CPU_MODELS,
  recommendedPresetsForArch,
  type HardwareSetupState,
  type MemoryRegionRow,
  type QuickPresetId,
} from "./binary/hardwareProfile";
import { useI18n } from "./i18n/context";
import { TermHelp } from "./i18n/TermHelp";
import { InstructionTiming } from "./InstructionTiming";
import type { BinaryProfile, ElfWorkflow } from "./types";

export type { LoopBoundRow } from "./binary/hardwareProfile";

export function BinaryConfiguration({
  binary,
  setup,
  activeBoardProfilePath,
  profiles,
  busy,
  onSetupChange,
  onRunWithSetup,
  onBrowseCfgOnly,
  onReloadProfiles,
}: {
  binary: ElfWorkflow | null;
  setup: HardwareSetupState;
  activeBoardProfilePath?: string;
  profiles: BinaryProfile[];
  busy: boolean;
  onSetupChange: (next: HardwareSetupState) => void;
  onRunWithSetup: (next?: HardwareSetupState) => void;
  onBrowseCfgOnly?: () => void;
  onReloadProfiles: () => void;
}) {
  const { m, s } = useI18n();
  const [problem, setProblem] = useState("");
  const [note, setNote] = useState("");
  const [passesText, setPassesText] = useState("");
  const [newLoopHeader, setNewLoopHeader] = useState("");
  const [newLoopBound, setNewLoopBound] = useState(16);

  const detectedArch =
    binary && typeof binary.image?.arch === "string" ? binary.image.arch : "";
  const recommendedPresets = recommendedPresetsForArch(detectedArch);

  const passTargetProfile =
    setup.mode === "external" ? setup.externalProfilePath : activeBoardProfilePath;

  useEffect(() => {
    let alive = true;
    binaryListPasses(passTargetProfile || undefined)
      .then((text) => {
        if (alive) setPassesText(text);
      })
      .catch(() => {
        if (alive) setPassesText("");
      });
    return () => {
      alive = false;
    };
  }, [passTargetProfile]);

  const patch = (partial: Partial<HardwareSetupState>) => {
    onSetupChange({ ...setup, ...partial });
  };

  const openProfileFile = async () => {
    setProblem("");
    try {
      const path = await open({
        multiple: false,
        filters: [{ name: "Board profiles", extensions: ["toml", "json"] }],
      });
      if (typeof path === "string") {
        const matched = profiles.find((p) => p.path === path);
        patch({
          mode: "external",
          externalProfilePath: path,
          cpu: matched?.cpu ?? setup.cpu,
        });
      }
    } catch (error) {
      setProblem(String(error));
    }
  };

  const addFlowFactFile = async () => {
    setProblem("");
    try {
      const path = await open({
        multiple: false,
        title: "Add F4 (.ff) or FFX (.ffx) flow-fact file",
        filters: [
          { name: "Flow facts", extensions: ["ff", "ffx"] },
          { name: "All files", extensions: ["*"] },
        ],
      });
      if (typeof path === "string" && !setup.flowfacts.includes(path)) {
        patch({ flowfacts: [...setup.flowfacts, path] });
      }
    } catch (error) {
      setProblem(String(error));
    }
  };

  const exportProfileToml = async () => {
    setProblem("");
    setNote("");
    try {
      const toml = buildHardwareProfileToml({
        ...setup,
        cpu: setup.cpu || "cortex-m4",
      });
      const target = await save({
        defaultPath: `${setup.profileName || setup.cpu || "board-profile"}.toml`,
        filters: [{ name: "Board profile TOML", extensions: ["toml"] }],
      });
      if (!target) return;
      await writeTextFile(target, toml);
      setNote(target);
    } catch (reason) {
      setProblem(String(reason));
    }
  };

  const triggerPreset = (presetId: QuickPresetId) => {
    const next = applyQuickPreset(setup, presetId);
    onSetupChange(next);
    onRunWithSetup(next);
  };

  return (
    <div className="wb-document">
      {/* Quick 1-Click Target Preset Selector */}
      <section className="wb-panel wb-preset-hero">
        <div className="wb-panel-heading">
          <div>
            <span className="wb-badge-pill">
              <Sparkles size={13} /> {m.elf.autoStageBadge}
            </span>
            <h2 style={{ marginTop: 6 }}>{m.elf.quickSetupTitle}</h2>
          </div>
          {detectedArch && (
            <span className="wb-arch-chip mono">
              <Cpu size={14} /> {m.elf.detectedArchLabel}: <strong>{detectedArch}</strong>
            </span>
          )}
        </div>
        <p className="wb-muted">{m.elf.quickSetupDesc}</p>

        <div className="wb-preset-grid">
          {recommendedPresets.map((presetId) => {
            const card = m.elf.presetCards[presetId];
            const isSelected =
              setup.mode === "managed" &&
              ((presetId === "m4Quick" && setup.cpu === "cortex-m4") ||
                (presetId === "m7Cache" && setup.cpu === "cortex-m7" && setup.enableIcache) ||
                (presetId === "riscvQuick" && setup.cpu.startsWith("riscv")) ||
                (presetId === "aarch64Quick" && setup.cpu.startsWith("aarch64")) ||
                (presetId === "x86Quick" && setup.cpu.startsWith("x86")));
            return (
              <div
                key={presetId}
                className={`wb-preset-card ${isSelected ? "is-selected" : ""}`}
              >
                <div>
                  <h3>{card.title}</h3>
                  <p>{card.desc}</p>
                </div>
                <button
                  type="button"
                  className={`wb-button ${isSelected ? "" : "wb-primary"}`}
                  disabled={busy}
                  onClick={() => triggerPreset(presetId)}
                >
                  <Play size={14} /> {m.elf.recommendedPresetBtn}
                </button>
              </div>
            );
          })}
        </div>

        {onBrowseCfgOnly && (
          <div className="wb-actions" style={{ marginTop: 10 }}>
            <button type="button" className="wb-button wb-quiet" onClick={onBrowseCfgOnly}>
              {m.elf.browseCfgOnlyBtn}
            </button>
          </div>
        )}
      </section>

      {/* Main Unified Hardware & WCET Solver Configuration */}
      <section className="wb-panel">
        <div className="wb-panel-heading">
          <div>
            <h2>
              {m.elf.configModeTitle} <TermHelp term="board_profile" />
            </h2>
            <p className="wb-muted">{m.elf.configModeSubtitle}</p>
          </div>
          <div className="wb-actions">
            {setup.mode === "managed" && (
              <button
                type="button"
                className="wb-button"
                disabled={busy}
                onClick={() => void exportProfileToml()}
              >
                <Download size={14} /> {m.elf.exportTomlBtn}
              </button>
            )}
            <button
              type="button"
              className="wb-button wb-primary"
              disabled={busy}
              onClick={() => onRunWithSetup(setup)}
            >
              <Play size={14} /> {m.elf.applyAndRunBtn}
            </button>
          </div>
        </div>

        {/* Mode Switcher: Visual Managed vs External .toml */}
        <div className="wb-mode-switch" role="radiogroup" aria-label={m.elf.configModeTitle}>
          <button
            type="button"
            className={`wb-mode-card ${setup.mode === "managed" ? "is-active" : ""}`}
            aria-pressed={setup.mode === "managed"}
            disabled={busy}
            onClick={() => patch({ mode: "managed" })}
          >
            <div className="wb-mode-card-head">
              <CheckCircle2 size={16} />
              <strong>{m.elf.modeManagedLabel}</strong>
            </div>
            <small>{m.elf.modeManagedDesc}</small>
          </button>
          <button
            type="button"
            className={`wb-mode-card ${setup.mode === "external" ? "is-active" : ""}`}
            aria-pressed={setup.mode === "external"}
            disabled={busy}
            onClick={() => patch({ mode: "external" })}
          >
            <div className="wb-mode-card-head">
              <Cpu size={16} />
              <strong>{m.elf.modeExternalLabel}</strong>
            </div>
            <small>{m.elf.modeExternalDesc}</small>
          </button>
        </div>

        <fieldset className="wb-fields" disabled={busy}>
          {setup.mode === "managed" ? (
            <>
              <label>
                <span>{m.elf.cpuModelLabel}</span>
                <select
                  value={setup.cpu}
                  onChange={(e) => patch({ cpu: e.target.value })}
                >
                  <option value="">{m.elf.cpuAutoOption}</option>
                  {setup.cpu && !(CPU_MODELS as readonly string[]).includes(setup.cpu) && (
                    <option value={setup.cpu}>{setup.cpu}</option>
                  )}
                  {CPU_MODELS.map((cpu) => (
                    <option key={cpu} value={cpu}>
                      {cpu}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                <span>{m.elf.coreClockMhzLabel}</span>
                <input
                  type="number"
                  min={1}
                  max={10000}
                  step="any"
                  value={setup.coreMhz}
                  onChange={(e) => patch({ coreMhz: Math.max(1, Number(e.target.value) || 100) })}
                />
              </label>
            </>
          ) : (
            <label>
              <span>{m.elf.boardProfileSelectLabel}</span>
              <select
                value={setup.externalProfilePath}
                onChange={(e) => {
                  const path = e.target.value;
                  const prof = profiles.find((p) => p.path === path);
                  patch({
                    externalProfilePath: path,
                    cpu: prof?.cpu ?? setup.cpu,
                  });
                }}
              >
                <option value="">{m.elf.noBoardProfileOption}</option>
                {setup.externalProfilePath &&
                  !profiles.some((p) => p.path === setup.externalProfilePath) && (
                    <option value={setup.externalProfilePath}>
                      {setup.externalProfilePath.split(/[\\/]/).pop()}
                    </option>
                  )}
                {profiles.map((prof) => (
                  <option key={prof.path} value={prof.path}>
                    {prof.name} {prof.cpu ? `(${prof.cpu})` : ""}
                  </option>
                ))}
              </select>
            </label>
          )}

          <label>
            <span>
              {m.elf.wcetSolverLabel} <TermHelp term="ipet" />
            </span>
            <select
              value={setup.requireSafe ? "ipet" : setup.pathAnalysis || "longest-path"}
              onChange={(e) =>
                patch({
                  pathAnalysis: e.target.value as HardwareSetupState["pathAnalysis"],
                })
              }
            >
              <option value="longest-path">{m.elf.wcetSolverLongest}</option>
              <option value="ipet">{m.elf.wcetSolverIpet}</option>
            </select>
          </label>

          <label className="tm-check-field">
            <span>{m.elf.certGateLabel}</span>
            <span className="tm-inline-toggle">
              <input
                type="checkbox"
                checked={setup.requireSafe}
                onChange={(e) =>
                  patch({
                    requireSafe: e.target.checked,
                    pathAnalysis: e.target.checked ? "ipet" : setup.pathAnalysis,
                  })
                }
              />
              <span>{m.elf.certGateDesc}</span>
            </span>
          </label>
        </fieldset>

        <div className="wb-actions">
          {setup.mode === "external" && (
            <button
              type="button"
              className="wb-button"
              disabled={busy}
              onClick={() => void openProfileFile()}
            >
              {m.elf.browseProfileBtn}
            </button>
          )}
          <button
            type="button"
            className="wb-button"
            disabled={busy}
            onClick={() => void addFlowFactFile()}
          >
            <Plus size={14} /> {m.elf.addFlowFactsBtn}
          </button>
          <TermHelp term="flow_facts" />
          {profiles.length === 0 && setup.mode === "external" && (
            <button
              type="button"
              className="wb-button wb-quiet"
              disabled={busy}
              onClick={onReloadProfiles}
            >
              Reload profiles
            </button>
          )}
        </div>

        {setup.flowfacts.length > 0 && (
          <div className="tm-edge-list" style={{ marginTop: 10 }}>
            {setup.flowfacts.map((ff) => (
              <span key={ff} className="tm-edge-pill mono">
                {ff.split(/[\\/]/).pop()}
                <button
                  type="button"
                  aria-label={`Remove ${ff}`}
                  onClick={() =>
                    patch({ flowfacts: setup.flowfacts.filter((item) => item !== ff) })
                  }
                >
                  <Trash2 size={12} />
                </button>
              </span>
            ))}
          </div>
        )}

        {problem && (
          <p className="wb-error-text" role="alert">
            {problem}
          </p>
        )}
        {note && (
          <p className="wb-muted" role="status">
            Saved: {note}
          </p>
        )}
      </section>

      {/* Loop Bounds Section (Always visible & directly synced with CFG Step 2!) */}
      <section className="wb-panel">
        <div className="wb-panel-heading">
          <h2>
            {m.elf.loopBoundsHeading} <TermHelp term="loop_bound" />
          </h2>
        </div>
        <p className="wb-muted">{m.elf.loopBoundsDesc}</p>

        <fieldset className="wb-fields wb-fields-two" disabled={busy}>
          <label>
            <span>{m.elf.defaultLoopBoundLabel}</span>
            <input
              type="number"
              min={1}
              value={setup.defaultLoopBound}
              onChange={(e) =>
                patch({ defaultLoopBound: Math.max(1, Number(e.target.value) || 1) })
              }
            />
          </label>
          <label className="tm-check-field">
            <span>
              {m.elf.nontermLoopLabel} <TermHelp term="root_status" />
            </span>
            <span className="tm-inline-toggle">
              <input
                type="checkbox"
                checked={setup.boundNonterminating}
                onChange={(e) => patch({ boundNonterminating: e.target.checked })}
              />
              <span>{m.elf.nontermLoopToggle}</span>
            </span>
          </label>
        </fieldset>

        <div className="tm-toolbar" style={{ marginTop: 10 }}>
          <input
            className="mono"
            placeholder={m.elf.loopAddrPlaceholder}
            value={newLoopHeader}
            disabled={busy}
            onChange={(e) => setNewLoopHeader(e.target.value)}
          />
          <input
            type="number"
            min={1}
            className="tm-small-num"
            value={newLoopBound}
            disabled={busy}
            onChange={(e) => setNewLoopBound(Math.max(1, Number(e.target.value) || 1))}
          />
          <button
            type="button"
            className="wb-button"
            disabled={busy || !newLoopHeader.trim()}
            onClick={() => {
              const hdr = newLoopHeader.trim();
              const filtered = setup.loopBounds.filter((item) => item.header !== hdr);
              patch({
                enableWcet: true,
                loopBounds: [...filtered, { header: hdr, bound: newLoopBound }],
              });
              setNewLoopHeader("");
            }}
          >
            <Plus size={14} /> {m.elf.addLoopBoundBtn}
          </button>
        </div>

        {setup.loopBounds.length > 0 && (
          <div className="tm-edge-list" style={{ marginTop: 10 }}>
            {setup.loopBounds.map((lb) => (
              <span key={lb.header} className="tm-edge-pill mono">
                {lb.header} -&gt; max {lb.bound}x
                <button
                  type="button"
                  disabled={busy}
                  aria-label={`Remove ${lb.header}`}
                  onClick={() =>
                    patch({
                      loopBounds: setup.loopBounds.filter((x) => x.header !== lb.header),
                    })
                  }
                >
                  <Trash2 size={12} />
                </button>
              </span>
            ))}
          </div>
        )}
      </section>

      {/* Managed Microarchitecture & Memory Wait States */}
      {setup.mode === "managed" && (
        <section className="wb-panel">
          <h2>{m.elf.microArchHeading}</h2>
          <p className="wb-muted">{m.elf.microArchDesc}</p>

          <div className="tm-check-row" style={{ marginBottom: 14 }}>
            <label>
              <input
                type="checkbox"
                disabled={busy}
                checked={setup.enableWcet}
                onChange={(e) => patch({ enableWcet: e.target.checked })}
              />
              <span>{m.elf.enableWcetToggle}</span>
              <TermHelp term="wcet" />
            </label>
            {setup.cpu === "cortex-m4" && (
              <label>
                <input
                  type="checkbox"
                  disabled={busy}
                  checked={setup.enablePipeline}
                  onChange={(e) => patch({ enablePipeline: e.target.checked })}
                />
                <span>{m.elf.enablePipelineToggle}</span>
              </label>
            )}
            <label>
              <input
                type="checkbox"
                disabled={busy}
                checked={setup.enableIcache}
                onChange={(e) => patch({ enableIcache: e.target.checked })}
              />
              <span>{m.elf.enableIcacheToggle}</span>
              <TermHelp term="icache" />
            </label>
            <label>
              <input
                type="checkbox"
                disabled={busy}
                checked={setup.enableDcache}
                onChange={(e) => patch({ enableDcache: e.target.checked })}
              />
              <span>{m.elf.enableDcacheToggle}</span>
              <TermHelp term="dcache" />
            </label>
            <label>
              <input
                type="checkbox"
                disabled={busy}
                checked={setup.enableMulticore}
                onChange={(e) => patch({ enableMulticore: e.target.checked })}
              />
              <span>{m.elf.enableMulticoreToggle}</span>
              <TermHelp term="multicore_interference" />
            </label>
          </div>

          <fieldset className="wb-fields wb-fields-two" disabled={busy}>
            <label>
              <span>
                {m.elf.branchPredictorLabel} <TermHelp term="branch_prediction" />
              </span>
              <select
                value={setup.branchModel}
                onChange={(e) =>
                  patch({ branchModel: e.target.value as HardwareSetupState["branchModel"] })
                }
              >
                <option value="none">{m.elf.branchNone}</option>
                <option value="btfn">{m.elf.branchBtfn}</option>
                <option value="bimodal">{m.elf.branchBimodal}</option>
                <option value="static-not-taken">{m.elf.branchStaticNt}</option>
                <option value="static-taken">{m.elf.branchStaticT}</option>
              </select>
            </label>
            {setup.branchModel !== "none" && (
              <label>
                <span>{m.elf.mispredictPenaltyLabel}</span>
                <input
                  type="number"
                  min={1}
                  value={setup.branchPenalty}
                  onChange={(e) => patch({ branchPenalty: Number(e.target.value) || 3 })}
                />
              </label>
            )}

            {setup.enableIcache && (
              <>
                <label>
                  <span>{m.elf.icacheSizeLabel}</span>
                  <input
                    type="number"
                    step={1024}
                    min={256}
                    value={setup.icacheSize}
                    onChange={(e) => patch({ icacheSize: Number(e.target.value) || 16384 })}
                  />
                </label>
                <label>
                  <span>{m.elf.icachePenaltyLabel}</span>
                  <input
                    type="number"
                    min={1}
                    value={setup.icachePenalty}
                    onChange={(e) => patch({ icachePenalty: Number(e.target.value) || 20 })}
                  />
                </label>
              </>
            )}

            {setup.enableDcache && (
              <>
                <label>
                  <span>{m.elf.dcacheSizeLabel}</span>
                  <input
                    type="number"
                    step={1024}
                    min={256}
                    value={setup.dcacheSize}
                    onChange={(e) => patch({ dcacheSize: Number(e.target.value) || 16384 })}
                  />
                </label>
                <label>
                  <span>{m.elf.dcachePenaltyLabel}</span>
                  <input
                    type="number"
                    min={1}
                    value={setup.dcachePenalty}
                    onChange={(e) => patch({ dcachePenalty: Number(e.target.value) || 20 })}
                  />
                </label>
              </>
            )}
          </fieldset>

          {setup.enableMulticore && (
            <fieldset className="wb-fields" disabled={busy} style={{ marginTop: 10 }}>
              <label>
                <span>{m.elf.mcTotalCoresLabel}</span>
                <input
                  type="number"
                  min={2}
                  value={setup.mcCores}
                  onChange={(e) => patch({ mcCores: Math.max(2, Number(e.target.value) || 2) })}
                />
              </label>
              <label>
                <span>{m.elf.mcCoreIdLabel}</span>
                <input
                  type="number"
                  min={0}
                  value={setup.mcCoreId}
                  onChange={(e) => patch({ mcCoreId: Math.max(0, Number(e.target.value) || 0) })}
                />
              </label>
              <label>
                <span>{m.elf.mcInterferenceLabel}</span>
                <div className="tm-segment-inputs">
                  <input
                    type="number"
                    min={0}
                    value={setup.mcFetchCycles}
                    onChange={(e) => patch({ mcFetchCycles: Number(e.target.value) || 0 })}
                  />
                  <input
                    type="number"
                    min={0}
                    value={setup.mcReadCycles}
                    onChange={(e) => patch({ mcReadCycles: Number(e.target.value) || 0 })}
                  />
                  <input
                    type="number"
                    min={0}
                    value={setup.mcWriteCycles}
                    onChange={(e) => patch({ mcWriteCycles: Number(e.target.value) || 0 })}
                  />
                </div>
              </label>
            </fieldset>
          )}

          <div style={{ marginTop: 18 }}>
            <h3>
              {m.elf.memoryMapHeading} <TermHelp term="wait_states" />
            </h3>
            <p className="wb-muted">{m.elf.memoryMapDesc}</p>
            <div className="wb-table-scroll">
              <table className="wb-table">
                <thead>
                  <tr>
                    <th>{s.elfSub.memColName}</th>
                    <th>{s.elfSub.memColKind}</th>
                    <th>{s.elfSub.memColStart}</th>
                    <th>{s.elfSub.memColSize}</th>
                    <th>{s.elfSub.memColExec}</th>
                    <th>{s.elfSub.memColFetchWait}</th>
                    <th>{s.elfSub.memColReadWait}</th>
                    <th>{s.elfSub.memColWriteWait}</th>
                    <th />
                  </tr>
                </thead>
                <tbody>
                  {setup.regions.map((r, idx) => (
                    <tr key={idx}>
                      <td>
                        <input
                          className="tm-cell-input mono"
                          disabled={busy}
                          value={r.name}
                          onChange={(e) =>
                            patch({
                              regions: setup.regions.map((item, i) =>
                                i === idx ? { ...item, name: e.target.value } : item,
                              ),
                            })
                          }
                        />
                      </td>
                      <td>
                        <select
                          disabled={busy}
                          value={r.kind}
                          onChange={(e) =>
                            patch({
                              regions: setup.regions.map((item, i) =>
                                i === idx
                                  ? { ...item, kind: e.target.value as MemoryRegionRow["kind"] }
                                  : item,
                              ),
                            })
                          }
                        >
                          <option value="flash">flash</option>
                          <option value="ram">ram</option>
                          <option value="peripheral">peripheral</option>
                        </select>
                      </td>
                      <td>
                        <input
                          className="tm-cell-input mono"
                          disabled={busy}
                          value={r.start}
                          onChange={(e) =>
                            patch({
                              regions: setup.regions.map((item, i) =>
                                i === idx ? { ...item, start: e.target.value } : item,
                              ),
                            })
                          }
                        />
                      </td>
                      <td>
                        <input
                          className="tm-cell-input mono"
                          disabled={busy}
                          value={r.size}
                          onChange={(e) =>
                            patch({
                              regions: setup.regions.map((item, i) =>
                                i === idx ? { ...item, size: e.target.value } : item,
                              ),
                            })
                          }
                        />
                      </td>
                      <td>
                        <input
                          type="checkbox"
                          disabled={busy}
                          checked={r.executable}
                          onChange={(e) =>
                            patch({
                              regions: setup.regions.map((item, i) =>
                                i === idx ? { ...item, executable: e.target.checked } : item,
                              ),
                            })
                          }
                        />
                      </td>
                      <td>
                        <input
                          type="number"
                          min={0}
                          disabled={busy}
                          className="tm-small-num"
                          value={r.fetchWait}
                          onChange={(e) =>
                            patch({
                              regions: setup.regions.map((item, i) =>
                                i === idx
                                  ? { ...item, fetchWait: Number(e.target.value) || 0 }
                                  : item,
                              ),
                            })
                          }
                        />
                      </td>
                      <td>
                        <input
                          type="number"
                          min={0}
                          disabled={busy}
                          className="tm-small-num"
                          value={r.readWait}
                          onChange={(e) =>
                            patch({
                              regions: setup.regions.map((item, i) =>
                                i === idx
                                  ? { ...item, readWait: Number(e.target.value) || 0 }
                                  : item,
                              ),
                            })
                          }
                        />
                      </td>
                      <td>
                        <input
                          type="number"
                          min={0}
                          disabled={busy}
                          className="tm-small-num"
                          value={r.writeWait}
                          onChange={(e) =>
                            patch({
                              regions: setup.regions.map((item, i) =>
                                i === idx
                                  ? { ...item, writeWait: Number(e.target.value) || 0 }
                                  : item,
                              ),
                            })
                          }
                        />
                      </td>
                      <td>
                        <button
                          type="button"
                          className="wb-button wb-icon"
                          disabled={busy}
                          onClick={() =>
                            patch({ regions: setup.regions.filter((_, i) => i !== idx) })
                          }
                        >
                          <Trash2 size={13} />
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            <button
              type="button"
              className="wb-button wb-quiet"
              disabled={busy}
              onClick={() =>
                patch({
                  regions: [
                    ...setup.regions,
                    {
                      name: `region_${setup.regions.length + 1}`,
                      kind: "ram",
                      start: "0x40000000",
                      size: "0x00010000",
                      executable: false,
                      fetchWait: 0,
                      readWait: 1,
                      writeWait: 1,
                    },
                  ],
                })
              }
            >
              <Plus size={13} /> {m.elf.addMemoryRegionBtn}
            </button>
          </div>
        </section>
      )}

      {/* Instruction Timing Coverage & Overrides */}
      {setup.mode === "managed" && (
        <details className="wb-panel wb-disclosure">
          <summary>{m.elf.insnOverridesHeading}</summary>
          <InstructionTiming
            binary={binary}
            overrides={setup.instructionOverrides}
            disabled={busy}
            onOverridesChange={(next) => patch({ instructionOverrides: next })}
          />
        </details>
      )}

      {/* Developer Pass Plan */}
      {passesText && (
        <details className="wb-panel wb-disclosure">
          <summary>{m.elf.passPlanHeading}</summary>
          <pre className="wb-assumptions mono">{passesText}</pre>
        </details>
      )}
    </div>
  );
}
