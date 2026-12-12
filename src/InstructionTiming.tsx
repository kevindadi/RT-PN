import { useState } from "react";
import { Plus, Trash2 } from "lucide-react";

import type { InstructionCostOverride } from "./binary/hardwareProfile";
import { useI18n } from "./i18n/context";
import { TermHelp } from "./i18n/TermHelp";
import type { ElfWorkflow } from "./types";

const CLASSES = [
  ["alu", "ALU / Logic (add, mov, cmp, ...)"],
  ["load", "Memory Load (ldr, ldrb, ldrh, ...)"],
  ["store", "Memory Store (str, strb, strh, ...)"],
  ["push-pop", "Stack Push / Pop"],
  ["ldm-stm", "Multi-register Load / Store (ldm, stm)"],
  ["branch", "Branch (b, bx, cbz, ...)"],
  ["call", "Function Call (bl, blx)"],
  ["return", "Function Return"],
  ["multiply", "Multiply (mul, mla, ...)"],
  ["divide", "Divide (sdiv, udiv)"],
  ["barrier", "Memory Barrier (dmb, dsb, isb)"],
  ["nop", "NOP"],
  ["other", "Unclassified / Fallback"],
] as const;

export function InstructionTiming({
  binary,
  overrides,
  disabled,
  onOverridesChange,
}: {
  binary: ElfWorkflow | null;
  overrides: InstructionCostOverride[];
  disabled?: boolean;
  onOverridesChange: (next: InstructionCostOverride[]) => void;
}) {
  const { m, s } = useI18n();
  const [classSel, setClassSel] = useState("load");
  const [mnemonic, setMnemonic] = useState("");
  const [minCycles, setMinCycles] = useState("2");
  const [maxCycles, setMaxCycles] = useState("3");

  const coverage = binary?.coverage;
  const maxClass = coverage?.classes[0]?.count || 1;

  const addOverride = () => {
    const min = Math.max(0, Math.round(Number(minCycles) || 0));
    const max = Math.max(min, Math.round(Number(maxCycles) || min));
    const cleanMnemonic = mnemonic.trim().toLowerCase();
    const kind: "class" | "mnemonic" = cleanMnemonic ? "mnemonic" : "class";
    const selector = cleanMnemonic || classSel;

    const filtered = overrides.filter(
      (item) => !(item.kind === kind && item.selector.toLowerCase() === selector),
    );
    onOverridesChange([...filtered, { kind, selector, min, max }]);
    setMnemonic("");
  };

  return (
    <div className="timing-editor">
      {coverage && (
        <div className="wb-panel" style={{ marginBottom: 14 }}>
          <div className="wb-panel-heading">
            <h3>{m.elf.coverageHeading}</h3>
            <TermHelp term="unknown_mnemonics" />
          </div>
          <dl className="wb-facts" style={{ marginBottom: 12 }}>
            <div>
              <dt>{s.elfSub.ovTotalInsn}</dt>
              <dd>{coverage.total_instructions.toLocaleString("en-US")}</dd>
            </div>
            <div>
              <dt>{s.elfSub.ovClassesPresent}</dt>
              <dd>{coverage.classes.length}</dd>
            </div>
            <div>
              <dt>{s.elfSub.ovUnknownCount}</dt>
              <dd className={coverage.unknown_mnemonics > 0 ? "wb-error-text" : undefined}>
                {coverage.unknown_mnemonics}
              </dd>
            </div>
          </dl>
          <div className="coverage-bars">
            {coverage.classes.map((row) => (
              <div key={row.class} className="coverage-row">
                <span className="mono">{row.class}</span>
                <div className="coverage-track">
                  <div
                    className="coverage-fill"
                    style={{ width: `${Math.max(2, (row.count / maxClass) * 100)}%` }}
                  />
                </div>
                <b className="mono">{row.count.toLocaleString("en-US")}</b>
              </div>
            ))}
          </div>
        </div>
      )}

      <div className="wb-fields">
        <label>
          <span>{s.elfSub.ovClassLabel}</span>
          <select
            disabled={disabled}
            value={classSel}
            onChange={(e) => setClassSel(e.target.value)}
          >
            {CLASSES.map(([val, label]) => (
              <option key={val} value={val}>
                {label}
              </option>
            ))}
          </select>
        </label>
        <label>
          <span>{s.elfSub.ovMnemonicLabel}</span>
          <input
            disabled={disabled}
            value={mnemonic}
            placeholder={s.elfSub.ovMnemonicPlaceholder}
            onChange={(e) => setMnemonic(e.target.value)}
          />
        </label>
        <label>
          <span>{s.elfSub.ovMinLabel}</span>
          <input
            type="number"
            min={0}
            disabled={disabled}
            value={minCycles}
            onChange={(e) => setMinCycles(e.target.value)}
          />
        </label>
        <label>
          <span>{s.elfSub.ovMaxLabel}</span>
          <input
            type="number"
            min={0}
            disabled={disabled}
            value={maxCycles}
            onChange={(e) => setMaxCycles(e.target.value)}
          />
        </label>
      </div>
      <div className="wb-actions" style={{ marginTop: 10 }}>
        <button type="button" className="wb-button" disabled={disabled} onClick={addOverride}>
          <Plus size={14} /> {s.elfSub.ovAddBtn}
        </button>
      </div>

      {overrides.length > 0 ? (
        <div className="tm-edge-list" style={{ marginTop: 12 }}>
          {overrides.map((ov, idx) => (
            <span key={`${ov.kind}-${ov.selector}-${idx}`} className="tm-edge-pill mono">
              {ov.kind}:{ov.selector} = [{ov.min}..{ov.max}] cy
              <button
                type="button"
                disabled={disabled}
                aria-label={`Remove ${ov.selector}`}
                onClick={() => onOverridesChange(overrides.filter((_, i) => i !== idx))}
              >
                <Trash2 size={12} />
              </button>
            </span>
          ))}
        </div>
      ) : (
        <p className="wb-muted" style={{ marginTop: 10 }}>
          {s.elfSub.ovEmptyHint}
        </p>
      )}
    </div>
  );
}
