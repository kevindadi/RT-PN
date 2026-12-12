import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

import type {
  AllocationReport,
  AnalysisOptions,
  AnalysisPayload,
  BinaryFunctionCfg,
  BinaryOptions,
  BinaryProfile,
  ElfWorkflow,
  EngineHealth,
  EngineInfo,
  FilledSource,
  PendingMeasurement,
  WorkspaceProject,
} from "./types";
import type {
  ElfSystemCandidates,
  ModelDescription,
  ModelDiagnostic,
  SystemModel,
} from "./model/systemModel";

export async function pickSpecification(): Promise<string | null> {
  const selected = await open({
    multiple: false,
    directory: false,
    title: "Open a task model (RTSL, DOT, TDG JSON, or PTPN)",
    filters: [
      { name: "Task & PTPN models", extensions: ["rtsl", "dot", "gv", "json", "rtpn", "ptpn"] },
      { name: "All files", extensions: ["*"] },
    ],
  });
  return typeof selected === "string" ? selected : null;
}

export async function pickElf(): Promise<string | null> {
  const selected = await open({
    multiple: false,
    directory: false,
    title: "Import an ELF artifact",
    filters: [
      { name: "ELF binaries", extensions: ["elf", "out", "axf"] },
      { name: "All files", extensions: ["*"] },
    ],
  });
  return typeof selected === "string" ? selected : null;
}

export function analyzeModel(
  path: string,
  options?: AnalysisOptions,
): Promise<AnalysisPayload> {
  return invoke<AnalysisPayload>("analyze_model", { path, options: options ?? null });
}

/** Terminates the running analyzer process (state-space budget escape hatch). */
export function cancelAnalysis(): Promise<void> {
  return invoke<void>("cancel_analysis");
}

export function engineHealth(): Promise<EngineHealth[]> {
  return invoke<EngineHealth[]>("engine_health");
}

export function writeTextFile(path: string, contents: string): Promise<void> {
  return invoke<void>("write_text_file", { path, contents });
}

/** Pending `measured by llm` tasks reported by `ptpn check`. */
export function pendingTimings(path: string): Promise<PendingMeasurement[]> {
  return invoke<PendingMeasurement[]>("pending_timings", { path });
}

/** Runs `ptpn fill` and returns the patched source written next to the artifacts. */
export function fillTimings(
  path: string,
  values: Record<string, Array<[number, number]>>,
): Promise<FilledSource> {
  return invoke<FilledSource>("fill_timings", { path, values });
}

/** Searches core allocations and returns the exported allocation report. */
export function allocateCores(
  path: string,
  options?: {
    max_candidates?: number;
    candidate_max_states?: number;
    objective?: string;
    require_certified_wcet?: boolean;
  },
): Promise<AllocationReport> {
  return invoke<AllocationReport>("allocate_cores", { path, options: options ?? null });
}

export function readTextFile(path: string): Promise<string> {
  return invoke<string>("read_text_file", { path });
}

/** `ptpn describe`: the analyzer's restatement of the effective semantics. */
export function describeModel(
  path: string,
  policy?: string,
  tie?: string,
): Promise<string> {
  return invoke<string>("describe_model", { path, policy: policy ?? null, tie: tie ?? null });
}

/** Base directory holding the packaged examples (`examples/ptpn`, `examples/elf2tdg`). */
export function exampleBase(): Promise<string> {
  return invoke<string>("example_base");
}

export async function pickProject(): Promise<string | null> {
  const selected = await open({
    multiple: false,
    directory: false,
    title: "Open an RT-PN project",
    filters: [
      { name: "RT-PN project", extensions: ["rtpn"] },
      { name: "All files", extensions: ["*"] },
    ],
  });
  return typeof selected === "string" ? selected : null;
}

/** Runs the ELF -> readable ELF -> CFG (+ preview image) workflow. */
export function analyzeElf(path: string, options?: BinaryOptions): Promise<ElfWorkflow> {
  return invoke<ElfWorkflow>("analyze_elf", { path, options: options ?? null });
}

/** Board timing profiles shipped with the binary example tree. */
export function binaryProfiles(): Promise<BinaryProfile[]> {
  return invoke<BinaryProfile[]>("binary_profiles");
}

