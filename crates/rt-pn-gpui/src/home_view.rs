//! Guided Home screen for RT-PN: workflow chooser cards, recent SQLite firmware
//! analyses, engine health strip, and workflow guide modal trigger.

use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::Sizable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rt_pn_core::EngineHealth;
use serde_json::Value;

use crate::theme;

#[derive(Clone, Debug)]
pub struct RecentFirmwareItem {
    pub id: String,
    pub name: String,
    pub elf_path: String,
    pub arch: String,
    pub functions: i64,
    pub run_count: i64,
    pub latest_wcet_root: Option<String>,
    pub latest_wcet_cycles: Option<f64>,
    pub last_run_ids: Vec<(String, String)>, // (run_id, label)
}

impl RecentFirmwareItem {
    pub fn from_workspace_json(val: &Value) -> Vec<Self> {
        let Some(arr) = val.as_array() else {
            return Vec::new();
        };
        arr.iter()
            .filter_map(|item| {
                let id = item.get("id")?.as_str()?.to_string();
                let name = item
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("firmware")
                    .to_string();
                let elf_path = item
                    .get("elf_path")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                let arch = item
                    .get("arch")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown")
                    .to_string();
                let functions = item.get("functions").and_then(Value::as_i64).unwrap_or(0);
                let run_count = item.get("run_count").and_then(Value::as_i64).unwrap_or(1);
                let latest_wcet_root = item
                    .get("latest_wcet_root")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                let latest_wcet_cycles = item.get("latest_wcet_cycles").and_then(Value::as_f64);
                let last_run_ids = item
                    .get("last_runs")
                    .and_then(Value::as_array)
                    .map(|runs| {
                        runs.iter()
                            .filter_map(|r| {
                                let rid = r.get("run_id").and_then(Value::as_str)?.to_string();
                                let prof = r
                                    .get("profile")
                                    .and_then(Value::as_str)
                                    .unwrap_or("run");
                                Some((rid, prof.to_string()))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                Some(Self {
                    id,
                    name,
                    elf_path,
                    arch,
                    functions,
                    run_count,
                    latest_wcet_root,
                    latest_wcet_cycles,
                    last_run_ids,
                })
            })
            .collect()
    }
}

#[derive(Clone, Debug)]
pub enum HomeEvent {
    OpenModel,
    NewBlankModel,
    TrySchedulingExample,
    OpenElf,
    TryFirmwareExample,
    OpenProject,
    OpenTextReport,
    ResumeWorkspace,
    OpenGuide,
    OpenRecentFirmware(String),
    CompareRecentFirmware {
        project_id: String,
        run_a: String,
        run_b: String,
    },
    DeleteRecentFirmware(String),
}

pub struct HomeView {
    pub engines: Vec<EngineHealth>,
    pub recent: Vec<RecentFirmwareItem>,
    pub can_resume: bool,
    pub resume_label: String,
}

impl EventEmitter<HomeEvent> for HomeView {}

impl HomeView {
    pub fn new() -> Self {
        Self {
            engines: Vec::new(),
            recent: Vec::new(),
            can_resume: false,
            resume_label: String::new(),
        }
    }

    fn render_step_pill(num: &str, label: &str, color: Rgba) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap_1p5()
            .px_2p5()
            .py_1()
            .rounded_md()
            .bg(theme::bg_elevated())
            .border_1()
            .border_color(theme::border_subtle())
            .child(
                div()
                    .w(px(18.0))
                    .h(px(18.0))
                    .rounded_full()
                    .bg(color)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme::bg_canvas())
                    .child(num.to_string()),
            )
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme::text_primary())
                    .child(label.to_string()),
            )
    }
}

