//! GPU-painted Petri Net (PTPN), State-Class Graph (SCG), Dependency DAG,
//! and Core Execution Gantt canvases (strict English UI).

use std::collections::{HashMap, HashSet};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rt_pn_core::layout::LayoutGraph;
use rt_pn_core::simulator::{GanttSlice, SimViewSnapshot};
use rt_pn_core::system_model::SystemModel;

use crate::theme;

/// Paint the interactive Petri Net canvas (cubic Bézier arcs, live marking tokens,
/// active green / suspended amber / last-fired violet transitions).
pub fn paint_petri_canvas(
    layout: &LayoutGraph,
    snap: &SimViewSnapshot,
    selected_node: Option<&str>,
    zoom: f32,
    pan: Point<f32>,
) -> AnyElement {
    let nodes = layout.nodes.clone();
    let edges = layout.edges.clone();
    let active: HashSet<String> = snap.active_transitions.iter().cloned().collect();
    let suspended: HashSet<String> = snap.suspended_transitions.iter().cloned().collect();
    let last_fired = snap.last_fired_transition.clone();
    let tokens = snap.place_tokens.clone();
    let sel = selected_node.map(str::to_string);

    let edge_layer = canvas(
        |_bounds, _window, _cx| {},
        move |bounds, _, window, _cx| {
            for e in &edges {
                let (Some(a), Some(b)) = (nodes.get(e.from), nodes.get(e.to)) else {
                    continue;
                };
                let x0 = bounds.origin.x + px((a.x + a.width * 0.5) * zoom + pan.x);
                let y0 = bounds.origin.y + px((a.y + a.height * 0.5) * zoom + pan.y);
                let x1 = bounds.origin.x + px((b.x + b.width * 0.5) * zoom + pan.x);
                let y1 = bounds.origin.y + px((b.y + b.height * 0.5) * zoom + pan.y);
                let hot = last_fired.as_deref() == Some(a.id.as_str())
                    || last_fired.as_deref() == Some(b.id.as_str());
                let col = if hot {
                    theme::accent_violet()
                } else if active.contains(&a.id) || active.contains(&b.id) {
                    theme::accent_green()
                } else if suspended.contains(&a.id) || suspended.contains(&b.id) {
                    theme::accent_amber()
                } else {
                    theme::border_strong()
                };
                let mut pb = PathBuilder::stroke(px(if hot { 2.4 } else { 1.4 }));
                pb.move_to(point(x0, y0));
                let mid_x = (x0 + x1) * 0.5;
                pb.cubic_bezier_to(point(x1, y1), point(mid_x, y0), point(mid_x, y1));
                if let Ok(path) = pb.build() {
                    window.paint_path(path, theme::hsla_from(col));
                }
            }
        },
    )
    .size_full();

    let mut overlay = div().size_full().relative();
    for node in &layout.nodes {
        let sx = node.x * zoom + f32::from(pan.x);
        let sy = node.y * zoom + f32::from(pan.y);
        let sw = (node.width * zoom).max(30.0);
        let sh = (node.height * zoom).max(24.0);
        let is_sel = sel.as_deref() == Some(node.id.as_str());

        if node.is_circle {
            let tok = tokens.get(&node.id).copied().unwrap_or(0);
            overlay = overlay.child(
                div()
                    .absolute()
                    .left(px(sx))
                    .top(px(sy))
                    .w(px(sw))
                    .h(px(sh))
                    .rounded_full()
                    .bg(if tok > 0 {
                        theme::tint_cyan()
                    } else {
                        theme::bg_panel()
                    })
                    .border_1()
                    .border_color(if is_sel {
                        theme::accent_amber()
                    } else if tok > 0 {
                        theme::accent_cyan()
                    } else {
                        theme::border_strong()
                    })
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_color(if tok > 0 {
                                theme::accent_cyan()
                            } else {
                                theme::text_muted()
                            })
                            .child(if tok > 0 {
                                format!("{tok}")
                            } else {
                                "0".to_string()
                            }),
                    )
                    .child(
                        div()
                            .text_color(theme::text_secondary())
                            .truncate()
                            .child(node.id.clone()),
                    ),
            );
        } else {
            let is_act = snap.active_transitions.iter().any(|t| t == &node.id);
            let is_susp = snap.suspended_transitions.iter().any(|t| t == &node.id);
            let is_last = snap.last_fired_transition.as_deref() == Some(node.id.as_str());
            let border = if is_sel {
                theme::accent_amber()
            } else if is_last {
                theme::accent_violet()
            } else if is_act {
                theme::accent_green()
            } else if is_susp {
                theme::accent_amber()
            } else {
                theme::border_strong()
            };
            let bg = if is_last {
                theme::tint_violet()
            } else if is_act {
                theme::tint_green()
            } else if is_susp {
                theme::tint_amber()
            } else {
                theme::bg_elevated()
            };

            overlay = overlay.child(
                div()
                    .absolute()
                    .left(px(sx))
                    .top(px(sy))
                    .w(px(sw))
                    .h(px(sh))
                    .px_1p5()
                    .rounded_md()
                    .bg(bg)
                    .border_1()
                    .border_color(border)
                    .flex()
                    .flex_col()
                    .justify_center()
                    .text_xs()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::text_primary())
                            .truncate()
                            .child(node.id.clone()),
                    )
                    .child(
                        div()
                            .text_color(theme::text_muted())
                            .truncate()
                            .child(if node.extra.is_empty() {
                            node.detail.clone()
                        } else {
                            format!("{} · {}", node.detail, node.extra)
                        }),
                    ),
            );
        }
    }

    div()
        .size_full()
        .relative()
        .bg(theme::bg_canvas())
        .child(div().absolute().inset_0().child(edge_layer))
        .child(div().absolute().inset_0().child(overlay))
        .into_any_element()
}

