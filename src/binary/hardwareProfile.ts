import { isTauri } from "@tauri-apps/api/core";
import { readTextFile, stageBoardProfile } from "../api";
import type { BinaryOptions, BinaryProfile } from "../types";

export interface LoopBoundRow {
  header: string;
  bound: number;
}

export interface MemoryRegionRow {
  name: string;
  kind: "flash" | "ram" | "peripheral";
  start: string;
  size: string;
  executable: boolean;
  fetchWait: number;
  readWait: number;
  writeWait: number;
}

export interface InstructionCostOverride {
  kind: "class" | "mnemonic";
  selector: string;
  min: number;
  max: number;
}

export type HardwareConfigMode = "managed" | "external";

export interface HardwareSetupState {
  mode: HardwareConfigMode;
  profileName: string;
  cpu: string;
  coreMhz: number;
  externalProfilePath: string;
  pathAnalysis: "" | "longest-path" | "ipet";
  requireSafe: boolean;
  flowfacts: string[];
  enableWcet: boolean;
  defaultLoopBound: number;
  boundNonterminating: boolean;
  loopBounds: LoopBoundRow[];
  enablePipeline: boolean;
  enableIcache: boolean;
  icacheSize: number;
  icachePenalty: number;
  enableDcache: boolean;
  dcacheSize: number;
  dcachePenalty: number;
  branchModel: "none" | "btfn" | "bimodal" | "static-not-taken" | "static-taken";
  branchPenalty: number;
  enableMulticore: boolean;
  mcCores: number;
  mcCoreId: number;
  mcFetchCycles: number;
  mcReadCycles: number;
  mcWriteCycles: number;
  regions: MemoryRegionRow[];
  instructionOverrides: InstructionCostOverride[];
}

export const CPU_MODELS = [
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
] as const;

export const DEFAULT_CORTEX_M_REGIONS: MemoryRegionRow[] = [
  {
    name: "flash",
    kind: "flash",
    start: "0x08000000",
    size: "0x00200000",
    executable: true,
    fetchWait: 2,
    readWait: 2,
    writeWait: 0,
  },
  {
    name: "sram",
    kind: "ram",
    start: "0x20000000",
    size: "0x00080000",
    executable: false,
    fetchWait: 0,
    readWait: 0,
    writeWait: 0,
  },
];

export const DEFAULT_GENERIC_REGIONS: MemoryRegionRow[] = [
  {
    name: "code_ram",
    kind: "ram",
    start: "0x00000000",
    size: "0x80000000",
    executable: true,
    fetchWait: 0,
    readWait: 0,
    writeWait: 0,
  },
];

export function createDefaultHardwareSetup(): HardwareSetupState {
  return {
    mode: "managed",
    profileName: "target-board",
    cpu: "",
    coreMhz: 168,
    externalProfilePath: "",
    pathAnalysis: "longest-path",
    requireSafe: false,
    flowfacts: [],
    enableWcet: true,
    defaultLoopBound: 8,
    boundNonterminating: true,
    loopBounds: [],
    enablePipeline: false,
    enableIcache: false,
    icacheSize: 16384,
    icachePenalty: 20,
    enableDcache: false,
    dcacheSize: 16384,
    dcachePenalty: 20,
    branchModel: "none",
    branchPenalty: 3,
    enableMulticore: false,
    mcCores: 2,
    mcCoreId: 0,
    mcFetchCycles: 2,
    mcReadCycles: 4,
    mcWriteCycles: 4,
    regions: structuredClone(DEFAULT_CORTEX_M_REGIONS),
    instructionOverrides: [],
  };
}

export type QuickPresetId = "m4Quick" | "m7Cache" | "riscvQuick" | "aarch64Quick" | "x86Quick";

