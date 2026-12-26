//! GPU-rendered WCRT envelope bar charts, `R = Q + C + S` stacked decomposition,
//! chains/channel metrics, and parallel multi-policy sweep comparison panel.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::Sizable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rt_pn_core::cli::PolicySweepRow;
use rt_pn_core::model::AnalysisResult;

use crate::theme;

pub fn render_metrics_and_sweep(
    analysis: Option<&AnalysisResult>,
    sweep_rows: &[PolicySweepRow],
    sweep_busy: bool,
    active_policy: &str,
    zh: bool,
    on_run_sweep: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_pick_policy: impl Fn(String, &mut Window, &mut App) + Clone + 'static,
) -> AnyElement {
    let mut root = div()
        .id("metrics-sweep-scroll")
        .size_full()
        .overflow_y_scroll()
        .p_4()
        .flex()
        .flex_col()
        .gap_4()
        .bg(theme::bg_canvas());

    // 1. WCRT Envelope & R = Q + C + S Decomposition Card
    if let Some(res) = analysis {
        let sched = res
            .metrics
            .get("schedulable")
            .and_then(|v| v.as_bool());
        let exact = res.metrics.get("exact").and_then(|v| v.as_bool()).unwrap_or(false);
        let deadlocks = res
            .metrics
            .get("deadlock_states")
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0);
        let time_unit = res
            .metrics
            .get("time_unit")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("ticks");

        let mut summary_strip = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_3()
            .p_3()
            .rounded_md()
            .bg(theme::bg_panel())
            .border_1()
            .border_color(theme::border_subtle());

        let (verdict_text, verdict_col, verdict_bg) = match sched {
            Some(true) if deadlocks == 0 => (
                if zh { "可调度 · SCHEDULABLE" } else { "SCHEDULABLE" },
                theme::accent_green(),
                theme::tint_green(),
            ),
            Some(false) => (
                if zh { "不可调度 · DEADLINE MISS" } else { "UNSCHEDULABLE / MISS" },
                theme::accent_red(),
                theme::tint_red(),
            ),
            _ => (
                if zh { "部分结果 / 未知" } else { "PARTIAL / UNKNOWN" },
                theme::accent_amber(),
                theme::tint_amber(),
            ),
        };

        summary_strip = summary_strip
            .child(
                div()
                    .px_2p5()
                    .py_1()
                    .rounded_sm()
                    .bg(verdict_bg)
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(verdict_col)
                    .child(verdict_text),
            )
            .child(metric_kv(
                if zh { "策略" } else { "Policy" },
                active_policy.to_string(),
                theme::accent_cyan(),
            ))
            .child(metric_kv(
                if zh { "状态类" } else { "States" },
                format!("{} / {} edges", res.scg.nodes.len(), res.scg.edges.len()),
                theme::text_primary(),
            ))
            .child(metric_kv(
                if zh { "死锁状态" } else { "Deadlocks" },
                deadlocks.to_string(),
                if deadlocks > 0 {
                    theme::accent_red()
                } else {
                    theme::accent_green()
                },
            ))
            .child(metric_kv(
                if zh { "精确性" } else { "Exact" },
                if exact { "EXACT" } else { "BOUND" }.to_string(),
                if exact {
                    theme::accent_teal()
                } else {
                    theme::accent_amber()
                },
            ))
            .child(metric_kv(
                if zh { "耗时" } else { "Elapsed" },
                format!("{} ms", res.elapsed_ms),
                theme::text_secondary(),
            ));

        root = root.child(summary_strip);

        // Task WCRT Envelope Bars + R = Q + C + S Decomposition
        if let Some(tasks) = res.metrics.get("tasks").and_then(|v| v.as_array()) {
            let max_scale = tasks
                .iter()
                .flat_map(|t| {
                    [
                        t.get("wcrt").and_then(|v| v.as_f64()).unwrap_or(0.0),
                        t.get("deadline").and_then(|v| v.as_f64()).unwrap_or(0.0),
                    ]
                })
                .fold(1.0f64, f64::max);

            let mut card = div()
                .p_3()
                .rounded_md()
                .bg(theme::bg_panel())
                .border_1()
                .border_color(theme::border_subtle())
                .flex()
                .flex_col()
                .gap_2p5()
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
                                .child(if zh {
                                    format!("任务响应时间包络 [BCRT, WCRT] vs 截止期 ({time_unit})")
                                } else {
                                    format!("Task Response Envelopes [BCRT, WCRT] vs Deadlines ({time_unit})")
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme::text_muted())
                                .child("Blue/Teal = [BCRT..WCRT]  |  Red tick = Deadline  |  Stacked = R=Q+C+S"),
                        ),
                );

            for task in tasks {
                let name = task.get("name").and_then(|v| v.as_str()).unwrap_or("?");
                let core = task.get("core").and_then(|v| v.as_i64()).unwrap_or(0);
                let is_isr = task.get("is_isr").and_then(|v| v.as_bool()).unwrap_or(false);
                let bcrt = task.get("bcrt").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let wcrt = task.get("wcrt").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let deadline = task.get("deadline").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let slack = task.get("slack").and_then(|v| v.as_f64());
                let missed = task
                    .get("deadline_missed")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let jitter_violated = task
                    .get("jitter_violated")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);

                let bcrt_f = (bcrt / max_scale).clamp(0.0, 1.0) as f32;
                let wcrt_f = (wcrt / max_scale).clamp(0.0, 1.0) as f32;
                let dl_f = if deadline > 0.0 {
                    Some((deadline / max_scale).clamp(0.0, 1.0) as f32)
                } else {
                    None
                };

                let bar_canvas = canvas(
                    |_b, _w, _cx| (),
                    move |bounds, _, window, _cx| {
                        let ox = f32::from(bounds.origin.x);
                        let oy = f32::from(bounds.origin.y);
                        let w = f32::from(bounds.size.width).max(20.0);
                        let h = f32::from(bounds.size.height);

                        // Track background
                        window.paint_quad(fill(
                            Bounds::new(point(px(ox), px(oy + 4.0)), size(px(w), px(h - 8.0))),
                            theme::bg_elevated(),
                        ));

                        // [0..BCRT] base fill
                        if bcrt_f > 0.001 {
                            window.paint_quad(fill(
                                Bounds::new(
                                    point(px(ox), px(oy + 5.0)),
                                    size(px((bcrt_f * w).max(3.0)), px(h - 10.0)),
                                ),
                                rgb(0x1d4ed8),
                            ));
                        }

                        // [BCRT..WCRT] span fill
                        let span_x = ox + bcrt_f * w;
                        let span_w = ((wcrt_f - bcrt_f) * w).max(4.0);
                        window.paint_quad(fill(
                            Bounds::new(
                                point(px(span_x), px(oy + 5.0)),
                                size(px(span_w), px(h - 10.0)),
                            ),
                            if missed {
                                theme::accent_red()
                            } else {
                                theme::accent_teal()
                            },
                        ));

                        // Deadline vertical marker
                        if let Some(df) = dl_f {
                            let dx = ox + df * w;
                            window.paint_quad(fill(
                                Bounds::new(point(px(dx), px(oy)), size(px(2.5), px(h))),
                                theme::accent_red(),
                            ));
                        }
                    },
                )
                .h(px(20.0))
                .flex_1();

                let mut task_row = div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_2()
                    .rounded_sm()
                    .bg(theme::bg_canvas())
                    .border_1()
                    .border_color(if missed || jitter_violated {
                        theme::accent_red()
                    } else {
                        theme::border_subtle()
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(140.0))
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .text_xs()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme::text_primary())
                                            .truncate()
                                            .child(name.to_string()),
                                    )
                                    .when(is_isr, |d| {
                                        d.child(
                                            div()
                                                .px_1()
                                                .rounded_sm()
                                                .bg(theme::tint_amber())
                                                .text_color(theme::accent_amber())
                                                .child("ISR"),
                                        )
                                    })
                                    .child(
                                        div()
                                            .text_color(theme::text_muted())
                                            .child(format!("c{core}")),
                                    ),
                            )
                            .child(bar_canvas)
                            .child(
                                div()
                                    .w(px(185.0))
                                    .text_xs()
                                    .text_color(if missed {
                                        theme::accent_red()
                                    } else {
                                        theme::text_secondary()
                                    })
                                    .child(format!(
                                        "[{bcrt:.1}, {wcrt:.1}]{}{}",
                                        if deadline > 0.0 {
                                            format!(" / D={deadline:.0}")
                                        } else {
                                            String::new()
                                        },
                                        slack
                                            .map(|s| format!(" (slack {s:.1})"))
                                            .unwrap_or_default()
                                    )),
                            ),
                    );

                // Optional R = Q + C + S stacked decomposition bar
                if let Some(dec) = task.get("wcrt_decomposition").filter(|d| {
                    d.get("available").and_then(|v| v.as_bool()).unwrap_or(false)
                }) {
                    let q = dec.get("initial_queue").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let c = dec.get("service_time").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let i = dec.get("interruption_time").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let rec = dec.get("recovery_time").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let sp = dec.get("spin_wait").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let lk = dec.get("lock_wait").and_then(|v| v.as_f64()).unwrap_or(0.0)
                        + dec.get("inter_segment_wait").and_then(|v| v.as_f64()).unwrap_or(0.0)
                        + dec.get("other_wait").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let tot = (q + c + i + rec + sp + lk).max(0.001);

                    let parts = vec![
                        ("Q", q, rgb(0x38bdf8)),
                        ("C", c, rgb(0x2dd4bf)),
                        ("Preempt", i, rgb(0xf59e0b)),
                        ("CRPD", rec, rgb(0xf472b6)),
                        ("Spin", sp, rgb(0xf43f5e)),
                        ("Lock", lk, rgb(0xa78bfa)),
                    ];
                    let legend: String = parts
                        .iter()
                        .filter(|(_, val, _)| *val > 0.001)
                        .map(|(lbl, val, _)| format!("{lbl}={val:.1}"))
                        .collect::<Vec<_>>()
                        .join(" · ");

                    let parts_paint: Vec<(f32, Rgba)> = parts
                        .iter()
                        .filter(|(_, val, _)| *val > 0.001)
                        .map(|(_, val, col)| ((*val / tot) as f32, *col))
                        .collect();

                    let decomp_canvas = canvas(
                        |_b, _w, _cx| (),
                        move |bounds, _, window, _cx| {
                            let mut x = f32::from(bounds.origin.x);
                            let y = f32::from(bounds.origin.y);
                            let total_w = f32::from(bounds.size.width);
                            let h = f32::from(bounds.size.height);
                            for (frac, col) in &parts_paint {
                                let seg_w = (frac * total_w).max(2.0);
                                window.paint_quad(fill(
                                    Bounds::new(point(px(x), px(y)), size(px(seg_w), px(h))),
                                    *col,
                                ));
                                x += seg_w;
                            }
                        },
                    )
                    .h(px(7.0))
                    .w_full();

                    task_row = task_row.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .pl(px(148.0))
                            .child(decomp_canvas)
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme::text_muted())
                                    .child(format!("R=Q+C+S: {legend}")),
                            ),
                    );
                }

                card = card.child(task_row);
            }
            root = root.child(card);
        }

        // Chains & Channels (new prioritized-tpn bfc3ba7 metrics)
        let chains = res
            .metrics
            .get("chains")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let channels = res
            .metrics
            .get("channels")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        if !chains.is_empty() || !channels.is_empty() {
            let mut ext_card = div()
                .p_3()
                .rounded_md()
                .bg(theme::bg_panel())
                .border_1()
                .border_color(theme::border_subtle())
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::text_primary())
                        .child(if zh {
                            "端到端链路（DataAge / ReactionTime）与 FIFO 通道指标"
                        } else {
                            "End-to-End Chains & Bounded FIFO Channel Metrics"
                        }),
                );
            for ch in &chains {
                let id = ch.get("id").and_then(|v| v.as_str()).unwrap_or("?");
                let sem = ch.get("semantics").and_then(|v| v.as_str()).unwrap_or("precedence");
                let wcrt = ch.get("wcrt").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let dl = ch.get("deadline").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let miss = ch.get("deadline_missed").and_then(|v| v.as_bool()).unwrap_or(false);
                ext_card = ext_card.child(
                    div()
                        .text_xs()
                        .text_color(if miss { theme::accent_red() } else { theme::accent_teal() })
                        .child(format!("Chain `{id}` [{sem}]: WCRT={wcrt:.1} / D={dl:.0}")),
                );
            }
            for chan in &channels {
                let src = chan.get("source").and_then(|v| v.as_str()).unwrap_or("?");
                let dst = chan.get("target").and_then(|v| v.as_str()).unwrap_or("?");
                let max_occ = chan.get("max_occupancy").and_then(|v| v.as_i64()).unwrap_or(0);
                let cap = chan.get("buffer_size").and_then(|v| v.as_i64()).unwrap_or(1);
                let ovf = chan.get("overflow").and_then(|v| v.as_bool()).unwrap_or(false);
                ext_card = ext_card.child(
                    div()
                        .text_xs()
                        .text_color(if ovf { theme::accent_red() } else { theme::accent_cyan() })
                        .child(format!(
                            "Channel {src} -> {dst}: max occupancy {max_occ}/{cap}{}",
                            if ovf { " [OVERFLOW]" } else { "" }
                        )),
                );
            }
            root = root.child(ext_card);
        }
    }

    // 2. Parallel Multi-Policy Sweep Comparison Card
    let mut sweep_card = div()
        .p_3()
        .rounded_md()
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
                        .child(if zh {
                            "多调度策略并行对比扫描（点击任意策略即刻切换模拟）"
                        } else {
                            "Parallel Policy Sweep Comparison (Click Any Row to Simulate)"
                        }),
                )
                .child(
                    Button::new("run-policy-sweep")
                        .xsmall()
                        .primary()
                        .label(if sweep_busy {
                            if zh { "扫描中..." } else { "Sweeping..." }
                        } else if zh {
                            "▶ 运行全策略并行扫描"
                        } else {
                            "▶ Run Policy Sweep"
                        })
                        .on_click(on_run_sweep),
                ),
        );

    if sweep_rows.is_empty() {
        sweep_card = sweep_card.child(
            div()
                .text_xs()
                .text_color(theme::text_muted())
                .child(if zh {
                    "点击右上角按钮在后台并行对比 fixed/resume/restart/pip/pcp/srp/rm/dm/edf/fifo/llf 的可调度性、最大 WCRT、状态数与死锁情况。"
                } else {
                    "Click Run Policy Sweep to evaluate all scheduling policies in parallel and compare WCRT, state counts, and deadlocks."
                }),
        );
    } else {
        for (idx, row) in sweep_rows.iter().enumerate() {
            let pol = row.policy.clone();
            let is_active = row.policy == active_policy;
            let pick = on_pick_policy.clone();
            let verdict = if !row.ok {
                "ERR"
            } else if row.deadlocks > 0 {
                "DEADLOCK"
            } else if row.schedulable == Some(false) {
                "MISS"
            } else if row.partial {
                "PARTIAL"
            } else {
                "OK"
            };
            let vcol = match verdict {
                "OK" => theme::accent_green(),
                "PARTIAL" => theme::accent_amber(),
                _ => theme::accent_red(),
            };
            sweep_card = sweep_card.child(
                div()
                    .id(SharedString::from(format!("sweep-row-{idx}")))
                    .px_2p5()
                    .py_1p5()
                    .rounded_sm()
                    .cursor_pointer()
                    .border_1()
                    .border_color(if is_active {
                        theme::accent_cyan()
                    } else {
                        theme::border_subtle()
                    })
                    .bg(if is_active {
                        theme::bg_selected()
                    } else {
                        theme::bg_canvas()
                    })
                    .hover(|h| h.bg(theme::bg_hover()))
                    .on_click(move |_, window, cx| pick(pol.clone(), window, cx))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_xs()
                    .child(
                        div()
                            .w(px(180.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::text_primary())
                            .child(row.policy.clone()),
                    )
                    .child(
                        div()
                            .w(px(76.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(vcol)
                            .child(verdict),
                    )
                    .child(
                        div()
                            .w(px(110.0))
                            .text_color(theme::accent_teal())
                            .child(format!(
                                "maxWCRT {}",
                                row.max_wcrt
                                    .map(|v| format!("{v:.1}"))
                                    .unwrap_or_else(|| "-".to_string())
                            )),
                    )
                    .child(
                        div()
                            .w(px(90.0))
                            .text_color(theme::text_secondary())
                            .child(format!("{} states", row.states)),
                    )
                    .child(
                        div()
                            .w(px(76.0))
                            .text_color(if row.deadlocks > 0 {
                                theme::accent_red()
                            } else {
                                theme::text_muted()
                            })
                            .child(format!("{} dlk", row.deadlocks)),
                    )
                    .child(
                        div()
                            .w(px(64.0))
                            .text_color(theme::text_muted())
                            .child(format!("{} ms", row.elapsed_ms)),
                    ),
            );
        }
    }

    root.child(sweep_card).into_any_element()
}

fn metric_kv(label: &str, value: String, color: Rgba) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_1()
        .text_xs()
        .child(div().text_color(theme::text_muted()).child(format!("{label}:")))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color)
                .child(value),
        )
}