/// Paint the interactive State-Class Graph (SCG) canvas where clicking adjacent reachable
/// state classes steps the simulator directly.
pub fn paint_scg_canvas(
    layout: &LayoutGraph,
    current_vertex: Option<usize>,
    visited: &HashSet<usize>,
    deadlocks: &HashSet<usize>,
    zoom: f32,
    pan: Point<f32>,
    on_click_vertex: impl Fn(usize, &mut Window, &mut App) + Clone + 'static,
) -> AnyElement {
    let nodes = layout.nodes.clone();
    let edges = layout.edges.clone();
    let cur = current_vertex;
    let vis = visited.clone();

    let edge_layer = canvas(
        |_bounds, _window, _cx| {},
        move |bounds, _, window, _cx| {
            for e in &edges {
                let (Some(a), Some(b)) = (nodes.get(e.from), nodes.get(e.to)) else {
                    continue;
                };
                let x0 = bounds.origin.x + px((a.x + a.width * 0.5) * zoom + pan.x);
                let y0 = bounds.origin.y + px((a.y + a.height * 0.5) * zoom + pan.y);
                let x1 = bounds.origin.x + px((b.x + b.width * 0.5) * zoom + pan.x);
                let y1 = bounds.origin.y + px((b.y + b.height * 0.5) * zoom + pan.y);
                let hot = cur == Some(e.from) || (vis.contains(&e.from) && vis.contains(&e.to));
                let col = if cur == Some(e.from) {
                    theme::accent_cyan()
                } else if hot {
                    theme::accent_teal()
                } else {
                    theme::border_strong()
                };
                let mut pb = PathBuilder::stroke(px(if cur == Some(e.from) { 2.2 } else { 1.3 }));
                pb.move_to(point(x0, y0));
                let mid_x = (x0 + x1) * 0.5;
                pb.cubic_bezier_to(point(x1, y1), point(mid_x, y0), point(mid_x, y1));
                if let Ok(path) = pb.build() {
                    window.paint_path(path, theme::hsla_from(col));
                }
            }
        },
    )
    .size_full();

    let mut overlay = div().size_full().relative();
    for (idx, node) in layout.nodes.iter().enumerate() {
        let sx = node.x * zoom + f32::from(pan.x);
        let sy = node.y * zoom + f32::from(pan.y);
        let sw = (node.width * zoom).max(52.0);
        let sh = (node.height * zoom).max(28.0);
        let is_cur = current_vertex == Some(idx);
        let is_vis = visited.contains(&idx);
        let is_dead = deadlocks.contains(&idx);
        let cb = on_click_vertex.clone();

        overlay = overlay.child(
            div()
                .id(SharedString::from(format!("scg-node-{idx}")))
                .absolute()
                .left(px(sx))
                .top(px(sy))
                .w(px(sw))
                .h(px(sh))
                .px_2()
                .py_0p5()
                .rounded_md()
                .cursor_pointer()
                .bg(if is_cur {
                    theme::tint_cyan()
                } else if is_dead {
                    theme::tint_red()
                } else if is_vis {
                    theme::tint_green()
                } else {
                    theme::bg_panel()
                })
                .border_1()
                .border_color(if is_cur {
                    theme::accent_cyan()
                } else if is_dead {
                    theme::accent_red()
                } else if is_vis {
                    theme::accent_teal()
                } else {
                    theme::border_strong()
                })
                .hover(|s| s.bg(theme::bg_hover()))
                .flex()
                .flex_col()
                .justify_center()
                .text_xs()
                .on_click(move |_, window, cx| {
                    cb(idx, window, cx);
                })
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .text_color(if is_dead {
                            theme::accent_red()
                        } else {
                            theme::text_primary()
                        })
                        .truncate()
                        .child(if is_dead {
                            format!("{} [DEADLOCK]", node.id)
                        } else {
                            node.id.clone()
                        }),
                )
                .child(
                    div()
                        .text_color(theme::text_muted())
                        .truncate()
                        .child(if node.extra.is_empty() {
                            node.detail.clone()
                        } else {
                            format!("{} · {}", node.detail, node.extra)
                        }),
                ),
        );
    }

    div()
        .size_full()
        .relative()
        .bg(theme::bg_canvas())
        .child(div().absolute().inset_0().child(edge_layer))
        .child(div().absolute().inset_0().child(overlay))
        .into_any_element()
}

