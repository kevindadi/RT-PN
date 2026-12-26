//! Step 3 (Verdict & Benchmark) panels for the Scheduling Pipeline (PTPN):
//! - Verdict Banner, KPI strip, Per-Task BCRT/WCRT/Slack Table with expandable
//!   `R = Q + C + S` stacked decomposition, Continuous Suspension, Chains & Run History Diff
//! - Visual Response-Time Envelopes vs. Deadlines (`Timing Windows`)
//! - Parallel 11-Policy Benchmark Sweep, `ptpn inspect` restatement, and Formal Semantics

use std::collections::HashSet;

use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::Sizable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rt_pn_core::cli::{self, PolicySweepRow};
use rt_pn_core::project::AnalysisPayload;
use rt_pn_core::system_model;
use serde_json::Value;

use crate::model_store::RunSnapshot;
use crate::theme;

/// Render Step 3a: Verdict Banner, KPIs, Per-Task WCRT Table + Decomposition, Chains & Run Diff.
#[allow(clippy::too_many_arguments)]
pub fn render_verdict_and_wcrt(
    payload: Option<&AnalysisPayload>,
    expanded_tasks: &HashSet<String>,
    run_history: &[RunSnapshot],
    show_run_diff: bool,
    on_toggle_expand: impl Fn(String, &mut Window, &mut App) + Clone + 'static,
    on_jump_task: impl Fn(String, &mut Window, &mut App) + Clone + 'static,
    on_replay_witness: impl Fn(String, &mut Window, &mut App) + Clone + 'static,
    on_open_benchmark: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_open_solver: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_toggle_run_diff: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let Some(pay) = payload else {
        return div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .text_sm()
            .text_color(theme::text_muted())
            .child("Click 'Run Verification' in the top bar (or Step 2) to verify schedulability and deadlocks.")
            .into_any_element();
    };

    let res = &pay.result;
    let sched = res.metrics.get("schedulable").and_then(Value::as_bool);
    let deadlocks = res
        .metrics
        .get("deadlock_states")
        .and_then(Value::as_array)
        .map(|a| a.len())
        .unwrap_or(0);
    let time_unit = res
        .metrics
        .get("time_unit")
        .and_then(Value::as_str)
        .unwrap_or("ms");

    let (verdict_title, v_col, v_bg) = if res.canceled {
        ("Verification Canceled", theme::accent_amber(), theme::tint_amber())
    } else if !res.ok {
        ("Verification Failed", theme::accent_red(), theme::tint_red())
    } else if deadlocks > 0 {
        (
            "Reachable Deadlock Found",
            theme::accent_red(),
            theme::tint_red(),
        )
    } else if sched == Some(false) {
        (
            "Unschedulable (Deadline Miss Detected)",
            theme::accent_red(),
            theme::tint_red(),
        )
    } else if res.partial {
        (
            "Verification Inconclusive (Exploration Budget Reached)",
            theme::accent_amber(),
            theme::tint_amber(),
        )
    } else if sched == Some(true) {
        (
            "Verified: Schedulable & Deadlock-Free",
            theme::accent_green(),
            theme::tint_green(),
        )
    } else {
        (
            "Verified: No Reachable Deadlock Found",
            theme::accent_green(),
            theme::tint_green(),
        )
    };

    let on_replay_dead = on_replay_witness.clone();
    let has_deadlock_trace = pay.deadlock_trace.is_some();

    let banner = div()
        .p_4()
        .rounded_lg()
        .bg(v_bg)
        .border_1()
        .border_color(v_col)
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_base()
                        .font_weight(FontWeight::BOLD)
                        .text_color(v_col)
                        .child(verdict_title),
                )
                .when(!res.error.trim().is_empty(), |d| {
                    d.child(
                        div()
                            .text_xs()
                            .text_color(theme::text_primary())
                            .child(res.error.clone()),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .when(has_deadlock_trace, |d| {
                    d.child(
                        Button::new("verdict-replay-dead")
                            .small()
                            .with_variant(ButtonVariant::Primary)
                            .label("Replay Deadlock Trace ->")
                            .on_click(move |_, window, cx| {
                                on_replay_dead("deadlock".to_string(), window, cx);
                            }),
                    )
                })
                .when(res.partial, |d| {
                    d.child(
                        Button::new("verdict-inc-budget")
                            .small()
                            .outline()
                            .label("Increase Budget / Preset")
                            .on_click(on_open_solver),
                    )
                })
                .child(
                    Button::new("verdict-cmp-policies")
                        .small()
                        .outline()
                        .label("Compare All Policies")
                        .on_click(on_open_benchmark),
                ),
        );

    let tasks_arr = res
        .metrics
        .get("tasks")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let miss_count = tasks_arr
        .iter()
        .filter(|t| t.get("deadline_missed").and_then(Value::as_bool).unwrap_or(false))
        .count();
    let peak_clocks = res
        .metrics
        .get("peak_clock_dim")
        .and_then(Value::as_u64)
        .map(|v| format!("{v} clocks"))
        .unwrap_or_else(|| "-".to_string());

    let kpis = div()
        .w_full()
        .grid()
        .grid_cols(5)
        .gap_3()
        .child(kpi_box(
            "Explored State Classes",
            format!("{}", res.scg.nodes.len()),
            theme::accent_cyan(),
        ))
        .child(kpi_box(
            "Proven Deadline Misses",
            format!("{miss_count}"),
            if miss_count > 0 {
                theme::accent_red()
            } else {
                theme::accent_green()
            },
        ))
        .child(kpi_box(
            "Deadlock States",
            format!("{deadlocks}"),
            if deadlocks > 0 {
                theme::accent_red()
            } else {
                theme::accent_green()
            },
        ))
        .child(kpi_box(
            "Solver Duration",
            format!("{} ms", res.elapsed_ms),
            theme::text_primary(),
        ))
        .child(kpi_box("Peak DBM Clocks", peak_clocks, theme::text_secondary()));

    // Per-Task WCRT Table + Expandable R = Q + C + S Decomposition
    let mut task_rows = div().flex().flex_col().gap_1p5();
    for (ti, t) in tasks_arr.iter().enumerate() {
        let name = t.get("name").and_then(Value::as_str).unwrap_or("-").to_string();
        let core = t.get("core").and_then(Value::as_i64).unwrap_or(0);
        let bcrt = t.get("bcrt").and_then(Value::as_f64);
        let wcrt = t.get("wcrt").and_then(Value::as_f64);
        let deadline = t.get("deadline").and_then(Value::as_f64);
        let slack = t.get("slack").and_then(Value::as_f64);
        let missed = t.get("deadline_missed").and_then(Value::as_bool).unwrap_or(false);
        let exact = t.get("wcrt_exact").and_then(Value::as_bool).unwrap_or(false);
        let verdict = t
            .get("verdict")
            .and_then(Value::as_str)
            .unwrap_or(if missed { "Missed" } else { "Meets" });
        let is_expanded = expanded_tasks.contains(&name);

        let name_jump = name.clone();
        let name_exp = name.clone();
        let cb_jump = on_jump_task.clone();
        let cb_exp = on_toggle_expand.clone();
        let cb_rep_w = on_replay_witness.clone();
        let cb_rep_nc = on_replay_witness.clone();

        let has_w_trace = t
            .get("worst_case_trace")
            .and_then(Value::as_array)
            .is_some_and(|a| !a.is_empty());
        let has_noncomp = t.get("periodic_non_completion").is_some();

        let mut row_box = div()
            .rounded_md()
            .bg(if missed {
                theme::tint_red()
            } else {
                theme::bg_elevated()
            })
            .border_1()
            .border_color(if missed {
                theme::accent_red()
            } else {
                theme::border_subtle()
            })
            .flex()
            .flex_col()
            .child(
                div()
                    .px_3()
                    .py_2()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .text_xs()
                    .child(
                        Button::new(SharedString::from(format!("vt-jump-{ti}")))
                            .xsmall()
                            .ghost()
                            .label(name.clone())
                            .on_click(move |_, window, cx| {
                                cb_jump(name_jump.clone(), window, cx);
                            }),
                    )
                    .child(
                        div()
                            .w(px(46.0))
                            .text_color(theme::core_color(core))
                            .child(format!("c{core}")),
                    )
                    .child(
                        div()
                            .w(px(76.0))
                            .text_color(theme::text_secondary())
                            .child(
                                bcrt.map(|v| format!("{v:.1} {time_unit}"))
                                    .unwrap_or_else(|| "-".to_string()),
                            ),
                    )
                    .child(
                        div()
                            .w(px(120.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(if missed {
                                theme::accent_red()
                            } else {
                                theme::accent_cyan()
                            })
                            .child(
                                wcrt.map(|v| {
                                    format!(
                                        "{v:.1} {time_unit}{}",
                                        if exact { " (Exact)" } else { "" }
                                    )
                                })
                                .unwrap_or_else(|| "-".to_string()),
                            ),
                    )
                    .child(
                        div()
                            .w(px(80.0))
                            .text_color(theme::text_secondary())
                            .child(
                                deadline
                                    .map(|v| format!("D={v:.1}"))
                                    .unwrap_or_else(|| "-".to_string()),
                            ),
                    )
                    .child(
                        div()
                            .w(px(82.0))
                            .text_color(if missed {
                                theme::accent_red()
                            } else {
                                theme::accent_green()
                            })
                            .child(
                                slack
                                    .map(|v| format!("{v:+.1}"))
                                    .unwrap_or_else(|| "-".to_string()),
                            ),
                    )
                    .child(
                        div()
                            .w(px(78.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if missed {
                                theme::accent_red()
                            } else {
                                theme::accent_green()
                            })
                            .child(verdict.to_string()),
                    )
                    .child(
                        Button::new(SharedString::from(format!("vt-exp-{ti}")))
                            .xsmall()
                            .outline()
                            .label(if is_expanded { "Hide" } else { "Breakdown" })
                            .on_click(move |_, window, cx| {
                                cb_exp(name_exp.clone(), window, cx);
                            }),
                    ),
            );

        if is_expanded {
            let q_wait = t
                .get("initial_wait")
                .or_else(|| t.pointer("/decomposition/queue_delay"))
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let service = t
                .get("wcet")
                .or_else(|| t.pointer("/decomposition/service_time"))
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let preempt = t
                .get("interference")
                .or_else(|| t.pointer("/decomposition/preemption_delay"))
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let block = t
                .get("blocking")
                .or_else(|| t.pointer("/decomposition/blocking_delay"))
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let spin = t.get("spin_wait").and_then(Value::as_f64).unwrap_or(0.0);
            let total = (q_wait + service + preempt + block + spin).max(wcrt.unwrap_or(1.0)).max(1.0);
            let prempts = t.get("preemptions").and_then(Value::as_i64).unwrap_or(0);
            let susp_info = t.get("max_continuous_suspension").map(|s| {
                let lb = s.get("lb").and_then(Value::as_f64).unwrap_or(0.0);
                let ub = s.get("ub").and_then(Value::as_f64).unwrap_or(0.0);
                let sv = s.get("verdict").and_then(Value::as_str).unwrap_or("info");
                format!("Continuous suspension ({sv}): [{lb:.1}, {ub:.1}] {time_unit}")
            });
            let name_w = name.clone();
            let name_nc = name.clone();

            let bar = canvas(
                |_bounds, _window, _cx| {},
                move |bounds, _, window, _cx| {
                    let w = f32::from(bounds.size.width).max(1.0);
                    let segs = [
                        (q_wait, theme::accent_violet()),
                        (service, theme::accent_cyan()),
                        (preempt, theme::accent_amber()),
                        (block + spin, theme::accent_red()),
                    ];
                    let mut x = 0.0f32;
                    for (val, col) in segs {
                        if val <= 0.0 {
                            continue;
                        }
                        let sw = ((val / total) as f32 * w).max(2.0);
                        let rect = Bounds::new(
                            point(bounds.origin.x + px(x), bounds.origin.y),
                            size(px(sw.min(w - x)), bounds.size.height),
                        );
                        window.paint_quad(fill(rect, theme::hsla_from(col)));
                        x += sw;
                    }
                },
            )
            .w_full()
            .h(px(14.0));

            row_box = row_box.child(
                div()
                    .px_3()
                    .py_2p5()
                    .border_t_1()
                    .border_color(theme::border_subtle())
                    .bg(theme::bg_panel())
                    .flex()
                    .flex_col()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::text_primary())
                                    .child(format!(
                                        "R = Q + C + S Decomposition · Preemptions: {prempts}"
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .when(has_w_trace, |d| {
                                        d.child(
                                            Button::new(SharedString::from(format!("vt-rep-w-{ti}")))
                                                .xsmall()
                                                .with_variant(ButtonVariant::Primary)
                                                .label("Replay WCRT Witness")
                                                .on_click(move |_, window, cx| {
                                                    cb_rep_w(format!("wcrt:{name_w}"), window, cx);
                                                }),
                                        )
                                    })
                                    .when(has_noncomp, |d| {
                                        d.child(
                                            Button::new(SharedString::from(format!("vt-rep-nc-{ti}")))
                                                .xsmall()
                                                .outline()
                                                .label("Replay Periodic Non-Completion")
                                                .on_click(move |_, window, cx| {
                                                    cb_rep_nc(
                                                        format!("noncomp:{name_nc}"),
                                                        window,
                                                        cx,
                                                    );
                                                }),
                                        )
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(14.0))
                            .rounded_sm()
                            .overflow_hidden()
                            .bg(theme::bg_canvas())
                            .child(bar),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_3()
                            .child(legend_item("Queue (Q)", format!("{q_wait:.1}"), theme::accent_violet()))
                            .child(legend_item("Service (C)", format!("{service:.1}"), theme::accent_cyan()))
                            .child(legend_item("Preempt / Int", format!("{preempt:.1}"), theme::accent_amber()))
                            .child(legend_item(
                                "Lock / Spin",
                                format!("{:.1}", block + spin),
                                theme::accent_red(),
                            )),
                    )
                    .when_some(susp_info, |d, info| {
                        d.child(div().text_color(theme::accent_amber()).child(info))
                    }),
            );
        }

        task_rows = task_rows.child(row_box);
    }

    // End-to-End Chains Table (when metrics.chains is present)
    let chains_arr = res
        .metrics
        .get("chains")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut chain_rows = div().flex().flex_col().gap_1();
    for (ci, ch) in chains_arr.iter().enumerate() {
        let cid = ch
            .get("id")
            .or_else(|| ch.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("-")
            .to_string();
        let seq = ch
            .get("tasks")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(" -> ")
            })
            .unwrap_or_default();
        let wcrt = ch.get("wcrt").and_then(Value::as_f64);
        let dl = ch.get("deadline").and_then(Value::as_f64);
        let missed = ch.get("deadline_missed").and_then(Value::as_bool).unwrap_or(false);
        let cb_ch = on_replay_witness.clone();
        let cid_click = cid.clone();
        chain_rows = chain_rows.child(
            div()
                .px_3()
                .py_1p5()
                .rounded_sm()
                .bg(theme::bg_elevated())
                .flex()
                .items_center()
                .justify_between()
                .text_xs()
                .child(div().w(px(120.0)).font_weight(FontWeight::BOLD).text_color(theme::text_primary()).child(cid))
                .child(div().flex_1().text_color(theme::text_secondary()).child(seq))
                .child(div().w(px(90.0)).text_color(if missed { theme::accent_red() } else { theme::accent_cyan() }).child(
                    wcrt.map(|v| format!("{v:.1} {time_unit}")).unwrap_or_else(|| "-".into()),
                ))
                .child(div().w(px(80.0)).text_color(theme::text_muted()).child(
                    dl.map(|v| format!("D={v:.1}")).unwrap_or_else(|| "-".into()),
                ))
                .child(
                    Button::new(SharedString::from(format!("ch-rep-{ci}")))
                        .xsmall()
                        .outline()
                        .label("Replay")
                        .on_click(move |_, window, cx| {
                            cb_ch(format!("chain:{cid_click}"), window, cx);
                        }),
                ),
        );
    }

    // Run History & Model Diff Section
    let mut history_box = div()
        .p_4()
        .rounded_lg()
        .bg(theme::bg_panel())
        .border_1()
        .border_color(theme::border_subtle())
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::text_primary())
                        .child(format!("Run History ({})", run_history.len())),
                )
                .when(run_history.len() >= 2, |d| {
                    d.child(
                        Button::new("verdict-run-diff")
                            .xsmall()
                            .outline()
                            .label(if show_run_diff {
                                "Hide Last 2 Runs Diff"
                            } else {
                                "Compare Last 2 Runs & Model Changes"
                            })
                            .on_click(on_toggle_run_diff),
                    )
                }),
        );

    for snap in run_history.iter().take(6) {
        history_box = history_box.child(
            div()
                .px_2p5()
                .py_1()
                .rounded_sm()
                .bg(theme::bg_elevated())
                .flex()
                .items_center()
                .justify_between()
                .text_xs()
                .child(
                    div()
                        .text_color(theme::text_primary())
                        .child(format!(
                            "#{} · {} · policy={} · {} states · {} ms",
                            snap.id, snap.timestamp, snap.policy, snap.states, snap.elapsed_ms
                        )),
                )
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(match snap.verdict_label() {
                            "Verified" => theme::accent_green(),
                            "Deadlock" | "Unschedulable" | "Failed" => theme::accent_red(),
                            _ => theme::accent_amber(),
                        })
                        .child(snap.verdict_label()),
                ),
        );
    }

    if show_run_diff && run_history.len() >= 2 {
        let curr = &run_history[0];
        let prev = &run_history[1];
        let model_diffs = match (&prev.model_snapshot, &curr.model_snapshot) {
            (Some(a), Some(b)) => system_model::diff_system_models(a, b),
            _ => Vec::new(),
        };
        let mut diff_card = div()
            .p_3()
            .rounded_md()
            .bg(theme::bg_canvas())
            .border_1()
            .border_color(theme::border_strong())
            .flex()
            .flex_col()
            .gap_1p5()
            .text_xs()
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme::accent_cyan())
                    .child(format!(
                        "RUN COMPARISON: #{} ({}) -> #{} ({})",
                        prev.id, prev.model_name, curr.id, curr.model_name
                    )),
            )
            .child(
                div()
                    .text_color(theme::text_secondary())
                    .child(format!(
                        "Verdict: {} -> {} | States: {} -> {} (budget {}->{}) | Exact: {}->{} | Truncated: {}->{} | Tie: {}->{} | {}ms -> {}ms",
                        prev.verdict_label(),
                        curr.verdict_label(),
                        prev.states,
                        curr.states,
                        prev.max_states_budget,
                        curr.max_states_budget,
                        prev.exact,
                        curr.exact,
                        prev.truncated,
                        curr.truncated,
                        prev.tie,
                        curr.tie,
                        prev.elapsed_ms,
                        curr.elapsed_ms
                    )),
            );
        if !model_diffs.is_empty() {
            for line in model_diffs {
                diff_card = diff_card.child(div().text_color(theme::accent_amber()).child(line));
            }
        }
        for (task, &cw) in &curr.task_wcrt {
            let pw = prev.task_wcrt.get(task).copied();
            let delta = pw.map(|p| cw - p).unwrap_or(0.0);
            diff_card = diff_card.child(
                div()
                    .text_color(if delta > 0.01 {
                        theme::accent_red()
                    } else if delta < -0.01 {
                        theme::accent_green()
                    } else {
                        theme::text_secondary()
                    })
                    .child(format!(
                        "WCRT {task}: {} -> {cw:.1} ({delta:+.1})",
                        pw.map(|p| format!("{p:.1}")).unwrap_or_else(|| "-".into())
                    )),
            );
        }
        history_box = history_box.child(diff_card);
    }

    div()
        .id("verdict-scroll")
        .size_full()
        .min_w_0()
        .overflow_y_scroll()
        .overflow_x_hidden()
        .p_4()
        .flex()
        .flex_col()
        .gap_4()
        .child(banner)
        .child(kpis)
        .child(
            div()
                .p_4()
                .rounded_lg()
                .bg(theme::bg_panel())
                .border_1()
                .border_color(theme::border_subtle())
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::text_primary())
                        .child("Per-Task Response Times (BCRT / WCRT) & Deadline Slack"),
                )
                .child(task_rows),
        )
        .when(!chains_arr.is_empty(), |this| {
            this.child(
                div()
                    .p_4()
                    .rounded_lg()
                    .bg(theme::bg_panel())
                    .border_1()
                    .border_color(theme::border_subtle())
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::text_primary())
                            .child("End-to-End Task Chains"),
                    )
                    .child(chain_rows),
            )
        })
        .when(!run_history.is_empty(), |this| this.child(history_box))
        .into_any_element()
}

