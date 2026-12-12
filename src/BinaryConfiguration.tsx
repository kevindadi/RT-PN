import { useEffect, useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { Plus, Trash2 } from "lucide-react";

import { binaryListPasses, writeTextFile } from "./api";
import { InstructionTiming } from "./InstructionTiming";
import type { BinaryOptions, BinaryProfile, ElfWorkflow } from "./types";

const CPU_MODELS = [
  "cortex-m0",
  "cortex-m0plus",
  "cortex-m3",
  "cortex-m4",
  "cortex-m7",
  "cortex-m33",
  "riscv32",
  "riscv32-bounded",
  "riscv64",
  "riscv64-bounded",
  "aarch64",
  "aarch64-bounded",
  "x86-64",
];

export interface LoopBoundRow {
  header: string;
  bound: number;
}

interface MemoryRegionRow {
  name: string;
  kind: "flash" | "ram" | "peripheral";
  start: string;
  size: string;
  executable: boolean;
  fetchWait: number;
  readWait: number;
  writeWait: number;
}

function archFamilyForCpu(cpu: string): string {
  if (cpu.startsWith("cortex-m")) return "thumb";
  if (cpu.startsWith("riscv32")) return "riscv32";
  if (cpu.startsWith("riscv64")) return "riscv64";
  if (cpu.startsWith("aarch64")) return "aarch64";
  if (cpu.startsWith("x86")) return "x86-64";
  return "thumb";
}

export function BinaryConfiguration({
  binary,
  options,
  profiles,
  busy,
  loopBounds,
  onLoopBoundsChange,
  onOptionsChange,
  onReloadProfiles,
}: {
  binary: ElfWorkflow | null;
  options: BinaryOptions;
  profiles: BinaryProfile[];
  busy: boolean;
  loopBounds?: LoopBoundRow[];
  onLoopBoundsChange?: (rows: LoopBoundRow[]) => void;
  onOptionsChange: (next: BinaryOptions) => void;
  onReloadProfiles: () => void;
}) {
  const [problem, setProblem] = useState("");
  const [note, setNote] = useState("");
  const [passesText, setPassesText] = useState("");

  // Structured profile composer state
  const [profileName, setProfileName] = useState("custom-board");
  const [coreHz, setCoreHz] = useState(168_000_000);
  const [enablePipeline, setEnablePipeline] = useState(false);
  const [enableIcache, setEnableIcache] = useState(false);
  const [icacheSize, setIcacheSize] = useState(16384);
  const [icachePenalty, setIcachePenalty] = useState(20);
  const [enableDcache, setEnableDcache] = useState(false);
  const [dcacheSize, setDcacheSize] = useState(16384);
  const [dcachePenalty, setDcachePenalty] = useState(20);
  const [branchModel, setBranchModel] = useState<string>("none");
  const [branchPenalty, setBranchPenalty] = useState(3);
  const [enableMulticore, setEnableMulticore] = useState(false);
  const [mcCores, setMcCores] = useState(2);
  const [mcCoreId, setMcCoreId] = useState(0);
  const [mcReadCycles, setMcReadCycles] = useState(4);
  const [mcWriteCycles, setMcWriteCycles] = useState(4);
  const [mcFetchCycles, setMcFetchCycles] = useState(2);
  const [enableWcet, setEnableWcet] = useState(true);
  const [defaultLoopBound, setDefaultLoopBound] = useState(8);
  const [boundNonterminating, setBoundNonterminating] = useState(true);
  const [newLoopHeader, setNewLoopHeader] = useState("");
  const [newLoopBound, setNewLoopBound] = useState(16);
  const [regions, setRegions] = useState<MemoryRegionRow[]>([
    {
      name: "flash",
      kind: "flash",
      start: "0x08000000",
      size: "0x00100000",
      executable: true,
      fetchWait: 2,
      readWait: 2,
      writeWait: 0,
    },
    {
      name: "sram",
      kind: "ram",
      start: "0x20000000",
      size: "0x00040000",
      executable: false,
      fetchWait: 0,
      readWait: 0,
      writeWait: 0,
    },
  ]);

  const activeLoops = loopBounds ?? [];
  const selectedProfile = profiles.find((candidate) => candidate.path === options.board_profile);

  useEffect(() => {
    let alive = true;
    binaryListPasses(options.board_profile)
      .then((text) => {
        if (alive) setPassesText(text);
      })
      .catch(() => {
        if (alive) setPassesText("");
      });
    return () => {
      alive = false;
    };
  }, [options.board_profile]);

  const openProfileFile = async () => {
    setProblem("");
    try {
      const path = await open({
        multiple: false,
        filters: [{ name: "Board profiles", extensions: ["toml", "json"] }],
      });
      if (typeof path === "string") {
        onOptionsChange({ ...options, board_profile: path, cpu: undefined });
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
      if (typeof path === "string") {
        const current = options.flowfacts ?? [];
        if (!current.includes(path)) {
          onOptionsChange({ ...options, flowfacts: [...current, path] });
        }
      }
    } catch (error) {
      setProblem(String(error));
    }
  };

  const buildGeneratedToml = () => {
    const cpu = options.cpu || selectedProfile?.cpu || "cortex-m4";
    const arch = archFamilyForCpu(cpu);
    const lines: string[] = [
      "schema_version = 2",
      `id = "board:${profileName.replace(/[^A-Za-z0-9_-]/g, "-")}"`,
      `name = "${profileName}"`,
      `arch = "${arch}"`,
      `cpu = "${cpu}"`,
      "",
      "[clocks.core]",
      `hz = ${Math.max(1000, Math.round(coreHz))}`,
      "",
    ];

    for (const r of regions) {
      lines.push(
        "[[memory]]",
        `name = "${r.name}"`,
        `kind = "${r.kind}"`,
        `start = ${r.start}`,
        `size = ${r.size}`,
        `executable = ${r.executable}`,
        `fetch_wait_states = ${Math.max(0, r.fetchWait)}`,
        `data_read_wait_states = ${Math.max(0, r.readWait)}`,
        `data_write_wait_states = ${Math.max(0, r.writeWait)}`,
        "",
      );
    }

    if (enablePipeline && cpu === "cortex-m4") {
      lines.push("[pipeline]", "issue_width = 1", "branch_penalty = { min = 1, max = 3 }", "");
    }
    if (enableIcache) {
      lines.push(
        "[instruction_cache]",
        `size = ${icacheSize}`,
        "line_bytes = 32",
        "ways = 4",
        `miss_penalty = ${icachePenalty}`,
        "",
      );
    }
    if (enableDcache) {
      lines.push(
        "[data_cache]",
        `size = ${dcacheSize}`,
        "line_bytes = 32",
        "ways = 4",
        `miss_penalty = ${dcachePenalty}`,
        "",
      );
    }
    if (branchModel !== "none") {
      lines.push(
        "[branch_prediction]",
        `model = "${branchModel}"`,
        `mispredict_penalty = ${branchPenalty}`,
        "",
      );
    }
    if (enableMulticore) {
      lines.push(
        "[multicore]",
        'model = "access-budget"',
        `cores = ${Math.max(2, mcCores)}`,
        `core_id = ${Math.max(0, Math.min(mcCores - 1, mcCoreId))}`,
        `data_read_interference_cycles = ${mcReadCycles}`,
        `data_write_interference_cycles = ${mcWriteCycles}`,
        `instruction_fetch_interference_cycles = ${mcFetchCycles}`,
        "",
      );
    }
    if (enableWcet) {
      lines.push(
        "[wcet]",
        `default_loop_bound = ${Math.max(1, defaultLoopBound)}`,
        `bound_nonterminating_loops = ${boundNonterminating}`,
        "",
      );
      for (const lb of activeLoops) {
        lines.push(
          "[[wcet.loop_bounds]]",
          `header = ${lb.header.startsWith("0x") ? lb.header : `0x${lb.header}`}`,
          `bound = ${Math.max(1, Math.round(lb.bound))}`,
          "",
        );
      }
    }
    return lines.join("\n");
  };

  const saveStructuredProfile = async () => {
    setProblem("");
    setNote("");
    try {
      const target = await save({
        defaultPath: `${profileName || "board-profile"}.toml`,
        filters: [{ name: "Board profile TOML", extensions: ["toml"] }],
      });
      if (!target) return;
      const toml = buildGeneratedToml();
      await writeTextFile(target, toml);
      const cpu = options.cpu || selectedProfile?.cpu || "cortex-m4";
      onOptionsChange({ ...options, cpu, board_profile: target });
      setNote(`Saved and selected ${target}. Click Run timing analysis to apply.`);
    } catch (reason) {
      setProblem(String(reason));
    }
  };

  return (
    <div className="wb-document">
      <section className="wb-panel">
        <h2>Hardware &amp; WCET solver options</h2>
        <p className="wb-muted">
          Select the CPU timing model, board profile, WCET path solver (longest-path or IPET microlp), and external F4/FFX flow facts.
        </p>
        <fieldset className="wb-fields" disabled={busy}>
          <label>
            <span>CPU timing model</span>
            <select
              value={options.cpu ?? ""}
              onChange={(event) =>
                onOptionsChange({ ...options, cpu: event.target.value || undefined })
              }
            >
              <option value="">Auto-detect or use profile</option>
              {options.cpu && !CPU_MODELS.includes(options.cpu) && (
                <option>{options.cpu}</option>
              )}
              {CPU_MODELS.map((cpu) => (
                <option key={cpu}>{cpu}</option>
              ))}
            </select>
          </label>
          <label>
            <span>Board profile (.toml)</span>
            <select
              value={options.board_profile ?? ""}
              onChange={(event) => {
                const path = event.target.value;
                const profile = profiles.find((candidate) => candidate.path === path);
                onOptionsChange({
                  ...options,
                  board_profile: path || undefined,
                  cpu: profile?.cpu ?? options.cpu,
                });
              }}
            >
              <option value="">No board profile</option>
              {options.board_profile && !selectedProfile && (
                <option value={options.board_profile}>
                  {options.board_profile.split(/[\\/]/).pop()}
                </option>
              )}
              {profiles.map((profile) => (
                <option key={profile.path} value={profile.path}>
                  {profile.name}
                </option>
              ))}
            </select>
          </label>
          <label>
            <span>Core frequency override</span>
            <input
              value={options.freq ?? ""}
              placeholder="Use profile or e.g. 168MHz"
              onChange={(event) =>
                onOptionsChange({ ...options, freq: event.target.value || undefined })
              }
            />
          </label>
          <label>
            <span>WCET path backend</span>
            <select
              value={options.path_analysis ?? ""}
              onChange={(e) =>
                onOptionsChange({ ...options, path_analysis: e.target.value || undefined })
              }
            >
              <option value="">Default (longest-path)</option>
              <option value="longest-path">CFG Longest Path</option>
              <option value="ipet">IPET / ILP (microlp)</option>
            </select>
          </label>
          <label className="tm-check-field">
            <span>Certification gate</span>
            <span className="tm-inline-toggle">
              <input
                type="checkbox"
                checked={Boolean(options.require_safe)}
                onChange={(e) =>
                  onOptionsChange({ ...options, require_safe: e.target.checked })
                }
              />
              <span>Require safe upper bound (--require-safe)</span>
            </span>
          </label>
        </fieldset>

        <div className="wb-actions">
          <button className="wb-button" disabled={busy} onClick={() => void openProfileFile()}>
            Open profile file
          </button>
          <button className="wb-button" disabled={busy} onClick={() => void addFlowFactFile()}>
            <Plus size={14} /> Add F4/FFX flow facts
          </button>
          {profiles.length === 0 && (
            <button className="wb-button wb-quiet" disabled={busy} onClick={onReloadProfiles}>
              Reload profiles
            </button>
          )}
        </div>

        {(options.flowfacts?.length ?? 0) > 0 && (
          <div className="tm-edge-list" style={{ marginTop: 10 }}>
            {(options.flowfacts ?? []).map((ff) => (
              <span key={ff} className="tm-edge-pill mono">
                {ff.split(/[\\/]/).pop()}
                <button
                  type="button"
                  aria-label={`Remove ${ff}`}
                  onClick={() =>
                    onOptionsChange({
                      ...options,
                      flowfacts: (options.flowfacts ?? []).filter((item) => item !== ff),
                    })
                  }
                >
                  <Trash2 size={12} />
                </button>
              </span>
            ))}
          </div>
        )}

        {selectedProfile?.cpu && options.cpu && selectedProfile.cpu !== options.cpu && (
          <p className="wb-warning" role="alert">
            This board profile requires {selectedProfile.cpu}.
          </p>
        )}
        {problem && (
          <p className="wb-error-text" role="alert">
            {problem}
          </p>
        )}
        {note && (
          <p className="wb-muted" role="status">
            {note}
          </p>
        )}
      </section>

      <details className="wb-panel wb-disclosure">
        <summary>Structured board profile builder (memory, caches, multicore, loop bounds)</summary>
        <p className="wb-muted">
          Compose a validated schema v2 TOML profile without hand-writing TOML tables, then save and bind it to the next run.
        </p>
        <fieldset className="wb-fields" disabled={busy}>
          <label>
            <span>Profile name</span>
            <input value={profileName} onChange={(e) => setProfileName(e.target.value)} />
          </label>
          <label>
            <span>Core clock (Hz)</span>
            <input
              type="number"
              min={1000}
              value={coreHz}
              onChange={(e) => setCoreHz(Number(e.target.value) || 168_000_000)}
            />
          </label>
          <label>
            <span>Branch predictor</span>
            <select value={branchModel} onChange={(e) => setBranchModel(e.target.value)}>
              <option value="none">Disabled</option>
              <option value="btfn">BTFN (backward-taken)</option>
              <option value="bimodal">2-bit bimodal</option>
              <option value="static-not-taken">Static not-taken</option>
              <option value="static-taken">Static taken</option>
            </select>
          </label>
          {branchModel !== "none" && (
            <label>
              <span>Mispredict penalty (cycles)</span>
              <input
                type="number"
                min={1}
                value={branchPenalty}
                onChange={(e) => setBranchPenalty(Number(e.target.value) || 3)}
              />
            </label>
          )}
        </fieldset>

        <div className="tm-check-row" style={{ marginBottom: 12 }}>
          <label>
            <input
              type="checkbox"
              checked={enablePipeline}
              onChange={(e) => setEnablePipeline(e.target.checked)}
            />
            <span>Cortex-M4 pipeline schedule</span>
          </label>
          <label>
            <input
              type="checkbox"
              checked={enableIcache}
              onChange={(e) => setEnableIcache(e.target.checked)}
            />
            <span>LRU I-Cache ({icacheSize} B, {icachePenalty} cy miss)</span>
          </label>
          <label>
            <input
              type="checkbox"
              checked={enableDcache}
              onChange={(e) => setEnableDcache(e.target.checked)}
            />
            <span>LRU D-Cache ({dcacheSize} B, {dcachePenalty} cy miss)</span>
          </label>
          <label>
            <input
              type="checkbox"
              checked={enableMulticore}
              onChange={(e) => setEnableMulticore(e.target.checked)}
            />
            <span>Multicore access-budget interference</span>
          </label>
          <label>
            <input
              type="checkbox"
              checked={enableWcet}
              onChange={(e) => setEnableWcet(e.target.checked)}
            />
            <span>Enable [wcet] root bounds</span>
          </label>
        </div>

        {(enableIcache || enableDcache) && (
          <fieldset className="wb-fields wb-fields-two" disabled={busy}>
            {enableIcache && (
              <>
                <label>
                  <span>I-Cache size (bytes)</span>
                  <input
                    type="number"
                    step={1024}
                    value={icacheSize}
                    onChange={(e) => setIcacheSize(Number(e.target.value) || 16384)}
                  />
                </label>
                <label>
                  <span>I-Cache miss penalty (cy)</span>
                  <input
                    type="number"
                    min={1}
                    value={icachePenalty}
                    onChange={(e) => setIcachePenalty(Number(e.target.value) || 20)}
                  />
                </label>
              </>
            )}
            {enableDcache && (
              <>
                <label>
                  <span>D-Cache size (bytes)</span>
                  <input
                    type="number"
                    step={1024}
                    value={dcacheSize}
                    onChange={(e) => setDcacheSize(Number(e.target.value) || 16384)}
                  />
                </label>
                <label>
                  <span>D-Cache miss penalty (cy)</span>
                  <input
                    type="number"
                    min={1}
                    value={dcachePenalty}
                    onChange={(e) => setDcachePenalty(Number(e.target.value) || 20)}
                  />
                </label>
              </>
            )}
          </fieldset>
        )}

        {enableMulticore && (
          <fieldset className="wb-fields" disabled={busy}>
            <label>
              <span>Total cores</span>
              <input
                type="number"
                min={2}
                value={mcCores}
                onChange={(e) => setMcCores(Math.max(2, Number(e.target.value) || 2))}
              />
            </label>
            <label>
              <span>Analyzed core_id</span>
              <input
                type="number"
                min={0}
                value={mcCoreId}
                onChange={(e) => setMcCoreId(Math.max(0, Number(e.target.value) || 0))}
              />
            </label>
            <label>
              <span>Fetch / Read / Write interference (cy)</span>
              <div className="tm-segment-inputs">
                <input
                  type="number"
                  min={0}
                  value={mcFetchCycles}
                  onChange={(e) => setMcFetchCycles(Number(e.target.value) || 0)}
                />
                <input
                  type="number"
                  min={0}
                  value={mcReadCycles}
                  onChange={(e) => setMcReadCycles(Number(e.target.value) || 0)}
                />
                <input
                  type="number"
                  min={0}
                  value={mcWriteCycles}
                  onChange={(e) => setMcWriteCycles(Number(e.target.value) || 0)}
                />
              </div>
            </label>
          </fieldset>
        )}

        <h3 style={{ fontSize: 14, marginTop: 12 }}>Memory regions ([[memory]])</h3>
        <div className="wb-table-scroll">
          <table className="wb-table">
            <thead>
              <tr>
                <th>Name</th>
                <th>Kind</th>
                <th>Start</th>
                <th>Size</th>
                <th>Exec</th>
                <th>Fetch wait</th>
                <th>Read wait</th>
                <th>Write wait</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {regions.map((r, idx) => (
                <tr key={idx}>
                  <td>
                    <input
                      className="tm-cell-input mono"
                      value={r.name}
                      onChange={(e) =>
                        setRegions((prev) =>
                          prev.map((item, i) =>
                            i === idx ? { ...item, name: e.target.value } : item,
                          ),
                        )
                      }
                    />
                  </td>
                  <td>
                    <select
                      value={r.kind}
                      onChange={(e) =>
                        setRegions((prev) =>
                          prev.map((item, i) =>
                            i === idx
                              ? { ...item, kind: e.target.value as MemoryRegionRow["kind"] }
                              : item,
                          ),
                        )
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
                      value={r.start}
                      onChange={(e) =>
                        setRegions((prev) =>
                          prev.map((item, i) =>
                            i === idx ? { ...item, start: e.target.value } : item,
                          ),
                        )
                      }
                    />
                  </td>
                  <td>
                    <input
                      className="tm-cell-input mono"
                      value={r.size}
                      onChange={(e) =>
                        setRegions((prev) =>
                          prev.map((item, i) =>
                            i === idx ? { ...item, size: e.target.value } : item,
                          ),
                        )
                      }
                    />
                  </td>
                  <td>
                    <input
                      type="checkbox"
                      checked={r.executable}
                      onChange={(e) =>
                        setRegions((prev) =>
                          prev.map((item, i) =>
                            i === idx ? { ...item, executable: e.target.checked } : item,
                          ),
                        )
                      }
                    />
                  </td>
                  <td>
                    <input
                      type="number"
                      min={0}
                      className="tm-small-num"
                      value={r.fetchWait}
                      onChange={(e) =>
                        setRegions((prev) =>
                          prev.map((item, i) =>
                            i === idx ? { ...item, fetchWait: Number(e.target.value) || 0 } : item,
                          ),
                        )
                      }
                    />
                  </td>
                  <td>
                    <input
                      type="number"
                      min={0}
                      className="tm-small-num"
                      value={r.readWait}
                      onChange={(e) =>
                        setRegions((prev) =>
                          prev.map((item, i) =>
                            i === idx ? { ...item, readWait: Number(e.target.value) || 0 } : item,
                          ),
                        )
                      }
                    />
                  </td>
                  <td>
                    <input
                      type="number"
                      min={0}
                      className="tm-small-num"
                      value={r.writeWait}
                      onChange={(e) =>
                        setRegions((prev) =>
                          prev.map((item, i) =>
                            i === idx ? { ...item, writeWait: Number(e.target.value) || 0 } : item,
                          ),
                        )
                      }
                    />
                  </td>
                  <td>
                    <button
                      type="button"
                      className="wb-button wb-icon"
                      onClick={() => setRegions((prev) => prev.filter((_, i) => i !== idx))}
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
          onClick={() =>
            setRegions((prev) => [
              ...prev,
              {
                name: `region_${prev.length + 1}`,
                kind: "ram",
                start: "0x40000000",
                size: "0x00010000",
                executable: false,
                fetchWait: 0,
                readWait: 1,
                writeWait: 1,
              },
            ])
          }
        >
          <Plus size={13} /> Add memory region
        </button>

        {enableWcet && (
          <div style={{ marginTop: 14 }}>
            <h3 style={{ fontSize: 14 }}>WCET &amp; per-loop bounds ([wcet])</h3>
            <fieldset className="wb-fields wb-fields-two" disabled={busy}>
              <label>
                <span>Default loop bound</span>
                <input
                  type="number"
                  min={1}
                  value={defaultLoopBound}
                  onChange={(e) => setDefaultLoopBound(Math.max(1, Number(e.target.value) || 1))}
                />
              </label>
              <label className="tm-check-field">
                <span>Non-terminating loops</span>
                <span className="tm-inline-toggle">
                  <input
                    type="checkbox"
                    checked={boundNonterminating}
                    onChange={(e) => setBoundNonterminating(e.target.checked)}
                  />
                  <span>Bound infinite task loops (marks result partial)</span>
                </span>
              </label>
            </fieldset>

            {onLoopBoundsChange && (
              <>
                <div className="tm-toolbar">
                  <input
                    placeholder="Loop header block address, e.g. 0x08000100"
                    value={newLoopHeader}
                    onChange={(e) => setNewLoopHeader(e.target.value)}
                  />
                  <input
                    type="number"
                    min={1}
                    className="tm-small-num"
                    value={newLoopBound}
                    onChange={(e) => setNewLoopBound(Math.max(1, Number(e.target.value) || 1))}
                  />
                  <button
                    type="button"
                    className="wb-button"
                    disabled={!newLoopHeader.trim()}
                    onClick={() => {
                      const hdr = newLoopHeader.trim();
                      const filtered = activeLoops.filter((item) => item.header !== hdr);
                      onLoopBoundsChange([...filtered, { header: hdr, bound: newLoopBound }]);
                      setNewLoopHeader("");
                    }}
                  >
                    <Plus size={14} /> Add loop bound
                  </button>
                </div>
                {activeLoops.length > 0 && (
                  <div className="tm-edge-list" style={{ marginTop: 8 }}>
                    {activeLoops.map((lb) => (
                      <span key={lb.header} className="tm-edge-pill mono">
                        {lb.header} -&gt; max {lb.bound}
                        <button
                          type="button"
                          onClick={() =>
                            onLoopBoundsChange(activeLoops.filter((x) => x.header !== lb.header))
                          }
                        >
                          <Trash2 size={12} />
                        </button>
                      </span>
                    ))}
                  </div>
                )}
              </>
            )}
          </div>
        )}

        <div className="wb-actions" style={{ marginTop: 14 }}>
          <button
            type="button"
            className="wb-button wb-primary"
            disabled={busy}
            onClick={() => void saveStructuredProfile()}
          >
            Save &amp; select generated TOML profile
          </button>
        </div>
      </details>

      {binary && (
        <details className="wb-panel wb-disclosure">
          <summary>Instruction timing coverage and overrides</summary>
          <InstructionTiming
            binary={binary}
            boardProfile={options.board_profile ?? ""}
            onProfileSaved={(path) => onOptionsChange({ ...options, board_profile: path })}
          />
        </details>
      )}

      {passesText && (
        <details className="wb-panel wb-disclosure">
          <summary>Active elf2tdg pass plan (--list-passes)</summary>
          <pre className="wb-assumptions mono">{passesText}</pre>
        </details>
      )}
    </div>
  );
}
