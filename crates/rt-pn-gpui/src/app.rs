//! Root GPUI application shell for RT-PN (strict English UI).
//!
//! Coordinates the guided Home screen, the 4-step Scheduling Verification Pipeline (PTPN),
//! the 4-step Firmware Timing Pipeline (ELF), standalone Report Inspector, `.rtpn` v2
//! project save/load, drag-and-drop / CLI startup routing, Workflow Guide modal, and
//! collapsible Engine Log drawer.

use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::{Disableable as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rt_pn_core::project::{
    self, ProjectBudgets, ProjectFile, ProjectSolverOptions,
};
use rt_pn_core::{probe_all_engines, workspace, EngineHealth};

use crate::binary_workspace::{BinaryStep, BinaryWorkspaceEvent, BinaryWorkspaceView};
use crate::home_view::{HomeEvent, HomeView, RecentFirmwareItem};
use crate::ptpn_workspace::{
    ModelingTab, PtpnStep, SchedulingWorkspaceEvent, SchedulingWorkspaceView,
};
use crate::report_inspector::ReportInspectorView;
use crate::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ActiveScreen {
    Home,
    Scheduling,
    Binary,
    Report,
}

pub struct RtPnApp {
    screen: ActiveScreen,
    last_workspace: Option<ActiveScreen>,
    home: Entity<HomeView>,
    scheduling: Entity<SchedulingWorkspaceView>,
    binary: Entity<BinaryWorkspaceView>,
    standalone_report: Entity<ReportInspectorView>,
    engines: Vec<EngineHealth>,
    status_text: String,
    show_guide: bool,
    show_logs: bool,
    _subs: Vec<Subscription>,
}

impl RtPnApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let home = cx.new(|_| HomeView::new());
        let scheduling = cx.new(|cx| SchedulingWorkspaceView::new(window, cx));
        let binary = cx.new(|cx| BinaryWorkspaceView::new(window, cx));
        let standalone_report = cx.new(|cx| ReportInspectorView::new(window, cx));

        let sub_home = cx.subscribe_in(&home, window, Self::on_home_event);
        let sub_bin = cx.subscribe_in(&binary, window, Self::on_binary_event);
        let sub_sched = cx.subscribe_in(&scheduling, window, Self::on_scheduling_event);

        // Background startup probes: engine health + recent SQLite firmware analyses
        cx.spawn(async move |this, cx| {
            let (engines, recent) = cx
                .background_spawn(async move {
                    let eng = probe_all_engines();
                    let rec = workspace::recent(Some(12))
                        .map(|v| RecentFirmwareItem::from_workspace_json(&v))
                        .unwrap_or_default();
                    (eng, rec)
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.engines = engines.clone();
                app.home.update(cx, |h, cx| {
                    h.engines = engines;
                    h.recent = recent;
                    cx.notify();
                });
                cx.notify();
            });
        })
        .detach();

        let mut app = Self {
            screen: ActiveScreen::Home,
            last_workspace: None,
            home,
            scheduling,
            binary,
            standalone_report,
            engines: Vec::new(),
            status_text: "Ready".to_string(),
            show_guide: false,
            show_logs: false,
            _subs: vec![sub_home, sub_bin, sub_sched],
        };

        // Route CLI startup file argument if present
        let startup = project::startup_paths();
        if let Some(first) = startup.into_iter().next() {
            app.open_any_path(first, window, cx);
        }

        app
    }

    fn refresh_recent_history(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let rec = cx
                .background_spawn(async move {
                    workspace::recent(Some(12))
                        .map(|v| RecentFirmwareItem::from_workspace_json(&v))
                        .unwrap_or_default()
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.home.update(cx, |h, cx| {
                    h.recent = rec;
                    cx.notify();
                });
            });
        })
        .detach();
    }

    fn update_home_resume(&mut self, cx: &mut Context<Self>) {
        let can_resume = self.last_workspace.is_some();
        let label = match self.last_workspace {
            Some(ActiveScreen::Scheduling) => self.scheduling.read(cx).store.display_name(),
            Some(ActiveScreen::Binary) => self.binary.read(cx).display_name(),
            Some(ActiveScreen::Report) => "Report Inspector".to_string(),
            _ => String::new(),
        };
        self.home.update(cx, |h, cx| {
            h.can_resume = can_resume;
            h.resume_label = label;
            cx.notify();
        });
    }

    fn enter_screen(&mut self, screen: ActiveScreen, window: &mut Window, cx: &mut Context<Self>) {
        self.screen = screen;
        if screen != ActiveScreen::Home {
            self.last_workspace = Some(screen);
        }
        self.update_home_resume(cx);
        let title = match screen {
            ActiveScreen::Home => "RT-PN | Real-Time Systems Workbench".to_string(),
            ActiveScreen::Scheduling => {
                format!("RT-PN | {}", self.scheduling.read(cx).store.display_name())
            }
            ActiveScreen::Binary => {
                format!("RT-PN | {}", self.binary.read(cx).display_name())
            }
            ActiveScreen::Report => "RT-PN | Report Inspector".to_string(),
        };
        window.set_window_title(&title);
        cx.notify();
    }

    fn on_home_event(
        &mut self,
        _emitter: &Entity<HomeView>,
        event: &HomeEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            HomeEvent::OpenModel => self.pick_and_open_model(window, cx),
            HomeEvent::NewBlankModel => {
                self.scheduling.update(cx, |s, cx| s.new_blank_model(window, cx));
                self.enter_screen(ActiveScreen::Scheduling, window, cx);
            }
            HomeEvent::TrySchedulingExample => {
                self.scheduling
                    .update(cx, |s, cx| s.open_bundled_example(window, cx));
                self.enter_screen(ActiveScreen::Scheduling, window, cx);
            }
            HomeEvent::OpenElf => self.pick_and_open_elf(window, cx),
            HomeEvent::TryFirmwareExample => {
                self.binary.update(cx, |b, cx| b.open_bundled_example(cx));
                self.scheduling.update(cx, |s, _| s.has_linked_elf = true);
                self.enter_screen(ActiveScreen::Binary, window, cx);
            }
            HomeEvent::OpenProject => self.pick_and_open_project(window, cx),
            HomeEvent::OpenTextReport => self.pick_and_open_report(window, cx),
            HomeEvent::ResumeWorkspace => {
                if let Some(prev) = self.last_workspace {
                    self.enter_screen(prev, window, cx);
                }
            }
            HomeEvent::OpenGuide => {
                self.show_guide = true;
                cx.notify();
            }
            HomeEvent::OpenRecentFirmware(id) => {
                let id = id.clone();
                self.binary
                    .update(cx, |b, cx| b.restore_cached_project(id, cx));
                self.scheduling.update(cx, |s, _| s.has_linked_elf = true);
                self.enter_screen(ActiveScreen::Binary, window, cx);
            }
            HomeEvent::CompareRecentFirmware {
                project_id,
                run_a,
                run_b,
            } => {
                let (pid, ra, rb) = (project_id.clone(), run_a.clone(), run_b.clone());
                self.binary
                    .update(cx, |b, cx| b.compare_cached_runs(pid, ra, rb, cx));
                self.scheduling.update(cx, |s, _| s.has_linked_elf = true);
                self.enter_screen(ActiveScreen::Binary, window, cx);
            }
            HomeEvent::DeleteRecentFirmware(id) => {
                let id = id.clone();
                cx.spawn(async move |this, cx| {
                    let _ = cx
                        .background_spawn(async move { workspace::delete_project(&id) })
                        .await;
                    let _ = this.update(cx, |app, cx| {
                        app.refresh_recent_history(cx);
                    });
                })
                .detach();
            }
        }
    }

    fn on_binary_event(
        &mut self,
        _emitter: &Entity<BinaryWorkspaceView>,
        event: &BinaryWorkspaceEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            BinaryWorkspaceEvent::PromoteModel(model) => {
                let m = model.clone();
                self.scheduling.update(cx, |s, cx| {
                    s.has_linked_elf = true;
                    s.load_system_model(m, None, false, window, cx);
                });
                self.enter_screen(ActiveScreen::Scheduling, window, cx);
            }
            BinaryWorkspaceEvent::SyncElfCycles(cand) => {
                let c = cand.clone();
                self.scheduling.update(cx, |s, cx| {
                    s.refresh_elf_cycles(&c, cx);
                });
                self.enter_screen(ActiveScreen::Scheduling, window, cx);
            }
            BinaryWorkspaceEvent::SwitchToScheduling => {
                self.enter_screen(ActiveScreen::Scheduling, window, cx);
            }
            BinaryWorkspaceEvent::HistoryChanged => {
                self.refresh_recent_history(cx);
            }
            BinaryWorkspaceEvent::StatusMessage(msg) => {
                self.status_text = msg.clone();
                cx.notify();
            }
            BinaryWorkspaceEvent::TitleChanged(name) => {
                if self.screen == ActiveScreen::Binary {
                    window.set_window_title(&format!("RT-PN | {name}"));
                }
                self.update_home_resume(cx);
            }
        }
    }

    fn on_scheduling_event(
        &mut self,
        _emitter: &Entity<SchedulingWorkspaceView>,
        event: &SchedulingWorkspaceEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            SchedulingWorkspaceEvent::InspectElfFunction(sel) => {
                let s = sel.clone();
                self.binary
                    .update(cx, |b, cx| b.open_function_cfg(s, None, cx));
                self.enter_screen(ActiveScreen::Binary, window, cx);
            }
            SchedulingWorkspaceEvent::SwitchToBinary => {
                self.enter_screen(ActiveScreen::Binary, window, cx);
            }
            SchedulingWorkspaceEvent::StatusMessage(msg) => {
                self.status_text = msg.clone();
                cx.notify();
            }
            SchedulingWorkspaceEvent::TitleChanged(name) => {
                if self.screen == ActiveScreen::Scheduling {
                    window.set_window_title(&format!("RT-PN | {name}"));
                }
                self.update_home_resume(cx);
            }
            SchedulingWorkspaceEvent::ModelChanged(count, has_elf) => {
                self.binary.update(cx, |b, cx| {
                    b.promoted_task_count = *count;
                    b.has_existing_elf_tasks = *has_elf;
                    cx.notify();
                });
            }
        }
    }

    fn pick_and_open_model(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(p) = rfd::FileDialog::new()
            .set_title("Open Task Model (RTSL, DOT, TDG JSON, or Project)")
            .add_filter(
                "Task Models & Projects",
                &["rtsl", "json", "dot", "gv", "rtpn", "ptpn"],
            )
            .add_filter("All Files", &["*"])
            .pick_file()
        {
            self.open_any_path(p, window, cx);
        }
    }

    fn pick_and_open_elf(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(p) = rfd::FileDialog::new()
            .set_title("Open ELF Firmware Binary")
            .add_filter("ELF Binaries", &["elf", "out", "axf"])
            .add_filter("All Files", &["*"])
            .pick_file()
        {
            self.open_any_path(p, window, cx);
        }
    }

    fn pick_and_open_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(p) = rfd::FileDialog::new()
            .set_title("Open RT-PN Project (.rtpn)")
            .add_filter("RT-PN Project", &["rtpn"])
            .add_filter("All Files", &["*"])
            .pick_file()
        {
            self.open_project_file(p, window, cx);
        }
    }

    fn pick_and_open_report(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(p) = rfd::FileDialog::new()
            .set_title("Open Text Report or Log")
            .add_filter("Text & Reports", &["txt", "log", "md"])
            .add_filter("All Files", &["*"])
            .pick_file()
        {
            self.standalone_report
                .update(cx, |ri, cx| ri.open_file_path(p, cx));
            self.enter_screen(ActiveScreen::Report, window, cx);
        }
    }

    fn open_any_path(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        match ext.as_str() {
            "rtpn" => self.open_project_file(path, window, cx),
            "elf" | "out" | "axf" => {
                self.binary
                    .update(cx, |b, cx| b.open_elf_file(path, None, BinaryStep::Hardware, cx));
                self.scheduling.update(cx, |s, _| s.has_linked_elf = true);
                self.enter_screen(ActiveScreen::Binary, window, cx);
            }
            "txt" | "log" | "md" => {
                self.standalone_report
                    .update(cx, |ri, cx| ri.open_file_path(path, cx));
                self.enter_screen(ActiveScreen::Report, window, cx);
            }
            _ => {
                self.scheduling
                    .update(cx, |s, cx| s.open_model_file(path, false, window, cx));
                self.enter_screen(ActiveScreen::Scheduling, window, cx);
            }
        }
    }

    fn open_project_file(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        match project::load_project_file(&path) {
            Ok(proj) => {
                if proj.workflow == "binary" {
                    let elf = PathBuf::from(&proj.model_path);
                    self.binary.update(cx, |b, cx| {
                        b.open_elf_file(elf, proj.binary_options.clone(), BinaryStep::Timing, cx);
                    });
                    self.scheduling.update(cx, |s, _| s.has_linked_elf = true);
                    self.enter_screen(ActiveScreen::Binary, window, cx);
                } else {
                    self.scheduling.update(cx, |s, cx| {
                        s.options.max_states = proj.budgets.max_states;
                        s.options.timeout_secs = proj.budgets.timeout_secs;
                        s.options.max_memory_mb = proj.budgets.max_memory_mb;
                        if let Some(p) = proj.policy.clone() {
                            s.options.policy = p;
                        }
                        if let Some(t) = proj.tie.clone() {
                            s.options.tie = t;
                        }
                        if let Some(so) = &proj.solver_options {
                            so.apply_to(&mut s.options);
                        }
                        if let Some(model) = proj.model.clone() {
                            let src = (!proj.model_path.is_empty()).then(|| PathBuf::from(&proj.model_path));
                            s.load_system_model(model, src, false, window, cx);
                        } else if !proj.model_path.is_empty() {
                            s.open_model_file(PathBuf::from(&proj.model_path), false, window, cx);
                        }
                    });
                    self.enter_screen(ActiveScreen::Scheduling, window, cx);
                }
                self.status_text = format!("Opened project {}", path.display());
                cx.notify();
            }
            Err(err) => {
                self.status_text = err;
                cx.notify();
            }
        }
    }

    fn save_project_file(&mut self, cx: &mut Context<Self>) {
        let is_binary = self.screen == ActiveScreen::Binary;
        let default_name = if is_binary {
            format!("{}.rtpn", self.binary.read(cx).display_name())
        } else {
            format!("{}.rtpn", self.scheduling.read(cx).store.display_name())
        };
        let Some(target) = rfd::FileDialog::new()
            .set_title("Save RT-PN Project (.rtpn)")
            .set_file_name(default_name)
            .add_filter("RT-PN Project", &["rtpn"])
            .save_file()
        else {
            return;
        };

        let saved_at = format!(
            "{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0)
        );
        let proj = if is_binary {
            let b = self.binary.read(cx);
            ProjectFile {
                version: 2,
                workflow: "binary".to_string(),
                model_path: b
                    .elf_path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default(),
                model: None,
                stage: "analysis".to_string(),
                budgets: ProjectBudgets::default(),
                policy: None,
                tie: None,
                solver_options: None,
                binary_options: Some(b.options.clone()),
                saved_at,
            }
        } else {
            let s = self.scheduling.read(cx);
            ProjectFile {
                version: 2,
                workflow: "spec".to_string(),
                model_path: s
                    .store
                    .source_path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default(),
                model: s.store.model.clone(),
                stage: "results".to_string(),
                budgets: ProjectBudgets {
                    max_states: s.options.max_states,
                    timeout_secs: s.options.timeout_secs,
                    max_memory_mb: s.options.max_memory_mb,
                },
                policy: Some(s.effective_policy()),
                tie: Some(s.options.tie.clone()),
                solver_options: Some(ProjectSolverOptions::from_run_options(&s.options)),
                binary_options: None,
                saved_at,
            }
        };

        match project::save_project_file(&target, &proj) {
            Ok(_) => {
                if !is_binary {
                    self.scheduling.update(cx, |s, _| s.store.mark_saved(None));
                }
                self.status_text = format!("Saved project to {}", target.display());
            }
            Err(err) => self.status_text = err,
        }
        cx.notify();
    }

    fn render_guide_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .absolute()
            .inset_0()
            .bg(rgba(0x00000099))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px(740.0))
                    .p_5()
                    .rounded_lg()
                    .bg(theme::bg_panel())
                    .border_1()
                    .border_color(theme::border_strong())
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme::text_primary())
                                    .child("RT-PN Dual-Workspace Workflow Guide"),
                            )
                            .child(
                                Button::new("guide-close")
                                    .xsmall()
                                    .outline()
                                    .label("Close")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.show_guide = false;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .grid()
                            .grid_cols(2)
                            .gap_4()
                            .text_xs()
                            .child(
                                div()
                                    .min_w_0()
                                    .p_3()
                                    .rounded_md()
                                    .bg(theme::bg_elevated())
                                    .flex()
                                    .flex_col()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme::accent_cyan())
                                            .child("Scheduling Verification Pipeline (PTPN)"),
                                    )
                                    .child(div().text_color(theme::text_secondary()).child("1. System Modeling: edit tasks, dependencies, cores/locks, or RTSL/JSON/DOT source."))
                                    .child(div().text_color(theme::text_secondary()).child("2. Policy & Solver: pick scheduling protocol, verification preset, and state-space budgets."))
                                    .child(div().text_color(theme::text_secondary()).child("3. Verdict & Benchmark: inspect deadlocks, BCRT/WCRT decomposition, timing windows, and 11-policy sweep."))
                                    .child(div().text_color(theme::text_secondary()).child("4. Replay & Evidence: step through Token-Game or Exact SCG witnesses, compare policies, or review full reports.")),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .p_3()
                                    .rounded_md()
                                    .bg(theme::bg_elevated())
                                    .flex()
                                    .flex_col()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme::accent_teal())
                                            .child("Firmware Timing Pipeline (ELF)"),
                                    )
                                    .child(div().text_color(theme::text_secondary()).child("1. Target & Hardware: choose a CPU preset or .toml board profile, caches, memory waits, and loop bounds."))
                                    .child(div().text_color(theme::text_secondary()).child("2. Code & Control Flow: browse Overview, Functions, interactive CFG & disassembly, Memory Map, and Report Inspector."))
                                    .child(div().text_color(theme::text_secondary()).child("3. Timing & WCET: inspect entry-point WCET bounds, highlight worst paths on CFG, and run A/B profile comparisons."))
                                    .child(div().text_color(theme::text_secondary()).child("4. Task Bridge: convert units and promote firmware roots/locks/edges directly into a PTPN scheduling model.")),
                            ),
                    ),
            )
            .into_any_element()
    }
}