/// Render Step 3b: Visual Response-Time Envelopes vs Deadlines + Raw ASCII Timeline disclosure.
pub fn render_timing_windows(
    payload: Option<&AnalysisPayload>,
    show_ascii: bool,
    on_toggle_ascii: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let Some(pay) = payload else {
        return div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .text_sm()
            .text_color(theme::text_muted())
            .child("Run verification to inspect response-time envelopes against deadlines.")
            .into_any_element();
    };
    let tasks = pay
        .result
        .metrics
        .get("tasks")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let unit = pay
        .result
        .metrics
        .get("time_unit")
        .and_then(Value::as_str)
        .unwrap_or("ms");

    let mut scale_max = 1.0f64;
    for t in &tasks {
        for k in ["wcrt", "deadline", "period"] {
            if let Some(v) = t.get(k).and_then(Value::as_f64) {
                scale_max = scale_max.max(v);
            }
        }
    }

    let mut rows = div().flex().flex_col().gap_2p5();
    for t in &tasks {
        let name = t.get("name").and_then(Value::as_str).unwrap_or("-").to_string();
        let bcrt = t.get("bcrt").and_then(Value::as_f64).unwrap_or(0.0);
        let wcrt = t.get("wcrt").and_then(Value::as_f64).unwrap_or(0.0);
        let dl = t.get("deadline").and_then(Value::as_f64);
        let missed = t.get("deadline_missed").and_then(Value::as_bool).unwrap_or(false);
        let slack = dl.map(|d| d - wcrt);

        let chart = canvas(
            |_bounds, _window, _cx| {},
            move |bounds, _, window, _cx| {
                let w = f32::from(bounds.size.width).max(1.0);
                // 0..BCRT lead bar
                let lead_w = (bcrt / scale_max) as f32 * w;
                if lead_w > 1.0 {
                    let r = Bounds::new(
                        point(bounds.origin.x, bounds.origin.y + px(6.0)),
                        size(px(lead_w), px(8.0)),
                    );
                    window.paint_quad(fill(r, theme::hsla_from(theme::border_strong())));
                }
                // [BCRT, WCRT] envelope bar
                let x0 = lead_w;
                let x1 = (wcrt / scale_max) as f32 * w;
                let env_w = (x1 - x0).max(4.0);
                let col = if missed {
                    theme::accent_red()
                } else {
                    theme::accent_cyan()
                };
                let r = Bounds::new(
                    point(bounds.origin.x + px(x0), bounds.origin.y + px(3.0)),
                    size(px(env_w), px(14.0)),
                );
                window.paint_quad(fill(r, theme::hsla_from(col)));

                // Deadline marker tick
                if let Some(d) = dl {
                    let dx = (d / scale_max) as f32 * w;
                    let tick = Bounds::new(
                        point(bounds.origin.x + px(dx), bounds.origin.y),
                        size(px(2.0), bounds.size.height),
                    );
                    window.paint_quad(fill(tick, theme::hsla_from(theme::accent_red())));
                }
            },
        )
        .flex_1()
        .h(px(20.0));

        let label_right = match (dl, slack) {
            (Some(d), Some(s)) => {
                if missed {
                    format!("[{bcrt:.1}, {wcrt:.1}] / D={d:.1} (Missed {s:.1})")
                } else {
                    format!("[{bcrt:.1}, {wcrt:.1}] / D={d:.1} (+{s:.1} {unit})")
                }
            }
            _ => format!("[{bcrt:.1}, {wcrt:.1}] {unit}"),
        };

        rows = rows.child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .text_xs()
                .child(
                    div()
                        .w(px(140.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::text_primary())
                        .truncate()
                        .child(name),
                )
                .child(
                    div()
                        .flex_1()
                        .h(px(20.0))
                        .rounded_sm()
                        .bg(theme::bg_canvas())
                        .border_1()
                        .border_color(theme::border_subtle())
                        .child(chart),
                )
                .child(
                    div()
                        .w(px(220.0))
                        .text_right()
                        .text_color(if missed {
                            theme::accent_red()
                        } else {
                            theme::text_secondary()
                        })
                        .child(label_right),
                ),
        );
    }

    div()
        .id("timing-win-scroll")
        .size_full()
        .min_w_0()
        .overflow_y_scroll()
        .overflow_x_hidden()
        .p_4()
        .flex()
        .flex_col()
        .gap_4()
        .child(
            div()
                .p_4()
                .rounded_lg()
                .bg(theme::bg_panel())
                .border_1()
                .border_color(theme::border_subtle())
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::text_primary())
                        .child("Visual Response-Time Envelopes vs. Deadlines"),
                )
                .child(rows),
        )
        .child(
            div()
                .p_3()
                .rounded_lg()
                .bg(theme::bg_panel())
                .border_1()
                .border_color(theme::border_subtle())
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    Button::new("tw-ascii-toggle")
                        .xsmall()
                        .ghost()
                        .label(if show_ascii {
                            "v Raw Analyzer ASCII Timeline Output"
                        } else {
                            "> View Raw Analyzer ASCII Timeline Output"
                        })
                        .on_click(on_toggle_ascii),
                )
                .when(show_ascii, |d| {
                    d.child(
                        div()
                            .p_3()
                            .rounded_md()
                            .bg(theme::bg_canvas())
                            .text_xs()
                            .text_color(theme::text_secondary())
                            .child(pay.docs.timeline.clone()),
                    )
                }),
        )
        .into_any_element()
}