export function applyQuickPreset(
  base: HardwareSetupState,
  preset: QuickPresetId,
): HardwareSetupState {
  switch (preset) {
    case "m4Quick":
      return {
        ...base,
        mode: "managed",
        profileName: "cortex-m4-168mhz",
        cpu: "cortex-m4",
        coreMhz: 168,
        enableWcet: true,
        defaultLoopBound: 8,
        boundNonterminating: true,
        enablePipeline: true,
        enableIcache: false,
        enableDcache: false,
        branchModel: "btfn",
        branchPenalty: 3,
        regions: structuredClone(DEFAULT_CORTEX_M_REGIONS),
      };
    case "m7Cache":
      return {
        ...base,
        mode: "managed",
        profileName: "cortex-m7-216mhz-cache",
        cpu: "cortex-m7",
        coreMhz: 216,
        enableWcet: true,
        defaultLoopBound: 8,
        boundNonterminating: true,
        enablePipeline: false,
        enableIcache: true,
        icacheSize: 16384,
        icachePenalty: 20,
        enableDcache: true,
        dcacheSize: 16384,
        dcachePenalty: 20,
        branchModel: "bimodal",
        branchPenalty: 4,
        regions: [
          {
            name: "flash",
            kind: "flash",
            start: "0x08000000",
            size: "0x00200000",
            executable: true,
            fetchWait: 0,
            readWait: 0,
            writeWait: 0,
          },
          {
            name: "sram",
            kind: "ram",
            start: "0x20000000",
            size: "0x00080000",
            executable: false,
            fetchWait: 0,
            readWait: 0,
            writeWait: 0,
          },
        ],
      };
    case "riscvQuick":
      return {
        ...base,
        mode: "managed",
        profileName: "riscv32-100mhz",
        cpu: "riscv32-bounded",
        coreMhz: 100,
        enableWcet: true,
        defaultLoopBound: 8,
        boundNonterminating: true,
        enablePipeline: false,
        enableIcache: false,
        enableDcache: false,
        branchModel: "btfn",
        branchPenalty: 2,
        regions: structuredClone(DEFAULT_GENERIC_REGIONS),
      };
    case "aarch64Quick":
      return {
        ...base,
        mode: "managed",
        profileName: "aarch64-1ghz",
        cpu: "aarch64-bounded",
        coreMhz: 1000,
        enableWcet: true,
        defaultLoopBound: 8,
        boundNonterminating: true,
        enablePipeline: false,
        enableIcache: true,
        icacheSize: 32768,
        icachePenalty: 24,
        enableDcache: true,
        dcacheSize: 32768,
        dcachePenalty: 24,
        branchModel: "bimodal",
        branchPenalty: 6,
        regions: structuredClone(DEFAULT_GENERIC_REGIONS),
      };
    case "x86Quick":
      return {
        ...base,
        mode: "managed",
        profileName: "x86-64-3ghz",
        cpu: "x86-64",
        coreMhz: 3000,
        enableWcet: true,
        defaultLoopBound: 8,
        boundNonterminating: true,
        enablePipeline: false,
        enableIcache: false,
        enableDcache: false,
        branchModel: "none",
        regions: [],
      };
  }
}

export function recommendedPresetsForArch(archRaw: string): QuickPresetId[] {
  const arch = archRaw.toLowerCase();
  if (arch.includes("thumb") || (arch.includes("arm") && !arch.includes("aarch64"))) {
    return ["m4Quick", "m7Cache"];
  }
  if (arch.includes("riscv")) {
    return ["riscvQuick"];
  }
  if (arch.includes("aarch64")) {
    return ["aarch64Quick"];
  }
  if (arch.includes("x86")) {
    return ["x86Quick"];
  }
  return ["m4Quick", "m7Cache", "riscvQuick", "aarch64Quick"];
}

export function normalizeHexAddress(addr: string): string {
  const clean = addr.trim().replace(/_/g, "");
  if (!clean) return "0x0";
  return clean.startsWith("0x") || clean.startsWith("0X") ? clean : `0x${clean}`;
}