impl Render for HomeView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let can_resume = self.can_resume;
        let resume_label = self.resume_label.clone();

        // Top Bar
        let top_bar = div()
            .w_full()
            .flex_shrink_0()
            .h(px(48.0))
            .px_5()
            .bg(theme::bg_topbar())
            .border_b_1()
            .border_color(theme::border_strong())
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2p5()
                    .child(
                        div()
                            .px_2()
                            .py_0p5()
                            .rounded_sm()
                            .bg(theme::tint_cyan())
                            .border_1()
                            .border_color(theme::accent_cyan())
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::accent_cyan())
                            .child("RT-PN"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::text_primary())
                            .child("Real-Time Systems Workbench"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .when(can_resume, |this| {
                        this.child(
                            Button::new("home-resume")
                                .small()
                                .with_variant(ButtonVariant::Primary)
                                .label(if resume_label.is_empty() {
                                    "Resume Workspace".to_string()
                                } else {
                                    format!("Resume: {resume_label}")
                                })
                                .on_click(cx.listener(|_, _, _, cx| {
                                    cx.emit(HomeEvent::ResumeWorkspace);
                                })),
                        )
                    })
                    .child(
                        Button::new("home-open-project")
                            .small()
                            .ghost()
                            .label("Open Project (.rtpn)")
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.emit(HomeEvent::OpenProject);
                            })),
                    )
                    .child(
                        Button::new("home-open-report")
                            .small()
                            .ghost()
                            .label("Open Text Report")
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.emit(HomeEvent::OpenTextReport);
                            })),
                    )
                    .child(
                        Button::new("home-guide")
                            .small()
                            .ghost()
                            .label("Workflow Guide")
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.emit(HomeEvent::OpenGuide);
                            })),
                    ),
            );

        // Card 1: Scheduling Analysis (Design-First / PTPN)
        let sched_card = div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .p_5()
            .rounded_lg()
            .bg(theme::bg_panel())
            .border_1()
            .border_color(theme::border_strong())
            .flex()
            .flex_col()
            .justify_between()
            .gap_4()
            .child(
                div()
                    .w_full()
                    .min_w_0()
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
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme::accent_cyan())
                                    .child("DESIGN-FIRST · PTPN"),
                            )
                            .child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded_sm()
                                    .bg(theme::tint_cyan())
                                    .text_xs()
                                    .text_color(theme::accent_cyan())
                                    .child("RTSL · TDG JSON · DOT"),
                            ),
                    )
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::text_primary())
                            .child("Scheduling & Deadlock Verification"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme::text_secondary())
                            .child(
                                "Author or import task graphs, configure scheduling and lock protocols, verify WCRT bounds and deadlock freedom, and step through Petri net or state-class traces.",
                            ),
                    )
                    .child(
                        div()
                            .pt_1()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(Self::render_step_pill("1", "Task & Lock Model", theme::accent_cyan()))
                            .child(div().text_xs().text_color(theme::text_muted()).child("->"))
                            .child(Self::render_step_pill("2", "Policy & Solver", theme::accent_cyan()))
                            .child(div().text_xs().text_color(theme::text_muted()).child("->"))
                            .child(Self::render_step_pill("3", "WCRT & Trace Proof", theme::accent_cyan())),
                    ),
            )
            .child(
                div()
                    .pt_2()
                    .border_t_1()
                    .border_color(theme::border_subtle())
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("home-open-model")
                            .small()
                            .with_variant(ButtonVariant::Primary)
                            .label("Open Task Model")
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.emit(HomeEvent::OpenModel);
                            })),
                    )
                    .child(
                        Button::new("home-new-model")
                            .small()
                            .outline()
                            .label("New Blank Model")
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.emit(HomeEvent::NewBlankModel);
                            })),
                    )
                    .child(
                        Button::new("home-try-sched")
                            .small()
                            .ghost()
                            .label("Try Scheduling Example ->")
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.emit(HomeEvent::TrySchedulingExample);
                            })),
                    ),
            );

        // Card 2: Binary Analysis (Code-First / ELF)
        let elf_card = div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .p_5()
            .rounded_lg()
            .bg(theme::bg_panel())
            .border_1()
            .border_color(theme::border_strong())
            .flex()
            .flex_col()
            .justify_between()
            .gap_4()
            .child(
                div()
                    .w_full()
                    .min_w_0()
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
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme::accent_teal())
                                    .child("CODE-FIRST · ELF"),
                            )
                            .child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded_sm()
                                    .bg(theme::tint_green())
                                    .text_xs()
                                    .text_color(theme::accent_teal())
                                    .child("ELF · AXF · OUT"),
                            ),
                    )
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::text_primary())
                            .child("Firmware Timing & Task Extraction"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme::text_secondary())
                            .child(
                                "Import an embedded firmware binary, select a target CPU and board timing model, inspect functions, CFG, disassembly, and reports, then bridge tasks into PTPN.",
                            ),
                    )
                    .child(
                        div()
                            .pt_1()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(Self::render_step_pill("1", "Target & Hardware", theme::accent_teal()))
                            .child(div().text_xs().text_color(theme::text_muted()).child("->"))
                            .child(Self::render_step_pill("2", "CFG & Local WCET", theme::accent_teal()))
                            .child(div().text_xs().text_color(theme::text_muted()).child("->"))
                            .child(Self::render_step_pill("3", "Bridge to PTPN", theme::accent_teal())),
                    ),
            )
            .child(
                div()
                    .pt_2()
                    .border_t_1()
                    .border_color(theme::border_subtle())
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("home-open-elf")
                            .small()
                            .with_variant(ButtonVariant::Primary)
                            .label("Open ELF Binary")
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.emit(HomeEvent::OpenElf);
                            })),
                    )
                    .child(
                        Button::new("home-try-elf")
                            .small()
                            .ghost()
                            .label("Try Firmware Example ->")
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.emit(HomeEvent::TryFirmwareExample);
                            })),
                    ),
            );

        // Recent Firmware Analyses (SQLite Workspace History)
        let mut recent_section = div()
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
                            .child("Recent Firmware Analyses"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme::text_muted())
                            .child("Cached runs open immediately without re-running elf2tdg"),
                    ),
            );

        if self.recent.is_empty() {
            recent_section = recent_section.child(
                div()
                    .p_4()
                    .rounded_md()
                    .bg(theme::bg_panel())
                    .border_1()
                    .border_color(theme::border_subtle())
                    .text_xs()
                    .text_color(theme::text_muted())
                    .child("No cached firmware analyses yet. Open an ELF binary or run the firmware example to populate workspace history."),
            );
        } else {
            let mut rows = div().flex().flex_col().gap_2();
            for (idx, item) in self.recent.iter().enumerate() {
                let pid = item.id.clone();
                let pid_del = item.id.clone();
                let can_cmp = item.last_run_ids.len() >= 2;
                let cmp_ids = if can_cmp {
                    Some((
                        item.id.clone(),
                        item.last_run_ids[1].0.clone(),
                        item.last_run_ids[0].0.clone(),
                    ))
                } else {
                    None
                };
                let wcet_str = match (&item.latest_wcet_root, item.latest_wcet_cycles) {
                    (Some(r), Some(c)) => format!("{r}: {c:.0} cy"),
                    (Some(r), None) => r.clone(),
                    _ => format!("{} functions", item.functions),
                };

                rows = rows.child(
                    div()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .bg(theme::bg_panel())
                        .border_1()
                        .border_color(theme::border_subtle())
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme::text_primary())
                                                .child(item.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .px_1p5()
                                                .py_0p5()
                                                .rounded_sm()
                                                .bg(theme::bg_elevated())
                                                .text_xs()
                                                .text_color(theme::text_secondary())
                                                .child(format!(
                                                    "{} · {} run(s)",
                                                    item.arch, item.run_count
                                                )),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(theme::accent_teal())
                                                .child(wcet_str),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme::text_muted())
                                        .truncate()
                                        .child(item.elf_path.clone()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .child(
                                    Button::new(SharedString::from(format!("rec-open-{idx}")))
                                        .xsmall()
                                        .outline()
                                        .label("Open")
                                        .on_click(cx.listener(move |_, _, _, cx| {
                                            cx.emit(HomeEvent::OpenRecentFirmware(pid.clone()));
                                        })),
                                )
                                .when_some(cmp_ids, |this, (p, ra, rb)| {
                                    this.child(
                                        Button::new(SharedString::from(format!("rec-cmp-{idx}")))
                                            .xsmall()
                                            .ghost()
                                            .label("Compare Last 2")
                                            .on_click(cx.listener(move |_, _, _, cx| {
                                                cx.emit(HomeEvent::CompareRecentFirmware {
                                                    project_id: p.clone(),
                                                    run_a: ra.clone(),
                                                    run_b: rb.clone(),
                                                });
                                            })),
                                    )
                                })
                                .child(
                                    Button::new(SharedString::from(format!("rec-del-{idx}")))
                                        .xsmall()
                                        .ghost()
                                        .label("Remove")
                                        .on_click(cx.listener(move |_, _, _, cx| {
                                            cx.emit(HomeEvent::DeleteRecentFirmware(
                                                pid_del.clone(),
                                            ));
                                        })),
                                ),
                        ),
                );
            }
            recent_section = recent_section.child(rows);
        }

        // Engine Health Footer
        let mut engine_bar = div()
            .w_full()
            .flex_shrink_0()
            .h(px(34.0))
            .px_5()
            .bg(theme::bg_topbar())
            .border_t_1()
            .border_color(theme::border_subtle())
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .text_xs();

        let mut engine_pills = div().flex().items_center().gap_3();
        for eng in &self.engines {
            let ok = eng.source != "missing";
            let src = eng.source.to_ascii_uppercase();
            let ver = eng.version.as_deref().unwrap_or("");
            let ext = if eng.external_override { " | EXTERNAL" } else { "" };
            engine_pills = engine_pills.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .child(
                        div()
                            .w(px(7.0))
                            .h(px(7.0))
                            .rounded_full()
                            .bg(if ok {
                                theme::accent_green()
                            } else {
                                theme::accent_red()
                            }),
                    )
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::text_primary())
                            .child(eng.name.to_ascii_uppercase()),
                    )
                    .child(
                        div()
                            .text_color(if ok {
                                theme::text_secondary()
                            } else {
                                theme::accent_red()
                            })
                            .child(if ok {
                                if ver.is_empty() {
                                    format!("{src}{ext}")
                                } else {
                                    format!("{src}{ext} · {ver}")
                                }
                            } else {
                                "unavailable".to_string()
                            }),
                    ),
            );
        }
        engine_bar = engine_bar
            .child(engine_pills)
            .child(
                div()
                    .text_color(theme::text_muted())
                    .child("Drop .rtsl, .json, .dot, .rtpn, .elf, or .txt onto this window to open"),
            );

        div()
            .size_full()
            .overflow_hidden()
            .bg(theme::bg_canvas())
            .flex()
            .flex_col()
            .child(top_bar)
            .child(
                div()
                    .id("home-scroll")
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .overflow_y_scroll()
                    .overflow_x_hidden()
                    .px_6()
                    .py_5()
                    .child(
                        div()
                            .w_full()
                            .max_w(px(1200.0))
                            .mx_auto()
                            .flex()
                            .flex_col()
                            .gap_5()
                            .child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .text_xl()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme::text_primary())
                                            .child("Real-Time Firmware Timing & Scheduling Workbench"),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(theme::text_secondary())
                                            .child(
                                                "Choose a guided workflow below to begin. Both pipelines share a unified system model so firmware timing bounds flow directly into scheduling verification.",
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .grid()
                                    .grid_cols(2)
                                    .gap_4()
                                    .child(sched_card)
                                    .child(elf_card),
                            )
                            .child(recent_section),
                    ),
            )
            .child(engine_bar)
    }
}
