import { AlertTriangle, Lock } from "lucide-react";
import type { TaskSpec, TimeUnit, TimingSegment } from "../model/systemModel";

export function SegmentEditor({
  task,
  timeUnit,
  deterministicOnly,
  disabled,
  onChangeSegments,
  onSwitchToManualSplit,
}: {
  task: TaskSpec;
  timeUnit: TimeUnit;
  deterministicOnly: boolean;
  disabled?: boolean;
  onChangeSegments: (segments: TimingSegment[]) => void;
  onSwitchToManualSplit?: () => void;
}) {
  const unitLabel = timeUnit === "cycles" ? "cy" : timeUnit;
  const isElfUnsplitWithLocks =
    task.timing.kind === "elf2tdg" &&
    task.locks.length > 0 &&
    task.timing.split === "whole";

  const updateBound = (index: number, bound: "min" | "max", raw: string) => {
    const trimmed = raw.trim();
    const parsed = trimmed === "" ? null : Number(trimmed);
    const val = parsed !== null && Number.isFinite(parsed) ? parsed : null;
    const next = task.segments.map((seg, idx) => {
      if (idx !== index) return seg;
      if (deterministicOnly && val !== null) {
        return { ...seg, min: val, max: val };
      }
      if (bound === "min") {
        const nextMax =
          val !== null && seg.max !== null && seg.max < val ? val : seg.max;
        return { ...seg, min: val, max: nextMax };
      }
      return { ...seg, max: val };
    });
    onChangeSegments(next);
  };

  const updateSegmentMeta = (
    index: number,
    patch: Partial<Pick<TimingSegment, "preemptible" | "priority">>,
  ) => {
    const next = task.segments.map((seg, idx) =>
      idx === index ? { ...seg, ...patch } : seg,
    );
    onChangeSegments(next);
  };

  return (
    <div className="tm-segment-editor">
      <div className="tm-section-subhead">
        <span>
          Execution segments ({task.segments.length} = 2 * {task.locks.length} locks + 1)
        </span>
        <small>{unitLabel}</small>
      </div>

      {isElfUnsplitWithLocks && (
        <div className="tm-inline-warn" role="status">
          <AlertTriangle size={14} />
          <div>
            <strong>Unsplit ELF lock timing (split: whole)</strong>
            <p>
              Critical-section bounds default to 0 {unitLabel} until elf2tdg splits
              lock events. Analysis is permitted, but PIP/PCP/SRP blocking is optimistic.
            </p>
            {onSwitchToManualSplit && (
              <button
                type="button"
                className="wb-button wb-quiet tm-mini-btn"
                disabled={disabled}
                onClick={onSwitchToManualSplit}
              >
                Refine segments manually
              </button>
            )}
          </div>
        </div>
      )}

      <div className="tm-segment-chain">
        {task.segments.map((seg, idx) => {
          const isCritical = seg.label.startsWith("cs:") || seg.label.includes("hold:");
          const heldSpin = task.locks.some(
            (lock) => lock.startsWith("spin") && seg.label.includes(lock),
          );
          const pending = seg.min === null || seg.max === null;
          const invalid =
            seg.min !== null && seg.max !== null && (seg.min < 0 || seg.max < seg.min);

          return (
            <div
              key={`${idx}-${seg.label}`}
              className={[
                "tm-segment-row",
                isCritical ? "tm-segment-critical" : "",
                heldSpin ? "tm-segment-spin" : "",
                pending ? "tm-segment-pending" : "",
                invalid ? "tm-segment-invalid" : "",
              ]
                .filter(Boolean)
                .join(" ")}
            >
              <div className="tm-segment-label" title={seg.label}>
                {isCritical && <Lock size={12} />}
                <span className="mono">{seg.label}</span>
                {heldSpin && <em className="tm-badge tm-badge-spin">non-preempt</em>}
              </div>
              <div className="tm-segment-inputs">
                <input
                  type="number"
                  min={0}
                  step="any"
                  aria-label={`Segment ${seg.label} min`}
                  placeholder="min"
                  disabled={disabled}
                  value={seg.min ?? ""}
                  onChange={(e) => updateBound(idx, "min", e.target.value)}
                />
                <span className="tm-range-sep">..</span>
                <input
                  type="number"
                  min={0}
                  step="any"
                  aria-label={`Segment ${seg.label} max`}
                  placeholder="max"
                  disabled={disabled || deterministicOnly}
                  value={seg.max ?? ""}
                  onChange={(e) => updateBound(idx, "max", e.target.value)}
                />
                <select
                  className="tm-seg-preempt"
                  aria-label={`Segment ${seg.label} preemption`}
                  title="Per-segment preemption override (v2.0)"
                  disabled={disabled}
                  value={
                    seg.preemptible === true
                      ? "true"
                      : seg.preemptible === false
                        ? "false"
                        : "auto"
                  }
                  onChange={(e) =>
                    updateSegmentMeta(idx, {
                      preemptible:
                        e.target.value === "true"
                          ? true
                          : e.target.value === "false"
                            ? false
                            : undefined,
                    })
                  }
                >
                  <option value="auto">preempt: auto</option>
                  <option value="true">T_S (preempt)</option>
                  <option value="false">T_NS (non-preempt)</option>
                </select>
                <input
                  type="number"
                  className="tm-seg-prio"
                  aria-label={`Segment ${seg.label} priority override`}
                  title="Optional per-segment priority override (v2.0)"
                  placeholder="prio"
                  disabled={disabled}
                  value={seg.priority ?? ""}
                  onChange={(e) => {
                    const raw = e.target.value.trim();
                    const parsed = raw === "" ? undefined : Number(raw);
                    updateSegmentMeta(idx, {
                      priority:
                        parsed !== undefined && Number.isFinite(parsed)
                          ? Math.round(parsed)
                          : undefined,
                    });
                  }}
                />
              </div>
            </div>
          );
        })}
      </div>
      {deterministicOnly && (
        <p className="tm-field-hint">
          LLF requires deterministic execution times (min = max is enforced automatically).
        </p>
      )}
    </div>
  );
}
