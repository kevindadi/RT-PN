import { CodeStage } from "./CodeStage";
import { useI18n } from "./i18n/context";
import { TermHelp } from "./i18n/TermHelp";
import type { TaskMetricRow } from "./SchedulingResults";

export function VisualTimeline({
  tasks,
  timeUnit,
  rawDoc,
}: {
  tasks: TaskMetricRow[];
  timeUnit: string;
  rawDoc: string;
}) {
  const { m, s } = useI18n();
  const observedTasks = tasks.filter(
    (t) => t.observed !== false && (typeof t.wcrt === "number" || typeof t.deadline === "number"),
  );
  const maxScale = Math.max(
    1,
    ...observedTasks.map((t) => Math.max(t.wcrt ?? 0, t.deadline ?? 0)),
  );
  const unitLabel = timeUnit === "cycles" ? "cy" : timeUnit;

  return (
    <div className="wb-document">
      <section className="wb-panel">
        <div className="wb-panel-heading">
          <div>
            <h2>
              {m.ptpn.visualTimelineHeading}{" "}
              <TermHelp term="bcrt" /> <TermHelp term="wcrt" /> <TermHelp term="slack" />
            </h2>
            <p className="wb-muted">{m.ptpn.visualTimelineSubtitle}</p>
          </div>
        </div>

        {observedTasks.length > 0 ? (
          <div className="wb-envelope-list">
            {observedTasks.map((task, idx) => {
              const bcrt = Math.max(0, task.bcrt ?? 0);
              const wcrt = Math.max(bcrt, task.wcrt ?? 0);
              const deadline = task.deadline && task.deadline > 0 ? task.deadline : null;
              const missed = Boolean(
                task.deadline_missed || (deadline !== null && wcrt > deadline),
              );
              const startPct = Math.min(100, (bcrt / maxScale) * 100);
              const widthPct = Math.max(1.5, Math.min(100 - startPct, ((wcrt - bcrt) / maxScale) * 100));
              const zeroToBcrtPct = startPct;
              const deadlinePct =
                deadline !== null ? Math.min(100, (deadline / maxScale) * 100) : null;

              return (
                <div key={`${task.name ?? "task"}-${idx}`} className="wb-envelope-row">
                  <div className="wb-envelope-label">
                    <strong className="mono">{task.name ?? "task"}</strong>
                    <small className="wb-muted">
                      c{task.core ?? 0} | [{bcrt}, {wcrt}] {unitLabel}
                    </small>
                  </div>
                  <div className="wb-envelope-track">
                    {zeroToBcrtPct > 0 && (
                      <div
                        className="wb-envelope-lead"
                        style={{ width: `${zeroToBcrtPct}%` }}
                      />
                    )}
                    <div
                      className={`wb-envelope-window ${missed ? "is-missed" : ""}`}
                      style={{ left: `${startPct}%`, width: `${widthPct}%` }}
                      title={`[${bcrt}, ${wcrt}] ${unitLabel}`}
                    />
                    {deadlinePct !== null && (
                      <div
                        className="wb-envelope-deadline"
                        style={{ left: `${deadlinePct}%` }}
                        title={`Deadline: ${deadline} ${unitLabel}`}
                      />
                    )}
                  </div>
                  <div className="wb-envelope-meta mono">
                    {deadline !== null ? (
                      <span className={missed ? "wb-error-text" : "bin-delta-good"}>
                        D={deadline} ({missed ? s.ptpnSub.resMissed : `+${(deadline - wcrt).toFixed(0)}`})
                      </span>
                    ) : (
                      <span className="wb-muted">{wcrt} {unitLabel}</span>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        ) : (
          <p className="wb-muted">{s.ptpnSub.resNoTasks}</p>
        )}
      </section>

      {rawDoc && (
        <details className="wb-panel wb-disclosure">
          <summary>{m.ptpn.rawTimelineDisclosure}</summary>
          <div style={{ marginTop: 10 }}>
            <CodeStage doc={rawDoc} stageKey="spec-timeline" />
          </div>
        </details>
      )}
    </div>
  );
}