impl Render for RtPnApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.screen == ActiveScreen::Home {
            return div()
                .size_full()
                .relative()
                .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                    if let Some(first) = paths.paths().first() {
                        this.open_any_path(first.clone(), window, cx);
                    }
                }))
                .child(self.home.clone())
                .when(self.show_guide, |d| d.child(self.render_guide_modal(cx)))
                .into_any_element();
        }

        let is_sched = self.screen == ActiveScreen::Scheduling;
        let is_bin = self.screen == ActiveScreen::Binary;

        let active_name = match self.screen {
            ActiveScreen::Scheduling => {
                let s = self.scheduling.read(cx);
                format!(
                    "{}{}",
                    s.store.display_name(),
                    if s.store.dirty { " *" } else { "" }
                )
            }
            ActiveScreen::Binary => self.binary.read(cx).display_name(),
            ActiveScreen::Report => "Standalone Report Inspector".to_string(),
            ActiveScreen::Home => String::new(),
        };

        let sched_busy = self.scheduling.read(cx).busy;
        let sched_stale = self.scheduling.read(cx).store.is_stale();
        let sched_can_undo = self.scheduling.read(cx).store.can_undo();
        let sched_can_redo = self.scheduling.read(cx).store.can_redo();
        let sched_core_any = self.scheduling.read(cx).store.has_core_any();
        let bin_busy = self.binary.read(cx).busy;
        let bin_dirty = self.binary.read(cx).config_dirty;

        let header = div()
            .w_full()
            .flex_shrink_0()
            .h(px(46.0))
            .px_3()
            .bg(theme::bg_topbar())
            .border_b_1()
            .border_color(theme::border_strong())
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("nav-home")
                            .xsmall()
                            .ghost()
                            .label("<- Home")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.enter_screen(ActiveScreen::Home, window, cx);
                            })),
                    )
                    .child(
                        div()
                            .px_1p5()
                            .py_0p5()
                            .rounded_sm()
                            .bg(if is_bin {
                                theme::tint_green()
                            } else {
                                theme::tint_cyan()
                            })
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(if is_bin {
                                theme::accent_teal()
                            } else {
                                theme::accent_cyan()
                            })
                            .child(if is_bin {
                                "ELF"
                            } else if is_sched {
                                "PTPN"
                            } else {
                                "REPORT"
                            }),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::text_primary())
                            .child(active_name),
                    )
                    .when(is_sched, |d| {
                        d.child(div().w(px(1.0)).h(px(16.0)).bg(theme::border_subtle()))
                            .child(
                                Button::new("tb-undo")
                                    .xsmall()
                                    .ghost()
                                    .disabled(!sched_can_undo)
                                    .label("Undo")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.scheduling.update(cx, |s, cx| s.undo(window, cx));
                                    })),
                            )
                            .child(
                                Button::new("tb-redo")
                                    .xsmall()
                                    .ghost()
                                    .disabled(!sched_can_redo)
                                    .label("Redo")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.scheduling.update(cx, |s, cx| s.redo(window, cx));
                                    })),
                            )
                            .child(
                                Button::new("tb-check")
                                    .xsmall()
                                    .ghost()
                                    .label("Check Model")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.scheduling.update(cx, |s, cx| s.check_model_backend(cx));
                                    })),
                            )
                            .when(sched_core_any, |el| {
                                el.child(
                                    Button::new("tb-alloc")
                                        .xsmall()
                                        .outline()
                                        .label("Auto-Allocate Cores")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.scheduling.update(cx, |s, cx| {
                                                s.step = PtpnStep::Modeling;
                                                s.modeling_tab = ModelingTab::CoresLocks;
                                                s.run_core_allocation(cx);
                                            });
                                        })),
                                )
                            })
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .when(is_sched, |d| {
                        d.child(
                            Button::new("tb-open-model")
                                .xsmall()
                                .ghost()
                                .label("Open")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.pick_and_open_model(window, cx);
                                })),
                        )
                        .child(
                            Button::new("tb-new-model")
                                .xsmall()
                                .ghost()
                                .label("New")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.scheduling.update(cx, |s, cx| s.new_blank_model(window, cx));
                                })),
                        )
                        .child(
                            Button::new("tb-example-sched")
                                .xsmall()
                                .ghost()
                                .label("Example")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.scheduling
                                        .update(cx, |s, cx| s.open_bundled_example(window, cx));
                                })),
                        )
                    })
                    .when(is_bin, |d| {
                        d.child(
                            Button::new("tb-open-elf")
                                .xsmall()
                                .ghost()
                                .label("Open ELF")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.pick_and_open_elf(window, cx);
                                })),
                        )
                        .child(
                            Button::new("tb-example-elf")
                                .xsmall()
                                .ghost()
                                .label("Example")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.binary.update(cx, |b, cx| b.open_bundled_example(cx));
                                })),
                        )
                    })
                    .when(is_sched || is_bin, |d| {
                        d.child(
                            Button::new("tb-save-proj")
                                .xsmall()
                                .ghost()
                                .label("Save .rtpn")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.save_project_file(cx);
                                })),
                        )
                        .child(
                            Button::new("tb-open-proj")
                                .xsmall()
                                .ghost()
                                .label("Open .rtpn")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.pick_and_open_project(window, cx);
                                })),
                        )
                    })
                    .child(
                        Button::new("tb-guide")
                            .xsmall()
                            .ghost()
                            .label("Guide")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_guide = !this.show_guide;
                                cx.notify();
                            })),
                    )
                    .when(is_sched, |d| {
                        if sched_busy {
                            d.child(
                                Button::new("tb-cancel")
                                    .small()
                                    .with_variant(ButtonVariant::Danger)
                                    .label("Cancel Run")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.scheduling.update(cx, |s, cx| s.cancel_verification(cx));
                                    })),
                            )
                        } else {
                            d.child(
                                Button::new("tb-run-ptpn")
                                    .small()
                                    .with_variant(ButtonVariant::Primary)
                                    .label(if sched_stale {
                                        "Re-run Verification (Modified)"
                                    } else {
                                        "Run Verification"
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.scheduling.update(cx, |s, cx| s.run_verification(cx));
                                    })),
                            )
                        }
                    })
                    .when(is_bin, |d| {
                        d.child(
                            Button::new("tb-run-elf")
                                .small()
                                .with_variant(ButtonVariant::Primary)
                                .disabled(bin_busy)
                                .label(if bin_busy {
                                    "Analyzing..."
                                } else if bin_dirty {
                                    "Re-run Timing (Config Updated)"
                                } else {
                                    "Run Timing Analysis"
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.binary.update(cx, |b, cx| {
                                        let st = if b.step == BinaryStep::Hardware {
                                            BinaryStep::Timing
                                        } else {
                                            b.step
                                        };
                                        b.run_analysis(st, cx);
                                    });
                                })),
                        )
                    }),
            );

        let logs_lines: Vec<String> = if is_bin {
            self.binary.read(cx).engine_logs.clone()
        } else {
            self.scheduling.read(cx).engine_logs.clone()
        };

        let footer_summary = if is_bin {
            let b = self.binary.read(cx);
            if b.busy {
                b.busy_label.clone()
            } else if let Some(wf) = &b.workflow {
                format!(
                    "{} functions · {} blocks · {} roots · {}",
                    wf.functions,
                    wf.blocks,
                    wf.roots.len(),
                    b.active_cpu_label().unwrap_or_else(|| "no CPU".into())
                )
            } else {
                self.status_text.clone()
            }
        } else if is_sched {
            let s = self.scheduling.read(cx);
            if s.busy {
                "Running ptpn formal verification...".to_string()
            } else if let Some(m) = &s.store.model {
                format!(
                    "{} tasks · {} cores · unit: {} · policy: {} · {} check(s)",
                    m.tasks.len(),
                    m.cores,
                    m.time_unit,
                    s.effective_policy(),
                    s.diagnostics.len()
                )
            } else {
                self.status_text.clone()
            }
        } else {
            self.status_text.clone()
        };

        let footer = div()
            .bg(theme::bg_topbar())
            .border_t_1()
            .border_color(theme::border_subtle())
            .flex()
            .flex_col()
            .when(self.show_logs, |d| {
                let tail: String = logs_lines
                    .iter()
                    .rev()
                    .take(80)
                    .rev()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\n");
                d.child(
                    div()
                        .id("engine-log-drawer")
                        .h(px(160.0))
                        .overflow_y_scroll()
                        .p_3()
                        .bg(theme::bg_canvas())
                        .border_b_1()
                        .border_color(theme::border_subtle())
                        .text_xs()
                        .text_color(theme::text_secondary())
                        .child(if tail.is_empty() {
                            "No engine output yet.".to_string()
                        } else {
                            tail
                        }),
                )
            })
            .child(
                div()
                    .h(px(28.0))
                    .px_3()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_xs()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(7.0))
                                    .h(px(7.0))
                                    .rounded_full()
                                    .bg(if sched_busy || bin_busy {
                                        theme::accent_amber()
                                    } else {
                                        theme::accent_green()
                                    }),
                            )
                            .child(div().text_color(theme::text_secondary()).child(footer_summary)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_color(theme::text_muted())
                                    .truncate()
                                    .child(self.status_text.clone()),
                            )
                            .child(
                                Button::new("toggle-engine-log")
                                    .xsmall()
                                    .ghost()
                                    .label(format!(
                                        "Engine Log ({})",
                                        logs_lines.len()
                                    ))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.show_logs = !this.show_logs;
                                        cx.notify();
                                    })),
                            ),
                    ),
            );

        let workspace_body: AnyElement = match self.screen {
            ActiveScreen::Scheduling => self.scheduling.clone().into_any_element(),
            ActiveScreen::Binary => self.binary.clone().into_any_element(),
            ActiveScreen::Report => self.standalone_report.clone().into_any_element(),
            ActiveScreen::Home => self.home.clone().into_any_element(),
        };

        div()
            .size_full()
            .overflow_hidden()
            .relative()
            .bg(theme::bg_canvas())
            .flex()
            .flex_col()
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                if let Some(first) = paths.paths().first() {
                    this.open_any_path(first.clone(), window, cx);
                }
            }))
            .child(header)
            .child(div().flex_1().min_h_0().min_w_0().w_full().overflow_hidden().child(workspace_body))
            .child(footer)
            .when(self.show_guide, |d| d.child(self.render_guide_modal(cx)))
            .into_any_element()
    }
}