/** Save/refresh the persistent workspace project for an analyzed ELF. */
export function workspaceSaveProject(
  name: string,
  elfPath: string,
  options: BinaryOptions,
  payload: ElfWorkflow,
): Promise<WorkspaceProject> {
  return invoke<WorkspaceProject>("workspace_save_project", {
    name,
    elfPath,
    options,
    payload,
  });
}

/** Recent projects, indexed in SQLite for instant startup previews. */
export function workspaceRecent(limit = 12): Promise<WorkspaceProject[]> {
  return invoke<WorkspaceProject[]>("workspace_recent", { limit });
}

/** Restore an analyzed project from its cached text results (no re-analysis). */
export function workspaceOpenProject(id: string): Promise<{
  project: { id: string; elf_path?: string; options?: BinaryOptions };
  payload: ElfWorkflow;
}> {
  return invoke("workspace_open_project", { id });
}

/** Restore one historical run (runs/<id>.json) without re-analysis. */
export function workspaceOpenRun(id: string, runId: string): Promise<{
  project: { id: string; elf_path?: string; options?: BinaryOptions };
  payload: ElfWorkflow;
}> {
  return invoke("workspace_open_run", { id, runId });
}

export function workspaceDeleteProject(id: string): Promise<void> {
  return invoke("workspace_delete_project", { id });
}

/** One function's CFG slice for the interactive CFG explorer. */
export function binaryFunction(
  path: string,
  selector: string,
  options?: BinaryOptions,
  runArtifact?: string,
): Promise<BinaryFunctionCfg> {
  return invoke<BinaryFunctionCfg>("binary_function", {
    path,
    selector,
    options: options ?? null,
    runArtifact: runArtifact ?? null,
  });
}

export function resolveCliPath(): Promise<EngineInfo | null> {
  return invoke<EngineInfo | null>("resolve_cli_path");
}

export function resolveElf2tdgPath(): Promise<EngineInfo | null> {
  return invoke<EngineInfo | null>("resolve_elf2tdg_path");
}

export function modelImport(path: string): Promise<SystemModel> {
  return invoke<SystemModel>("model_import", { path });
}

export function modelImportText(
  source: string,
  format: "rtsl" | "json" | "dot",
  name?: string,
): Promise<SystemModel> {
  return invoke<SystemModel>("model_import_text", {
    source,
    format,
    name: name ?? null,
  });
}

export function modelExport(
  model: SystemModel,
  format: "rtsl" | "json" | "dot",
  path?: string,
): Promise<string> {
  return invoke<string>("model_export", {
    model,
    format,
    path: path ?? null,
  });
}

export function modelValidate(
  model: SystemModel,
  policy?: string,
): Promise<ModelDiagnostic[]> {
  return invoke<ModelDiagnostic[]>("model_validate", {
    model,
    policy: policy ?? null,
  });
}

export function modelDescribe(
  model: SystemModel,
  policy?: string,
  tie?: string,
): Promise<ModelDescription> {
  return invoke<ModelDescription>("model_describe", {
    model,
    policy: policy ?? null,
    tie: tie ?? null,
  });
}

export function analyzeSystemModel(
  model: SystemModel,
  options?: AnalysisOptions,
): Promise<AnalysisPayload> {
  return invoke<AnalysisPayload>("analyze_system_model", {
    model,
    options: options ?? null,
  });
}

export function allocateSystemModel(
  model: SystemModel,
  options?: {
    max_candidates?: number;
    candidate_max_states?: number;
    objective?: string;
    require_certified_wcet?: boolean;
  },
): Promise<AllocationReport> {
  return invoke<AllocationReport>("allocate_system_model", {
    model,
    options: options ?? null,
  });
}

export function binarySystemModel(
  artifactPath: string,
  elfPath?: string,
): Promise<ElfSystemCandidates> {
  return invoke<ElfSystemCandidates>("binary_system_model", {
    artifactPath,
    elfPath: elfPath ?? null,
  });
}

export function binaryListPasses(boardProfile?: string): Promise<string> {
  return invoke<string>("binary_list_passes", {
    boardProfile: boardProfile ?? null,
  });
}

export function stageBoardProfile(name: string, contents: string): Promise<string> {
  return invoke<string>("stage_board_profile", { name, contents });
}