/// Render Step 3c: Multi-Policy Benchmark Sweep, `ptpn inspect` restatement & Formal Semantics.
#[allow(clippy::too_many_arguments)]
pub fn render_policy_benchmark_and_semantics(
    active_policy: &str,
    sweep_rows: &[PolicySweepRow],
    sweep_busy: bool,
    describe_text: Option<&str>,
    firing_phase: usize,
    on_run_sweep: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_adopt_policy: impl Fn(String, &mut Window, &mut App) + Clone + 'static,
    on_refresh_describe: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_select_phase: impl Fn(usize, &mut Window, &mut App) + Clone + 'static,
) -> AnyElement {
    let meta = cli::policy_meta(active_policy);

    let mut table = div().flex().flex_col().gap_1();
    for (idx, row) in sweep_rows.iter().enumerate() {
        let is_active = row.policy == active_policy;
        let (v_lbl, v_col) = if !row.ok {
            ("ERROR", theme::accent_red())
        } else if row.deadlocks > 0 {
            ("DEADLOCK", theme::accent_red())
        } else if row.schedulable == Some(false) {
            ("UNSCHEDULABLE", theme::accent_red())
        } else if row.partial {
            ("PARTIAL", theme::accent_amber())
        } else {
            ("OK", theme::accent_green())
        };
        let p_adopt = row.policy.clone();
        let cb_adopt = on_adopt_policy.clone();
        table = table.child(
            div()
                .px_3()
                .py_1p5()
                .rounded_sm()
                .bg(if is_active {
                    theme::bg_selected()
                } else {
                    theme::bg_elevated()
                })
                .flex()
                .items_center()
                .justify_between()
                .text_xs()
                .child(
                    div()
                        .w(px(210.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::text_primary())
                        .child(cli::policy_meta(&row.policy).label),
                )
                .child(div().w(px(110.0)).font_weight(FontWeight::BOLD).text_color(v_col).child(v_lbl))
                .child(div().w(px(90.0)).text_color(theme::accent_cyan()).child(
                    row.max_wcrt
                        .map(|w| format!("{w:.1}"))
                        .unwrap_or_else(|| "-".into()),
                ))
                .child(div().w(px(80.0)).text_color(theme::text_secondary()).child(format!("{} st", row.states)))
                .child(div().w(px(80.0)).text_color(if row.deadlocks > 0 { theme::accent_red() } else { theme::text_muted() }).child(format!("{} dl", row.deadlocks)))
                .child(div().w(px(70.0)).text_color(theme::text_muted()).child(format!("{} ms", row.elapsed_ms)))
                .child(if is_active {
                    div()
                        .px_2()
                        .py_0p5()
                        .rounded_sm()
                        .bg(theme::tint_cyan())
                        .text_color(theme::accent_cyan())
                        .child("Active")
                        .into_any_element()
                } else {
                    Button::new(SharedString::from(format!("sw-adopt-{idx}")))
                        .xsmall()
                        .outline()
                        .label("Adopt Policy")
                        .on_click(move |_, window, cx| {
                            cb_adopt(p_adopt.clone(), window, cx);
                        })
                        .into_any_element()
                }),
        );
    }

    let phases = [
        ("1. Time Elapse", "Advance active clocks within DBM zone Z; freeze suspended stopwatches"),
        ("2. Structural Enabling (E_struct)", "Identify all transitions whose input places hold required tokens"),
        ("3. Priority Filter (E_pri)", meta.epri_rule),
        ("4. Fire Transition", "Consume input tokens, emit output tokens, reset fired clocks"),
        ("5. Canonicalize Zone", "Apply DBM canonicalization & state-space reduction"),
    ];
    let mut phase_strip = div().flex().flex_wrap().gap_1p5();
    for (pi, (title, _)) in phases.iter().enumerate() {
        let active = pi == firing_phase % phases.len();
        let cb_p = on_select_phase.clone();
        phase_strip = phase_strip.child(
            Button::new(SharedString::from(format!("sem-ph-{pi}")))
                .xsmall()
                .with_variant(if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                })
                .label(*title)
                .on_click(move |_, window, cx| {
                    cb_p(pi, window, cx);
                }),
        );
    }
    let active_phase_desc = phases[firing_phase % phases.len()].1;

    div()
        .id("bench-sem-scroll")
        .size_full()
        .min_w_0()
        .overflow_y_scroll()
        .overflow_x_hidden()
        .p_4()
        .flex()
        .flex_col()
        .gap_4()
        .child(
            div()
                .p_4()
                .rounded_lg()
                .bg(theme::bg_panel())
                .border_1()
                .border_color(theme::border_subtle())
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::text_primary())
                                .child("Multi-Policy Benchmark (11 Scheduling Policies)"),
                        )
                        .child(
                            Button::new("bench-run-sweep")
                                .small()
                                .with_variant(ButtonVariant::Primary)
                                .label(if sweep_busy {
                                    "Benchmarking All Policies..."
                                } else {
                                    "Benchmark All Policies"
                                })
                                .on_click(on_run_sweep),
                        ),
                )
                .when(sweep_rows.is_empty(), |d| {
                    d.child(
                        div()
                            .text_xs()
                            .text_color(theme::text_muted())
                            .child("Run a bounded parallel sweep across fixed, resume/restart, RM, DM, PIP, PCP, SRP, EDF, FIFO, and LLF."),
                    )
                })
                .when(!sweep_rows.is_empty(), |d| d.child(table)),
        )
        .child(
            div()
                .p_4()
                .rounded_lg()
                .bg(theme::bg_panel())
                .border_1()
                .border_color(theme::border_subtle())
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::text_primary())
                        .child(format!("Formal Semantics — {}", meta.label)),
                )
                .child(
                    div()
                        .w_full()
                        .grid()
                        .grid_cols(3)
                        .gap_3()
                        .child(sem_card("FIRING RULES", meta.firing_rule, theme::accent_cyan()))
                        .child(sem_card(
                            "PREEMPTION & LOCKS",
                            meta.preemption_locks,
                            theme::accent_teal(),
                        ))
                        .child(sem_card(
                            "ENGINE CONSTRAINTS",
                            meta.engine_constraints,
                            theme::accent_amber(),
                        )),
                )
                .child(
                    div()
                        .p_3()
                        .rounded_md()
                        .bg(theme::bg_canvas())
                        .border_1()
                        .border_color(theme::border_subtle())
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme::text_muted())
                                .child("FIRING SEMANTICS CYCLE · S = (M, Z, E_struct, E_pri, Susp)"),
                        )
                        .child(phase_strip)
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme::accent_cyan())
                                .child(format!(
                                    "Active Phase Rule: {active_phase_desc}  |  Clocks: {}",
                                    meta.clocks
                                )),
                        ),
                ),
        )
        .child(
            div()
                .p_4()
                .rounded_lg()
                .bg(theme::bg_panel())
                .border_1()
                .border_color(theme::border_subtle())
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::text_primary())
                                .child("Analyzer Effective Priority & Lock Restatement (ptpn inspect)"),
                        )
                        .child(
                            Button::new("sem-describe")
                                .xsmall()
                                .outline()
                                .label("Refresh Semantic Restatement")
                                .on_click(on_refresh_describe),
                        ),
                )
                .child(
                    div()
                        .p_2p5()
                        .rounded_md()
                        .bg(theme::bg_canvas())
                        .text_xs()
                        .text_color(theme::text_secondary())
                        .child(
                            describe_text
                                .unwrap_or("Click 'Refresh Semantic Restatement' to query effective priorities, cores, and lock nesting from ptpn inspect.")
                                .to_string(),
                        ),
                ),
        )
        .into_any_element()
}

fn kpi_box(label: &str, value: String, color: Rgba) -> impl IntoElement {
    div()
        .min_w_0()
        .p_3()
        .rounded_lg()
        .bg(theme::bg_panel())
        .border_1()
        .border_color(theme::border_subtle())
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_xs().text_color(theme::text_muted()).child(label.to_string()))
        .child(
            div()
                .text_base()
                .font_weight(FontWeight::BOLD)
                .text_color(color)
                .child(value),
        )
}

fn legend_item(label: &str, value: String, color: Rgba) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_1p5()
        .child(div().w(px(8.0)).h(px(8.0)).rounded_sm().bg(color))
        .child(div().text_color(theme::text_muted()).child(format!("{label}:")))
        .child(div().font_weight(FontWeight::SEMIBOLD).text_color(theme::text_primary()).child(value))
}

fn sem_card(title: &str, body: &str, accent: Rgba) -> impl IntoElement {
    div()
        .min_w_0()
        .p_3()
        .rounded_md()
        .bg(theme::bg_elevated())
        .border_1()
        .border_color(theme::border_subtle())
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_xs().font_weight(FontWeight::BOLD).text_color(accent).child(title.to_string()))
        .child(div().text_xs().text_color(theme::text_secondary()).child(body.to_string()))
}