export function buildHardwareProfileToml(setup: HardwareSetupState): string {
  const cpu = setup.cpu.trim();
  if (!cpu) return "";
  const safeId = (setup.profileName || "target-board").replace(/[^A-Za-z0-9_-]/g, "-");
  const hz = Math.max(1_000, Math.round((setup.coreMhz || 100) * 1_000_000));

  // Omitting `arch` lets elf2tdg infer the exact arch family from `cpu` without thumb/thumbv7em mismatch.
  const lines: string[] = [
    "schema_version = 2",
    `id = "board:${safeId}"`,
    `name = "${(setup.profileName || "target-board").replace(/"/g, "'")}"`,
    `cpu = "${cpu}"`,
    "",
    "[clocks.core]",
    `hz = ${hz}`,
    "",
  ];

  for (const r of setup.regions) {
    if (!r.name.trim()) continue;
    lines.push(
      "[[memory]]",
      `name = "${r.name.trim().replace(/"/g, "")}"`,
      `kind = "${r.kind}"`,
      `start = ${normalizeHexAddress(r.start)}`,
      `size = ${normalizeHexAddress(r.size)}`,
      `executable = ${r.executable}`,
      `fetch_wait_states = ${Math.max(0, Math.round(r.fetchWait))}`,
      `data_read_wait_states = ${Math.max(0, Math.round(r.readWait))}`,
      `data_write_wait_states = ${Math.max(0, Math.round(r.writeWait))}`,
      "",
    );
  }

  for (const ov of setup.instructionOverrides) {
    const sel = ov.selector.trim().toLowerCase();
    if (!sel) continue;
    const lo = Math.max(0, Math.round(ov.min));
    const hi = Math.max(lo, Math.round(ov.max));
    lines.push(
      "[[instruction_costs]]",
      ov.kind === "mnemonic" ? `mnemonic = "${sel}"` : `class = "${sel}"`,
      `cycles = { min = ${lo}, max = ${hi} }`,
      "",
    );
  }

  if (setup.enablePipeline && cpu === "cortex-m4") {
    lines.push("[pipeline]", "issue_width = 1", "branch_penalty = { min = 1, max = 3 }", "");
  }

  if (setup.enableIcache) {
    lines.push(
      "[instruction_cache]",
      `size = ${Math.max(256, Math.round(setup.icacheSize))}`,
      "line_bytes = 32",
      "ways = 4",
      `miss_penalty = ${Math.max(1, Math.round(setup.icachePenalty))}`,
      "",
    );
  }

  if (setup.enableDcache) {
    lines.push(
      "[data_cache]",
      `size = ${Math.max(256, Math.round(setup.dcacheSize))}`,
      "line_bytes = 32",
      "ways = 4",
      `miss_penalty = ${Math.max(1, Math.round(setup.dcachePenalty))}`,
      "",
    );
  }

  if (setup.branchModel !== "none") {
    lines.push(
      "[branch_prediction]",
      `model = "${setup.branchModel}"`,
      `mispredict_penalty = ${Math.max(1, Math.round(setup.branchPenalty))}`,
      "",
    );
  }

  if (setup.enableMulticore) {
    const total = Math.max(2, Math.round(setup.mcCores));
    const cid = Math.max(0, Math.min(total - 1, Math.round(setup.mcCoreId)));
    lines.push(
      "[multicore]",
      'model = "access-budget"',
      `cores = ${total}`,
      `core_id = ${cid}`,
      `instruction_fetch_interference_cycles = ${Math.max(0, Math.round(setup.mcFetchCycles))}`,
      `data_read_interference_cycles = ${Math.max(0, Math.round(setup.mcReadCycles))}`,
      `data_write_interference_cycles = ${Math.max(0, Math.round(setup.mcWriteCycles))}`,
      "",
    );
  }

  if (setup.enableWcet || setup.loopBounds.length > 0) {
    lines.push(
      "[wcet]",
      "auto_loop_bounds = true",
      `default_loop_bound = ${Math.max(1, Math.round(setup.defaultLoopBound))}`,
      `bound_nonterminating_loops = ${setup.boundNonterminating}`,
      "max_states = 20000",
      "",
    );
    for (const lb of setup.loopBounds) {
      if (!lb.header.trim()) continue;
      lines.push(
        "[[wcet.loop_bounds]]",
        `header = ${normalizeHexAddress(lb.header)}`,
        `bound = ${Math.max(1, Math.round(lb.bound))}`,
        "",
      );
    }
  }

  return lines.join("\n");
}

export function hardwareSetupFromOptions(
  options: BinaryOptions,
  profiles: BinaryProfile[],
): HardwareSetupState {
  const base = createDefaultHardwareSetup();
  if (options.board_profile) {
    const matched = profiles.find((p) => p.path === options.board_profile);
    const freqNum = options.freq ? parseFreqToMhz(options.freq) : null;
    return {
      ...base,
      mode: "external",
      externalProfilePath: options.board_profile,
      cpu: options.cpu || matched?.cpu || "",
      coreMhz: freqNum ?? base.coreMhz,
      pathAnalysis:
        options.path_analysis === "ipet" || options.path_analysis === "longest-path"
          ? options.path_analysis
          : "longest-path",
      requireSafe: Boolean(options.require_safe),
      flowfacts: options.flowfacts ?? [],
    };
  }
  const freqNum = options.freq ? parseFreqToMhz(options.freq) : null;
  return {
    ...base,
    mode: "managed",
    cpu: options.cpu ?? "",
    coreMhz: freqNum ?? base.coreMhz,
    pathAnalysis:
      options.path_analysis === "ipet" || options.path_analysis === "longest-path"
        ? options.path_analysis
        : "longest-path",
    requireSafe: Boolean(options.require_safe),
    flowfacts: options.flowfacts ?? [],
  };
}

