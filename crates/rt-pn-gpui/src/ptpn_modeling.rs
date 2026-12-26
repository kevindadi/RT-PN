//! Step 1 (System Modeling) UI helpers for the Scheduling Verification Pipeline (PTPN):
//! - Task Table with search, core filter, sort, multi-select batch bar
//! - Persistent Right Task Inspector & `2*L + 1` Segment Editor & ELF Reverse Bridge
//! - Dependencies GPU DAG + Edge Builder + Dependency Inspector
//! - Cores & Locks + Core Allocation Pareto Table + Lock Matrix + End-to-End Chains
//! - Collapsible Problems Panel

use std::collections::{BTreeSet, HashMap, HashSet};

use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::Sizable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rt_pn_core::cli::{AllocationReport, SCHEDULING_POLICIES};
use rt_pn_core::project::AnalysisPayload;
use rt_pn_core::system_model::{
    AllowedCores, ModelDiagnostic, SystemModel, TaskSpec, TimingSource,
};
use serde_json::Value;

use crate::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskSort {
    Id,
    Core,
    Priority,
    Period,
    Deadline,
    Wcrt,
}

impl TaskSort {
    pub fn label(self) -> &'static str {
        match self {
            Self::Id => "Task ID",
            Self::Core => "Core",
            Self::Priority => "Priority",
            Self::Period => "Period",
            Self::Deadline => "Deadline",
            Self::Wcrt => "Latest WCRT",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Id => Self::Core,
            Self::Core => Self::Priority,
            Self::Priority => Self::Period,
            Self::Period => Self::Deadline,
            Self::Deadline => Self::Wcrt,
            Self::Wcrt => Self::Id,
        }
    }
}

pub fn task_wcrt_map(payload: Option<&AnalysisPayload>) -> HashMap<String, (f64, Option<f64>, bool)> {
    let mut map = HashMap::new();
    let Some(pay) = payload else {
        return map;
    };
    if let Some(arr) = pay.result.metrics.get("tasks").and_then(Value::as_array) {
        for t in arr {
            if let (Some(name), Some(wcrt)) = (
                t.get("name").and_then(Value::as_str),
                t.get("wcrt").and_then(Value::as_f64),
            ) {
                let slack = t.get("slack").and_then(Value::as_f64);
                let missed = t
                    .get("deadline_missed")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                map.insert(name.to_string(), (wcrt, slack, missed));
            }
        }
    }
    map
}

/// Render the collapsible bottom Problems Panel for Model Validation diagnostics.
pub fn render_problems_panel(
    diagnostics: &[ModelDiagnostic],
    expanded: bool,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_jump_diag: impl Fn(Option<String>, Option<String>, &mut Window, &mut App) + Clone + 'static,
) -> AnyElement {
    if diagnostics.is_empty() {
        return div().into_any_element();
    }
    let errs = diagnostics.iter().filter(|d| d.severity == "error").count();
    let warns = diagnostics.iter().filter(|d| d.severity == "warning").count();
    let infos = diagnostics.len().saturating_sub(errs + warns);

    let mut rows = div().flex().flex_col().gap_1();
    if expanded {
        for (idx, d) in diagnostics.iter().take(40).enumerate() {
            let col = match d.severity.as_str() {
                "error" => theme::accent_red(),
                "warning" => theme::accent_amber(),
                _ => theme::accent_cyan(),
            };
            let tid = d.task_id.clone();
            let fld = d.field.clone();
            let cb = on_jump_diag.clone();
            rows = rows.child(
                div()
                    .id(SharedString::from(format!("prob-row-{idx}")))
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .bg(theme::bg_elevated())
                    .hover(|s| s.bg(theme::bg_hover()))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .text_xs()
                    .on_click(move |_, window, cx| {
                        cb(tid.clone(), fld.clone(), window, cx);
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().font_weight(FontWeight::BOLD).text_color(col).child(d.code.clone()))
                            .child(div().text_color(theme::text_primary()).child(d.message.clone())),
                    )
                    .when_some(d.fix.clone(), |el, fix| {
                        el.child(div().text_color(theme::text_muted()).truncate().child(fix))
                    }),
            );
        }
    }

    div()
        .bg(theme::bg_panel())
        .border_t_1()
        .border_color(if errs > 0 {
            theme::accent_red()
        } else {
            theme::accent_amber()
        })
        .px_3()
        .py_1p5()
        .flex()
        .flex_col()
        .gap_1p5()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    Button::new("prob-toggle")
                        .xsmall()
                        .ghost()
                        .label(format!(
                            "{} Model Checks: {errs} error(s), {warns} warning(s), {infos} info",
                            if expanded { "v" } else { ">" }
                        ))
                        .on_click(on_toggle),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::text_muted())
                        .child("Click an issue to jump to its task or stage"),
                ),
        )
        .when(expanded, |this| {
            this.child(
                div()
                    .id("prob-scroll")
                    .max_h(px(150.0))
                    .overflow_y_scroll()
                    .child(rows),
            )
        })
        .into_any_element()
}

