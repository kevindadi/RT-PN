import { useEffect, useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { Check, Copy, Download, RefreshCw } from "lucide-react";
import { modelExport, modelImportText } from "../api";
import { serializeRtslPreview, type SystemModel } from "../model/systemModel";

type SourceFormat = "rtsl" | "json" | "dot";

export function SourceView({
  model,
  modelVersion,
  disabled,
  onApplyModel,
}: {
  model: SystemModel;
  modelVersion: number;
  disabled?: boolean;
  onApplyModel: (next: SystemModel) => void;
}) {
  const [format, setFormat] = useState<SourceFormat>("rtsl");
  const [text, setText] = useState(() => serializeRtslPreview(model));
  const [textEdited, setTextEdited] = useState(false);
  const [note, setNote] = useState("");
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    let active = true;
    setError("");
    if (format === "rtsl") {
      setText(serializeRtslPreview(model));
      setTextEdited(false);
    }
    setLoading(true);
    modelExport(model, format)
      .then((rendered) => {
        if (active) {
          setText(rendered);
          setTextEdited(false);
        }
      })
      .catch((reason) => {
        if (active && format !== "rtsl") {
          setError(String(reason));
        }
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [model, modelVersion, format]);

  const applyToModel = async () => {
    setError("");
    setNote("");
    try {
      const parsed = await modelImportText(text, format, model.name);
      onApplyModel({
        ...parsed,
        origin: {
          ...model.origin,
          kind: format,
        },
      });
      setTextEdited(false);
      setNote(`Applied ${format.toUpperCase()} edits to the task model.`);
    } catch (reason) {
      setError(String(reason));
    }
  };

  const exportFile = async () => {
    setError("");
    setNote("");
    try {
      const ext = format === "json" ? "json" : format === "dot" ? "dot" : "rtsl";
      const target = await save({
        defaultPath: `${model.name || "system"}.${ext}`,
        filters: [{ name: format.toUpperCase(), extensions: [ext] }],
      });
      if (!target) return;
      await modelExport(model, format, target);
      setNote(`Exported ${target}`);
    } catch (reason) {
      setError(String(reason));
    }
  };

  return (
    <div className="tm-source-editor">
      <div className="tm-toolbar">
        <div className="wb-subnav wb-subnav-inline" role="tablist" aria-label="Model text format">
          {(
            [
              ["rtsl", "RTSL v1"],
              ["json", "TDG JSON"],
              ["dot", "Graphviz DOT"],
            ] as const
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={format === id}
              aria-current={format === id ? "page" : undefined}
              onClick={() => setFormat(id)}
            >
              {label}
            </button>
          ))}
        </div>

        <div className="tm-toolbar-right wb-actions">
          {loading && <RefreshCw size={14} className="spin" />}
          <button
            type="button"
            className="wb-button wb-quiet"
            onClick={() => {
              void navigator.clipboard.writeText(text);
              setNote("Copied source to clipboard.");
            }}
          >
            <Copy size={14} /> Copy
          </button>
          <button
            type="button"
            className="wb-button"
            disabled={disabled}
            onClick={() => void exportFile()}
          >
            <Download size={14} /> Export {format.toUpperCase()}
          </button>
          <button
            type="button"
            className="wb-button wb-primary"
            disabled={disabled || !textEdited}
            onClick={() => void applyToModel()}
          >
            <Check size={14} /> Apply edits to model
          </button>
        </div>
      </div>

      {format === "dot" && (
        <p className="tm-field-hint">
          DOT convention: graph attrs <code>cpus=</code>, <code>policy=</code>, <code>time_unit=</code>; node attrs{" "}
          <code>kind=</code>, <code>core=</code>, <code>allowed_cores=</code>, <code>prio=</code>, <code>period=</code>,{" "}
          <code>deadline=</code>, <code>locks=</code>, <code>time=&quot;min,max; ...&quot;</code>, <code>start=</code>,{" "}
          <code>end=</code>.
        </p>
      )}
      {error && <p className="wb-error-text" role="alert">{error}</p>}
      {note && <p className="wb-muted" role="status">{note}</p>}

      <textarea
        className="tm-code-textarea mono"
        spellCheck={false}
        disabled={disabled}
        value={text}
        onChange={(e) => {
          setText(e.target.value);
          setTextEdited(true);
        }}
      />
    </div>
  );
}
