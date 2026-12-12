import { CheckCircle2, Play, ShieldCheck, Sparkles, Zap } from "lucide-react";
import { useI18n } from "./i18n/context";
import { TermHelp } from "./i18n/TermHelp";
import type { SystemModel } from "./model/systemModel";
import { policyById, SCHEDULING_POLICIES } from "./Semantics";

export interface BudgetState {
  maxStates: number;
  timeoutSecs: number;
  maxMemoryMb: number;
}

export interface SolverOptionsState {
  reduction: string;
  canonicalization: string;
  extrapolation: boolean;
  horizon: string;
  stopOnMiss: boolean;
  certifyPeriodic: boolean;
  checkMaxSuspension: boolean;
  maxSuspensionThreshold: string;
  maxSuspensionTask: string;
  recoveryCost: string;
  focusedMode: "none" | "priority-wcrt" | "response-dominance";
  focusedTask: string;
}

export function PtpnSolverConfig({
  model,
  effectivePolicy,
  tie,
  budget,
  solverOptions,
  busy,
  canRun,
  onPolicyChange,
  onTieChange,
  onBudgetChange,
  onSolverOptionsChange,
  onRunVerification,
}: {
  model: SystemModel | null;
  effectivePolicy: string;
  tie: string;
  budget: BudgetState;
  solverOptions: SolverOptionsState;
  busy: boolean;
  canRun: boolean;
  onPolicyChange: (policyId: string) => void;
  onTieChange: (tie: string) => void;
  onBudgetChange: (next: BudgetState) => void;
  onSolverOptionsChange: (next: SolverOptionsState) => void;
  onRunVerification: () => void;
}) {
  const { m, s } = useI18n();
  const activePolicyMeta = policyById(effectivePolicy);

  const isExactPreset =
    solverOptions.reduction === "none" &&
    solverOptions.canonicalization === "equality" &&
    !solverOptions.extrapolation &&
    !solverOptions.stopOnMiss;

  const isFastPreset =
    solverOptions.reduction === "upper-bound" &&
    solverOptions.extrapolation &&
    !solverOptions.stopOnMiss;

  const isHuntPreset = solverOptions.stopOnMiss;

  const applyPreset = (kind: "exact" | "fast" | "hunt") => {
    if (kind === "exact") {
      onSolverOptionsChange({
        ...solverOptions,
        reduction: "none",
        canonicalization: "equality",
        extrapolation: false,
        stopOnMiss: false,
      });
    } else if (kind === "fast") {
      onSolverOptionsChange({
        ...solverOptions,
        reduction: "upper-bound",
        canonicalization: "max-lower",
        extrapolation: true,
        stopOnMiss: false,
      });
    } else {
      onSolverOptionsChange({
        ...solverOptions,
        reduction: "none",
        canonicalization: "equality",
        extrapolation: false,
        stopOnMiss: true,
      });
    }
  };

  const fpPolicies = SCHEDULING_POLICIES.filter((p) =>
    ["fixed", "fixed_prior_with_resume", "fixed_prior_with_restart"].includes(p.id),
  );
  const lockPolicies = SCHEDULING_POLICIES.filter((p) =>
    ["pip", "pcp", "srp"].includes(p.id),
  );
  const classicPolicies = SCHEDULING_POLICIES.filter((p) =>
    ["rm", "dm", "edf", "llf", "fifo"].includes(p.id),
  );

  return (
    <div className="wb-document">
      {/* 1. Scheduling Policy & Lock Protocol Section */}
      <section className="wb-panel">
        <div className="wb-panel-heading">
          <div>
            <h2>
              {m.ptpn.policySectionHeading} <TermHelp term="scheduling_policy" />
            </h2>
            <p className="wb-muted">{m.ptpn.policySectionDesc}</p>
          </div>
          <button
            type="button"
            className="wb-button wb-primary"
            disabled={!canRun || busy}
            onClick={onRunVerification}
          >
            <Play size={15} /> {m.ptpn.runNowBtn}
          </button>
        </div>

        <fieldset className="wb-fields wb-fields-two" disabled={busy}>
          <label>
            <span>{m.ptpn.activePolicyLabel}</span>
            <select
              value={effectivePolicy}
              onChange={(e) => onPolicyChange(e.target.value)}
            >
              <optgroup label={s.ptpnSub.policyCatLock}>
                {lockPolicies.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.label} ({p.id})
                  </option>
                ))}
              </optgroup>
              <optgroup label={s.ptpnSub.policyCatFp}>
                {fpPolicies.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.label} ({p.id})
                  </option>
                ))}
              </optgroup>
              <optgroup label={s.ptpnSub.policyCatClassic}>
                {classicPolicies.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.label} ({p.id})
                  </option>
                ))}
              </optgroup>
            </select>
          </label>

          <label>
            <span>
              {m.ptpn.tieRuleLabel} <TermHelp term="tie_rule" />
            </span>
            <select value={tie} onChange={(e) => onTieChange(e.target.value)}>
              <option value="fifo">{m.toolbar.tieFifo}</option>
              <option value="arbitrary">{m.toolbar.tieArbitrary}</option>
            </select>
          </label>
        </fieldset>

        <div className="wb-inline-policy-card">
          <div>
            <strong>{activePolicyMeta.label}</strong>
            <p className="wb-muted" style={{ margin: "4px 0 0" }}>
              {activePolicyMeta.firing[0]} {activePolicyMeta.locks}
            </p>
          </div>
        </div>
      </section>

      {/* 2. 3-Tier Solver Mode Presets */}
      <section className="wb-panel">
        <div className="wb-panel-heading">
          <div>
            <h2>{m.ptpn.presetHeading}</h2>
            <p className="wb-muted">{m.ptpn.presetSubtitle}</p>
          </div>
          {!isExactPreset && !isFastPreset && !isHuntPreset && (
            <span className="wb-badge-pill">{m.ptpn.presetCustomBadge}</span>
          )}
        </div>

        <div className="wb-preset-grid">
          <button
            type="button"
            disabled={busy}
            className={`wb-preset-card wb-preset-selectable ${isExactPreset ? "is-selected" : ""}`}
            onClick={() => applyPreset("exact")}
          >
            <div className="wb-mode-card-head">
              <ShieldCheck size={17} />
              <h3>{m.ptpn.presetExactTitle}</h3>
            </div>
            <p>{m.ptpn.presetExactDesc}</p>
          </button>

          <button
            type="button"
            disabled={busy}
            className={`wb-preset-card wb-preset-selectable ${isFastPreset ? "is-selected" : ""}`}
            onClick={() => applyPreset("fast")}
          >
            <div className="wb-mode-card-head">
              <Zap size={17} />
              <h3>{m.ptpn.presetFastTitle}</h3>
            </div>
            <p>{m.ptpn.presetFastDesc}</p>
          </button>

          <button
            type="button"
            disabled={busy}
            className={`wb-preset-card wb-preset-selectable ${isHuntPreset ? "is-selected" : ""}`}
            onClick={() => applyPreset("hunt")}
          >
            <div className="wb-mode-card-head">
              <Sparkles size={17} />
              <h3>{m.ptpn.presetHuntTitle}</h3>
            </div>
            <p>{m.ptpn.presetHuntDesc}</p>
          </button>
        </div>
      </section>

      {/* 3. Exploration Resource Budgets */}
      <section className="wb-panel">
        <h2>
          {m.ptpn.budgetHeading} <TermHelp term="state_classes" />
        </h2>
        <p className="wb-muted">{m.ptpn.budgetDesc}</p>
        <fieldset className="wb-fields" disabled={busy}>
          {(
            [
              [m.ptpn.stateLimitLabel, "maxStates", 100, 1_000_000],
              [m.ptpn.timeLimitLabel, "timeoutSecs", 0, 3_600],
              [m.ptpn.memLimitLabel, "maxMemoryMb", 0, 65_536],
            ] as const
          ).map(([label, key, min, max]) => (
            <label key={key}>
              <span>{label}</span>
              <input
                type="number"
                min={min}
                max={max}
                value={budget[key]}
                onChange={(e) =>
                  onBudgetChange({ ...budget, [key]: Number(e.target.value) })
                }
                onBlur={() => {
                  const value = budget[key];
                  const nonzeroMin =
                    key === "timeoutSecs" ? 5 : key === "maxMemoryMb" ? 64 : min;
                  const next =
                    min === 0 && value === 0
                      ? 0
                      : Math.max(nonzeroMin, Math.min(max, Math.round(value)));
                  if (next !== value) {
                    onBudgetChange({ ...budget, [key]: next });
                  }
                }}
              />
            </label>
          ))}
        </fieldset>
      </section>

      {/* 4. Advanced Formal Solver Options */}
      <details className="wb-panel wb-disclosure">
        <summary>{m.ptpn.advancedSolverDisclosure}</summary>
        <p className="wb-muted" style={{ marginTop: 8 }}>
          {m.ptpn.advancedSolverDesc}
        </p>
        <fieldset className="wb-fields" disabled={busy}>
          <label>
            <span>
              {s.ptpnSub.solverReductionLabel} <TermHelp term="reduction_pass" />
            </span>
            <select
              value={solverOptions.reduction}
              onChange={(e) =>
                onSolverOptionsChange({ ...solverOptions, reduction: e.target.value })
              }
            >
              <option value="none">{s.ptpnSub.solverRedNone}</option>
              <option value="upper-bound">{s.ptpnSub.solverRedUpper}</option>
              <option value="cone">{s.ptpnSub.solverRedCone}</option>
              <option value="symmetry">{s.ptpnSub.solverRedSym}</option>
              <option value="screen">{s.ptpnSub.solverRedScreen}</option>
            </select>
          </label>
          <label>
            <span>
              {s.ptpnSub.solverCanonLabel} <TermHelp term="zone_canonicalization" />
            </span>
            <select
              value={solverOptions.canonicalization}
              onChange={(e) =>
                onSolverOptionsChange({
                  ...solverOptions,
                  canonicalization: e.target.value,
                })
              }
            >
              <option value="equality">{s.ptpnSub.solverCanonEq}</option>
              <option value="max-lower">{s.ptpnSub.solverCanonMaxLower}</option>
              <option value="intersection">{s.ptpnSub.solverCanonInter}</option>
            </select>
          </label>
          <label>
            <span>{s.ptpnSub.solverHorizonLabel}</span>
            <input
              type="number"
              min={0}
              placeholder={s.ptpnSub.solverHorizonPlaceholder}
              value={solverOptions.horizon}
              onChange={(e) =>
                onSolverOptionsChange({ ...solverOptions, horizon: e.target.value })
              }
            />
          </label>
          <label>
            <span>{s.ptpnSub.solverRecoveryLabel}</span>
            <input
              type="number"
              min={0}
              placeholder="0"
              value={solverOptions.recoveryCost}
              onChange={(e) =>
                onSolverOptionsChange({ ...solverOptions, recoveryCost: e.target.value })
              }
            />
          </label>
          <label>
            <span>{s.ptpnSub.solverFocusModeLabel}</span>
            <select
              value={solverOptions.focusedMode}
              onChange={(e) =>
                onSolverOptionsChange({
                  ...solverOptions,
                  focusedMode: e.target.value as SolverOptionsState["focusedMode"],
                })
              }
            >
              <option value="none">{s.ptpnSub.solverFocusNone}</option>
              <option value="priority-wcrt">{s.ptpnSub.solverFocusPrio}</option>
              <option value="response-dominance">{s.ptpnSub.solverFocusDom}</option>
            </select>
          </label>
          {solverOptions.focusedMode !== "none" && (
            <label>
              <span>{s.ptpnSub.solverFocusTaskLabel}</span>
              <input
                list="wb-solver-task-ids"
                placeholder="Task ID"
                value={solverOptions.focusedTask}
                onChange={(e) =>
                  onSolverOptionsChange({ ...solverOptions, focusedTask: e.target.value })
                }
              />
            </label>
          )}
        </fieldset>

        <datalist id="wb-solver-task-ids">
          {(model?.tasks ?? []).map((t) => (
            <option key={t.id} value={t.id} />
          ))}
        </datalist>

        <div className="tm-check-row" style={{ marginTop: 12 }}>
          <label>
            <input
              type="checkbox"
              disabled={busy}
              checked={solverOptions.extrapolation}
              onChange={(e) =>
                onSolverOptionsChange({
                  ...solverOptions,
                  extrapolation: e.target.checked,
                })
              }
            />
            <span>{s.ptpnSub.solverExtrapToggle}</span>
            <TermHelp term="k_extrapolation" />
          </label>
          <label>
            <input
              type="checkbox"
              disabled={busy}
              checked={solverOptions.stopOnMiss}
              onChange={(e) =>
                onSolverOptionsChange({
                  ...solverOptions,
                  stopOnMiss: e.target.checked,
                })
              }
            />
            <span>{s.ptpnSub.solverStopMissToggle}</span>
          </label>
          <label>
            <input
              type="checkbox"
              disabled={busy}
              checked={solverOptions.certifyPeriodic}
              onChange={(e) =>
                onSolverOptionsChange({
                  ...solverOptions,
                  certifyPeriodic: e.target.checked,
                })
              }
            />
            <span>{s.ptpnSub.solverCertPeriodicToggle}</span>
            <TermHelp term="periodic_non_completion" />
          </label>
          <label>
            <input
              type="checkbox"
              disabled={busy}
              checked={solverOptions.checkMaxSuspension}
              onChange={(e) =>
                onSolverOptionsChange({
                  ...solverOptions,
                  checkMaxSuspension: e.target.checked,
                })
              }
            />
            <span>{s.ptpnSub.solverMaxSuspToggle}</span>
            <TermHelp term="continuous_suspension" />
          </label>
        </div>

        {solverOptions.checkMaxSuspension && (
          <fieldset className="wb-fields" style={{ marginTop: 10 }} disabled={busy}>
            <label>
              <span>{s.ptpnSub.solverSuspThreshLabel}</span>
              <input
                type="number"
                min={0}
                step="any"
                value={solverOptions.maxSuspensionThreshold}
                onChange={(e) =>
                  onSolverOptionsChange({
                    ...solverOptions,
                    maxSuspensionThreshold: e.target.value,
                  })
                }
              />
            </label>
            <label>
              <span>{s.ptpnSub.solverSuspTaskLabel}</span>
              <input
                list="wb-solver-task-ids"
                value={solverOptions.maxSuspensionTask}
                onChange={(e) =>
                  onSolverOptionsChange({
                    ...solverOptions,
                    maxSuspensionTask: e.target.value,
                  })
                }
              />
            </label>
          </fieldset>
        )}
      </details>

      <div className="wb-actions" style={{ justifyContent: "flex-end" }}>
        <button
          type="button"
          className="wb-button wb-primary"
          disabled={!canRun || busy}
          onClick={onRunVerification}
        >
          <CheckCircle2 size={15} /> {m.ptpn.runNowBtn}
        </button>
      </div>
    </div>
  );
}