/// Render Core Allocation Results & Pareto Frontier inside Step 1 -> Cores & Locks.
pub fn render_allocation_report(
    report: &AllocationReport,
    on_adopt: impl Fn(HashMap<String, i64>, &mut Window, &mut App) + Clone + 'static,
) -> AnyElement {
    let val = &report.report;
    let strategy = val
        .get("strategy")
        .or_else(|| val.pointer("/summary/strategy"))
        .and_then(Value::as_str)
        .unwrap_or("search");
    let evaluated = val
        .get("evaluated")
        .or_else(|| val.pointer("/summary/evaluated"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let feasible = val
        .get("feasible")
        .or_else(|| val.pointer("/summary/feasible"))
        .and_then(Value::as_u64)
        .unwrap_or(0);

    let parse_assign = |obj: &Value| -> HashMap<String, i64> {
        let mut map = HashMap::new();
        if let Some(m) = obj
            .get("assignment")
            .or_else(|| obj.get("cores"))
            .and_then(Value::as_object)
        {
            for (k, v) in m {
                if let Some(c) = v.as_i64() {
                    map.insert(k.clone(), c);
                }
            }
        }
        map
    };

    let best_assign = val.get("best").map(parse_assign).unwrap_or_default();
    let pareto = val
        .get("pareto")
        .or_else(|| val.get("candidates"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let mut rows = div().flex().flex_col().gap_1();
    for (idx, cand) in pareto.iter().take(12).enumerate() {
        let assign = parse_assign(cand);
        let assign_str: String = assign
            .iter()
            .map(|(k, c)| format!("{k}:c{c}"))
            .collect::<Vec<_>>()
            .join(", ");
        let max_wcrt = cand
            .get("max_wcrt")
            .and_then(Value::as_f64)
            .map(|v| format!("{v:.1}"))
            .unwrap_or_else(|| "-".into());
        let load = cand
            .get("max_core_load")
            .and_then(Value::as_f64)
            .map(|v| format!("{:.0}%", v * 100.0))
            .unwrap_or_else(|| "-".into());
        let dls = cand.get("deadlocks").and_then(Value::as_u64).unwrap_or(0);
        let states = cand.get("states").and_then(Value::as_u64).unwrap_or(0);
        let cb = on_adopt.clone();

        rows = rows.child(
            div()
                .px_2p5()
                .py_1()
                .rounded_sm()
                .bg(theme::bg_elevated())
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .text_xs()
                .child(div().flex_1().truncate().text_color(theme::text_primary()).child(assign_str))
                .child(div().w(px(74.0)).text_color(theme::accent_cyan()).child(format!("WCRT {max_wcrt}")))
                .child(div().w(px(68.0)).text_color(theme::text_secondary()).child(format!("Load {load}")))
                .child(div().w(px(56.0)).text_color(if dls > 0 { theme::accent_red() } else { theme::accent_green() }).child(format!("{dls} dl")))
                .child(div().w(px(64.0)).text_color(theme::text_muted()).child(format!("{states} st")))
                .child(
                    Button::new(SharedString::from(format!("alloc-adopt-{idx}")))
                        .xsmall()
                        .outline()
                        .label("Adopt")
                        .on_click(move |_, window, cx| {
                            cb(assign.clone(), window, cx);
                        }),
                ),
        );
    }

    let cb_best = on_adopt;
    div()
        .p_3()
        .rounded_md()
        .bg(theme::bg_canvas())
        .border_1()
        .border_color(theme::border_strong())
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .text_xs()
                .child(
                    div()
                        .text_color(theme::accent_teal())
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!(
                            "Allocation Search ({strategy}): {evaluated} evaluated, {feasible} feasible"
                        )),
                )
                .when(!best_assign.is_empty(), |d| {
                    d.child(
                        Button::new("alloc-adopt-best")
                            .xsmall()
                            .with_variant(ButtonVariant::Primary)
                            .label("Adopt Best Assignment")
                            .on_click(move |_, window, cx| {
                                cb_best(best_assign.clone(), window, cx);
                            }),
                    )
                }),
        )
        .child(rows)
        .into_any_element()
}

/// Filter & sort tasks for Step 1a Task Table.
pub fn filtered_sorted_task_indices(
    model: &SystemModel,
    query: &str,
    core_filter: Option<i64>, // None = all, Some(-1) = any, Some(c) = c
    issues_only: bool,
    diagnostics: &[ModelDiagnostic],
    sort: TaskSort,
    wcrt_map: &HashMap<String, (f64, Option<f64>, bool)>,
) -> Vec<usize> {
    let q = query.trim().to_ascii_lowercase();
    let issue_tasks: HashSet<&str> = diagnostics
        .iter()
        .filter_map(|d| d.task_id.as_deref())
        .collect();
    let mut indices: Vec<usize> = (0..model.tasks.len())
        .filter(|&i| {
            let t = &model.tasks[i];
            if issues_only && !issue_tasks.contains(t.id.as_str()) {
                return false;
            }
            if let Some(cf) = core_filter {
                if cf == -1 {
                    if !matches!(&t.placement.allowed, Some(AllowedCores::Any(_))) {
                        return false;
                    }
                } else if t.placement.core != Some(cf) {
                    return false;
                }
            }
            if !q.is_empty() {
                let hay = format!("{} {} {}", t.id, t.kind, t.locks.join(" ")).to_ascii_lowercase();
                if !hay.contains(&q) {
                    return false;
                }
            }
            true
        })
        .collect();

    indices.sort_by(|&a, &b| {
        let ta = &model.tasks[a];
        let tb = &model.tasks[b];
        match sort {
            TaskSort::Id => ta.id.cmp(&tb.id),
            TaskSort::Core => ta
                .placement
                .core
                .unwrap_or(999)
                .cmp(&tb.placement.core.unwrap_or(999))
                .then_with(|| ta.id.cmp(&tb.id)),
            TaskSort::Priority => tb
                .priority
                .unwrap_or(0)
                .cmp(&ta.priority.unwrap_or(0))
                .then_with(|| ta.id.cmp(&tb.id)),
            TaskSort::Period => ta
                .activation
                .period
                .unwrap_or(f64::MAX)
                .total_cmp(&tb.activation.period.unwrap_or(f64::MAX)),
            TaskSort::Deadline => ta
                .deadline
                .unwrap_or(f64::MAX)
                .total_cmp(&tb.deadline.unwrap_or(f64::MAX)),
            TaskSort::Wcrt => {
                let wa = wcrt_map.get(&ta.id).map(|v| v.0).unwrap_or(-1.0);
                let wb = wcrt_map.get(&tb.id).map(|v| v.0).unwrap_or(-1.0);
                wb.total_cmp(&wa)
            }
        }
    });
    indices
}

pub fn task_source_badge(task: &TaskSpec) -> String {
    match &task.timing {
        TimingSource::Elf2tdg { status, .. } => format!("elf:{status}"),
        TimingSource::Pending { .. } => "pending".to_string(),
        TimingSource::Manual { provenance, .. } => provenance.clone(),
    }
}

pub fn priority_ceiling(model: &SystemModel, lock_id: &str) -> Option<i64> {
    model
        .tasks
        .iter()
        .filter(|t| t.locks.iter().any(|l| l == lock_id))
        .filter_map(|t| t.priority)
        .max()
}

pub fn core_utilization_pct(model: &SystemModel, core: i64) -> f64 {
    let mut u = 0.0;
    for t in &model.tasks {
        if t.placement.core == Some(core) {
            if let Some(p) = t.activation.period.filter(|&p| p > 0.0) {
                let wcet: f64 = t.segments.iter().filter_map(|s| s.max).sum();
                u += (wcet / p) * 100.0;
            }
        }
    }
    u
}

pub fn next_policy_id(current: &str) -> String {
    let idx = SCHEDULING_POLICIES
        .iter()
        .position(|&p| p == current)
        .map(|i| (i + 1) % SCHEDULING_POLICIES.len())
        .unwrap_or(0);
    SCHEDULING_POLICIES[idx].to_string()
}

pub fn all_lock_ids(model: &SystemModel) -> Vec<String> {
    let mut set: BTreeSet<String> = model.locks.iter().map(|l| l.id.clone()).collect();
    for t in &model.tasks {
        for l in &t.locks {
            set.insert(l.clone());
        }
    }
    set.into_iter().collect()
}
