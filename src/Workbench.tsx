import type { ReactNode } from "react";
import {
  ArrowRight,
  Binary,
  CircuitBoard,
  ClipboardCheck,
  Cpu,
  FileCode2,
  FolderOpen,
  GitBranch,
  Layers,
  Network,
  Plus,
  Route,
  SlidersHorizontal,
  Workflow as WorkflowIcon,
} from "lucide-react";

import type { Stage } from "./types";

export function WorkbenchBrand() {
  return (
    <span className="workbench-brand">
      <span className="workbench-brand-mark">
        <WorkflowIcon size={18} aria-hidden="true" />
      </span>
      <span>RT-PN</span>
    </span>
  );
}

export function WorkbenchHome({
  onNewModel,
  onOpenModel,
  onOpenFirmware,
  onModelExample,
  onFirmwareExample,
  children,
}: {
  onNewModel?: () => void;
  onOpenModel: () => void;
  onOpenFirmware: () => void;
  onModelExample: () => void;
  onFirmwareExample: () => void;
  children?: ReactNode;
}) {
  return (
    <main className="workbench-home-content">
      <div className="workbench-home-intro">
        <h1>
          Real-time systems
          <br />
          workbench
        </h1>
        <p>
          Configure task models interactively or lift compiled ELF timing into Priority Timed Petri Net verification.
        </p>
      </div>
      <div className="workflow-options">
        <section className="workflow-option workflow-option-model">
          <ol className="workflow-diagram" aria-label="Model, Petri net, then verification">
            <li>
              <span>
                <FileCode2 size={21} />
              </span>
              <b>Task model</b>
            </li>
            <li>
              <span>
                <Network size={21} />
              </span>
              <b>Petri net</b>
            </li>
            <li>
              <span>
                <ClipboardCheck size={21} />
              </span>
              <b>Verification</b>
            </li>
          </ol>
          <div className="workflow-option-content">
            <div>
              <h2>Scheduling verification</h2>
              <p>
                Configure cores, priorities, periods, locks, and dependencies in the task table or import RTSL, DOT, and TDG JSON.
              </p>
            </div>
            <div className="workflow-option-actions">
              <button className="wb-button wb-primary" onClick={onOpenModel}>
                <FolderOpen size={16} /> Open model
              </button>
              {onNewModel && (
                <button className="wb-button" onClick={onNewModel}>
                  <Plus size={15} /> New model
                </button>
              )}
              <button className="wb-button wb-quiet" onClick={onModelExample}>
                Try model example <ArrowRight size={15} />
              </button>
            </div>
          </div>
        </section>
        <section className="workflow-option workflow-option-firmware">
          <ol className="workflow-diagram" aria-label="ELF image, control flow, then timing">
            <li>
              <span>
                <Binary size={21} />
              </span>
              <b>ELF image</b>
            </li>
            <li>
              <span>
                <GitBranch size={21} />
              </span>
              <b>Local BCET/WCET</b>
            </li>
            <li>
              <span>
                <Cpu size={21} />
              </span>
              <b>Task bridge</b>
            </li>
          </ol>
          <div className="workflow-option-content">
            <div>
              <h2>Firmware timing &amp; bridge</h2>
              <p>
                Extract CFG, caches, pipeline, and loop-bounded WCET from an ELF binary, then promote roots into a PTPN task model.
              </p>
            </div>
            <div className="workflow-option-actions">
              <button className="wb-button wb-primary" onClick={onOpenFirmware}>
                <FolderOpen size={16} /> Open ELF
              </button>
              <button className="wb-button wb-quiet" onClick={onFirmwareExample}>
                Try firmware example <ArrowRight size={15} />
              </button>
            </div>
          </div>
        </section>
      </div>
      {children}
    </main>
  );
}

const MODEL_SECTIONS = [
  { label: "Model", icon: FileCode2, stages: ["tasks", "dependencies", "resources", "source", "dag"] },
  { label: "Run Limits", icon: SlidersHorizontal, stages: ["configuration"] },
  { label: "Results", icon: ClipboardCheck, stages: ["results", "timeline", "report"] },
  { label: "Evidence", icon: Route, stages: ["replay", "ptpn", "state", "semantics"] },
] as const satisfies ReadonlyArray<{ label: string; icon: typeof FileCode2; stages: readonly Stage[] }>;

