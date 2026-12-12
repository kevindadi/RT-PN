import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  ArrowLeft,
  ArrowRight,
  CheckCircle2,
  ChevronDown,
  CircleHelp,
  Copy,
  Eye,
  FileCode2,
  FolderOpen,
  Network,
  Play,
  Plus,
  Redo2,
  RefreshCw,
  Sparkles,
  Square,
  Terminal,
  Undo2,
  X,
} from "lucide-react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { join } from "@tauri-apps/api/path";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { save } from "@tauri-apps/plugin-dialog";

import {
  allocateCores,
  allocateSystemModel,
  analyzeElf,
  analyzeModel,
  analyzeSystemModel,
  binaryFunction,
  binaryProfiles,
  cancelAnalysis,
  describeModel,
  engineHealth,
  exampleBase,
  modelDescribe,
  modelImport,
  modelValidate,
  pickElf,
  pickProject,
  pickSpecification,
  readTextFile,
  workspaceDeleteProject,
  workspaceOpenProject,
  workspaceOpenRun,
  workspaceRecent,
  workspaceSaveProject,
  writeTextFile,
} from "./api";
import {
  applyQuickPreset,
  createDefaultHardwareSetup,
  hardwareSetupFromOptions,
  normalizeHexAddress,
  resolveBinaryOptionsFromSetup,
  type HardwareSetupState,
  type QuickPresetId,
} from "./binary/hardwareProfile";
import type { TaskRunMetric } from "./editors/TaskInspector";
import { ProblemsPanel } from "./editors/ProblemsPanel";
import { useI18n } from "./i18n/context";
import type { Messages } from "./i18n/messages";
import {
  createEmptySystemModel,
  diffSystemModels,
  type ModelDiagnostic,
  type SystemModel,
} from "./model/systemModel";
import { useModelStore } from "./model/modelStore";
import { mergeDiagnostics, validateModelLocal } from "./model/validate";
import type { BudgetState, SolverOptionsState } from "./PtpnSolverConfig";
import {
  collectReplayWitnesses,
  SchedulingResults,
  schedulingMetrics,
  schedulingOutcome,
} from "./SchedulingResults";
import {
  WorkbenchBrand,
  WorkbenchHome,
  WorkbenchLanguageToggle,
  WorkbenchNavigation,
  workspaceSections,
} from "./Workbench";
import type { CompareLane } from "./ReplayCompare";
import { stepsFor } from "./replayModel";
import { SCHEDULING_POLICIES, SemanticsStage, policyById } from "./Semantics";

const BinaryAnalysisView = lazy(() =>
  import("./BinaryAnalysis").then((m) => ({ default: m.BinaryAnalysisView })),
);
const BinaryConfiguration = lazy(() =>
  import("./BinaryConfiguration").then((m) => ({ default: m.BinaryConfiguration })),
);
const BinaryCfg = lazy(() =>
  import("./BinaryCfg").then((m) => ({ default: m.BinaryCfg })),
);
const BinaryElfLayout = lazy(() =>
  import("./BinaryStages").then((m) => ({ default: m.BinaryElfLayout })),
);
const BinaryFunctions = lazy(() =>
  import("./BinaryStages").then((m) => ({ default: m.BinaryFunctions })),
);
const BinaryOverview = lazy(() =>
  import("./BinaryStages").then((m) => ({ default: m.BinaryOverview })),
);
const TaskMappingWizard = lazy(() =>
  import("./binary/TaskMappingWizard").then((m) => ({ default: m.TaskMappingWizard })),
);
const DependencyGraph = lazy(() =>
  import("./editors/DependencyGraph").then((m) => ({ default: m.DependencyGraph })),
);
const ResourceMatrix = lazy(() =>
  import("./editors/ResourceMatrix").then((m) => ({ default: m.ResourceMatrix })),
);
const SourceView = lazy(() =>
  import("./editors/SourceView").then((m) => ({ default: m.SourceView })),
);
const TaskInspector = lazy(() =>
  import("./editors/TaskInspector").then((m) => ({ default: m.TaskInspector })),
);
const TaskTable = lazy(() =>
  import("./editors/TaskTable").then((m) => ({ default: m.TaskTable })),
);
const WorkflowGuide = lazy(() =>
  import("./Guide").then((m) => ({ default: m.WorkflowGuide })),
);
const CodeStage = lazy(() =>
  import("./CodeStage").then((m) => ({ default: m.CodeStage })),
);
const GraphPreview = lazy(() =>
  import("./GraphPreview").then((m) => ({ default: m.GraphPreview })),
);
const InlineGraphStage = lazy(() =>
  import("./GraphPreview").then((m) => ({ default: m.InlineGraphStage })),
);
const SvgPreview = lazy(() =>
  import("./GraphPreview").then((m) => ({ default: m.SvgPreview })),
);
const Mermaid = lazy(() =>
  import("./Mermaid").then((m) => ({ default: m.Mermaid })),
);
const PtpnSolverConfig = lazy(() =>
  import("./PtpnSolverConfig").then((m) => ({ default: m.PtpnSolverConfig })),
);
const VisualTimeline = lazy(() =>
  import("./VisualTimeline").then((m) => ({ default: m.VisualTimeline })),
);
const ScgReplay = lazy(() =>
  import("./Replay").then((m) => ({ default: m.ScgReplay })),
);
const ReplayCompare = lazy(() =>
  import("./ReplayCompare").then((m) => ({ default: m.ReplayCompare })),
);

import type {
  AllocationReport,
  AnalysisOptions,
  AnalysisPayload,
  BinaryFunctionCfg,
  BinaryFunctionRow,
  BinaryOptions,
  BinaryProfile,
  ElfWorkflow,
  EngineHealth,
  Graph,
  ProjectFile,
  RunRecord,
  Stage,
  SweepEntry,
  TraceStep,
  WorkbenchDocs,
  Workflow,
  WorkspaceProject,
} from "./types";

function stageMeta(
  stage: Stage,
  isBinary: boolean,
  m: Messages,
): { label: string; title: string; subtitle: string } {
  if (stage === "configuration") {
    return isBinary ? m.stages.configurationElf : m.stages.configurationPtpn;
  }
  return m.stages[stage];
}

type Tone = "muted" | "accent" | "good" | "warn" | "bad" | "violet";

interface Status {
  text: string;
  tone: Tone;
}

interface Detail {
  title: string;
  body: string;
}

interface PreviewState {
  graph: Graph;
  title: string;
  footer: string;
}

interface ImagePreviewState {
  svg: string;
  title: string;
  footer: string;
}

const DEFAULT_SOLVER_OPTIONS: SolverOptionsState = {
  reduction: "none",
  canonicalization: "equality",
  extrapolation: false,
  horizon: "",
  stopOnMiss: false,
  certifyPeriodic: false,
  checkMaxSuspension: false,
  maxSuspensionThreshold: "",
  maxSuspensionTask: "",
  recoveryCost: "",
  focusedMode: "none",
  focusedTask: "",
};

interface SchedulingConfiguration {
  budget: BudgetState;
  policy: string;
  tie: string;
  solverOptions: SolverOptionsState;
  modelVersion: number;
}

interface RunSnapshot {
  id: number;
  time: string;
  file: string;
  ok: boolean;
  partial: boolean;
  canceled: boolean;
  schedulable?: boolean | null;
  exact?: boolean;
  truncated?: boolean;
  states: number;
  budgets: BudgetState;
  elapsedMs: number;
  wcrt: Record<string, number>;
  modelSnapshot: SystemModel | null;
}

function snapshotFrom(
  payload: AnalysisPayload,
  budgets: BudgetState,
  id: number,
  modelSnapshot: SystemModel | null,
): RunSnapshot {
  const metrics = schedulingMetrics(payload);
  const wcrt: Record<string, number> = {};
  for (const task of metrics.tasks ?? []) {
    if (task?.name && typeof task.wcrt === "number") {
      wcrt[task.name] = task.wcrt;
    }
  }
  return {
    id,
    time: timestamp(),
    file: modelSnapshot?.name || fileName(payload.result.path),
    ok: payload.result.ok,
    partial: payload.result.partial,
    canceled: payload.result.canceled,
    schedulable: metrics.schedulable,
    exact: metrics.exact,
    truncated: metrics.truncated,
    states: payload.result.scg.nodes.length,
    budgets,
    elapsedMs: payload.result.elapsed_ms,
    wcrt,
    modelSnapshot: modelSnapshot ? structuredClone(modelSnapshot) : null,
  };
}

function reportNumber(value: number | undefined): string {
  return value === undefined ? "-" : String(value);
}

function deadlockTraceText(trace: TraceStep[]): string {
  const lines = ["DEADLOCK COUNTEREXAMPLE", ""];
  trace.forEach((step, index) => {
    if (index > 0) {
      lines.push(`   -- ${step.transition || "(transition)"} -->`);
    }
    lines.push(` ${step.state}  t=${step.elapsed || "?"}  M=${step.marking}`);
  });
  return lines.join("\n");
}

function buildMarkdownReport(
  payload: AnalysisPayload,
  budgets: BudgetState,
  policy: string,
  tie: string,
  sweep: SweepEntry[] = [],
  model?: SystemModel | null,
): string {
  const result = payload.result;
  const metrics = result.metrics ?? {};
  const lines = [
    "# RT-PN analysis report",
    "",
    `- Model: \`${model?.name || result.path}\``,
    `- Artifact: \`${result.path}\``,
    `- Workflow: ${result.workflow_label || "SPEC-FIRST"}`,
    `- Time unit: ${model?.timeUnit ?? "ms"}`,
    `- Generated: ${new Date().toISOString()}`,
    `- Status: ${result.ok ? (result.partial ? "PARTIAL (resource budget reached)" : "OK") : "FAILED"}`,
    `- Exit code: ${result.exit_code ?? "-"}`,
    `- Elapsed: ${result.elapsed_ms} ms`,
    `- Budget: max-states ${budgets.maxStates}, timeout ${budgets.timeoutSecs || "off"} s, max-memory ${budgets.maxMemoryMb || "off"} MB`,
    `- Scheduling policy: ${policy} | tie ${tie}`,
    "",
    "## Assumptions",
    "",
    payload.docs.assumptions || "(none)",
    "",
    "## State space",
    "",
    `- state classes: ${result.scg.nodes.length}`,
    `- transitions: ${result.scg.edges.length}`,
    `- places/transitions/arcs: ${result.net.places.length}/${result.net.transitions.length}/${result.net.arcs.length}`,
    "",
    "## Metrics JSON",
    "",
    "```json",
    JSON.stringify(metrics, null, 2),
    "```",
    "",
  ];
  if (sweep.length > 0) {
    lines.push(
      "## Policy sweep",
      "",
      "| policy | verdict | max WCRT | states | deadlocks | elapsed |",
      "| --- | --- | ---: | ---: | ---: | ---: |",
      ...sweep.map(
        (entry) =>
          `| ${entry.label} | ${entry.status} | ${entry.maxWcrt ?? "-"} | ${entry.states} | ${entry.deadlocks} | ${entry.elapsedMs} ms |`,
      ),
      "",
    );
  }
  if (payload.deadlock_trace && payload.deadlock_trace.length > 0) {
    lines.push(
      "## Deadlock counterexample",
      "",
      "```text",
      deadlockTraceText(payload.deadlock_trace),
      "```",
      "",
    );
  }
  lines.push(
    "## DAG",
    "",
    "```text",
    payload.docs.dag,
    "```",
    "",
    "## Report",
    "",
    "```text",
    payload.docs.report,
    "```",
    "",
  );
  if (result.error) {
    lines.push("## Error", "", "```text", result.error, "```", "");
  }
  return lines.join("\n");
}