/// Interactive layered Task Dependency Graph (DAG) for Step 1 Dependencies view.
pub fn paint_dependency_dag(
    model: &SystemModel,
    selected_task: Option<&str>,
    selected_edge: Option<&str>,
    on_select_task: impl Fn(String, &mut Window, &mut App) + Clone + 'static,
    on_select_edge: impl Fn(String, &mut Window, &mut App) + Clone + 'static,
) -> AnyElement {
    // Topological layering of model.tasks using model.edges
    let mut indeg: HashMap<&str, usize> = model
        .tasks
        .iter()
        .map(|t| (t.id.as_str(), 0usize))
        .collect();
    let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
    for edge in &model.edges {
        for s in &edge.sources {
            for t in &edge.targets {
                adj.entry(s.as_str()).or_default().push(t.as_str());
                if let Some(d) = indeg.get_mut(t.as_str()) {
                    *d += 1;
                }
            }
        }
    }
    let mut layer: HashMap<&str, usize> = HashMap::new();
    let mut q: std::collections::VecDeque<&str> = indeg
        .iter()
        .filter_map(|(&id, &d)| (d == 0).then_some(id))
        .collect();
    for &id in &q {
        layer.insert(id, 0);
    }
    while let Some(u) = q.pop_front() {
        let lu = layer.get(u).copied().unwrap_or(0);
        if let Some(nexts) = adj.get(u) {
            for &v in nexts {
                let entry = layer.entry(v).or_insert(0);
                if lu + 1 > *entry {
                    *entry = lu + 1;
                }
                if let Some(d) = indeg.get_mut(v) {
                    *d = d.saturating_sub(1);
                    if *d == 0 {
                        q.push_back(v);
                    }
                }
            }
        }
    }
    let mut buckets: HashMap<usize, Vec<usize>> = HashMap::new();
    for (ti, t) in model.tasks.iter().enumerate() {
        let l = layer.get(t.id.as_str()).copied().unwrap_or(0);
        buckets.entry(l).or_default().push(ti);
    }
    let mut pos: HashMap<String, (f32, f32)> = HashMap::new();
    for (l, indices) in buckets {
        for (row, ti) in indices.into_iter().enumerate() {
            pos.insert(
                model.tasks[ti].id.clone(),
                (28.0 + l as f32 * 230.0, 28.0 + row as f32 * 92.0),
            );
        }
    }

    let mut edges_draw: Vec<(Point<f32>, Point<f32>, Rgba, bool)> = Vec::new();
    for edge in &model.edges {
        let is_sel = selected_edge == Some(edge.id.as_str());
        let col = if is_sel {
            theme::accent_cyan()
        } else if edge.kind == "alt" {
            theme::accent_amber()
        } else if edge.kind == "fork" || edge.kind == "join" {
            theme::accent_violet()
        } else {
            theme::border_strong()
        };
        for s in &edge.sources {
            for t in &edge.targets {
                if let (Some(&(sx, sy)), Some(&(tx, ty))) = (pos.get(s), pos.get(t)) {
                    edges_draw.push((
                        point(sx + 172.0, sy + 30.0),
                        point(tx, ty + 30.0),
                        col,
                        is_sel,
                    ));
                }
            }
        }
    }

    let edge_canvas = canvas(
        |_bounds, _window, _cx| {},
        move |bounds, _, window, _cx| {
            for (p0, p1, col, bold) in &edges_draw {
                let x0 = bounds.origin.x + px(p0.x);
                let y0 = bounds.origin.y + px(p0.y);
                let x1 = bounds.origin.x + px(p1.x);
                let y1 = bounds.origin.y + px(p1.y);
                let mut pb = PathBuilder::stroke(px(if *bold { 2.5 } else { 1.6 }));
                pb.move_to(point(x0, y0));
                let mid_x = (x0 + x1) * 0.5;
                pb.cubic_bezier_to(point(x1, y1), point(mid_x, y0), point(mid_x, y1));
                if let Ok(path) = pb.build() {
                    window.paint_path(path, theme::hsla_from(*col));
                }
            }
        },
    )
    .size_full();

    let mut node_layer = div().size_full().relative();
    for (ti, task) in model.tasks.iter().enumerate() {
        let Some(&(x, y)) = pos.get(&task.id) else {
            continue;
        };
        let is_sel = selected_task == Some(task.id.as_str());
        let core = task.placement.core.unwrap_or(-1);
        let stripe = theme::core_color(core);
        let wcet: f64 = task.segments.iter().filter_map(|s| s.max).sum();
        let tid = task.id.clone();
        let cb = on_select_task.clone();

        node_layer = node_layer.child(
            div()
                .id(SharedString::from(format!("dag-task-{ti}")))
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(172.0))
                .h(px(60.0))
                .rounded_md()
                .overflow_hidden()
                .cursor_pointer()
                .bg(if is_sel {
                    theme::bg_selected()
                } else {
                    theme::bg_panel()
                })
                .border_1()
                .border_color(if is_sel {
                    theme::accent_cyan()
                } else {
                    theme::border_strong()
                })
                .flex()
                .on_click(move |_, window, cx| {
                    cb(tid.clone(), window, cx);
                })
                .child(div().w(px(4.0)).h_full().bg(stripe))
                .child(
                    div()
                        .flex_1()
                        .px_2()
                        .py_1()
                        .flex()
                        .flex_col()
                        .justify_between()
                        .text_xs()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme::text_primary())
                                        .truncate()
                                        .child(task.id.clone()),
                                )
                                .child(
                                    div()
                                        .text_color(stripe)
                                        .child(if core >= 0 {
                                            format!("c{core}")
                                        } else {
                                            "any".to_string()
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .text_color(theme::text_muted())
                                .child(format!(
                                    "{} · P={:?} · {:.0}{}",
                                    task.kind,
                                    task.priority.unwrap_or(0),
                                    wcet,
                                    model.time_unit
                                )),
                        ),
                ),
        );
    }

    // Edge pill chips on bottom of canvas for quick edge selection
    let mut edge_chips = div()
        .absolute()
        .left_3()
        .bottom_3()
        .right_3()
        .flex()
        .flex_wrap()
        .gap_1p5();
    for (ei, edge) in model.edges.iter().enumerate() {
        let is_sel = selected_edge == Some(edge.id.as_str());
        let eid = edge.id.clone();
        let cb = on_select_edge.clone();
        edge_chips = edge_chips.child(
            div()
                .id(SharedString::from(format!("dag-edge-chip-{ei}")))
                .px_2()
                .py_0p5()
                .rounded_sm()
                .cursor_pointer()
                .bg(if is_sel {
                    theme::tint_cyan()
                } else {
                    theme::bg_elevated()
                })
                .border_1()
                .border_color(if is_sel {
                    theme::accent_cyan()
                } else {
                    theme::border_subtle()
                })
                .text_xs()
                .text_color(theme::text_primary())
                .on_click(move |_, window, cx| {
                    cb(eid.clone(), window, cx);
                })
                .child(format!(
                    "[{}] {} -> {}",
                    edge.kind,
                    edge.sources.join(","),
                    edge.targets.join(",")
                )),
        );
    }

    div()
        .size_full()
        .relative()
        .bg(theme::bg_canvas())
        .child(div().absolute().inset_0().child(edge_canvas))
        .child(div().absolute().inset_0().child(node_layer))
        .when(!model.edges.is_empty(), |this| this.child(edge_chips))
        .into_any_element()
}

