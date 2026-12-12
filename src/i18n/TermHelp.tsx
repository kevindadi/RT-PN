import { useState } from "react";
import { CircleHelp, X } from "lucide-react";
import { GLOSSARY, type GlossaryKey } from "./glossary";
import { useI18n } from "./context";

export function TermHelp({
  term,
  label,
}: {
  term: GlossaryKey;
  label?: string;
}) {
  const { locale } = useI18n();
  const [open, setOpen] = useState(false);
  const entry = GLOSSARY[term]?.[locale];
  if (!entry) return label ? <span>{label}</span> : null;

  return (
    <span className="term-help-wrap">
      {label && <span className="term-help-label">{label}</span>}
      <button
        type="button"
        className="term-help-trigger"
        aria-label={entry.title}
        aria-expanded={open}
        title={`${entry.title}\n${entry.plain}`}
        onClick={(e) => {
          e.stopPropagation();
          e.preventDefault();
          setOpen((prev) => !prev);
        }}
      >
        <CircleHelp size={13} aria-hidden="true" />
      </button>
      {open && (
        <span
          className="term-help-popover"
          role="dialog"
          aria-label={entry.title}
          onClick={(e) => e.stopPropagation()}
        >
          <span className="term-help-head">
            <strong>{entry.title}</strong>
            <button
              type="button"
              className="term-help-close"
              aria-label="Close"
              onClick={(e) => {
                e.stopPropagation();
                setOpen(false);
              }}
            >
              <X size={13} />
            </button>
          </span>
          <span className="term-help-plain">{entry.plain}</span>
          <span className="term-help-tip">
            <em>{locale === "zh" ? "工程提示：" : "Tip: "}</em>
            {entry.tip}
          </span>
        </span>
      )}
    </span>
  );
}
