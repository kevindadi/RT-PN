import { AlertCircle, AlertTriangle, Info } from "lucide-react";
import type { ModelDiagnostic } from "../model/systemModel";

export function ProblemsPanel({
  diagnostics,
  onSelectDiagnostic,
}: {
  diagnostics: ModelDiagnostic[];
  onSelectDiagnostic: (diag: ModelDiagnostic) => void;
}) {
  if (diagnostics.length === 0) return null;

  const errors = diagnostics.filter((d) => d.severity === "error").length;
  const warnings = diagnostics.filter((d) => d.severity === "warning").length;
  const hints = diagnostics.filter((d) => d.severity === "hint").length;

  return (
    <details className="tm-problems-panel" open={errors > 0 || warnings > 0}>
      <summary>
        <span>
          Model checks:{" "}
          {errors > 0 && <strong className="wb-error-text">{errors} error(s) </strong>}
          {warnings > 0 && <strong className="wb-warning">{warnings} warning(s) </strong>}
          {hints > 0 && <span className="wb-muted">{hints} hint(s)</span>}
        </span>
        <small className="wb-muted">Click an issue to jump to its task or stage</small>
      </summary>
      <ul className="tm-problems-list">
        {diagnostics.map((diag, idx) => (
          <li key={`${diag.code}-${diag.taskId ?? "sys"}-${idx}`}>
            <button
              type="button"
              className={`tm-problem-row tm-diag-${diag.severity}`}
              onClick={() => onSelectDiagnostic(diag)}
            >
              {diag.severity === "error" ? (
                <AlertCircle size={14} />
              ) : diag.severity === "warning" ? (
                <AlertTriangle size={14} />
              ) : (
                <Info size={14} />
              )}
              <code className="mono">{diag.code}</code>
              {diag.taskId && <strong className="mono">{diag.taskId}</strong>}
              <span>{diag.message}</span>
            </button>
          </li>
        ))}
      </ul>
    </details>
  );
}