const FIRMWARE_SECTIONS = [
  { label: "Firmware", icon: CircuitBoard, stages: ["overview", "elf", "functions"] },
  { label: "Hardware", icon: SlidersHorizontal, stages: ["configuration"] },
  { label: "Timing", icon: ClipboardCheck, stages: ["analysis"] },
  { label: "Evidence", icon: Route, stages: ["cfg"] },
  { label: "Task Bridge", icon: Layers, stages: ["mapping"] },
] as const satisfies ReadonlyArray<{ label: string; icon: typeof FileCode2; stages: readonly Stage[] }>;

export function workspaceSections(binary: boolean) {
  return binary ? FIRMWARE_SECTIONS : MODEL_SECTIONS;
}

export interface NavCounts {
  tasks?: number;
  edges?: number;
  locks?: number;
  cores?: number;
  issues?: number;
  runs?: number;
  hasFirmware?: boolean;
}

export function WorkbenchNavigation({
  binary,
  activeStage,
  counts,
  onStageChange,
  onSwitchToFirmware,
  onSwitchToModel,
}: {
  binary: boolean;
  activeStage: Stage;
  counts?: NavCounts;
  onStageChange: (stage: Stage) => void;
  onSwitchToFirmware?: () => void;
  onSwitchToModel?: () => void;
}) {
  const sections = workspaceSections(binary);
  return (
    <nav aria-label="Analysis workspace" className="workbench-navigation">
      <div className="workbench-nav-title">
        {binary ? "Firmware timing" : "Scheduling verification"}
      </div>
      {sections.map(({ label, icon: Icon, stages }) => {
        const active = (stages as readonly Stage[]).includes(activeStage);
        return (
          <button
            key={label}
            aria-current={active ? "page" : undefined}
            onClick={() => {
              if (!active) onStageChange(stages[0]);
            }}
          >
            <Icon size={17} aria-hidden="true" />
            <span>{label}</span>
          </button>
        );
      })}

      {!binary && counts && (
        <div className="tm-nav-tree" aria-label="Model objects">
          <div className="workbench-nav-title" style={{ marginTop: 12 }}>
            Model objects
          </div>
          <button
            type="button"
            className="tm-nav-sub"
            aria-current={activeStage === "tasks" ? "page" : undefined}
            onClick={() => onStageChange("tasks")}
          >
            <span>Tasks</span>
            <small className="mono">{counts.tasks ?? 0}</small>
          </button>
          <button
            type="button"
            className="tm-nav-sub"
            aria-current={activeStage === "dependencies" ? "page" : undefined}
            onClick={() => onStageChange("dependencies")}
          >
            <span>Dependencies</span>
            <small className="mono">{counts.edges ?? 0}</small>
          </button>
          <button
            type="button"
            className="tm-nav-sub"
            aria-current={activeStage === "resources" ? "page" : undefined}
            onClick={() => onStageChange("resources")}
          >
            <span>Cores &amp; Locks</span>
            <small className="mono">
              {counts.cores ?? 1}c / {counts.locks ?? 0}l
            </small>
          </button>
          <button
            type="button"
            className="tm-nav-sub"
            aria-current={activeStage === "source" ? "page" : undefined}
            onClick={() => onStageChange("source")}
          >
            <span>Source I/O</span>
            <small className="mono">DSL</small>
          </button>
          {(counts.runs ?? 0) > 0 && (
            <button
              type="button"
              className="tm-nav-sub"
              aria-current={activeStage === "results" ? "page" : undefined}
              onClick={() => onStageChange("results")}
            >
              <span>Runs</span>
              <small className="mono">#{counts.runs}</small>
            </button>
          )}
        </div>
      )}

      {!binary && counts?.hasFirmware && onSwitchToFirmware && (
        <div className="tm-nav-bridge">
          <button type="button" className="wb-button wb-quiet tm-mini-btn" onClick={onSwitchToFirmware}>
            <Binary size={14} /> Linked ELF workspace
          </button>
        </div>
      )}
      {binary && (counts?.tasks ?? 0) > 0 && onSwitchToModel && (
        <div className="tm-nav-bridge">
          <button type="button" className="wb-button wb-quiet tm-mini-btn" onClick={onSwitchToModel}>
            <Network size={14} /> Open promoted task model ({counts?.tasks})
          </button>
        </div>
      )}
    </nav>
  );
}