export function parseFreqToMhz(freq: string): number | null {
  const clean = freq.trim().toLowerCase();
  if (!clean) return null;
  if (clean.endsWith("ghz")) {
    const n = Number(clean.slice(0, -3));
    return Number.isFinite(n) && n > 0 ? n * 1000 : null;
  }
  if (clean.endsWith("mhz")) {
    const n = Number(clean.slice(0, -3));
    return Number.isFinite(n) && n > 0 ? n : null;
  }
  if (clean.endsWith("khz")) {
    const n = Number(clean.slice(0, -3));
    return Number.isFinite(n) && n > 0 ? n / 1000 : null;
  }
  const raw = Number(clean);
  if (Number.isFinite(raw) && raw > 0) {
    return raw >= 1_000_000 ? raw / 1_000_000 : raw;
  }
  return null;
}

/**
 * Compiles the UI HardwareSetupState into concrete BinaryOptions ready for `analyzeElf`.
 * Automatically writes a managed .toml file via Tauri when visual hardware / loop bounds are active.
 */
export async function resolveBinaryOptionsFromSetup(
  setup: HardwareSetupState,
  profiles: BinaryProfile[],
): Promise<BinaryOptions> {
  const effectiveSolver = setup.requireSafe
    ? "ipet"
    : setup.pathAnalysis || undefined;

  if (setup.mode === "external") {
    const extPath = setup.externalProfilePath.trim();
    const matched = profiles.find((p) => p.path === extPath);
    const resolvedCpu = matched?.cpu || setup.cpu || undefined;

    // If user also staged inline loop bounds on the CFG, merge them into a staged copy of the external profile!
    if (extPath && setup.loopBounds.length > 0 && isTauri()) {
      try {
        const raw = await readTextFile(extPath);
        const hasWcetHeader = /^\s*\[wcet\]/m.test(raw);
        const extraLines: string[] = [""];
        if (!hasWcetHeader) {
          extraLines.push(
            "[wcet]",
            `default_loop_bound = ${Math.max(1, Math.round(setup.defaultLoopBound))}`,
            `bound_nonterminating_loops = ${setup.boundNonterminating}`,
            "",
          );
        }
        for (const lb of setup.loopBounds) {
          if (!lb.header.trim()) continue;
          extraLines.push(
            "[[wcet.loop_bounds]]",
            `header = ${normalizeHexAddress(lb.header)}`,
            `bound = ${Math.max(1, Math.round(lb.bound))}`,
            "",
          );
        }
        const merged = raw + "\n" + extraLines.join("\n");
        const staged = await stageBoardProfile("external-with-loops", merged);
        return {
          cpu: resolvedCpu,
          board_profile: staged,
          freq: setup.coreMhz > 0 ? `${setup.coreMhz}MHz` : undefined,
          path_analysis: effectiveSolver,
          flowfacts: setup.flowfacts,
          require_safe: setup.requireSafe,
        };
      } catch {
        // Fallback to raw external path if reading failed.
      }
    }

    return {
      cpu: resolvedCpu,
      board_profile: extPath || undefined,
      freq: !extPath && setup.coreMhz > 0 ? `${setup.coreMhz}MHz` : undefined,
      path_analysis: effectiveSolver,
      flowfacts: setup.flowfacts,
      require_safe: setup.requireSafe,
    };
  }

  // Managed visual configurator mode:
  const cpu = setup.cpu.trim();
  if (!cpu) {
    // Unconfigured / CFG browse-only run
    return {
      flowfacts: setup.flowfacts,
    };
  }

  const toml = buildHardwareProfileToml(setup);
  if (toml && isTauri()) {
    const stagedPath = await stageBoardProfile(setup.profileName || cpu, toml);
    return {
      cpu,
      board_profile: stagedPath,
      freq: setup.coreMhz > 0 ? `${setup.coreMhz}MHz` : undefined,
      path_analysis: effectiveSolver,
      flowfacts: setup.flowfacts,
      require_safe: setup.requireSafe,
    };
  }

  return {
    cpu,
    freq: setup.coreMhz > 0 ? `${setup.coreMhz}MHz` : undefined,
    path_analysis: effectiveSolver,
    flowfacts: setup.flowfacts,
    require_safe: setup.requireSafe,
  };
}