function RunCompare({
  a,
  b,
  onClose,
}: {
  a: RunSnapshot;
  b: RunSnapshot;
  onClose: () => void;
}) {
  const modelDiffs = diffSystemModels(a.modelSnapshot, b.modelSnapshot);
  const rows: Array<{ label: string; before: string; after: string; regressed: boolean }> = [
    {
      label: "status",
      before: a.ok ? (a.partial ? "PARTIAL" : "OK") : "FAILED",
      after: b.ok ? (b.partial ? "PARTIAL" : "OK") : "FAILED",
      regressed: a.ok && !b.ok,
    },
    {
      label: "schedulable",
      before: reportNumber(a.schedulable === undefined ? undefined : Number(a.schedulable)),
      after: reportNumber(b.schedulable === undefined ? undefined : Number(b.schedulable)),
      regressed: a.schedulable === true && b.schedulable === false,
    },
    {
      label: "state classes",
      before: String(a.states),
      after: String(b.states),
      regressed: b.states > a.states,
    },
    {
      label: "exact",
      before: String(a.exact ?? "-"),
      after: String(b.exact ?? "-"),
      regressed: a.exact === true && b.exact === false,
    },
    {
      label: "truncated",
      before: String(a.truncated ?? "-"),
      after: String(b.truncated ?? "-"),
      regressed: a.truncated === false && b.truncated === true,
    },
    {
      label: "elapsed ms",
      before: String(a.elapsedMs),
      after: String(b.elapsedMs),
      regressed: false,
    },
    {
      label: "budget",
      before: `${a.budgets.maxStates}/${a.budgets.timeoutSecs}s`,
      after: `${b.budgets.maxStates}/${b.budgets.timeoutSecs}s`,
      regressed: false,
    },
  ];
  const tasks = [...new Set([...Object.keys(a.wcrt), ...Object.keys(b.wcrt)])].sort();
  return (
    <div className="preview-backdrop" onMouseDown={onClose}>
      <div className="preview-window" onMouseDown={(event) => event.stopPropagation()}>
        <div className="preview-header">
          <div>
            <div className="preview-eyebrow">RUN COMPARISON &amp; MODEL DIFF</div>
            <div className="preview-title">
              {b.file} | #{a.id} -&gt; #{b.id}
            </div>
          </div>
          <button type="button" className="wb-button" onClick={onClose}>
            Close
          </button>
        </div>
        <div className="preview-canvas" style={{ display: "block", overflow: "auto", padding: 18 }}>
          {modelDiffs.length > 0 && (
            <div style={{ marginBottom: 14, padding: 10, border: "1px solid #243649", borderRadius: 7 }}>
              <div className="sem-eyebrow" style={{ marginBottom: 6 }}>
                MODEL CHANGES BETWEEN RUNS
              </div>
              <ul style={{ margin: 0, paddingLeft: 18, fontSize: 12, color: "#9fd6ff" }}>
                {modelDiffs.map((diff, idx) => (
                  <li key={idx} className="mono">
                    {diff}
                  </li>
                ))}
              </ul>
            </div>
          )}
          <table style={{ width: "100%", borderCollapse: "collapse", fontSize: 12 }}>
            <thead>
              <tr style={{ color: "#7c8ca8", textAlign: "left" }}>
                <th style={{ padding: 6 }}>metric</th>
                <th style={{ padding: 6 }}>run #{a.id}</th>
                <th style={{ padding: 6 }}>run #{b.id}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => (
                <tr key={row.label} style={{ borderTop: "1px solid #1d3350" }}>
                  <td style={{ padding: 6, color: "#b9d3ec" }}>{row.label}</td>
                  <td style={{ padding: 6 }}>{row.before}</td>
                  <td style={{ padding: 6, color: row.regressed ? "#ff8a8a" : "#e6f1ff" }}>
                    {row.after}
                    {row.regressed ? "  ^" : ""}
                  </td>
                </tr>
              ))}
              {tasks.map((task) => {
                const before = a.wcrt[task];
                const after = b.wcrt[task];
                const regressed =
                  before !== undefined && after !== undefined && after > before;
                return (
                  <tr key={`task-${task}`} style={{ borderTop: "1px solid #11243b" }}>
                    <td style={{ padding: 6, color: "#8ca9c8" }}>wcrt | {task}</td>
                    <td style={{ padding: 6 }}>{reportNumber(before)}</td>
                    <td style={{ padding: 6, color: regressed ? "#ff8a8a" : "#e6f1ff" }}>
                      {reportNumber(after)}
                      {regressed ? "  ^" : ""}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
}

function stageDoc(stage: Stage, docs: WorkbenchDocs | undefined): string {
  if (!docs) return "";
  switch (stage) {
    case "dag":
      return docs.dag;
    case "ptpn":
      return docs.ptpn;
    case "state":
      return docs.state;
    case "timeline":
      return docs.timeline;
    case "report":
      return docs.report;
    default:
      return "";
  }
}

function binaryDoc(stage: Stage, elf: ElfWorkflow | null | undefined): string {
  if (!elf) return "";
  switch (stage) {
    case "elf":
      return elf.elf_view;
    case "cfg":
      return elf.cfg_text;
    default:
      return "";
  }
}

function fileName(path: string | null | undefined): string {
  if (!path) return "Unsaved model";
  return path.split(/[\\/]/).pop() ?? path;
}

function engineTag(engine: { source: string; external_override: boolean }): string {
  return engine.external_override
    ? `${engine.source.toUpperCase()}|EXTERNAL`
    : engine.source.toUpperCase();
}

function isBinaryPath(path: string): boolean {
  return /\.(elf|out|axf)$/i.test(path);
}

function isRawPtpnPath(path: string | null | undefined): boolean {
  return Boolean(path && /\.ptpn$/i.test(path));
}

function timestamp(): string {
  return new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
}

export default function App() {
  const { m, s } = useI18n();
  const {
    model,
    dirty: modelDirty,
    version: modelVersion,
    canUndo,
    canRedo,
    dispatch: dispatchModel,
    loadModel,
    clearModel,
  } = useModelStore();

  const [workflow, setWorkflow] = useState<Workflow>("none");
  const [hub, setHub] = useState(true);
  const [analysis, setAnalysis] = useState<AnalysisPayload | null>(null);
  const [binary, setBinary] = useState<ElfWorkflow | null>(null);
  const [currentPath, setCurrentPath] = useState<string | null>(null);
  const [rawPtpnSource, setRawPtpnSource] = useState<string>("");
  const [activeStage, setActiveStage] = useState<Stage>("tasks");
  const [selectedTaskId, setSelectedTaskId] = useState<string | null>(null);
  const [selectedEdgeId, setSelectedEdgeId] = useState<string | null>(null);
  const [engineDiagnostics, setEngineDiagnostics] = useState<ModelDiagnostic[]>([]);
  const [computedPriorities, setComputedPriorities] = useState<Record<string, number>>({});

  const [showOutput, setShowOutput] = useState(false);
  const [homeComparison, setHomeComparison] = useState<Detail | null>(null);
  const [specRunConfig, setSpecRunConfig] = useState<SchedulingConfiguration | null>(null);

  const [hardwareSetup, setHardwareSetup] = useState<HardwareSetupState>(
    createDefaultHardwareSetup,
  );
  const [appliedHardwareJson, setAppliedHardwareJson] = useState<string>("");
  const [binaryRunOptions, setBinaryRunOptions] = useState<BinaryOptions | null>(null);
  const [binaryUsesStoredRun, setBinaryUsesStoredRun] = useState(false);

  const runningRef = useRef(false);
  const cfgRequest = useRef(0);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState<Status>({ text: "NO PROJECT", tone: "muted" });
  const [history, setHistory] = useState<RunRecord[]>([]);
  const [detail, setDetail] = useState<Detail>({
    title: "NO MODEL",
    body: "Choose a workflow to begin.",
  });
  const [preview, setPreview] = useState<PreviewState | null>(null);
  const [imagePreview, setImagePreview] = useState<ImagePreviewState | null>(null);
  const [guideOpen, setGuideOpen] = useState(false);
  const [cli, setCli] = useState<EngineHealth | null>(null);
  const [elf2tdg, setElf2tdg] = useState<EngineHealth | null>(null);
  const [budget, setBudget] = useState<BudgetState>({
    maxStates: 20000,
    timeoutSecs: 120,
    maxMemoryMb: 2048,
  });
  const [liveLog, setLiveLog] = useState<string[]>([]);
  const [liveElapsed, setLiveElapsed] = useState(0);
  const [snapshots, setSnapshots] = useState<RunSnapshot[]>([]);
  const [compareOpen, setCompareOpen] = useState(false);
  const [allocation, setAllocation] = useState<AllocationReport | null>(null);
  const [allocateBusy, setAllocateBusy] = useState(false);
  const [policyOverride, setPolicyOverride] = useState<string>("");
  const [tie, setTie] = useState("fifo");
  const [solverOptions, setSolverOptions] =
    useState<SolverOptionsState>(DEFAULT_SOLVER_OPTIONS);
  const [selectedWitnessId, setSelectedWitnessId] = useState<string | null>(null);
  const [describeText, setDescribeText] = useState("");
  const [describeBusy, setDescribeBusy] = useState(false);
  const [sweep, setSweep] = useState<SweepEntry[]>([]);
  const [sweepBusy, setSweepBusy] = useState(false);
  const [sweepProgress, setSweepProgress] = useState({ done: 0, total: 0 });
  const [profiles, setProfiles] = useState<BinaryProfile[]>([]);
  const [cfgSelector, setCfgSelector] = useState<string | null>(null);
  const [functionCfg, setFunctionCfg] = useState<BinaryFunctionCfg | null>(null);
  const [cfgLoading, setCfgLoading] = useState(false);
  const [cfgError, setCfgError] = useState<string | null>(null);
  const [wcetPath, setWcetPath] = useState<string[] | null>(null);
  const [workspaceProjects, setWorkspaceProjects] = useState<WorkspaceProject[]>([]);

  const [compareMode, setCompareMode] = useState(false);
  const [compareSelected, setCompareSelected] = useState<string[]>([]);
  const [compareLanes, setCompareLanes] = useState<CompareLane[]>([]);
  const [compareBusy, setCompareBusy] = useState(false);
  const [compareProgress, setCompareProgress] = useState({ done: 0, total: 0 });
  const runStartedRef = useRef(0);
  const snapshotIdRef = useRef(1);
  const [error, setError] = useState<string | null>(null);
  const openPathRef = useRef<(path: string) => void>(() => undefined);

  const isBinary = workflow === "binary";
  const isRawPtpn = !isBinary && isRawPtpnPath(currentPath) && !model;
  const effectivePolicy = policyOverride || model?.policy || "fixed_prior_with_resume";

  const localDiagnostics = useMemo(
    () => (model ? validateModelLocal(model, effectivePolicy) : []),
    [model, effectivePolicy],
  );
  const diagnostics = useMemo(
    () => mergeDiagnostics(localDiagnostics, engineDiagnostics),
    [localDiagnostics, engineDiagnostics],
  );
  const blockingErrorCount = useMemo(
    () => diagnostics.filter((d) => d.severity === "error").length,
    [diagnostics],
  );
  const hasCoreAny = Boolean(model?.tasks.some((t) => t.placement.allowed === "any"));

  // Debounced engine-level validation
  useEffect(() => {
    if (isBinary || !model) {
      setEngineDiagnostics([]);
      return;
    }
    const handle = window.setTimeout(() => {
      void modelValidate(model, effectivePolicy)
        .then(setEngineDiagnostics)
        .catch(() => undefined);
    }, 350);
    return () => window.clearTimeout(handle);
  }, [isBinary, model, modelVersion, effectivePolicy]);

  // Computed RM / DM priorities
  useEffect(() => {
    if (isBinary || !model || (effectivePolicy !== "rm" && effectivePolicy !== "dm")) {
      setComputedPriorities({});
      return;
    }
    const handle = window.setTimeout(() => {
      void modelDescribe(model, effectivePolicy, tie)
        .then((res) => {
          setComputedPriorities(res.computedPriorities);
          if (res.description) setDescribeText(res.description);
        })
        .catch(() => undefined);
    }, 300);
    return () => window.clearTimeout(handle);
  }, [isBinary, model, modelVersion, effectivePolicy, tie]);

  useEffect(() => {
    if (!isTauri()) return;
    void workspaceRecent(12)
      .then(setWorkspaceProjects)
      .catch(() => undefined);
  }, [hub, workflow]);

  useEffect(() => {
    if (workflow !== "binary" || !isTauri()) return;
    void binaryProfiles()
      .then((items) => setProfiles(items))
      .catch(() => setProfiles([]));
  }, [workflow]);

  useEffect(() => {
    if (!isTauri()) return;
    engineHealth()
      .then((list) => {
        setCli(list.find((engine) => engine.name === "ptpn") ?? null);
        setElf2tdg(list.find((engine) => engine.name === "elf2tdg") ?? null);
      })
      .catch(() => {
        setCli(null);
        setElf2tdg(null);
      });
  }, []);

  useEffect(() => {
    if (!isTauri()) return;
    const pending = listen<{ line: string; elapsed_ms: number }>("analysis-log", (event) => {
      setLiveLog((previous) => [...previous.slice(-199), event.payload.line]);
      setLiveElapsed(event.payload.elapsed_ms);
    }).catch(() => () => undefined);
    return () => {
      void pending.then((unlisten) => unlisten()).catch(() => undefined);
    };
  }, []);

  useEffect(() => {
    if (!busy) return;
    const timer = window.setInterval(() => {
      if (runStartedRef.current > 0) {
        setLiveElapsed(Date.now() - runStartedRef.current);
      }
    }, 250);
    return () => window.clearInterval(timer);
  }, [busy]);

  useEffect(() => {
    if (!isTauri()) return;
    invoke<string[]>("startup_paths")
      .then((paths) => {
        const path = paths[0];
        if (path) {
          window.setTimeout(() => openPathRef.current(path), 250);
        }
      })
      .catch(() => undefined);
  }, []);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setPreview(null);
        setImagePreview(null);
        setShowOutput(false);
        setGuideOpen(false);
        setHomeComparison(null);
        return;
      }
      const target = event.target as HTMLElement | null;
      const inEditable = Boolean(
        target &&
          (target.tagName === "INPUT" ||
            target.tagName === "TEXTAREA" ||
            target.isContentEditable),
      );
      if (!inEditable && !isBinary && (event.ctrlKey || event.metaKey)) {
        if (event.key.toLowerCase() === "z" && !event.shiftKey && canUndo) {
          event.preventDefault();
          dispatchModel({ type: "undo" });
        } else if (
          (event.key.toLowerCase() === "y" ||
            (event.key.toLowerCase() === "z" && event.shiftKey)) &&
          canRedo
        ) {
          event.preventDefault();
          dispatchModel({ type: "redo" });
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [canUndo, canRedo, dispatchModel, isBinary]);

  useEffect(() => {
    if (!isTauri()) return;
    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === "drop") {
          const path = event.payload.paths?.[0];
          if (path) openPathRef.current(path);
        }
      })
      .then((stop) => {
        unlisten = stop;
      })
      .catch(() => undefined);
    return () => unlisten?.();
  }, []);

  const setWindowTitle = (name: string) => {
    if (!isTauri()) return;
    try {
      getCurrentWindow()
        .setTitle(`RT-PN  |  ${name}`)
        .catch(() => undefined);
    } catch {
      // Ignore outside native Tauri webview.
    }
  };

  const appendHistory = useCallback((verdict: string, detailText: string) => {
    setHistory((previous) =>
      [{ time: timestamp(), verdict, detail: detailText }, ...previous].slice(0, 8),
    );
  }, []);

  const runVerification = useCallback(
    async (targetModel?: SystemModel | null, override?: Partial<SchedulingConfiguration>) => {
      if (runningRef.current) return;
      const activeModel = targetModel ?? model;
      if (!activeModel && !currentPath) return;

      runningRef.current = true;
      const runPolicy = override?.policy ?? effectivePolicy;
      const runTie = override?.tie ?? tie;
      const runBudget = override?.budget ?? budget;

      cfgRequest.current += 1;
      setPreview(null);
      setImagePreview(null);
      setHub(false);
      setWorkflow("spec");
      setActiveStage("results");
      setBusy(true);
      setError(null);
      setStatus({ text: "Verifying model", tone: "warn" });
      setDetail({
        title: "Verification in progress",
        body: activeModel?.name ?? currentPath ?? "",
      });
      setLiveLog([]);
      setLiveElapsed(0);
      runStartedRef.current = Date.now();

      const horizonNum = Number(solverOptions.horizon);
      const suspThreshNum = Number(solverOptions.maxSuspensionThreshold);
      const recoveryNum = Number(solverOptions.recoveryCost);
      const extraOptions: Partial<AnalysisOptions> = {
        reduction: solverOptions.reduction || "none",
        canonicalization: solverOptions.canonicalization || "equality",
        extrapolation: solverOptions.extrapolation,
        horizon:
          solverOptions.horizon.trim() !== "" && Number.isFinite(horizonNum) && horizonNum > 0
            ? Math.round(horizonNum)
            : undefined,
        stop_on_miss: solverOptions.stopOnMiss,
        certify_periodic: solverOptions.certifyPeriodic,
        check_max_suspension: solverOptions.checkMaxSuspension,
        max_suspension_threshold:
          solverOptions.checkMaxSuspension &&
          solverOptions.maxSuspensionThreshold.trim() !== "" &&
          Number.isFinite(suspThreshNum) &&
          suspThreshNum >= 0
            ? suspThreshNum
            : undefined,
        max_suspension_task:
          solverOptions.checkMaxSuspension && solverOptions.maxSuspensionTask.trim()
            ? solverOptions.maxSuspensionTask.trim()
            : undefined,
        recovery_cost:
          solverOptions.recoveryCost.trim() !== "" &&
          Number.isFinite(recoveryNum) &&
          recoveryNum >= 0
            ? Math.round(recoveryNum)
            : undefined,
        priority_wcrt_task:
          solverOptions.focusedMode === "priority-wcrt" && solverOptions.focusedTask.trim()
            ? solverOptions.focusedTask.trim()
            : undefined,
        response_dominance_task:
          solverOptions.focusedMode === "response-dominance" &&
          solverOptions.focusedTask.trim()
            ? solverOptions.focusedTask.trim()
            : undefined,
      };

      try {
        const payload = activeModel
          ? await analyzeSystemModel(activeModel, {
              max_states: runBudget.maxStates,
              timeout_secs: runBudget.timeoutSecs,
              max_memory_mb: runBudget.maxMemoryMb,
              policy: runPolicy,
              tie: runTie,
              ...extraOptions,
            })
          : await analyzeModel(currentPath!, {
              max_states: runBudget.maxStates,
              timeout_secs: runBudget.timeoutSecs,
              max_memory_mb: runBudget.maxMemoryMb,
              policy: runPolicy,
              tie: runTie,
              ...extraOptions,
            });

        setAnalysis(payload);
        setSelectedWitnessId(null);
        const recordedConfig: SchedulingConfiguration = {
          budget: runBudget,
          policy: runPolicy,
          tie: runTie,
          solverOptions,
          modelVersion,
        };
        setSpecRunConfig(recordedConfig);
        setSnapshots((previous) =>
          [
            ...previous,
            snapshotFrom(payload, runBudget, snapshotIdRef.current++, activeModel ?? null),
          ].slice(-10),
        );

        const { result } = payload;
        const { partial, deadlocks, certified } = schedulingOutcome(payload);
        let verdict: Status;
        if (result.canceled) verdict = { text: "Canceled", tone: "warn" };
        else if (!result.ok) verdict = { text: "Verification failed", tone: "bad" };
        else if (payload.deadlock_trace?.length || (certified && deadlocks > 0)) {
          verdict = { text: "Deadlock found", tone: "bad" };
        } else if (partial) verdict = { text: "Exploration incomplete", tone: "warn" };
        else verdict = { text: "Verification complete", tone: "good" };

        setStatus(verdict);
        setDetail({
          title: verdict.text,
          body: result.ok
            ? `${result.scg.nodes.length} state classes, ${result.scg.edges.length} transitions`
            : result.error,
        });
        appendHistory(
          verdict.text,
          `${payload.docs.task_count} tasks, ${result.scg.nodes.length} state classes`,
        );
      } catch (reason) {
        setStatus({ text: "Verification failed", tone: "bad" });
        setError(String(reason));
        setDetail({ title: "Verification failed", body: String(reason) });
      } finally {
        runningRef.current = false;
        runStartedRef.current = 0;
        setBusy(false);
      }
    },
    [
      appendHistory,
      budget,
      currentPath,
      effectivePolicy,
      model,
      modelVersion,
      solverOptions,
      tie,
    ],
  );

  const loadSpecFromPath = useCallback(
    async (path: string, autoVerify = false) => {
      setError(null);
      setHub(false);
      setWorkflow("spec");
      setCurrentPath(path);
      setAnalysis(null);
      setSpecRunConfig(null);
      setHistory([]);
      setSnapshots([]);
      setAllocation(null);
      setDescribeText("");
      setSweep([]);
      setCompareMode(false);
      setCompareLanes([]);
      setPolicyOverride("");
      setWindowTitle(fileName(path));

      if (isRawPtpnPath(path)) {
        clearModel();
        const text = await readTextFile(path);
        setRawPtpnSource(text);
        setActiveStage("source");
        setStatus({ text: "PTPN net loaded", tone: "accent" });
        if (autoVerify) await runVerification(null);
        return;
      }

      const imported = await modelImport(path);
      loadModel(imported, false);
      setSelectedTaskId(imported.tasks[0]?.id ?? null);
      setSelectedEdgeId(null);
      setActiveStage("tasks");
      setStatus({ text: `Loaded ${imported.tasks.length} tasks`, tone: "accent" });
      setDetail({ title: "Task model loaded", body: path });
      if (autoVerify) {
        await runVerification(imported, { policy: imported.policy });
      }
    },
    [clearModel, loadModel, runVerification],
  );

  const startNewModel = useCallback(() => {
    const fresh = createEmptySystemModel("realtime_app");
    loadModel(fresh, true);
    setWorkflow("spec");
    setHub(false);
    setCurrentPath(null);
    setAnalysis(null);
    setSpecRunConfig(null);
    setAllocation(null);
    setPolicyOverride("");
    setSelectedTaskId(fresh.tasks[0]?.id ?? null);
    setSelectedEdgeId(null);
    setActiveStage("tasks");
    setStatus({ text: "Draft model ready", tone: "accent" });
    setWindowTitle(fresh.name);
  }, [loadModel]);

  const exportReport = useCallback(
    async (format: "md" | "json") => {
      if (!analysis || !specRunConfig) return;
      const { budget: b, policy: p, tie: t } = specRunConfig;
      const contents =
        format === "md"
          ? buildMarkdownReport(analysis, b, p, t, sweep, model)
          : JSON.stringify(
              {
                model,
                budgets: b,
                policy: p,
                tie: t,
                sweep,
                result: analysis.result,
                docs: analysis.docs,
              },
              null,
              2,
            );
      const stem = (model?.name || fileName(analysis.result.path)).replace(/\.[^.]+$/, "");
      try {
        const target = await save({
          defaultPath: `${stem}-report.${format}`,
          filters: [{ name: format.toUpperCase(), extensions: [format] }],
        });
        if (!target) return;
        await writeTextFile(target, contents);
        setDetail({ title: "REPORT EXPORTED", body: target });
      } catch (reason) {
        setError(String(reason));
      }
    },
    [analysis, model, specRunConfig, sweep],
  );

  const refreshDescription = useCallback(async () => {
    setDescribeBusy(true);
    try {
      if (model) {
        const res = await modelDescribe(model, effectivePolicy, tie);
        setDescribeText(res.description);
        setComputedPriorities(res.computedPriorities);
      } else if (currentPath) {
        setDescribeText(await describeModel(currentPath, effectivePolicy, tie));
      }
    } catch (reason) {
      setError(String(reason));
    } finally {
      setDescribeBusy(false);
    }
  }, [currentPath, effectivePolicy, model, tie]);

  const toggleComparePolicy = (id: string) => {
    setCompareSelected((previous) =>
      previous.includes(id) ? previous.filter((entry) => entry !== id) : [...previous, id],
    );
  };

  const openPolicyCompare = () => {
    setCompareSelected(
      Array.from(new Set([effectivePolicy, "fixed_prior_with_resume", "pcp", "pip"])),
    );
    setCompareMode(true);
  };

  const runPolicyComparison = useCallback(async () => {
    if ((!model && !currentPath) || isBinary || compareBusy) return;
    const policies = compareSelected.length > 0 ? compareSelected : [effectivePolicy];
    const maxStates = Math.min(budget.maxStates, 5_000);
    const timeoutSecs = Math.min(budget.timeoutSecs || 20, 20);
    setCompareBusy(true);
    setCompareLanes([]);
    setError(null);
    const lanes: CompareLane[] = [];
    for (const [position, id] of policies.entries()) {
      setCompareProgress({ done: position, total: policies.length });
      const info = policyById(id);
      let lane: CompareLane = {
        policy: id,
        label: info.label,
        status: "ERROR",
        mode: "",
        error: "",
        steps: [],
      };
      try {
        const payload = model
          ? await analyzeSystemModel(model, {
              max_states: maxStates,
              timeout_secs: timeoutSecs,
              max_memory_mb: budget.maxMemoryMb,
              policy: id,
              tie,
            })
          : await analyzeModel(currentPath!, {
              max_states: maxStates,
              timeout_secs: timeoutSecs,
              max_memory_mb: budget.maxMemoryMb,
              policy: id,
              tie,
            });
        const steps = stepsFor(payload.result.scg, payload.deadlock_trace);
        const deadlock = Boolean(payload.deadlock_trace?.length);
        const laneStatus = !payload.result.ok
          ? "ERROR"
          : deadlock
            ? "DEADLOCK"
            : payload.result.partial || payload.result.timed_out
              ? "PARTIAL"
              : "PATH";
        lane = {
          ...lane,
          status: laneStatus,
          mode: deadlock ? "deadlock counterexample" : "shortest path",
          steps,
          error: payload.result.ok ? "" : payload.result.error,
        };
      } catch (reason) {
        lane = { ...lane, error: String(reason) };
      }
      lanes.push(lane);
      setCompareLanes([...lanes]);
    }
    setCompareProgress({ done: policies.length, total: policies.length });
    setCompareBusy(false);
  }, [
    budget.maxMemoryMb,
    budget.maxStates,
    budget.timeoutSecs,
    compareBusy,
    compareSelected,
    currentPath,
    effectivePolicy,
    isBinary,
    model,
    tie,
  ]);

  const sweepMaxStates = Math.min(budget.maxStates, 8_000);
  const sweepTimeoutSecs = Math.min(budget.timeoutSecs || 30, 30);

  const runSweep = useCallback(async () => {
    if ((!model && !currentPath) || isBinary || sweepBusy) return;
    setSweepBusy(true);
    setSweep([]);
    setError(null);
    const entries: SweepEntry[] = [];
    for (const [index, candidate] of SCHEDULING_POLICIES.entries()) {
      setSweepProgress({ done: index, total: SCHEDULING_POLICIES.length });
      let entry: SweepEntry = {
        policy: candidate.id,
        label: candidate.label,
        status: "ERROR",
        ok: false,
        schedulable: null,
        states: 0,
        maxWcrt: null,
        deadlocks: 0,
        elapsedMs: 0,
        partial: false,
        error: "",
      };
      try {
        const payload = model
          ? await analyzeSystemModel(model, {
              max_states: sweepMaxStates,
              timeout_secs: sweepTimeoutSecs,
              max_memory_mb: budget.maxMemoryMb,
              policy: candidate.id,
              tie,
            })
          : await analyzeModel(currentPath!, {
              max_states: sweepMaxStates,
              timeout_secs: sweepTimeoutSecs,
              max_memory_mb: budget.maxMemoryMb,
              policy: candidate.id,
              tie,
            });
        const result = payload.result;
        const metrics = schedulingMetrics(payload);
        const deadlocks = metrics.deadlock_states?.length ?? 0;
        const wcrts = (metrics.tasks ?? [])
          .map((task) => task.wcrt)
          .filter((value): value is number => typeof value === "number" && Number.isFinite(value));
        const rowStatus = !result.ok
          ? "ERROR"
          : result.partial || result.timed_out
            ? "PARTIAL"
            : deadlocks > 0
              ? "DEADLOCK"
              : metrics.schedulable === false
                ? "UNSCHEDULABLE"
                : "OK";
        entry = {
          ...entry,
          status: rowStatus,
          ok: result.ok,
          schedulable: metrics.schedulable ?? null,
          states: result.scg?.nodes?.length ?? 0,
          maxWcrt: wcrts.length > 0 ? Math.max(...wcrts) : null,
          deadlocks,
          elapsedMs: result.elapsed_ms,
          partial: result.partial,
          error: result.ok ? "" : result.error,
        };
      } catch (reason) {
        entry = { ...entry, status: "ERROR", error: String(reason) };
      }
      entries.push(entry);
      setSweep([...entries]);
    }
    setSweepProgress({ done: SCHEDULING_POLICIES.length, total: SCHEDULING_POLICIES.length });
    setSweepBusy(false);
  }, [
    budget.maxMemoryMb,
    currentPath,
    isBinary,
    model,
    sweepBusy,
    sweepMaxStates,
    sweepTimeoutSecs,
    tie,
  ]);

  const executeBinaryRun = useCallback(
    async (
      path: string,
      newProject: boolean,
      resolvedOptions: BinaryOptions,
      setupSnapshot: HardwareSetupState,
      targetStage: Stage,
    ) => {
      if (runningRef.current) return;
      runningRef.current = true;
      cfgRequest.current += 1;
      setCfgLoading(false);
      setPreview(null);
      setImagePreview(null);
      setHub(false);
      setWorkflow("binary");
      setCurrentPath(path);
      setActiveStage(targetStage);
      setBusy(true);
      setError(null);
      setLiveLog([]);
      setLiveElapsed(0);
      runStartedRef.current = Date.now();
      setStatus({ text: newProject ? "Inspecting firmware" : "Analyzing timing", tone: "accent" });
      setDetail({ title: "Firmware analysis in progress", body: path });
      setWindowTitle(fileName(path));
      if (newProject) {
        setBinary(null);
        setBinaryRunOptions(null);
        setShowOutput(false);
      }
      try {
        const payload = await analyzeElf(path, resolvedOptions);
        cfgRequest.current += 1;
        setFunctionCfg(null);
        setCfgSelector(null);
        setCfgLoading(false);
        setCfgError(null);
        setWcetPath(null);
        setBinary(payload);
        setBinaryRunOptions(resolvedOptions);
        setAppliedHardwareJson(JSON.stringify(setupSnapshot));
        setBinaryUsesStoredRun(false);
        setStatus({ text: "Firmware ready", tone: "good" });
        setDetail({
          title: "Firmware ready",
          body: `${payload.functions} functions, ${payload.blocks} basic blocks\n${payload.artifacts_dir}`,
        });
        appendHistory("Firmware ready", `${payload.functions} functions, ${payload.calls} calls`);
        void workspaceSaveProject(fileName(path), path, resolvedOptions, payload)
          .then(() => workspaceRecent(12))
          .then(setWorkspaceProjects)
          .catch((err) => setError(`Could not save run history: ${String(err)}`));
      } catch (reason) {
        setStatus({ text: "Firmware analysis failed", tone: "bad" });
        setError(String(reason));
        setDetail({ title: "Firmware analysis failed", body: String(reason) });
      } finally {
        runningRef.current = false;
        runStartedRef.current = 0;
        setBusy(false);
      }
    },
    [appendHistory],
  );

  const runBinaryWithSetup = useCallback(
    async (path: string, nextSetup?: HardwareSetupState, targetStage: Stage = "analysis") => {
      const activeSetup = nextSetup ?? hardwareSetup;
      if (nextSetup) setHardwareSetup(nextSetup);
      try {
        const resolved = await resolveBinaryOptionsFromSetup(activeSetup, profiles);
        const hasTiming = Boolean(resolved.cpu || resolved.board_profile);
        await executeBinaryRun(
          path,
          false,
          resolved,
          activeSetup,
          hasTiming ? targetStage : "overview",
        );
      } catch (reason) {
        setError(String(reason));
      }
    },
    [executeBinaryRun, hardwareSetup, profiles],
  );

  const loadFunctionCfg = useCallback(
    async (selector: string, highlight: string[] | null = null) => {
      const elfTarget = binary?.elf_path ?? currentPath;
      if (!elfTarget || !selector || !binaryRunOptions) return;
      const request = ++cfgRequest.current;
      setWcetPath(highlight);
      setFunctionCfg(null);
      setCfgSelector(selector);
      setCfgLoading(true);
      setCfgError(null);
      try {
        const useArtifact = binaryUsesStoredRun || highlight !== null;
        const artifact = useArtifact
          ? binary?.artifacts.find((path) => path.endsWith(".cfg.json"))
          : undefined;
        if (useArtifact && !artifact) {
          throw new Error(
            "This run has no saved CFG artifact. Run timing analysis to rebuild the evidence.",
          );
        }
        const cfg = await binaryFunction(elfTarget, selector, binaryRunOptions, artifact);
        if (cfgRequest.current !== request) return;
        setFunctionCfg(cfg);
        setDetail({
          title: "Function control flow",
          body: `${cfg.name || selector}\n${cfg.address || "-"} | ${cfg.blocks.length} blocks`,
        });
      } catch (reason) {
        if (cfgRequest.current === request) setCfgError(String(reason));
      } finally {
        if (cfgRequest.current === request) setCfgLoading(false);
      }
    },
    [binary, binaryRunOptions, binaryUsesStoredRun, currentPath],
  );

  const functionSelector = (row: BinaryFunctionRow): string =>
    row.address || row.name || row.demangled_name || row.id || "";

  useEffect(() => {
    if (!isBinary || activeStage !== "cfg" || !binary || busy || cfgSelector || cfgLoading) return;
    const rootName = binary.roots
      .map((root) => (typeof root.name === "string" ? root.name : ""))
      .find(Boolean);
    const row = binary.function_rows[0];
    const selector = rootName || (row ? functionSelector(row) : "");
    if (selector) void loadFunctionCfg(selector);
  }, [activeStage, binary, busy, cfgLoading, cfgSelector, isBinary, loadFunctionCfg]);

  const cancelRun = useCallback(async () => {
    setStatus({ text: "CANCELING", tone: "warn" });
    try {
      await cancelAnalysis();
    } catch (err) {
      setError(String(err));
    }
  }, []);

  const runAllocation = useCallback(async () => {
    if ((!model && !currentPath) || isBinary) return;
    setAllocateBusy(true);
    setError(null);
    try {
      const opts = {
        max_candidates: 32,
        candidate_max_states: Math.min(budget.maxStates, 20000),
      };
      const report = model
        ? await allocateSystemModel(model, opts)
        : await allocateCores(currentPath!, opts);
      setAllocation(report);
      setDetail({ title: "CORE ALLOCATION", body: `report\n${report.path}` });
    } catch (reason) {
      setError(String(reason));
    } finally {
      setAllocateBusy(false);
    }
  }, [budget.maxStates, currentPath, isBinary, model]);

  const saveProject = useCallback(async () => {
    const project: ProjectFile = {
      version: 2,
      workflow: workflow === "binary" ? "binary" : "spec",
      modelPath: currentPath ?? model?.origin.path ?? "",
      model: model ?? undefined,
      stage: activeStage,
      budgets: budget,
      policy: policyOverride || model?.policy,
      tie,
      solverOptions: {
        reduction: solverOptions.reduction,
        canonicalization: solverOptions.canonicalization,
        extrapolation: solverOptions.extrapolation,
        horizon: solverOptions.horizon ? Number(solverOptions.horizon) || undefined : undefined,
        stop_on_miss: solverOptions.stopOnMiss,
        certify_periodic: solverOptions.certifyPeriodic,
        check_max_suspension: solverOptions.checkMaxSuspension,
        max_suspension_threshold: solverOptions.maxSuspensionThreshold
          ? Number(solverOptions.maxSuspensionThreshold)
          : undefined,
        max_suspension_task: solverOptions.maxSuspensionTask || undefined,
        recovery_cost: solverOptions.recoveryCost
          ? Number(solverOptions.recoveryCost)
          : undefined,
        priority_wcrt_task:
          solverOptions.focusedMode === "priority-wcrt" ? solverOptions.focusedTask : undefined,
        response_dominance_task:
          solverOptions.focusedMode === "response-dominance"
            ? solverOptions.focusedTask
            : undefined,
      },
      binaryOptions: binaryRunOptions ?? {},
      savedAt: new Date().toISOString(),
    };
    try {
      const target = await save({
        defaultPath: `${model?.name || "rt-pn-project"}.rtpn`,
        filters: [{ name: "RT-PN project", extensions: ["rtpn"] }],
      });
      if (!target) return;
      await writeTextFile(target, JSON.stringify(project, null, 2));
      dispatchModel({ type: "mark_saved", path: target });
      setStatus({ text: "Project saved", tone: "good" });
      setDetail({ title: "PROJECT SAVED", body: target });
    } catch (reason) {
      setError(String(reason));
    }
  }, [
    activeStage,
    binaryRunOptions,
    budget,
    currentPath,
    dispatchModel,
    model,
    policyOverride,
    solverOptions,
    tie,
    workflow,
  ]);

  const openProject = useCallback(async () => {
    try {
      const path = await pickProject();
      if (!path) return;
      const project = JSON.parse(await readTextFile(path)) as ProjectFile;
      if (project.budgets) setBudget(project.budgets);
      if (project.tie) setTie(project.tie);
      if (project.solverOptions) {
        const so = project.solverOptions;
        setSolverOptions({
          reduction: so.reduction ?? "none",
          canonicalization: so.canonicalization ?? "equality",
          extrapolation: Boolean(so.extrapolation),
          horizon: so.horizon !== undefined ? String(so.horizon) : "",
          stopOnMiss: Boolean(so.stop_on_miss),
          certifyPeriodic: Boolean(so.certify_periodic),
          checkMaxSuspension: Boolean(so.check_max_suspension),
          maxSuspensionThreshold:
            so.max_suspension_threshold !== undefined ? String(so.max_suspension_threshold) : "",
          maxSuspensionTask: so.max_suspension_task ?? "",
          recoveryCost: so.recovery_cost !== undefined ? String(so.recovery_cost) : "",
          focusedMode: so.priority_wcrt_task
            ? "priority-wcrt"
            : so.response_dominance_task
              ? "response-dominance"
              : "none",
          focusedTask: so.priority_wcrt_task ?? so.response_dominance_task ?? "",
        });
      }

      if (project.model) {
        loadModel(project.model, false);
        setSelectedTaskId(project.model.tasks[0]?.id ?? null);
        setPolicyOverride(
          project.policy && project.policy !== project.model.policy ? project.policy : "",
        );
      }

      if (project.workflow === "binary" && project.modelPath) {
        const opts = project.binaryOptions ?? {};
        const restoredSetup = hardwareSetupFromOptions(opts, profiles);
        setHardwareSetup(restoredSetup);
        await executeBinaryRun(
          project.modelPath,
          true,
          opts,
          restoredSetup,
          opts.cpu || opts.board_profile ? "analysis" : "configuration",
        );
      } else if (project.model) {
        setHub(false);
        setWorkflow("spec");
        setCurrentPath(project.modelPath || path);
        setActiveStage(project.stage || "tasks");
        setStatus({ text: "Project restored", tone: "good" });
        setWindowTitle(project.model.name);
      } else if (project.modelPath) {
        await loadSpecFromPath(project.modelPath, true);
      }
    } catch (reason) {
      setError(String(reason));
    }
  }, [executeBinaryRun, loadModel, loadSpecFromPath, profiles]);

  const openSpecDialog = useCallback(async () => {
    try {
      const path = await pickSpecification();
      if (!path || runningRef.current) return;
      if (path.toLowerCase().endsWith(".rtpn")) {
        const project = JSON.parse(await readTextFile(path)) as ProjectFile;
        if (project.model) {
          loadModel(project.model, false);
          setWorkflow("spec");
          setHub(false);
          setCurrentPath(path);
          setSelectedTaskId(project.model.tasks[0]?.id ?? null);
          setActiveStage("tasks");
          setStatus({ text: "Project loaded", tone: "accent" });
          return;
        }
      }
      await loadSpecFromPath(path, false);
    } catch (err) {
      setError(String(err));
    }
  }, [loadModel, loadSpecFromPath]);

  const openFreshElf = useCallback(
    async (path: string) => {
      const freshSetup = createDefaultHardwareSetup();
      setHardwareSetup(freshSetup);
      await executeBinaryRun(path, true, {}, freshSetup, "configuration");
    },
    [executeBinaryRun],
  );

  const openBinaryDialog = useCallback(async () => {
    try {
      const path = await pickElf();
      if (path) await openFreshElf(path);
    } catch (err) {
      setError(String(err));
    }
  }, [openFreshElf]);

  const openWorkspaceRun = useCallback(
    async (id: string, runId: string) => {
      try {
        const restored = await workspaceOpenRun(id, runId);
        setWorkflow("binary");
        setHub(false);
        setBinary(restored.payload);
        setCurrentPath(restored.project.elf_path ?? null);
        const options = restored.project.options ?? {};
        const restoredSetup = hardwareSetupFromOptions(options, profiles);
        setHardwareSetup(restoredSetup);
        setAppliedHardwareJson(JSON.stringify(restoredSetup));
        setBinaryRunOptions(options);
        setBinaryUsesStoredRun(true);
        cfgRequest.current += 1;
        setCfgLoading(false);
        setActiveStage(options.cpu || options.board_profile ? "analysis" : "configuration");
        setFunctionCfg(null);
        setCfgSelector(null);
        setCfgError(null);
        setWcetPath(null);
        setStatus({ text: "Historical run restored", tone: "violet" });
        setWindowTitle(fileName(restored.project.elf_path ?? "project"));
      } catch (reason) {
        setError(String(reason));
      }
    },
    [profiles],
  );

  const compareProjectRuns = useCallback(async (project: WorkspaceProject) => {
    const runs = project.last_runs ?? [];
    if (runs.length < 2 || !runs[0].run_id || !runs[1].run_id) return;
    try {
      const [a, b] = await Promise.all([
        workspaceOpenRun(project.id, runs[0].run_id),
        workspaceOpenRun(project.id, runs[1].run_id),
      ]);
      const roots = (payload: ElfWorkflow) =>
        new Map(
          (Array.isArray(payload.analysis?.wcet?.roots)
            ? (payload.analysis.wcet!.roots as Array<Record<string, unknown>>)
            : []
          ).map((root) => [
            String(root.name ?? root.function ?? "root"),
            typeof root.cycles === "number" ? root.cycles : null,
          ]),
        );
      const rootA = roots(a.payload);
      const rootB = roots(b.payload);
      const names = Array.from(new Set([...rootA.keys(), ...rootB.keys()])).sort();
      const lines = [
        `A  ${new Date(runs[0].at * 1000).toLocaleString()} | ${runs[0].profile || "no profile"}`,
        `B  ${new Date(runs[1].at * 1000).toLocaleString()} | ${runs[1].profile || "no profile"}`,
        "",
        `functions  ${a.payload.functions} -> ${b.payload.functions}`,
        `instructions  ${a.payload.coverage?.total_instructions ?? "?"} -> ${b.payload.coverage?.total_instructions ?? "?"}`,
        "",
        "WCET roots (A -> B, Delta B-A):",
      ];
      for (const name of names) {
        const cyclesA = rootA.get(name) ?? null;
        const cyclesB = rootB.get(name) ?? null;
        const delta = cyclesA !== null && cyclesB !== null ? cyclesB - cyclesA : null;
        lines.push(
          `  ${name}: ${cyclesA ?? "-"} -> ${cyclesB ?? "-"}` +
            (delta === null ? "" : ` (${delta > 0 ? "+" : ""}${delta.toFixed(1)} cy)`),
        );
      }
      setHomeComparison({ title: m.home.compareLastTwo, body: lines.join("\n") });
    } catch (reason) {
      setError(String(reason));
    }
  }, [m.home.compareLastTwo]);

  const openWorkspaceProject = useCallback(
    async (id: string) => {
      try {
        const restored = await workspaceOpenProject(id);
        setWorkflow("binary");
        setHub(false);
        setBinary(restored.payload);
        setCurrentPath(restored.project.elf_path ?? null);
        const options = restored.project.options ?? {};
        const restoredSetup = hardwareSetupFromOptions(options, profiles);
        setHardwareSetup(restoredSetup);
        setAppliedHardwareJson(JSON.stringify(restoredSetup));
        setBinaryRunOptions(options);
        setBinaryUsesStoredRun(true);
        cfgRequest.current += 1;
        setCfgLoading(false);
        setActiveStage(options.cpu || options.board_profile ? "analysis" : "configuration");
        setFunctionCfg(null);
        setCfgSelector(null);
        setCfgError(null);
        setWcetPath(null);
        setStatus({ text: "Project restored", tone: "violet" });
        setWindowTitle(fileName(restored.project.elf_path ?? "project"));
      } catch (reason) {
        setError(String(reason));
      }
    },
    [profiles],
  );

  const openPath = useCallback(
    (path: string) => {
      if (busy) return;
      if (isBinaryPath(path)) {
        if (path !== binary?.elf_path) {
          void openFreshElf(path);
        } else {
          void runBinaryWithSetup(path);
        }
      } else {
        void loadSpecFromPath(path, false);
      }
    },
    [binary?.elf_path, busy, loadSpecFromPath, openFreshElf, runBinaryWithSetup],
  );
  openPathRef.current = openPath;

  const openModelExample = useCallback(async () => {
    try {
      const base = await exampleBase();
      const sample = await join(base, "ptpn", "introduction", "demo-filled.rtsl");
      await loadSpecFromPath(sample, true);
      setActiveStage("results");
    } catch (reason) {
      setError(String(reason));
    }
  }, [loadSpecFromPath]);

  const openElfExample = useCallback(async () => {
    try {
      const base = await exampleBase();
      const profile = await join(base, "elf2tdg", "profiles", "cortex-m7-wcet.toml");
      const options: BinaryOptions = {
        cpu: "cortex-m7",
        board_profile: profile,
      };
      const elfPath = await join(
        base,
        "elf2tdg",
        "rust-concurrency",
        "artifacts",
        "rust-concurrency-analysis.elf",
      );
      const exSetup: HardwareSetupState = {
        ...createDefaultHardwareSetup(),
        mode: "external",
        cpu: "cortex-m7",
        externalProfilePath: profile,
      };
      setHardwareSetup(exSetup);
      await executeBinaryRun(elfPath, true, options, exSetup, "analysis");
    } catch (reason) {
      setError(String(reason));
    }
  }, [executeBinaryRun]);

  const section = workspaceSections(isBinary).find(({ stages }) =>
    (stages as readonly Stage[]).includes(activeStage),
  );
  const relatedStages = section?.stages ?? [];
  const doc = isBinary
    ? binaryDoc(activeStage, binary)
    : activeStage === "source" && isRawPtpn
      ? rawPtpnSource
      : stageDoc(activeStage, analysis?.docs);

  const taskMetricsList = schedulingMetrics(analysis).tasks ?? [];
  const runMetricsMap = useMemo(() => {
    const map: Record<string, TaskRunMetric> = {};
    for (const item of taskMetricsList) {
      if (item.name) map[item.name] = item;
    }
    return map;
  }, [taskMetricsList]);

  const resultPolicy = policyById(specRunConfig?.policy ?? effectivePolicy);
  const modelChangedSinceRun = Boolean(
    !isBinary && specRunConfig !== null && specRunConfig.modelVersion !== modelVersion,
  );
  const hardwareDirty = Boolean(
    isBinary &&
      appliedHardwareJson !== "" &&
      JSON.stringify(hardwareSetup) !== appliedHardwareJson,
  );
  const optionsDirty = isBinary
    ? hardwareDirty
    : specRunConfig !== null &&
      (specRunConfig.budget.maxStates !== budget.maxStates ||
        specRunConfig.budget.timeoutSecs !== budget.timeoutSecs ||
        specRunConfig.budget.maxMemoryMb !== budget.maxMemoryMb ||
        specRunConfig.policy !== effectivePolicy ||
        specRunConfig.tie !== tie ||
        JSON.stringify(specRunConfig.solverOptions) !== JSON.stringify(solverOptions) ||
        modelChangedSinceRun);

  const operationBusy = busy || sweepBusy || compareBusy || allocateBusy;

  const copyStage = async () => {
    try {
      const text = activeStage === "semantics" ? describeText || doc : doc;
      await navigator.clipboard.writeText(text);
      setStatus({ text: m.common.copied, tone: "accent" });
    } catch {
      setError("Clipboard unavailable");
    }
  };

  const openProgramGraphModal = () => {
    if (!binary) return;
    if (binary.cfg_svg) {
      setImagePreview({
        svg: binary.cfg_svg,
        title: m.elf.cfgProgramGraphBtn,
        footer: "Graphviz DOT SVG",
      });
      return;
    }
    if (binary.cfg_graph) {
      setPreview({
        graph: binary.cfg_graph,
        title: m.elf.cfgProgramGraphBtn,
        footer: "Interactive call graph",
      });
    }
  };

  const displayName = isBinary
    ? fileName(binary?.elf_path ?? currentPath)
    : model?.name || fileName(currentPath);
  const stage = stageMeta(activeStage, isBinary, m);
  const lastRun = isBinary
    ? binaryRunOptions === null
      ? ""
      : [
          binaryRunOptions.cpu || "Auto CPU",
          binaryRunOptions.freq,
          binaryRunOptions.path_analysis,
          binaryRunOptions.board_profile ? fileName(binaryRunOptions.board_profile) : "",
        ]
          .filter(Boolean)
          .join(" / ")
    : specRunConfig === null
      ? ""
      : [
          resultPolicy.label,
          `tie=${specRunConfig.tie}`,
          `${specRunConfig.budget.maxStates.toLocaleString("en-US")} states`,
        ].join(" / ");

  const canRun = isBinary
    ? Boolean(currentPath) && !operationBusy
    : Boolean(model || currentPath) &&
      !operationBusy &&
      blockingErrorCount === 0 &&
      !hasCoreAny;

  const selectedTask = useMemo(
    () => model?.tasks.find((t) => t.id === selectedTaskId) ?? null,
    [model, selectedTaskId],
  );
  const selectedEdge = useMemo(
    () => model?.edges.find((e) => e.id === selectedEdgeId) ?? null,
    [model, selectedEdgeId],
  );
  const showTaskInspector =
    !isBinary &&
    Boolean(model) &&
    (activeStage === "tasks" || activeStage === "dependencies");

  const activeElfCpuLabel = useMemo(() => {
    const modelObj = binary?.analysis?.model;
    if (modelObj && typeof modelObj.id === "string" && modelObj.id) {
      return modelObj.id;
    }
    return "";
  }, [binary]);

  const elfWcetRootsCount = useMemo(() => {
    const wcetObj = binary?.analysis?.wcet;
    if (wcetObj && Array.isArray(wcetObj.roots)) {
      return wcetObj.roots.length;
    }
    return 0;
  }, [binary]);

  const handleDiagnosticClick = (diag: ModelDiagnostic) => {
    if (diag.field === "edges") {
      setActiveStage("dependencies");
      return;
    }
    if (diag.taskId) {
      setSelectedTaskId(diag.taskId);
      setSelectedEdgeId(null);
      setActiveStage("tasks");
    }
  };

  const triggerQuickPreset = useCallback(
    (presetId: QuickPresetId) => {
      if (!currentPath) return;
      const next = applyQuickPreset(hardwareSetup, presetId);
      void runBinaryWithSetup(currentPath, next, "analysis");
    },
    [currentPath, hardwareSetup, runBinaryWithSetup],
  );

  const handlePolicyChange = (nextPol: string) => {
    if (model && nextPol === model.policy) {
      setPolicyOverride("");
    } else {
      setPolicyOverride(nextPol);
    }
  };

  if (workflow === "none" || hub) {
    return (
      <div className="workbench-home">
        <header className="home-bar">
          <WorkbenchBrand />
          <div className="wb-actions">
            {workflow !== "none" && (
              <button
                type="button"
                className="wb-button wb-quiet"
                onClick={() => setHub(false)}
              >
                {m.common.resumeWorkspace} <ArrowRight size={15} />
              </button>
            )}
            <button
              type="button"
              className="wb-button wb-quiet"
              onClick={() => void openProject()}
            >
              <FolderOpen size={15} /> {m.common.openProject}
            </button>
            <WorkbenchLanguageToggle />
            <button
              type="button"
              className="wb-button wb-icon"
              onClick={() => setGuideOpen(true)}
              aria-label={m.common.workflowGuide}
              title={m.common.workflowGuide}
            >
              <CircleHelp size={19} />
            </button>
          </div>
        </header>
        <WorkbenchHome
          onNewModel={startNewModel}
          onOpenModel={() => void openSpecDialog()}
          onOpenFirmware={() => void openBinaryDialog()}
          onModelExample={() => void openModelExample()}
          onFirmwareExample={() => void openElfExample()}
        >
          {workspaceProjects.length > 0 && (
            <section className="wb-recents">
              <h2>{m.home.recentFirmware}</h2>
              <div className="wb-recent-list">
                {workspaceProjects.map((project) => (
                  <div className="wb-recent" key={project.id}>
                    <button
                      type="button"
                      className="wb-recent-open"
                      onClick={() => void openWorkspaceProject(project.id)}
                      title={project.elf_path}
                    >
                      <FileCode2 size={17} />
                      <span>
                        <strong>{project.name}</strong>
                        <small>
                          {project.arch || "ELF"} / {project.run_count ?? 0}{" "}
                          {m.home.runsCount}
                        </small>
                      </span>
                    </button>
                    <details className="wb-menu">
                      <summary
                        className="wb-button wb-quiet"
                        aria-label={`${m.home.history}: ${project.name}`}
                      >
                        {m.home.history} <ChevronDown size={14} />
                      </summary>
                      <div className="wb-menu-content">
                        {project.last_runs?.map(
                          (run, index) =>
                            run.run_id && (
                              <button
                                key={run.run_id}
                                type="button"
                                onClick={() =>
                                  void openWorkspaceRun(project.id, run.run_id!)
                                }
                              >
                                {index === 0 ? m.home.latestRun : m.home.pastRun} /{" "}
                                {new Date(run.at * 1000).toLocaleString()}
                              </button>
                            ),
                        )}
                        <button
                          type="button"
                          disabled={(project.last_runs?.length ?? 0) < 2}
                          onClick={() => void compareProjectRuns(project)}
                        >
                          {m.home.compareLastTwo}
                        </button>
                        <button
                          type="button"
                          onClick={async () => {
                            if (
                              !window.confirm(
                                `${m.home.confirmRemoveHistory} (${project.name})`,
                              )
                            )
                              return;
                            try {
                              await workspaceDeleteProject(project.id);
                              setWorkspaceProjects((previous) =>
                                previous.filter((item) => item.id !== project.id),
                              );
                            } catch (reason) {
                              setError(String(reason));
                            }
                          }}
                        >
                          {m.home.removeFromHistory}
                        </button>
                      </div>
                    </details>
                  </div>
                ))}
              </div>
            </section>
          )}
          <footer className="home-footer">
            <span title={cli?.path}>
              <i className={cli ? "wb-engine-ready" : ""} /> PTPN{" "}
              {cli ? engineTag(cli) : m.home.engineUnavailable}
            </span>
            <span title={elf2tdg?.path}>
              <i className={elf2tdg ? "wb-engine-ready" : ""} /> elf2tdg{" "}
              {elf2tdg ? engineTag(elf2tdg) : m.home.engineUnavailable}
            </span>
          </footer>
        </WorkbenchHome>
        {homeComparison && (
          <div className="guide-overlay" onClick={() => setHomeComparison(null)}>
            <section
              className="guide-dialog wb-comparison"
              role="dialog"
              aria-modal="true"
              aria-label={homeComparison.title}
              onClick={(event) => event.stopPropagation()}
            >
              <div className="wb-panel-heading">
                <h2>{homeComparison.title}</h2>
                <button
                  type="button"
                  className="wb-button wb-icon"
                  aria-label={m.common.close}
                  onClick={() => setHomeComparison(null)}
                >
                  <X size={18} />
                </button>
              </div>
              <pre>{homeComparison.body}</pre>
            </section>
          </div>
        )}
        {guideOpen && (
          <Suspense
            fallback={<div className="wb-stage-loading">{m.common.loadingView}</div>}
          >
            <WorkflowGuide onClose={() => setGuideOpen(false)} />
          </Suspense>
        )}
        {error && (
          <button
            type="button"
            className="toast"
            role="alert"
            onClick={() => setError(null)}
          >
            {error}
          </button>
        )}
      </div>
    );
  }

  return (
    <div
      className={`workbench-shell ${
        isBinary ? "workbench-firmware" : "workbench-model"
      } ${showTaskInspector ? "workbench-with-inspector" : ""}`}
    >
      <header className="workbench-bar">
        <button
          type="button"
          className="wb-button wb-quiet wb-home-button"
          onClick={() => setHub(true)}
          disabled={operationBusy}
          title={m.common.backToHome}
          aria-label={m.common.backToHome}
        >
          <ArrowLeft size={15} /> <WorkbenchBrand />
        </button>
        <div className="wb-current-file" title={currentPath ?? undefined}>
          <FileCode2 size={15} />
          <span>{displayName}</span>
          {!isBinary && modelDirty && (
            <em className="tm-unsaved-dot" title={m.common.unsavedChanges}>
              *
            </em>
          )}
        </div>

        <div className="wb-actions wb-toolbar">
          {!isBinary && model && (
            <>
              <button
                type="button"
                className="wb-button wb-icon"
                title="Undo (Ctrl+Z)"
                aria-label="Undo"
                disabled={!canUndo || operationBusy}
                onClick={() => dispatchModel({ type: "undo" })}
              >
                <Undo2 size={15} />
              </button>
              <button
                type="button"
                className="wb-button wb-icon"
                title="Redo (Ctrl+Y)"
                aria-label="Redo"
                disabled={!canRedo || operationBusy}
                onClick={() => dispatchModel({ type: "redo" })}
              >
                <Redo2 size={15} />
              </button>

              <select
                className="tm-bar-select"
                aria-label={m.toolbar.policyPrefix}
                disabled={operationBusy}
                value={effectivePolicy}
                onChange={(e) => handlePolicyChange(e.target.value)}
              >
                {SCHEDULING_POLICIES.map((item) => (
                  <option key={item.id} value={item.id}>
                    {item.id === model.policy
                      ? `${m.toolbar.policyPrefix}: ${item.label}`
                      : `${m.toolbar.overridePrefix}: ${item.label}`}
                  </option>
                ))}
              </select>

              <button
                type="button"
                className="wb-button wb-quiet"
                disabled={operationBusy}
                onClick={() => {
                  void modelValidate(model, effectivePolicy)
                    .then((res) => {
                      setEngineDiagnostics(res);
                      const errs = mergeDiagnostics(localDiagnostics, res).filter(
                        (d) => d.severity === "error",
                      ).length;
                      setStatus(
                        errs > 0
                          ? { text: `${errs} error(s)`, tone: "bad" }
                          : { text: "Model valid", tone: "good" },
                      );
                    })
                    .catch((err) => setError(String(err)));
                }}
              >
                <CheckCircle2 size={14} /> {m.toolbar.checkModel}
              </button>
            </>
          )}

          <details className="wb-menu">
            <summary className="wb-button wb-quiet">
              {m.common.fileMenu} <ChevronDown size={13} />
            </summary>
            <div
              className="wb-menu-content"
              onClick={(event) => {
                if (event.target instanceof Element && event.target.closest("button")) {
                  event.currentTarget.closest("details")?.removeAttribute("open");
                }
              }}
            >
              <button type="button" disabled={operationBusy} onClick={startNewModel}>
                <Plus size={13} /> {m.toolbar.newTaskModel}
              </button>
              <button
                type="button"
                disabled={operationBusy}
                onClick={() => void (isBinary ? openBinaryDialog() : openSpecDialog())}
              >
                {isBinary ? m.toolbar.openElfFile : m.toolbar.openModelFile}
              </button>
              <button
                type="button"
                disabled={operationBusy}
                onClick={() => void (isBinary ? openElfExample() : openModelExample())}
              >
                {m.common.openExample}
              </button>
              <button
                type="button"
                disabled={operationBusy}
                onClick={() => void openProject()}
              >
                {m.common.openProject}
              </button>
              <button
                type="button"
                disabled={(!currentPath && !model) || operationBusy}
                onClick={() => void saveProject()}
              >
                {m.common.saveProject}
              </button>
            </div>
          </details>

          <WorkbenchLanguageToggle />

          <button
            type="button"
            className="wb-button wb-icon"
            aria-label={m.common.workflowGuide}
            title={m.common.workflowGuide}
            onClick={() => setGuideOpen(true)}
          >
            <CircleHelp size={18} />
          </button>

          {!isBinary && hasCoreAny && (
            <button
              type="button"
              className="wb-button"
              disabled={operationBusy}
              title={m.toolbar.unassignedCoresHint}
              onClick={() => {
                setActiveStage("resources");
                void runAllocation();
              }}
            >
              <Sparkles size={15} /> {m.toolbar.exploreAllocations}
            </button>
          )}

          {busy && !isBinary ? (
            <button
              type="button"
              className="wb-button"
              disabled={status.text === "CANCELING"}
              onClick={() => void cancelRun()}
            >
              <Square size={14} /> {m.toolbar.cancelRun}
            </button>
          ) : (
            <button
              type="button"
              className="wb-button wb-primary"
              disabled={!canRun}
              title={
                !isBinary && hasCoreAny
                  ? m.toolbar.unassignedCoresHint
                  : !isBinary && blockingErrorCount > 0
                    ? `Resolve ${blockingErrorCount} model error(s) before running`
                    : undefined
              }
              onClick={() => {
                if (isBinary) {
                  if (currentPath) void runBinaryWithSetup(currentPath);
                } else {
                  void runVerification();
                }
              }}
            >
              {busy ? <RefreshCw size={15} className="spin" /> : <Play size={15} />}
              {busy
                ? m.toolbar.analyzing
                : isBinary
                  ? optionsDirty
                    ? m.toolbar.rerunTimingDirty
                    : m.toolbar.runTimingAnalysis
                  : optionsDirty
                    ? m.toolbar.rerunVerificationDirty
                    : m.toolbar.runVerification}
            </button>
          )}
        </div>
      </header>

      <WorkbenchNavigation
        binary={isBinary}
        activeStage={activeStage}
        counts={{
          tasks: model?.tasks.length ?? 0,
          edges: model?.edges.length ?? 0,
          locks: model?.locks.length ?? 0,
          cores: model?.cores ?? 1,
          issues: diagnostics.length,
          blockingErrors: blockingErrorCount,
          runs: snapshots.length,
          hasFirmware: Boolean(binary),
          hasResults: Boolean(analysis?.result.ok),
          elfCpuLabel: activeElfCpuLabel,
          elfFunctions: binary?.functions ?? 0,
          elfWcetRoots: elfWcetRootsCount,
        }}
        onStageChange={setActiveStage}
        onSwitchToFirmware={() => {
          if (binary) {
            setWorkflow("binary");
            setActiveStage(activeElfCpuLabel ? "analysis" : "configuration");
          }
        }}
        onSwitchToModel={() => {
          if (model) {
            setWorkflow("spec");
            setActiveStage("tasks");
          }
        }}
      />

      <main className="workbench-main">
        <div className="workbench-document">
          <header className="wb-document-header">
            <div>
              <h1>{stage.title}</h1>
              <p>{stage.subtitle}</p>
            </div>
            <div className="wb-actions">
              {doc &&
                activeStage !== "cfg" &&
                activeStage !== "elf" &&
                activeStage !== "ptpn" &&
                activeStage !== "state" &&
                activeStage !== "timeline" && (
                  <button
                    type="button"
                    className="wb-button wb-quiet"
                    onClick={() => void copyStage()}
                  >
                    <Copy size={14} /> {m.common.copy}
                  </button>
                )}
              {!isBinary &&
                (section?.id === "results" || section?.id === "evidence") &&
                analysis && (
                  <details className="wb-menu">
                    <summary className="wb-button">
                      {m.common.export} <ChevronDown size={13} />
                    </summary>
                    <div className="wb-menu-content">
                      <button type="button" onClick={() => void exportReport("md")}>
                        {m.common.exportMd}
                      </button>
                      <button type="button" onClick={() => void exportReport("json")}>
                        {m.common.exportJson}
                      </button>
                    </div>
                  </details>
                )}
            </div>
          </header>

          {relatedStages.length > 1 && (
            <nav className="wb-subnav" aria-label="Section sub-views">
              {relatedStages
                .filter(
                  (item) =>
                    !(
                      isRawPtpn &&
                      (item === "tasks" ||
                        item === "dependencies" ||
                        item === "resources")
                    ),
                )
                .map((item) => (
                  <button
                    key={item}
                    type="button"
                    onClick={() => setActiveStage(item)}
                    aria-current={item === activeStage ? "page" : undefined}
                  >
                    {stageMeta(item, isBinary, m).label}
                  </button>
                ))}
            </nav>
          )}

          {(optionsDirty ||
            (lastRun &&
              (section?.id === "results" ||
                section?.id === "evidence" ||
                section?.id === "timing"))) && (
            <p className="wb-run-context">
              {lastRun && (
                <>
                  {m.toolbar.displayedRun}: <strong>{lastRun}</strong>
                </>
              )}
              {modelChangedSinceRun ? (
                <span>{m.toolbar.modelEditedNotice}</span>
              ) : (
                optionsDirty && <span>{m.toolbar.configEditedNotice}</span>
              )}
            </p>
          )}

          <div className="wb-stage-content">
            <Suspense
              fallback={
                <div className="wb-stage-loading">{m.common.loadingView}</div>
              }
            >
              {!isBinary && activeStage === "tasks" && model ? (
                <TaskTable
                  model={model}
                  activePolicy={effectivePolicy}
                  selectedTaskId={selectedTaskId}
                  diagnostics={diagnostics}
                  computedPriorities={computedPriorities}
                  runMetrics={runMetricsMap}
                  disabled={operationBusy}
                  onSelectTask={(id) => {
                    setSelectedEdgeId(null);
                    setSelectedTaskId(id);
                  }}
                  onAddTask={() => dispatchModel({ type: "add_task" })}
                  onUpdateTask={(id, updater) =>
                    dispatchModel({ type: "update_task", taskId: id, updater })
                  }
                  onBatchUpdateTasks={(ids, updater) =>
                    dispatchModel({
                      type: "batch_update_tasks",
                      taskIds: ids,
                      updater,
                    })
                  }
                  onDeleteTasks={(ids) => {
                    dispatchModel({ type: "delete_tasks", taskIds: ids });
                    if (selectedTaskId && ids.includes(selectedTaskId)) {
                      setSelectedTaskId(null);
                    }
                  }}
                />
              ) : !isBinary && activeStage === "dependencies" && model ? (
                <DependencyGraph
                  model={model}
                  activePolicy={effectivePolicy}
                  selectedTaskId={selectedTaskId}
                  selectedEdgeId={selectedEdgeId}
                  disabled={operationBusy}
                  onSelectTask={(id) => {
                    setSelectedEdgeId(null);
                    setSelectedTaskId(id);
                  }}
                  onSelectEdge={(edgeId) => {
                    setSelectedTaskId(null);
                    setSelectedEdgeId(edgeId);
                  }}
                  onUpdateTask={(id, updater) =>
                    dispatchModel({ type: "update_task", taskId: id, updater })
                  }
                  onAddEdge={(edge) => dispatchModel({ type: "add_edge", edge })}
                  onDeleteEdge={(edgeId) => {
                    dispatchModel({ type: "delete_edge", edgeId });
                    if (selectedEdgeId === edgeId) setSelectedEdgeId(null);
                  }}
                />
              ) : !isBinary && activeStage === "resources" && model ? (
                <ResourceMatrix
                  model={model}
                  allocation={allocation}
                  allocateBusy={allocateBusy}
                  disabled={operationBusy}
                  onUpdateSystem={(patch) =>
                    dispatchModel({ type: "update_system", patch })
                  }
                  onUpdateTask={(id, updater) =>
                    dispatchModel({ type: "update_task", taskId: id, updater })
                  }
                  onUpsertLock={(lock) =>
                    dispatchModel({ type: "upsert_lock", lock })
                  }
                  onDeleteLock={(lockId) =>
                    dispatchModel({ type: "delete_lock", lockId })
                  }
                  onSelectTask={(id) => {
                    setSelectedTaskId(id);
                    setActiveStage("tasks");
                  }}
                  onRunAllocation={() => void runAllocation()}
                  onAdoptAllocation={(assignment) => {
                    dispatchModel({ type: "apply_allocation", assignment });
                    setStatus({ text: "Core allocation adopted", tone: "good" });
                  }}
                />
              ) : !isBinary && activeStage === "source" && model ? (
                <SourceView
                  model={model}
                  modelVersion={modelVersion}
                  disabled={operationBusy}
                  onApplyModel={(next) => {
                    loadModel(next, true);
                    setSelectedTaskId(next.tasks[0]?.id ?? null);
                    setStatus({ text: "Applied source edits", tone: "accent" });
                  }}
                />
              ) : activeStage === "configuration" ? (
                isBinary ? (
                  <BinaryConfiguration
                    binary={binary}
                    setup={hardwareSetup}
                    activeBoardProfilePath={binaryRunOptions?.board_profile}
                    profiles={profiles}
                    busy={operationBusy}
                    onSetupChange={setHardwareSetup}
                    onRunWithSetup={(next) => {
                      if (currentPath) void runBinaryWithSetup(currentPath, next);
                    }}
                    onBrowseCfgOnly={
                      binary ? () => setActiveStage("overview") : undefined
                    }
                    onReloadProfiles={() => {
                      void binaryProfiles()
                        .then(setProfiles)
                        .catch((reason) => setError(String(reason)));
                    }}
                  />
                ) : (
                  <PtpnSolverConfig
                    model={model}
                    effectivePolicy={effectivePolicy}
                    tie={tie}
                    budget={budget}
                    solverOptions={solverOptions}
                    busy={operationBusy}
                    canRun={canRun}
                    onPolicyChange={handlePolicyChange}
                    onTieChange={setTie}
                    onBudgetChange={setBudget}
                    onSolverOptionsChange={setSolverOptions}
                    onRunVerification={() => void runVerification()}
                  />
                )
              ) : activeStage === "results" && !isBinary && analysis ? (
                <div className="wb-document">
                  <SchedulingResults
                    payload={analysis}
                    onReplay={() => {
                      setSelectedWitnessId(null);
                      setActiveStage("replay");
                    }}
                    onReplayWitness={(witnessId) => {
                      setSelectedWitnessId(witnessId);
                      setActiveStage("replay");
                    }}
                    onStateSpace={() => setActiveStage("state")}
                    onConfigure={() => setActiveStage("configuration")}
                    onOpenBenchmark={() => setActiveStage("semantics")}
                    onSelectTask={
                      model
                        ? (taskName) => {
                            if (model.tasks.some((t) => t.id === taskName)) {
                              setSelectedTaskId(taskName);
                              setSelectedEdgeId(null);
                              setActiveStage("tasks");
                            }
                          }
                        : undefined
                    }
                  />
                  {history.length > 0 && (
                    <details className="wb-panel wb-disclosure">
                      <summary>{s.ptpnSub.resHistoryTitle}</summary>
                      <ul className="wb-history">
                        {history.map((entry, index) => (
                          <li key={`${entry.time}-${index}`}>
                            <time>{entry.time}</time>
                            <strong>{entry.verdict}</strong>
                            <span>{entry.detail}</span>
                          </li>
                        ))}
                      </ul>
                      <button
                        type="button"
                        className="wb-button"
                        disabled={snapshots.length < 2}
                        onClick={() => setCompareOpen(true)}
                      >
                        {s.ptpnSub.resCompareRunsBtn}
                      </button>
                    </details>
                  )}
                </div>
              ) : activeStage === "timeline" && !isBinary && analysis ? (
                <VisualTimeline
                  tasks={taskMetricsList}
                  timeUnit={model?.timeUnit ?? "ms"}
                  rawDoc={doc}
                />
              ) : activeStage === "ptpn" && !isBinary && analysis ? (
                <InlineGraphStage
                  graph={analysis.ptpn_graph}
                  doc={doc}
                  stageKey="spec-ptpn"
                  onFullscreen={
                    analysis.ptpn_graph
                      ? () =>
                          setPreview({
                            graph: analysis.ptpn_graph!,
                            title: m.stages.ptpn.title,
                            footer: "PTPN",
                          })
                      : undefined
                  }
                />
              ) : activeStage === "state" && !isBinary && analysis ? (
                <InlineGraphStage
                  graph={analysis.state_graph}
                  doc={doc}
                  stageKey="spec-state"
                  onFullscreen={
                    analysis.state_graph
                      ? () =>
                          setPreview({
                            graph: analysis.state_graph!,
                            title: m.stages.state.title,
                            footer: "State-Class Graph",
                          })
                      : undefined
                  }
                />
              ) : activeStage === "overview" && binary ? (
                <BinaryOverview
                  binary={binary}
                  busy={operationBusy}
                  onQuickPresetRun={triggerQuickPreset}
                  onOpenHardwareSetup={() => setActiveStage("configuration")}
                  onOpenFunctions={() => setActiveStage("functions")}
                  onOpenTimingResults={() => setActiveStage("analysis")}
                  onSelectFunction={(row) => {
                    setActiveStage("cfg");
                    void loadFunctionCfg(functionSelector(row));
                  }}
                  onSelectSelector={(sel) => {
                    setActiveStage("cfg");
                    void loadFunctionCfg(sel);
                  }}
                />
              ) : activeStage === "functions" && binary ? (
                <BinaryFunctions
                  binary={binary}
                  onSelect={(row) => {
                    setActiveStage("cfg");
                    void loadFunctionCfg(functionSelector(row));
                  }}
                />
              ) : activeStage === "elf" && binary ? (
                <BinaryElfLayout binary={binary} />
              ) : activeStage === "cfg" && binary ? (
                <BinaryCfg
                  cfg={functionCfg}
                  loading={cfgLoading}
                  error={cfgError}
                  selector={cfgSelector ?? ""}
                  functionRows={binary.function_rows}
                  loopBounds={hardwareSetup.loopBounds}
                  highlightPath={wcetPath}
                  hasProgramGraph={Boolean(binary.cfg_svg || binary.cfg_graph)}
                  onSelectFunction={(sel) => void loadFunctionCfg(sel)}
                  onClearHighlightPath={() => setWcetPath(null)}
                  onOpenProgramGraph={openProgramGraphModal}
                  onReload={() => {
                    if (cfgSelector) void loadFunctionCfg(cfgSelector, wcetPath);
                  }}
                  onSetLoopBound={(header, bound) => {
                    const norm = normalizeHexAddress(header).toLowerCase();
                    setHardwareSetup((prev) => ({
                      ...prev,
                      enableWcet: true,
                      loopBounds: [
                        ...prev.loopBounds.filter(
                          (item) =>
                            normalizeHexAddress(item.header).toLowerCase() !== norm,
                        ),
                        { header: normalizeHexAddress(header), bound },
                      ],
                    }));
                    setStatus({
                      text: `Loop bound ${header} -> ${bound}x`,
                      tone: "accent",
                    });
                  }}
                  onTriggerRerun={
                    currentPath ? () => void runBinaryWithSetup(currentPath) : undefined
                  }
                />
              ) : activeStage === "analysis" && binary ? (
                <BinaryAnalysisView
                  binary={binary}
                  options={binaryRunOptions ?? {}}
                  profiles={profiles}
                  busy={operationBusy}
                  onOpenConfig={() => setActiveStage("configuration")}
                  onOpenCfg={() => setActiveStage("cfg")}
                  onOpenMapping={() => setActiveStage("mapping")}
                  onOpenPath={(selector, path) => {
                    setActiveStage("cfg");
                    void loadFunctionCfg(selector, path);
                  }}
                  onQuickEnableWcet={
                    currentPath
                      ? () => {
                          const next: HardwareSetupState = {
                            ...hardwareSetup,
                            mode: "managed",
                            cpu:
                              hardwareSetup.cpu ||
                              activeElfCpuLabel ||
                              "cortex-m4",
                            enableWcet: true,
                          };
                          void runBinaryWithSetup(currentPath, next, "analysis");
                        }
                      : undefined
                  }
                />
              ) : activeStage === "mapping" && binary ? (
                <TaskMappingWizard
                  binary={binary}
                  existingModel={model}
                  onOpenConfig={() => setActiveStage("configuration")}
                  onRefreshModelTimings={(candidates, runId) => {
                    dispatchModel({
                      type: "refresh_elf_timings",
                      candidates,
                      runId,
                    });
                    setWorkflow("spec");
                    setActiveStage("tasks");
                    setStatus({
                      text: "Refreshed ELF timings in task model",
                      tone: "good",
                    });
                  }}
                  onPromoteModel={(promoted) => {
                    loadModel(promoted, true);
                    setPolicyOverride("");
                    setSelectedTaskId(promoted.tasks[0]?.id ?? null);
                    setSelectedEdgeId(null);
                    setWorkflow("spec");
                    setActiveStage("tasks");
                    setStatus({
                      text: `Promoted ${promoted.tasks.length} ELF tasks`,
                      tone: "good",
                    });
                  }}
                />
              ) : activeStage === "semantics" && !isBinary ? (
                <SemanticsStage
                  policy={resultPolicy}
                  tie={specRunConfig?.tie ?? tie}
                  describeText={describeText}
                  describeBusy={describeBusy}
                  onRefreshDescription={() => void refreshDescription()}
                  sweep={sweep}
                  sweepBusy={sweepBusy}
                  sweepProgress={sweepProgress}
                  sweepBudget={{
                    maxStates: sweepMaxStates,
                    timeoutSecs: sweepTimeoutSecs,
                  }}
                  canSweep={
                    Boolean(model || currentPath) && (!operationBusy || sweepBusy)
                  }
                  onRunSweep={() => void runSweep()}
                  onAdoptPolicy={
                    model
                      ? (polId) => {
                          dispatchModel({
                            type: "update_system",
                            patch: { policy: polId },
                          });
                          setPolicyOverride("");
                          setStatus({
                            text: `Policy -> ${polId}`,
                            tone: "good",
                          });
                        }
                      : undefined
                  }
                />
              ) : activeStage === "dag" && !isBinary && analysis ? (
                <div className="wb-document">
                  {analysis.result.tdg_mermaid && (
                    <details className="wb-panel wb-disclosure" open>
                      <summary>TDG Mermaid Flowchart</summary>
                      <Mermaid chart={analysis.result.tdg_mermaid} />
                    </details>
                  )}
                  <CodeStage doc={doc} stageKey={`${workflow}-${activeStage}`} />
                </div>
              ) : activeStage === "replay" &&
                !isBinary &&
                analysis &&
                (analysis.result.scg.valid ||
                  collectReplayWitnesses(analysis).length > 0) ? (
                compareMode ? (
                  <ReplayCompare
                    lanes={compareLanes}
                    busy={compareBusy}
                    progress={compareProgress}
                    selected={compareSelected}
                    onToggle={toggleComparePolicy}
                    onRun={() => {
                      if (!operationBusy) void runPolicyComparison();
                    }}
                    onClose={() => setCompareMode(false)}
                    maxStates={Math.min(budget.maxStates, 5_000)}
                    timeoutSecs={Math.min(budget.timeoutSecs || 20, 20)}
                    tie={tie}
                    modelLabel={displayName}
                  />
                ) : (
                  <ScgReplay
                    scg={analysis.result.scg}
                    trace={analysis.deadlock_trace}
                    witnesses={collectReplayWitnesses(analysis)}
                    initialWitnessId={selectedWitnessId}
                    modelLabel={displayName}
                    policy={resultPolicy.label}
                    tie={specRunConfig?.tie ?? tie}
                    tasks={taskMetricsList}
                    onCompare={openPolicyCompare}
                  />
                )
              ) : doc ? (
                <CodeStage doc={doc} stageKey={`${workflow}-${activeStage}`} />
              ) : (
                <div className="wb-empty" role="status">
                  {busy ? (
                    <RefreshCw size={24} className="spin" />
                  ) : (
                    <Network size={24} />
                  )}
                  <h2>
                    {busy
                      ? m.toolbar.analyzing
                      : isBinary
                        ? m.elf.timingNoModelBannerTitle
                        : m.toolbar.runVerification}
                  </h2>
                  <p>
                    {isBinary
                      ? m.elf.quickSetupDesc
                      : m.stages.configurationPtpn.subtitle}
                  </p>
                  {!busy && !isBinary && canRun && (
                    <button
                      type="button"
                      className="wb-button wb-primary"
                      onClick={() => void runVerification()}
                    >
                      <Play size={15} /> {m.toolbar.runVerification}
                    </button>
                  )}
                  {!busy && isBinary && (
                    <button
                      type="button"
                      className="wb-button wb-primary"
                      onClick={() => setActiveStage("configuration")}
                    >
                      {m.elf.overviewCards.noTimingModelAction}{" "}
                      <ArrowRight size={15} />
                    </button>
                  )}
                </div>
              )}
            </Suspense>

            {!isBinary &&
              model &&
              (activeStage === "tasks" ||
                activeStage === "dependencies" ||
                activeStage === "resources") && (
                <ProblemsPanel
                  diagnostics={diagnostics}
                  onSelectDiagnostic={handleDiagnosticClick}
                />
              )}
          </div>
        </div>
      </main>

      {showTaskInspector && model && (
        <Suspense fallback={null}>
          <TaskInspector
            model={model}
            activePolicy={effectivePolicy}
            task={selectedTask}
            selectedEdge={selectedEdge}
            diagnostics={diagnostics}
            computedPriority={
              selectedTask ? computedPriorities[selectedTask.id] : undefined
            }
            runMetric={selectedTask ? runMetricsMap[selectedTask.id] : undefined}
            disabled={operationBusy}
            onUpdateTask={(id, updater) =>
              dispatchModel({ type: "update_task", taskId: id, updater })
            }
            onRenameTask={(oldId, newId) => {
              dispatchModel({ type: "rename_task", oldId, newId });
              setSelectedTaskId(newId);
            }}
            onDeleteTask={(id) => {
              dispatchModel({ type: "delete_tasks", taskIds: [id] });
              if (selectedTaskId === id) setSelectedTaskId(null);
            }}
            onUpsertLock={(id) =>
              dispatchModel({
                type: "upsert_lock",
                lock: { id, kind: id.startsWith("spin") ? "spin" : "mutex" },
              })
            }
            onUpdateEdge={(edgeId, patch) =>
              dispatchModel({ type: "update_edge", edgeId, patch })
            }
            onDeleteEdge={(edgeId) => {
              dispatchModel({ type: "delete_edge", edgeId });
              if (selectedEdgeId === edgeId) setSelectedEdgeId(null);
            }}
            onJumpToElfCfg={
              binary
                ? (selector) => {
                    setWorkflow("binary");
                    setActiveStage("cfg");
                    void loadFunctionCfg(selector);
                  }
                : undefined
            }
          />
        </Suspense>
      )}

      {showOutput && (
        <section className="wb-output" aria-label={m.common.runOutput}>
          <div className="wb-panel-heading">
            <h2>{m.common.runOutput}</h2>
            <button
              type="button"
              className="wb-button wb-icon"
              onClick={() => setShowOutput(false)}
              aria-label={m.common.close}
            >
              <X size={17} />
            </button>
          </div>
          <div className="wb-output-content">
            <div>
              <strong>{detail.title}</strong>
              <pre>{detail.body}</pre>
            </div>
            <pre>
              {busy
                ? liveLog.slice(-80).join("\n") || "Waiting for output..."
                : analysis?.result.logs.join("\n") ||
                  binary?.warnings.join("\n") ||
                  "No log output."}
            </pre>
            {!isBinary && analysis?.docs.assumptions && (
              <details>
                <summary>Analysis assumptions</summary>
                <pre>{analysis.docs.assumptions}</pre>
              </details>
            )}
          </div>
        </section>
      )}

      <footer className="workbench-footer">
        <span className={`wb-status wb-status-${status.tone}`} role="status">
          <i />
          {status.text}
        </span>
        {!isBinary && model && (
          <span className="wb-muted">
            {model.tasks.length} tasks | {model.cores} cores | unit: {model.timeUnit}
            {diagnostics.length > 0 ? ` | ${diagnostics.length} check(s)` : ""}
          </span>
        )}
        {isBinary && binary && (
          <span className="wb-muted mono">
            {binary.functions} fn | {binary.blocks} blocks | {binary.roots.length} roots
            {activeElfCpuLabel ? ` | ${activeElfCpuLabel}` : ""}
          </span>
        )}
        {busy && <span className="wb-muted">{(liveElapsed / 1000).toFixed(1)} s</span>}
        <button
          type="button"
          className="wb-button wb-quiet"
          onClick={() => setShowOutput((previous) => !previous)}
          aria-expanded={showOutput}
        >
          <Terminal size={15} /> {m.common.runOutput}
        </button>
      </footer>

      <Suspense fallback={null}>
        {preview && (
          <GraphPreview
            graph={preview.graph}
            title={preview.title}
            footer={preview.footer}
            onClose={() => setPreview(null)}
          />
        )}

        {imagePreview && (
          <SvgPreview
            svg={imagePreview.svg}
            title={imagePreview.title}
            footer={imagePreview.footer}
            onClose={() => setImagePreview(null)}
          />
        )}

        {compareOpen && snapshots.length >= 2 && (
          <RunCompare
            a={snapshots[snapshots.length - 2]}
            b={snapshots[snapshots.length - 1]}
            onClose={() => setCompareOpen(false)}
          />
        )}

        {guideOpen && <WorkflowGuide onClose={() => setGuideOpen(false)} />}
      </Suspense>

      {error && (
        <button
          type="button"
          className="toast"
          role="alert"
          onClick={() => setError(null)}
        >
          {error}
        </button>
      )}
    </div>
  );
}
