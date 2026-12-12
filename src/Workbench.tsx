import type { ReactNode } from "react";
import {
  AlertTriangle,
  ArrowRight,
  Binary,
  CheckCircle2,
  ClipboardCheck,
  Cpu,
  FileCode2,
  FolderOpen,
  GitBranch,
  Globe,
  Layers,
  Network,
  Plus,
  Route,
  SlidersHorizontal,
  Workflow as WorkflowIcon,
} from "lucide-react";

import { useI18n } from "./i18n/context";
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

export function WorkbenchLanguageToggle() {
  const { locale, toggleLocale, m } = useI18n();
  return (
    <button
      type="button"
      className="wb-button wb-quiet wb-lang-toggle"
      onClick={toggleLocale}
      aria-label={m.common.langSwitchLabel}
      title={m.common.langSwitchLabel}
    >
      <Globe size={14} aria-hidden="true" />
      <span className={locale === "zh" ? "wb-lang-active" : "wb-lang-dim"}>{m.common.langZh}</span>
      <span className="wb-lang-sep">/</span>
      <span className={locale === "en" ? "wb-lang-active" : "wb-lang-dim"}>{m.common.langEn}</span>
    </button>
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
  const { m } = useI18n();
  return (
    <main className="workbench-home-content">
      <div className="workbench-home-intro">
        <h1>{m.home.heroTitle}</h1>
        <p>{m.home.heroSubtitle}</p>
      </div>
      <div className="workflow-options">
        <section className="workflow-option workflow-option-model">
          <ol className="workflow-diagram" aria-label={m.home.ptpnTitle}>
            <li>
              <span>
                <FileCode2 size={20} />
              </span>
              <b>{m.home.ptpnStep1}</b>
            </li>
            <li>
              <span>
                <SlidersHorizontal size={20} />
              </span>
              <b>{m.home.ptpnStep2}</b>
            </li>
            <li>
              <span>
                <ClipboardCheck size={20} />
              </span>
              <b>{m.home.ptpnStep3}</b>
            </li>
          </ol>
          <div className="workflow-option-content">
            <div>
              <h2>{m.home.ptpnTitle}</h2>
              <p>{m.home.ptpnDesc}</p>
            </div>
            <div className="workflow-option-actions">
              <button className="wb-button wb-primary" onClick={onOpenModel}>
                <FolderOpen size={16} /> {m.home.openModel}
              </button>
              {onNewModel && (
                <button className="wb-button" onClick={onNewModel}>
                  <Plus size={15} /> {m.home.newModel}
                </button>
              )}
              <button className="wb-button wb-quiet" onClick={onModelExample}>
                {m.home.tryModelExample} <ArrowRight size={15} />
              </button>
            </div>
          </div>
        </section>

        <section className="workflow-option workflow-option-firmware">
          <ol className="workflow-diagram" aria-label={m.home.elfTitle}>
            <li>
              <span>
                <Cpu size={20} />
              </span>
              <b>{m.home.elfStep1}</b>
            </li>
            <li>
              <span>
                <GitBranch size={20} />
              </span>
              <b>{m.home.elfStep2}</b>
            </li>
            <li>
              <span>
                <Layers size={20} />
              </span>
              <b>{m.home.elfStep3}</b>
            </li>
          </ol>
          <div className="workflow-option-content">
            <div>
              <h2>{m.home.elfTitle}</h2>
              <p>{m.home.elfDesc}</p>
            </div>
            <div className="workflow-option-actions">
              <button className="wb-button wb-primary" onClick={onOpenFirmware}>
                <FolderOpen size={16} /> {m.home.openElf}
              </button>
              <button className="wb-button wb-quiet" onClick={onFirmwareExample}>
                {m.home.tryElfExample} <ArrowRight size={15} />
              </button>
            </div>
          </div>
        </section>
      </div>
      {children}
    </main>
  );
}

export interface PipelineSectionDef {
  id: "modeling" | "solver" | "results" | "evidence" | "hardware" | "code" | "timing" | "bridge";
  stepNumber: number;
  icon: typeof FileCode2;
  stages: readonly Stage[];
}

export const MODEL_SECTIONS: ReadonlyArray<PipelineSectionDef> = [
  { id: "modeling", stepNumber: 1, icon: FileCode2, stages: ["tasks", "dependencies", "resources", "source"] },
  { id: "solver", stepNumber: 2, icon: SlidersHorizontal, stages: ["configuration"] },
  { id: "results", stepNumber: 3, icon: ClipboardCheck, stages: ["results", "timeline", "semantics"] },
  { id: "evidence", stepNumber: 4, icon: Route, stages: ["replay", "ptpn", "state", "dag", "report"] },
];

export const FIRMWARE_SECTIONS: ReadonlyArray<PipelineSectionDef> = [
  { id: "hardware", stepNumber: 1, icon: SlidersHorizontal, stages: ["configuration"] },
  { id: "code", stepNumber: 2, icon: GitBranch, stages: ["overview", "functions", "cfg", "elf"] },
  { id: "timing", stepNumber: 3, icon: ClipboardCheck, stages: ["analysis"] },
  { id: "bridge", stepNumber: 4, icon: Layers, stages: ["mapping"] },
];

export function workspaceSections(binary: boolean): ReadonlyArray<PipelineSectionDef> {
  return binary ? FIRMWARE_SECTIONS : MODEL_SECTIONS;
}

export interface NavCounts {
  tasks?: number;
  edges?: number;
  locks?: number;
  cores?: number;
  issues?: number;
  blockingErrors?: number;
  runs?: number;
  hasFirmware?: boolean;
  hasResults?: boolean;
  elfCpuLabel?: string;
  elfFunctions?: number;
  elfWcetRoots?: number;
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
  const { m } = useI18n();
  const sections = workspaceSections(binary);

  const sectionMeta = (sec: PipelineSectionDef): { title: string; hint: string; badge?: ReactNode } => {
    if (binary) {
      switch (sec.id) {
        case "hardware": {
          const cpu = counts?.elfCpuLabel;
          return {
            title: m.nav.elfSteps.hardware.title,
            hint: m.nav.elfSteps.hardware.hint,
            badge: cpu ? (
              <span className="wb-step-badge wb-step-badge-ok">{cpu}</span>
            ) : (
              <span className="wb-step-badge wb-step-badge-warn">
                <AlertTriangle size={11} /> {m.nav.badgePickCpu}
              </span>
            ),
          };
        }
        case "code":
          return {
            title: m.nav.elfSteps.code.title,
            hint: m.nav.elfSteps.code.hint,
            badge:
              (counts?.elfFunctions ?? 0) > 0 ? (
                <span className="wb-step-badge">
                  {counts?.elfFunctions} {m.nav.badgeFunctions}
                </span>
              ) : undefined,
          };
        case "timing":
          return {
            title: m.nav.elfSteps.timing.title,
            hint: m.nav.elfSteps.timing.hint,
            badge:
              (counts?.elfWcetRoots ?? 0) > 0 ? (
                <span className="wb-step-badge wb-step-badge-ok">
                  <CheckCircle2 size={11} /> {counts?.elfWcetRoots} {m.nav.badgeRoots}
                </span>
              ) : undefined,
          };
        default:
          return {
            title: m.nav.elfSteps.bridge.title,
            hint: m.nav.elfSteps.bridge.hint,
          };
      }
    }

    switch (sec.id) {
      case "modeling": {
        const errs = counts?.blockingErrors ?? 0;
        const tCount = counts?.tasks ?? 0;
        return {
          title: m.nav.ptpnSteps.modeling.title,
          hint: m.nav.ptpnSteps.modeling.hint,
          badge:
            errs > 0 ? (
              <span className="wb-step-badge wb-step-badge-err">
                <AlertTriangle size={11} /> {errs}
              </span>
            ) : tCount > 0 ? (
              <span className="wb-step-badge">
                {tCount}T / {counts?.cores ?? 1}C
              </span>
            ) : undefined,
        };
      }
      case "solver":
        return {
          title: m.nav.ptpnSteps.solver.title,
          hint: m.nav.ptpnSteps.solver.hint,
        };
      case "results":
        return {
          title: m.nav.ptpnSteps.results.title,
          hint: m.nav.ptpnSteps.results.hint,
          badge: counts?.hasResults ? (
            <span className="wb-step-badge wb-step-badge-ok">
              <CheckCircle2 size={11} /> {m.nav.badgeReady}
            </span>
          ) : undefined,
        };
      default:
        return {
          title: m.nav.ptpnSteps.evidence.title,
          hint: m.nav.ptpnSteps.evidence.hint,
        };
    }
  };

  return (
    <nav aria-label="Analysis workspace" className="workbench-navigation">
      <div className="workbench-nav-title">
        {binary ? m.nav.firmwareWorkspaceTitle : m.nav.ptpnWorkspaceTitle}
      </div>

      <div className="wb-pipeline-steps">
        {sections.map((sec) => {
          const Icon = sec.icon;
          const active = (sec.stages as readonly Stage[]).includes(activeStage);
          const meta = sectionMeta(sec);
          return (
            <button
              key={sec.id}
              type="button"
              className={`wb-pipeline-step ${active ? "is-active" : ""}`}
              aria-current={active ? "page" : undefined}
              onClick={() => {
                if (!active) onStageChange(sec.stages[0]);
              }}
            >
              <div className="wb-pipeline-step-top">
                <span className="wb-pipeline-step-icon">
                  <Icon size={16} aria-hidden="true" />
                </span>
                <span className="wb-pipeline-step-title">{meta.title}</span>
              </div>
              <div className="wb-pipeline-step-hint">{meta.hint}</div>
              {meta.badge && <div className="wb-pipeline-step-badges">{meta.badge}</div>}
            </button>
          );
        })}
      </div>

      {!binary && counts?.hasFirmware && onSwitchToFirmware && (
        <div className="tm-nav-bridge">
          <button type="button" className="wb-button tm-bridge-switch-btn" onClick={onSwitchToFirmware}>
            <Binary size={15} />
            <span>{m.nav.switchToLinkedElf}</span>
          </button>
        </div>
      )}
      {binary && (counts?.tasks ?? 0) > 0 && onSwitchToModel && (
        <div className="tm-nav-bridge">
          <button type="button" className="wb-button tm-bridge-switch-btn" onClick={onSwitchToModel}>
            <Network size={15} />
            <span>
              {m.nav.switchToPromotedModel} ({counts?.tasks})
            </span>
          </button>
        </div>
      )}
    </nav>
  );
}
