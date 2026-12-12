import { X } from "lucide-react";
import { useI18n } from "./i18n/context";

export function WorkflowGuide({ onClose }: { onClose: () => void }) {
  const { m } = useI18n();
  return (
    <div className="guide-overlay" onClick={onClose}>
      <div
        className="guide-dialog wb-guide"
        role="dialog"
        aria-modal="true"
        aria-labelledby="workflow-guide-title"
        onClick={(event) => event.stopPropagation()}
      >
        <div className="wb-panel-heading">
          <h2 id="workflow-guide-title">{m.guide.title}</h2>
          <button
            type="button"
            className="wb-button wb-icon"
            onClick={onClose}
            aria-label={m.common.close}
          >
            <X size={18} />
          </button>
        </div>
        <div className="guide-grid">
          <section className="wb-panel">
            <h2>{m.guide.ptpnHeading}</h2>
            <ol className="guide-steps">
              {m.guide.ptpnSteps.map((step, index) => (
                <li key={index}>
                  <strong>{step.bold}</strong> {step.text}
                </li>
              ))}
            </ol>
          </section>
          <section className="wb-panel">
            <h2>{m.guide.elfHeading}</h2>
            <ol className="guide-steps">
              {m.guide.elfSteps.map((step, index) => (
                <li key={index}>
                  <strong>{step.bold}</strong> {step.text}
                </li>
              ))}
            </ol>
          </section>
        </div>
      </div>
    </div>
  );
}