/// Compact multi-core Gantt chart strip for the active simulator trace.
pub fn render_gantt_strip(slices: &[GanttSlice], sim_time: f64) -> AnyElement {
    let mut cores: Vec<i64> = slices
        .iter()
        .filter(|s| s.core >= 0)
        .map(|s| s.core)
        .collect();
    cores.sort_unstable();
    cores.dedup();
    if cores.is_empty() {
        cores.push(0);
    }
    let max_t = slices
        .iter()
        .map(|s| s.end_time)
        .fold(sim_time.max(1.0), f64::max);

    let mut lanes = div().flex().flex_col().gap_1();
    for core in cores {
        let lane_slices: Vec<GanttSlice> = slices
            .iter()
            .filter(|s| s.core == core)
            .cloned()
            .collect();
        let lane_col = theme::core_color(core);
        let paint = canvas(
            |_bounds, _window, _cx| {},
            move |bounds, _, window, _cx| {
                let w = f32::from(bounds.size.width).max(1.0);
                for sl in &lane_slices {
                    let x0 = (sl.start_time / max_t) as f32 * w;
                    let x1 = (sl.end_time / max_t) as f32 * w;
                    let rw = (x1 - x0).max(3.0);
                    let rect = Bounds::new(
                        point(bounds.origin.x + px(x0), bounds.origin.y + px(2.0)),
                        size(px(rw), bounds.size.height - px(4.0)),
                    );
                    window.paint_quad(fill(rect, theme::hsla_from(lane_col)));
                }
                let px_cur = (sim_time / max_t) as f32 * w;
                let cursor_rect = Bounds::new(
                    point(bounds.origin.x + px(px_cur), bounds.origin.y),
                    size(px(1.5), bounds.size.height),
                );
                window.paint_quad(fill(cursor_rect, theme::hsla_from(theme::accent_amber())));
            },
        )
        .flex_1()
        .h(px(20.0));

        lanes = lanes.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .w(px(52.0))
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(lane_col)
                        .child(format!("Core {core}")),
                )
                .child(
                    div()
                        .flex_1()
                        .h(px(20.0))
                        .rounded_sm()
                        .bg(theme::bg_canvas())
                        .border_1()
                        .border_color(theme::border_subtle())
                        .child(paint),
                ),
        );
    }

    div()
        .p_2p5()
        .rounded_md()
        .bg(theme::bg_panel())
        .border_1()
        .border_color(theme::border_subtle())
        .flex()
        .flex_col()
        .gap_1p5()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .text_xs()
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme::text_secondary())
                        .child("CORE EXECUTION TIMELINE"),
                )
                .child(
                    div()
                        .text_color(theme::text_muted())
                        .child(format!("t = {sim_time:.1} / {max_t:.1}")),
                ),
        )
        .child(lanes)
        .into_any_element()
}
