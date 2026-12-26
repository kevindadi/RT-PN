//! Workspace 2: Dual-Mode Interactive P-TPN Simulation, SCG Explorer,
//! WCRT / Policy Sweep, and SystemModel Studio Workbench.
//!
//! Keyboard shortcuts when focused:
//! - `Space`      : Play / Pause
//! - `Right` / `.`: Single auto-step forward
//! - `Left` / `,` : Step back (undo)
//! - `r`          : Reset simulation
//! - `t`          : Toggle Token Game <-> SCG Exact
//! - `g`          : Toggle Petri Net Canvas <-> SCG Graph Canvas
//! - `f`          : Fit / Reset viewport zoom & pan
//! - `1`..`9`     : Fire N-th fireable transition / SCG branch immediately

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::Sizable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rt_pn_core::binary::{self, ElfSystemCandidates};
use rt_pn_core::cli::{self, PolicySweepRow, RunOptions};
use rt_pn_core::graph::Graph;
use rt_pn_core::layout::{LayoutDirection, LayoutGraph};
use rt_pn_core::model::AnalysisResult;
use rt_pn_core::simulator::{
    AutoStepStrategy, ScgSimulator, SimMode, SimViewSnapshot, TokenGameSimulator,
};
use rt_pn_core::system_model::{
    self, SystemModel, TaskActivation, TaskPlacement, TaskSpec, TimingSegment, TimingSource,
};
use rt_pn_core::{examples_directory, workbench};

use crate::ptpn_metrics_panel::render_metrics_and_sweep;
use crate::theme;

const POLICIES: &[&str] = &[
    "fixed_prior_with_resume",
    "fixed_prior_with_restart",
    "pip",
    "pcp",
    "srp",
    "rm",
    "dm",
    "edf",
    "fifo",
    "llf",
];

const REDUCTIONS: &[&str] = &["none", "upper-bound", "cone", "symmetry", "screen"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CenterTab {
    PetriNet,
    ScgGraph,
    MetricsSweep,
    ModelStudio,
}

pub struct SendReportEvent {
    pub title: String,
    pub text: String,
}

impl EventEmitter<SendReportEvent> for PtpnSimView {}

pub struct PtpnSimView {
    pub model_path: Option<PathBuf>,
    pub system_model: Option<SystemModel>,
    pub policy_idx: usize,
    pub tie_arbitrary: bool,
    pub reduction_idx: usize,
    pub certify_periodic: bool,
    pub check_max_suspension: bool,
    pub recovery_cost: u64,

    pub analysis: Option<AnalysisResult>,
    pub docs: Option<workbench::WorkbenchDocs>,
    pub net_layout: LayoutGraph,
    pub scg_layout: LayoutGraph,
    pub selected_node_id: Option<String>,

    pub center_tab: CenterTab,
    pub sim_mode: SimMode,
    pub scg_sim: Option<ScgSimulator>,
    pub token_sim: Option<TokenGameSimulator>,
    pub strategy: AutoStepStrategy,

    pub sweep_rows: Vec<PolicySweepRow>,
    pub sweep_busy: bool,

    pub playing: bool,
    pub play_interval_ms: u64,
    pub busy: bool,
    pub status_msg: String,
    pub zh: bool,

    // Canvas pan/zoom state
    pub pan_x: f32,
    pub pan_y: f32,
    pub zoom: f32,
    dragging: bool,
    last_drag_pos: Option<Point<Pixels>>,

    focus_handle: FocusHandle,
    cancel_flag: Arc<AtomicBool>,
    trace_scroll: UniformListScrollHandle,
}

impl PtpnSimView {
    pub fn new(zh: bool, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        let mut view = Self {
            model_path: None,
            system_model: None,
            policy_idx: 0,
            tie_arbitrary: false,
            reduction_idx: 0,
            certify_periodic: false,
            check_max_suspension: false,
            recovery_cost: 0,
            analysis: None,
            docs: None,
            net_layout: LayoutGraph::default(),
            scg_layout: LayoutGraph::default(),
            selected_node_id: None,
            center_tab: CenterTab::PetriNet,
            sim_mode: SimMode::TokenGame,
            scg_sim: None,
            token_sim: None,
            strategy: AutoStepStrategy::Earliest,
            sweep_rows: Vec::new(),
            sweep_busy: false,
            playing: false,
            play_interval_ms: 500,
            busy: false,
            status_msg: "Select a model or click a built-in example to start P-TPN simulation."
                .to_string(),
            zh,
            pan_x: 24.0,
            pan_y: 24.0,
            zoom: 1.0,
            dragging: false,
            last_drag_pos: None,
            focus_handle,
            cancel_flag: Arc::new(AtomicBool::new(false)),
            trace_scroll: UniformListScrollHandle::new(),
        };

        if let Some(base) = examples_directory() {
            let hw = base.join("ptpn").join("motivating-examples").join("hw.json");
            if hw.is_file() {
                view.run_model(hw, cx);
            }
        }
        view
    }

    pub fn active_policy(&self) -> &'static str {
        POLICIES[self.policy_idx % POLICIES.len()]
    }

    pub fn active_reduction(&self) -> &'static str {
        REDUCTIONS[self.reduction_idx % REDUCTIONS.len()]
    }

    fn current_run_options(&self) -> RunOptions {
        RunOptions {
            max_states: 20_000,
            timeout_secs: 30,
            max_memory_mb: 2048,
            policy: self.active_policy().to_string(),
            tie: if self.tie_arbitrary {
                "arbitrary".to_string()
            } else {
                "fifo".to_string()
            },
            reduction: self.active_reduction().to_string(),
            certify_periodic: self.certify_periodic,
            check_max_suspension: self.check_max_suspension,
            recovery_cost: (self.recovery_cost > 0).then_some(self.recovery_cost),
            ..Default::default()
        }
    }

    pub fn load_bridged_elf_candidates(
        &mut self,
        candidates: ElfSystemCandidates,
        cx: &mut Context<Self>,
    ) {
        let freq = candidates.frequency_hz.unwrap_or(0.0);
        let default_period = if freq > 0.0 {
            (freq * 0.01).round() // 10 ms in clock cycles
        } else {
            100_000.0
        };
        let model = binary::promote_candidates_to_model(&candidates, default_period);
        if let Some(idx) = POLICIES.iter().position(|&p| p == model.policy) {
            self.policy_idx = idx;
        }
        self.system_model = Some(model.clone());
        self.center_tab = CenterTab::PetriNet;
        self.run_system_model(model, cx);
    }

    pub fn run_system_model(&mut self, model: SystemModel, cx: &mut Context<Self>) {
        match system_model::write_model_tdg_artifact(&model, false, "gpui") {
            Ok(path) => {
                self.system_model = Some(model);
                self.run_model_internal(path, false, cx);
            }
            Err(err) => {
                self.status_msg = format!("Cannot export SystemModel to TDG JSON: {err}");
                cx.notify();
            }
        }
    }

    pub fn run_model(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.run_model_internal(path, true, cx);
    }

    fn run_model_internal(&mut self, path: PathBuf, reimport_model: bool, cx: &mut Context<Self>) {
        let Some(cli_path) = cli::resolve_cli() else {
            self.status_msg = "ptpn CLI not found — run `just stage` first.".to_string();
            cx.notify();
            return;
        };

        self.playing = false;
        self.model_path = Some(path.clone());
        self.busy = true;
        self.sweep_rows.clear();
        self.status_msg = format!(
            "Running ptpn analyze ({}) on {}...",
            self.active_policy(),
            path.file_name().and_then(|s| s.to_str()).unwrap_or("model")
        );
        cx.notify();

        let opts = self.current_run_options();
        let cancel = Arc::clone(&self.cancel_flag);
        cancel.store(false, std::sync::atomic::Ordering::Relaxed);

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let imported = if reimport_model {
                        system_model::import_file(&path).ok()
                    } else {
                        None
                    };
                    let res = cli::run_analysis(&cli_path, &path, &opts, &cancel, |_| {});
                    let docs = workbench::render(&res);
                    let net_layout = if res.net.valid {
                        LayoutGraph::compute(
                            &Graph::from_petri(&res.net),
                            LayoutDirection::LeftToRight,
                        )
                    } else {
                        LayoutGraph::default()
                    };
                    let scg_layout = if res.scg.valid && res.scg.nodes.len() <= 400 {
                        LayoutGraph::compute(
                            &Graph::from_state(&res.scg),
                            LayoutDirection::LeftToRight,
                        )
                    } else {
                        LayoutGraph::default()
                    };
                    (imported, res, docs, net_layout, scg_layout)
                })
                .await;

            let _ = this.update(cx, |view, cx| {
                let (imported, res, docs, net_layout, scg_layout) = result;
                view.busy = false;
                if let Some(m) = imported {
                    view.system_model = Some(m);
                }
                if !res.ok {
                    view.status_msg = format!("ptpn error: {}", res.error);
                    view.analysis = Some(res);
                    view.docs = Some(docs);
                    cx.notify();
                    return;
                }
                let scg_sim = ScgSimulator::from_analysis(&res);
                let token_sim = TokenGameSimulator::from_petri(&res.net);
                let states_n = res.scg.nodes.len();
                let places_n = res.net.places.len();
                let trans_n = res.net.transitions.len();
                let elapsed = res.elapsed_ms;

                view.net_layout = net_layout;
                view.scg_layout = scg_layout;
                view.scg_sim = Some(scg_sim);
                view.token_sim = Some(token_sim);
                view.analysis = Some(res);
                view.docs = Some(docs);
                view.selected_node_id = None;
                view.pan_x = 24.0;
                view.pan_y = 24.0;
                view.zoom = 1.0;
                view.status_msg = format!(
                    "Verified in {elapsed} ms — {places_n} places, {trans_n} transitions, {states_n} state classes"
                );
                cx.notify();
            });
        })
        .detach();
    }

    fn run_policy_sweep(&mut self, cx: &mut Context<Self>) {
        let Some(cli_path) = cli::resolve_cli() else {
            return;
        };
        let Some(model_path) = self.model_path.clone() else {
            return;
        };
        self.sweep_busy = true;
        self.status_msg = "Running parallel sweep across 10 scheduling policies...".to_string();
        cx.notify();

        let tie = if self.tie_arbitrary {
            "arbitrary".to_string()
        } else {
            "fifo".to_string()
        };
        cx.spawn(async move |this, cx| {
            let rows = cx
                .background_spawn(async move {
                    cli::run_policy_sweep(&cli_path, &model_path, POLICIES, &tie, 6_000, 15)
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.sweep_busy = false;
                view.status_msg = format!("Policy sweep complete ({} policies evaluated)", rows.len());
                view.sweep_rows = rows;
                cx.notify();
            });
        })
        .detach();
    }

    fn open_model_dialog(&mut self, cx: &mut Context<Self>) {
        let picked = rfd::FileDialog::new()
            .set_title("Open Task Model (TDG JSON / RTSL / DOT)")
            .add_filter("Task Models", &["json", "rtsl", "dot", "gv"])
            .add_filter("All Files", &["*"])
            .pick_file();
        if let Some(path) = picked {
            self.run_model(path, cx);
        }
    }

    fn export_model(&mut self, fmt: &str, cx: &mut Context<Self>) {
        let Some(model) = &self.system_model else {
            return;
        };
        let content = match fmt {
            "rtsl" => Ok(system_model::to_rtsl(model)),
            _ => system_model::to_tdg_json(model, false)
                .and_then(|v| serde_json::to_string_pretty(&v).map_err(|e| e.to_string())),
        };
        let text = match content {
            Ok(t) => t,
            Err(e) => {
                self.status_msg = format!("Export error: {e}");
                cx.notify();
                return;
            }
        };
        let ext = if fmt == "rtsl" { "rtsl" } else { "json" };
        let target = rfd::FileDialog::new()
            .set_title("Export SystemModel")
            .set_file_name(format!("{}.{ext}", model.name))
            .add_filter("Model", &[ext])
            .save_file();
        if let Some(path) = target {
            match std::fs::write(&path, text) {
                Ok(()) => self.status_msg = format!("Saved model to {}", path.display()),
                Err(e) => self.status_msg = format!("Write failed: {e}"),
            }
            cx.notify();
        }
    }

    fn load_sample(&mut self, which: &str, cx: &mut Context<Self>) {
        let Some(base) = examples_directory() else {
            self.status_msg = "examples/ directory not found".to_string();
            cx.notify();
            return;
        };
        let path = match which {
            "hw" => base.join("ptpn").join("motivating-examples").join("hw.json"),
            "deadlock" => base
                .parent()
                .map(|root| root.join("tests/fixtures/ptpn/deadlock-locks.json"))
                .unwrap_or_else(|| base.join("ptpn/motivating-examples/hw.json")),
            _ => base
                .parent()
                .map(|root| root.join("engines/prioritized-tpn/benchmarks/examples/demo.json"))
                .unwrap_or_else(|| base.join("ptpn/motivating-examples/hw.json")),
        };
        if !path.is_file() {
            self.status_msg = format!("Sample not found: {}", path.display());
            cx.notify();
            return;
        }
        self.run_model(path, cx);
    }

    fn current_snapshot(&self) -> Option<SimViewSnapshot> {
        match self.sim_mode {
            SimMode::ScgExact => self.scg_sim.as_ref().map(|s| s.snapshot()),
            SimMode::TokenGame => self.token_sim.as_ref().map(|s| s.snapshot()),
        }
    }

    fn step_auto(&mut self, cx: &mut Context<Self>) -> bool {
        let advanced = match self.sim_mode {
            SimMode::ScgExact => self.scg_sim.as_mut().is_some_and(|s| s.auto_step()),
            SimMode::TokenGame => self
                .token_sim
                .as_mut()
                .is_some_and(|s| s.auto_step(self.strategy)),
        };
        if !advanced {
            self.playing = false;
        }
        cx.notify();
        advanced
    }

    fn step_back(&mut self, cx: &mut Context<Self>) {
        self.playing = false;
        match self.sim_mode {
            SimMode::ScgExact => {
                if let Some(s) = &mut self.scg_sim {
                    s.step_back();
                }
            }
            SimMode::TokenGame => {
                if let Some(s) = &mut self.token_sim {
                    s.step_back();
                }
            }
        }
        cx.notify();
    }

    fn reset_sim(&mut self, cx: &mut Context<Self>) {
        self.playing = false;
        match self.sim_mode {
            SimMode::ScgExact => {
                if let Some(s) = &mut self.scg_sim {
                    s.reset();
                }
            }
            SimMode::TokenGame => {
                if let Some(s) = &mut self.token_sim {
                    s.reset();
                }
            }
        }
        cx.notify();
    }

    fn fire_action(&mut self, action_id: usize, cx: &mut Context<Self>) {
        self.playing = false;
        match self.sim_mode {
            SimMode::ScgExact => {
                if let Some(s) = &mut self.scg_sim {
                    s.fire_edge(action_id);
                }
            }
            SimMode::TokenGame => {
                if let Some(s) = &mut self.token_sim {
                    s.fire_transition(action_id);
                }
            }
        }
        cx.notify();
    }

    fn fire_by_transition_name(&mut self, name: &str, cx: &mut Context<Self>) {
        let Some(snap) = self.current_snapshot() else {
            return;
        };
        if let Some(opt) = snap
            .fireable_options
            .iter()
            .find(|o| o.transition_name == name && o.can_fire_now)
        {
            self.fire_action(opt.action_id, cx);
        }
    }

    fn toggle_play(&mut self, cx: &mut Context<Self>) {
        self.playing = !self.playing;
        cx.notify();
        if !self.playing {
            return;
        }
        cx.spawn(async move |this, cx| {
            loop {
                let delay = this
                    .read_with(cx, |v, _| (v.playing, v.play_interval_ms))
                    .unwrap_or((false, 500));
                if !delay.0 {
                    break;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(delay.1))
                    .await;
                let keep_going = this
                    .update(cx, |view, cx| {
                        if !view.playing {
                            return false;
                        }
                        view.step_auto(cx)
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    fn handle_key_down(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let key = ev.keystroke.key.as_str();
        match key {
            "space" => self.toggle_play(cx),
            "right" | "." => {
                self.playing = false;
                self.step_auto(cx);
            }
            "left" | "," => self.step_back(cx),
            "r" => self.reset_sim(cx),
            "t" => {
                self.playing = false;
                self.sim_mode = if self.sim_mode == SimMode::TokenGame {
                    SimMode::ScgExact
                } else {
                    SimMode::TokenGame
                };
                cx.notify();
            }
            "g" => {
                self.center_tab = if self.center_tab == CenterTab::PetriNet {
                    CenterTab::ScgGraph
                } else {
                    CenterTab::PetriNet
                };
                self.pan_x = 24.0;
                self.pan_y = 24.0;
                self.zoom = 1.0;
                cx.notify();
            }
            "f" => {
                self.pan_x = 24.0;
                self.pan_y = 24.0;
                self.zoom = 1.0;
                cx.notify();
            }
            d if d.len() == 1 && d.as_bytes()[0].is_ascii_digit() && d != "0" => {
                let idx = (d.as_bytes()[0] - b'1') as usize;
                if let Some(snap) = self.current_snapshot() {
                    if let Some(opt) = snap.fireable_options.get(idx).filter(|o| o.can_fire_now) {
                        self.fire_action(opt.action_id, cx);
                    }
                }
            }
            _ => {}
        }
    }

    fn send_report_to_triage(&mut self, cx: &mut Context<Self>) {
        let Some(docs) = &self.docs else {
            return;
        };
        let full = format!(
            "{}\n\n{}\n\n{}\n\n{}\n",
            docs.report, docs.dag, docs.ptpn, docs.state
        );
        let name = self
            .model_path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("ptpn-model");
        cx.emit(SendReportEvent {
            title: format!("{name}.ptpn-report.txt"),
            text: full,
        });
    }
}

impl Render for PtpnSimView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let zh = self.zh;
        let snap = self.current_snapshot();

        // Top model & solver toolbar
        let top_bar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1p5()
            .px_3()
            .py_2()
            .bg(theme::bg_panel())
            .border_b_1()
            .border_color(theme::border_subtle())
            .child(
                Button::new("open-ptpn-model")
                    .xsmall()
                    .primary()
                    .label(if zh { "打开模型" } else { "Open Model" })
                    .on_click(cx.listener(|this, _, _, cx| this.open_model_dialog(cx))),
            )
            .child(
                Button::new("sample-hw")
                    .xsmall()
                    .label(if zh { "示例: hw" } else { "Sample: hw" })
                    .on_click(cx.listener(|this, _, _, cx| this.load_sample("hw", cx))),
            )
            .child(
                Button::new("sample-deadlock")
                    .xsmall()
                    .label(if zh { "示例: 死锁" } else { "Sample: Deadlock" })
                    .on_click(cx.listener(|this, _, _, cx| this.load_sample("deadlock", cx))),
            )
            .child(
                Button::new("sample-demo")
                    .xsmall()
                    .label(if zh { "示例: demo" } else { "Sample: Demo" })
                    .on_click(cx.listener(|this, _, _, cx| this.load_sample("demo", cx))),
            )
            .child(div().w(px(1.0)).h(px(16.0)).bg(theme::border_strong()))
            .child(
                Button::new("subtab-petri")
                    .xsmall()
                    .with_variant(if self.center_tab == CenterTab::PetriNet {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .label(if zh { "P-TPN 模拟网 [g]" } else { "Petri Net [g]" })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.center_tab = CenterTab::PetriNet;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("subtab-scg")
                    .xsmall()
                    .with_variant(if self.center_tab == CenterTab::ScgGraph {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .label(if zh { "SCG 状态类图" } else { "SCG Graph" })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.center_tab = CenterTab::ScgGraph;
                        this.sim_mode = SimMode::ScgExact;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("subtab-metrics")
                    .xsmall()
                    .with_variant(if self.center_tab == CenterTab::MetricsSweep {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .label(if zh { "WCRT & 策略扫描" } else { "WCRT & Sweep" })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.center_tab = CenterTab::MetricsSweep;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("subtab-studio")
                    .xsmall()
                    .with_variant(if self.center_tab == CenterTab::ModelStudio {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .label(if zh { "模型编辑器" } else { "Model Studio" })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.center_tab = CenterTab::ModelStudio;
                        cx.notify();
                    })),
            )
            .child(div().flex_1())
            .child(
                Button::new("cycle-policy")
                    .xsmall()
                    .secondary()
                    .label(format!("Policy: {}", self.active_policy()))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.policy_idx = (this.policy_idx + 1) % POLICIES.len();
                        if let Some(p) = this.model_path.clone() {
                            this.run_model(p, cx);
                        } else {
                            cx.notify();
                        }
                    })),
            )
            .when(self.docs.is_some(), |d| {
                d.child(
                    Button::new("send-to-triage")
                        .xsmall()
                        .label(if zh { "报告→审查器" } else { "Report -> Triage" })
                        .on_click(cx.listener(|this, _, _, cx| this.send_report_to_triage(cx))),
                )
            });

        // Simulation transport & mode bar
        let mut sim_bar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1p5()
            .px_3()
            .py_1p5()
            .bg(theme::bg_elevated())
            .border_b_1()
            .border_color(theme::border_subtle())
            .child(
                Button::new("mode-token")
                    .xsmall()
                    .with_variant(if self.sim_mode == SimMode::TokenGame {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .label(if zh { "令牌博弈 [t]" } else { "Token Game [t]" })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.playing = false;
                        this.sim_mode = SimMode::TokenGame;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("mode-scg")
                    .xsmall()
                    .with_variant(if self.sim_mode == SimMode::ScgExact {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .label(if zh { "SCG 精确步进" } else { "SCG Exact" })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.playing = false;
                        this.sim_mode = SimMode::ScgExact;
                        cx.notify();
                    })),
            )
            .child(div().w(px(1.0)).h(px(16.0)).bg(theme::border_strong()))
            .child(
                Button::new("sim-reset")
                    .xsmall()
                    .ghost()
                    .label(if zh { "⏮ 重置 [r]" } else { "⏮ Reset [r]" })
                    .on_click(cx.listener(|this, _, _, cx| this.reset_sim(cx))),
            )
            .child(
                Button::new("sim-back")
                    .xsmall()
                    .ghost()
                    .label(if zh { "◀ 后退" } else { "◀ Back" })
                    .on_click(cx.listener(|this, _, _, cx| this.step_back(cx))),
            )
            .child(
                Button::new("sim-play")
                    .xsmall()
                    .with_variant(if self.playing {
                        ButtonVariant::Warning
                    } else {
                        ButtonVariant::Success
                    })
                    .label(if self.playing {
                        if zh { "⏸ 暂停 [Space]" } else { "⏸ Pause [Space]" }
                    } else if zh {
                        "▶ 播放 [Space]"
                    } else {
                        "▶ Play [Space]"
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_play(cx))),
            )
            .child(
                Button::new("sim-step")
                    .xsmall()
                    .secondary()
                    .label(if zh { "单步 ▶" } else { "Step ▶" })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.playing = false;
                        this.step_auto(cx);
                    })),
            )
            .child(
                Button::new("sim-speed")
                    .xsmall()
                    .ghost()
                    .label(format!("{}ms", self.play_interval_ms))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.play_interval_ms = match this.play_interval_ms {
                            800 => 450,
                            450 => 200,
                            200 => 80,
                            _ => 800,
                        };
                        cx.notify();
                    })),
            );

        if self.sim_mode == SimMode::TokenGame {
            sim_bar = sim_bar
                .child(
                    Button::new("sim-advance-event")
                        .xsmall()
                        .ghost()
                        .label(if zh { "+推进 Δt" } else { "+Next Δt" })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.playing = false;
                            if let Some(s) = &mut this.token_sim {
                                if s.advance_to_next_event() <= 1e-9 {
                                    s.advance_time(1.0);
                                }
                            }
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("sim-strategy")
                        .xsmall()
                        .ghost()
                        .label(match self.strategy {
                            AutoStepStrategy::Earliest => "Earliest",
                            AutoStepStrategy::WorstCase => "Worst-Case",
                            AutoStepStrategy::RoundRobin => "RoundRobin",
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.strategy = match this.strategy {
                                AutoStepStrategy::Earliest => AutoStepStrategy::WorstCase,
                                AutoStepStrategy::WorstCase => AutoStepStrategy::RoundRobin,
                                AutoStepStrategy::RoundRobin => AutoStepStrategy::Earliest,
                            };
                            cx.notify();
                        })),
                );
        } else if let Some(scg_sim) = &self.scg_sim {
            for (wi, w) in scg_sim.witnesses.iter().take(2).enumerate() {
                let label = w.label.clone();
                sim_bar = sim_bar.child(
                    Button::new(SharedString::from(format!("witness-{wi}")))
                        .xsmall()
                        .ghost()
                        .label(label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(s) = &mut this.scg_sim {
                                s.load_witness(wi);
                            }
                            cx.notify();
                        })),
                );
            }
        }

        sim_bar = sim_bar.child(div().flex_1());
        if let Some(s) = &snap {
            sim_bar = sim_bar
                .child(
                    div()
                        .px_2()
                        .py_0p5()
                        .rounded_sm()
                        .text_xs()
                        .bg(theme::bg_canvas())
                        .text_color(theme::accent_cyan())
                        .child(format!("{}  (step {})", s.current_state_label, s.step_index)),
                )
                .when(s.is_deadlock, |d| {
                    d.child(
                        div()
                            .px_2()
                            .py_0p5()
                            .rounded_sm()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .bg(theme::tint_red())
                            .text_color(theme::accent_red())
                            .child("DEADLOCK"),
                    )
                });
        }
        sim_bar = sim_bar
            .child(
                Button::new("zoom-out")
                    .xsmall()
                    .ghost()
                    .label("-")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.zoom = (this.zoom * 0.85).clamp(0.35, 2.5);
                        cx.notify();
                    })),
            )
            .child(
                Button::new("zoom-reset")
                    .xsmall()
                    .ghost()
                    .label(format!("{:.0}% [f]", self.zoom * 100.0))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.zoom = 1.0;
                        this.pan_x = 24.0;
                        this.pan_y = 24.0;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("zoom-in")
                    .xsmall()
                    .ghost()
                    .label("+")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.zoom = (this.zoom * 1.18).clamp(0.35, 2.5);
                        cx.notify();
                    })),
            );

        let main_center: AnyElement = match self.center_tab {
            CenterTab::PetriNet => self.render_petri_canvas(snap.as_ref(), cx).into_any_element(),
            CenterTab::ScgGraph => self.render_scg_canvas(cx).into_any_element(),
            CenterTab::MetricsSweep => {
                let on_run = cx.listener(|this, _, _, cx| this.run_policy_sweep(cx));
                let entity = cx.entity().clone();
                let on_pick = move |pol: String, _w: &mut Window, cx: &mut App| {
                    entity.update(cx, |this, cx| {
                        if let Some(i) = POLICIES.iter().position(|&p| p == pol) {
                            this.policy_idx = i;
                        }
                        this.center_tab = CenterTab::PetriNet;
                        if let Some(p) = this.model_path.clone() {
                            this.run_model(p, cx);
                        }
                    });
                };
                render_metrics_and_sweep(
                    self.analysis.as_ref(),
                    &self.sweep_rows,
                    self.sweep_busy,
                    self.active_policy(),
                    zh,
                    on_run,
                    on_pick,
                )
                .into_any_element()
            }
            CenterTab::ModelStudio => self.render_model_studio(cx).into_any_element(),
        };

        let show_gantt = matches!(self.center_tab, CenterTab::PetriNet | CenterTab::ScgGraph);
        let gantt_pane = show_gantt.then(|| self.render_gantt(snap.as_ref()));
        let inspector_pane = self.render_inspector(snap.as_ref(), cx);

        let footer = div()
            .px_3()
            .py_1()
            .bg(theme::bg_panel())
            .border_t_1()
            .border_color(theme::border_subtle())
            .flex()
            .items_center()
            .justify_between()
            .text_xs()
            .text_color(theme::text_muted())
            .child(if self.busy {
                format!("⏳ {}", self.status_msg)
            } else {
                self.status_msg.clone()
            })
            .child(if zh {
                "快捷键: Space 播放 · ←/→ 步进 · 1-9 触发分支 · r 重置 · t 切模式 · g 切SCG图 · f 复位画布"
            } else {
                "Keys: Space play · Left/Right step · 1-9 fire · r reset · t mode · g SCG · f fit"
            });

        div()
            .id("ptpn-sim-root")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::bg_canvas())
            .text_color(theme::text_primary())
            .child(top_bar)
            .child(sim_bar)
            .child(
                div()
                    .flex_1()
                    .flex()
                    .overflow_hidden()
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .flex()
                            .flex_col()
                            .overflow_hidden()
                            .child(div().flex_1().overflow_hidden().child(main_center))
                            .when_some(gantt_pane, |d, g| d.child(g)),
                    )
                    .child(inspector_pane),
            )
            .child(footer)
    }
}

impl PtpnSimView {
    fn render_petri_canvas(
        &self,
        snap: Option<&SimViewSnapshot>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let layout = self.net_layout.clone();
        let pan_x = self.pan_x;
        let pan_y = self.pan_y;
        let zoom = self.zoom;

        let active_set: HashSet<String> = snap
            .map(|s| s.active_transitions.iter().cloned().collect())
            .unwrap_or_default();
        let susp_set: HashSet<String> = snap
            .map(|s| s.suspended_transitions.iter().cloned().collect())
            .unwrap_or_default();
        let fireable_now: HashSet<String> = snap
            .map(|s| {
                s.fireable_options
                    .iter()
                    .filter(|o| o.can_fire_now)
                    .map(|o| o.transition_name.clone())
                    .collect()
            })
            .unwrap_or_default();
        let last_fired = snap.and_then(|s| s.last_fired_transition.clone());
        let place_tokens: HashMap<String, i64> = snap
            .map(|s| s.place_tokens.clone())
            .unwrap_or_default();
        let selected_id = self.selected_node_id.clone();

        let edge_canvas = paint_graph_edges(
            layout.clone(),
            pan_x,
            pan_y,
            zoom,
            active_set.clone(),
            last_fired.clone(),
        );

        let mut container = self.make_pannable_canvas("ptpn-canvas", edge_canvas, cx);

        if layout.nodes.is_empty() {
            return container.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_sm()
                    .text_color(theme::text_muted())
                    .child(if self.zh {
                        "请打开或选择示例任务模型以加载 P-TPN 交互式模拟网"
                    } else {
                        "Open a task model or pick a sample above to load an interactive P-TPN net"
                    }),
            );
        }

        for node in &layout.nodes {
            let sx = pan_x + node.x * zoom;
            let sy = pan_y + node.y * zoom;
            let sw = node.width * zoom;
            let sh = node.height * zoom;
            let node_id = node.id.clone();
            let is_selected = selected_id.as_deref() == Some(node.id.as_str());

            if node.is_circle {
                let tokens = place_tokens.get(&node.id).copied().unwrap_or(0);
                let marked = tokens > 0;
                container = container.child(
                    div()
                        .id(SharedString::from(format!("place-{}", node.index)))
                        .absolute()
                        .left(px(sx))
                        .top(px(sy))
                        .w(px(sw))
                        .h(px(sh))
                        .rounded_full()
                        .border_2()
                        .border_color(if is_selected {
                            theme::accent_amber()
                        } else if marked {
                            theme::accent_cyan()
                        } else {
                            theme::border_strong()
                        })
                        .bg(if marked {
                            theme::bg_selected()
                        } else {
                            theme::bg_panel()
                        })
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.selected_node_id = Some(node_id.clone());
                            window.focus(&this.focus_handle, cx);
                            cx.notify();
                        }))
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .overflow_hidden()
                        .px_1()
                        .child(
                            div()
                                .text_xs()
                                .truncate()
                                .text_color(if marked {
                                    theme::text_primary()
                                } else {
                                    theme::text_secondary()
                                })
                                .child(node.id.clone()),
                        )
                        .when(marked, |d| {
                            d.child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme::accent_cyan())
                                    .child(format!("● {tokens}")),
                            )
                        }),
                );
            } else {
                let is_fireable = fireable_now.contains(&node.id);
                let is_active = active_set.contains(&node.id);
                let is_susp = susp_set.contains(&node.id);
                let is_just_fired = last_fired.as_deref() == Some(node.id.as_str());

                let (border_c, bg_c, badge_txt) = if is_fireable {
                    (theme::accent_green(), theme::tint_green(), "FIRE ▶")
                } else if is_just_fired {
                    (theme::accent_cyan(), theme::tint_cyan(), "FIRED")
                } else if is_susp {
                    (theme::accent_amber(), theme::tint_amber(), "SUSP")
                } else if is_active {
                    (theme::accent_teal(), theme::bg_elevated(), "ACTIVE")
                } else {
                    (theme::border_strong(), theme::bg_panel(), "")
                };

                container = container.child(
                    div()
                        .id(SharedString::from(format!("trans-{}", node.index)))
                        .absolute()
                        .left(px(sx))
                        .top(px(sy))
                        .w(px(sw))
                        .h(px(sh))
                        .rounded_md()
                        .border_2()
                        .border_color(if is_selected {
                            theme::accent_violet()
                        } else {
                            border_c
                        })
                        .bg(bg_c)
                        .px_1p5()
                        .py_1()
                        .flex()
                        .flex_col()
                        .justify_between()
                        .overflow_hidden()
                        .cursor_pointer()
                        .hover(|s| s.bg(theme::bg_hover()))
                        .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                            this.selected_node_id = Some(node_id.clone());
                            window.focus(&this.focus_handle, cx);
                            if is_fireable && !ev.modifiers().shift {
                                this.fire_by_transition_name(&node_id, cx);
                            } else {
                                cx.notify();
                            }
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .truncate()
                                        .text_color(theme::text_primary())
                                        .child(node.id.clone()),
                                )
                                .when(!badge_txt.is_empty(), |d| {
                                    d.child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(border_c)
                                            .child(badge_txt),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .text_xs()
                                .text_color(theme::text_secondary())
                                .child(node.detail.clone())
                                .child(div().text_color(theme::text_muted()).child(node.extra.clone())),
                        ),
                );
            }
        }

        container
    }

    fn render_scg_canvas(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let layout = self.scg_layout.clone();
        let pan_x = self.pan_x;
        let pan_y = self.pan_y;
        let zoom = self.zoom;

        let curr_vertex = self.scg_sim.as_ref().and_then(|s| s.current_vertex());
        let visited = self
            .scg_sim
            .as_ref()
            .map(|s| s.visited_vertices())
            .unwrap_or_default();
        let deadlocks: HashSet<usize> = self
            .scg_sim
            .as_ref()
            .map(|s| s.deadlock_vertices().clone())
            .unwrap_or_default();

        let mut adjacent: HashSet<usize> = HashSet::new();
        if let Some(cv) = curr_vertex {
            for e in &layout.edges {
                if e.from == cv {
                    adjacent.insert(e.to);
                }
            }
        }

        let hot_ids: HashSet<String> = visited
            .iter()
            .filter_map(|&v| layout.nodes.get(v).map(|n| n.id.clone()))
            .collect();
        let curr_id = curr_vertex.and_then(|v| layout.nodes.get(v).map(|n| n.id.clone()));

        let edge_canvas = paint_graph_edges(layout.clone(), pan_x, pan_y, zoom, hot_ids, curr_id);
        let mut container = self.make_pannable_canvas("scg-canvas", edge_canvas, cx);

        if layout.nodes.is_empty() {
            let count = self
                .analysis
                .as_ref()
                .map(|a| a.scg.nodes.len())
                .unwrap_or(0);
            return container.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_sm()
                    .text_color(theme::text_muted())
                    .child(if count > 400 {
                        format!(
                            "SCG has {count} state classes (>400 canvas cap). Use SCG Exact inspector to step interactively."
                        )
                    } else {
                        "No state-class graph available yet.".to_string()
                    }),
            );
        }

        for node in &layout.nodes {
            let sx = pan_x + node.x * zoom;
            let sy = pan_y + node.y * zoom;
            let sw = node.width * zoom;
            let sh = node.height * zoom;
            let v_idx = node.index;
            let is_curr = curr_vertex == Some(v_idx);
            let is_adj = adjacent.contains(&v_idx);
            let is_dead = deadlocks.contains(&v_idx);
            let is_visited = visited.contains(&v_idx);

            let (border_c, bg_c, badge) = if is_curr {
                (theme::accent_cyan(), theme::bg_selected(), "CURRENT")
            } else if is_dead {
                (theme::accent_red(), theme::tint_red(), "DEADLOCK")
            } else if is_adj {
                (theme::accent_green(), theme::tint_green(), "STEP ▶")
            } else if is_visited {
                (theme::accent_teal(), theme::bg_elevated(), "VISITED")
            } else {
                (theme::border_strong(), theme::bg_panel(), "")
            };

            container = container.child(
                div()
                    .id(SharedString::from(format!("scg-node-{v_idx}")))
                    .absolute()
                    .left(px(sx))
                    .top(px(sy))
                    .w(px(sw))
                    .h(px(sh))
                    .rounded_md()
                    .border_2()
                    .border_color(border_c)
                    .bg(bg_c)
                    .px_1p5()
                    .py_1()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .overflow_hidden()
                    .when(is_adj, |d| d.cursor_pointer().hover(|h| h.bg(theme::bg_hover())))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        window.focus(&this.focus_handle, cx);
                        if is_adj {
                            this.playing = false;
                            this.sim_mode = SimMode::ScgExact;
                            if let Some(sim) = &mut this.scg_sim {
                                sim.fire_to_vertex(v_idx);
                            }
                            cx.notify();
                        }
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_xs()
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme::text_primary())
                                    .child(node.id.clone()),
                            )
                            .when(!badge.is_empty(), |d| {
                                d.child(
                                    div()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(border_c)
                                        .child(badge),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_xs()
                            .truncate()
                            .text_color(theme::text_secondary())
                            .child(node.detail.clone()),
                    ),
            );
        }

        container
    }

    fn render_model_studio(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let zh = self.zh;
        let mut root = div()
            .id("model-studio-scroll")
            .size_full()
            .overflow_y_scroll()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .bg(theme::bg_canvas());

        // Solver Options Bar
        let solver_card = div()
            .p_3()
            .rounded_md()
            .bg(theme::bg_panel())
            .border_1()
            .border_color(theme::border_subtle())
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::text_secondary())
                    .child(if zh { "求解器参数:" } else { "Solver:" }),
            )
            .child(
                Button::new("opt-tie")
                    .xsmall()
                    .ghost()
                    .label(format!(
                        "Tie: {}",
                        if self.tie_arbitrary { "arbitrary" } else { "fifo" }
                    ))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.tie_arbitrary = !this.tie_arbitrary;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("opt-red")
                    .xsmall()
                    .ghost()
                    .label(format!("Reduction: {}", self.active_reduction()))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.reduction_idx = (this.reduction_idx + 1) % REDUCTIONS.len();
                        cx.notify();
                    })),
            )
            .child(
                Button::new("opt-cert")
                    .xsmall()
                    .with_variant(if self.certify_periodic {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .label(format!(
                        "Certify Periodic: {}",
                        if self.certify_periodic { "ON" } else { "OFF" }
                    ))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.certify_periodic = !this.certify_periodic;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("opt-susp")
                    .xsmall()
                    .with_variant(if self.check_max_suspension {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .label(format!(
                        "Max Suspension: {}",
                        if self.check_max_suspension { "ON" } else { "OFF" }
                    ))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.check_max_suspension = !this.check_max_suspension;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("opt-crpd")
                    .xsmall()
                    .ghost()
                    .label(format!("CRPD: {}", self.recovery_cost))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.recovery_cost = (this.recovery_cost + 1) % 6;
                        cx.notify();
                    })),
            );
        root = root.child(solver_card);

        let Some(model) = &self.system_model else {
            return root.child(
                div()
                    .text_sm()
                    .text_color(theme::text_muted())
                    .child("Load a model or bridge an ELF from Workspace 1 to edit tasks."),
            );
        };

        let header_bar = div()
            .p_3()
            .rounded_md()
            .bg(theme::bg_panel())
            .border_1()
            .border_color(theme::border_subtle())
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::text_primary())
                            .child(model.name.clone()),
                    )
                    .child(
                        div()
                            .px_1p5()
                            .py_0p5()
                            .rounded_sm()
                            .bg(theme::bg_elevated())
                            .text_color(theme::accent_cyan())
                            .child(format!(
                                "{} cores · unit {} · origin {}",
                                model.cores, model.time_unit, model.origin.kind
                            )),
                    )
                    .child(
                        Button::new("studio-cores-dec")
                            .xsmall()
                            .ghost()
                            .label("C-")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(m) = &mut this.system_model {
                                    m.cores = m.cores.saturating_sub(1).max(1);
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("studio-cores-inc")
                            .xsmall()
                            .ghost()
                            .label("C+")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(m) = &mut this.system_model {
                                    m.cores = (m.cores + 1).min(32);
                                }
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .child(
                        Button::new("studio-add-task")
                            .xsmall()
                            .label(if zh { "+ 添加任务" } else { "+ Add Task" })
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(m) = &mut this.system_model {
                                    let idx = m.tasks.len() + 1;
                                    m.tasks.push(TaskSpec {
                                        id: format!("task_{idx}"),
                                        kind: "periodic".to_string(),
                                        activation: TaskActivation {
                                            period: Some(50.0),
                                            start: true,
                                            end: true,
                                            ..Default::default()
                                        },
                                        deadline: Some(50.0),
                                        priority: Some(100),
                                        placement: TaskPlacement {
                                            core: Some(0),
                                            allowed: None,
                                        },
                                        segments: vec![TimingSegment {
                                            min: Some(2.0),
                                            max: Some(4.0),
                                            label: "exec".to_string(),
                                            ..Default::default()
                                        }],
                                        timing: TimingSource::Manual {
                                            provenance: "estimated".to_string(),
                                            method: Some("gpui-studio".to_string()),
                                            artifact: None,
                                        },
                                        ..Default::default()
                                    });
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("studio-exp-json")
                            .xsmall()
                            .ghost()
                            .label("Export TDG JSON")
                            .on_click(cx.listener(|this, _, _, cx| this.export_model("json", cx))),
                    )
                    .child(
                        Button::new("studio-exp-rtsl")
                            .xsmall()
                            .ghost()
                            .label("Export RTSL")
                            .on_click(cx.listener(|this, _, _, cx| this.export_model("rtsl", cx))),
                    )
                    .child(
                        Button::new("studio-apply-run")
                            .xsmall()
                            .primary()
                            .label(if zh { "▶ 应用并重新模拟" } else { "▶ Apply & Simulate" })
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(m) = this.system_model.clone() {
                                    this.center_tab = CenterTab::PetriNet;
                                    this.run_system_model(m, cx);
                                }
                            })),
                    ),
            );
        root = root.child(header_bar);

        // Per-task interactive cards
        let mut tasks_card = div()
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
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::text_secondary())
                    .child(format!(
                        "{} ({})  ·  {} locks/semaphores  ·  {} edges",
                        if zh { "任务列表（快速调参后点击应用即可实时重算）" } else { "TASKS (QUICK TUNE & APPLY)" },
                        model.tasks.len(),
                        model.locks.len(),
                        model.edges.len()
                    )),
            );

        let max_cores = model.cores.max(1) as i64;
        for (ti, task) in model.tasks.iter().enumerate() {
            let core = task.placement.core.unwrap_or(0);
            let prio = task.priority.unwrap_or(100);
            let dl = task.deadline.unwrap_or(0.0);
            let wcet = task
                .segments
                .iter()
                .filter_map(|s| s.max)
                .sum::<f64>();
            let bcet = task
                .segments
                .iter()
                .filter_map(|s| s.min)
                .sum::<f64>();
            let is_isr = task.is_isr || task.kind == "interrupt";

            tasks_card = tasks_card.child(
                div()
                    .px_2p5()
                    .py_1p5()
                    .rounded_sm()
                    .bg(theme::bg_canvas())
                    .border_1()
                    .border_color(theme::border_subtle())
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .w(px(150.0))
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme::text_primary())
                                    .truncate()
                                    .child(task.id.clone()),
                            )
                            .child(
                                div()
                                    .px_1()
                                    .rounded_sm()
                                    .bg(if is_isr {
                                        theme::tint_amber()
                                    } else {
                                        theme::bg_elevated()
                                    })
                                    .text_color(if is_isr {
                                        theme::accent_amber()
                                    } else {
                                        theme::text_muted()
                                    })
                                    .child(if is_isr {
                                        "ISR".to_string()
                                    } else {
                                        task.kind.clone()
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                Button::new(SharedString::from(format!("t-core-{ti}")))
                                    .xsmall()
                                    .ghost()
                                    .label(format!("Core c{core}"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(m) = &mut this.system_model {
                                            if let Some(t) = m.tasks.get_mut(ti) {
                                                let cur = t.placement.core.unwrap_or(0);
                                                t.placement.core = Some((cur + 1) % max_cores);
                                            }
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new(SharedString::from(format!("t-pdec-{ti}")))
                                    .xsmall()
                                    .ghost()
                                    .label("π-")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(m) = &mut this.system_model {
                                            if let Some(t) = m.tasks.get_mut(ti) {
                                                t.priority = Some((t.priority.unwrap_or(100) - 10).max(1));
                                            }
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(div().text_color(theme::accent_cyan()).child(format!("π={prio}")))
                            .child(
                                Button::new(SharedString::from(format!("t-pinc-{ti}")))
                                    .xsmall()
                                    .ghost()
                                    .label("π+")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(m) = &mut this.system_model {
                                            if let Some(t) = m.tasks.get_mut(ti) {
                                                t.priority = Some(t.priority.unwrap_or(100) + 10);
                                            }
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new(SharedString::from(format!("t-wdec-{ti}")))
                                    .xsmall()
                                    .ghost()
                                    .label("W-")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(m) = &mut this.system_model {
                                            if let Some(t) = m.tasks.get_mut(ti) {
                                                if let Some(seg) = t.segments.first_mut() {
                                                    let lo = seg.min.unwrap_or(1.0);
                                                    seg.max = Some((seg.max.unwrap_or(lo) - 1.0).max(lo));
                                                }
                                            }
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .text_color(theme::accent_teal())
                                    .child(format!("[{bcet:.0},{wcet:.0}]")),
                            )
                            .child(
                                Button::new(SharedString::from(format!("t-winc-{ti}")))
                                    .xsmall()
                                    .ghost()
                                    .label("W+")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(m) = &mut this.system_model {
                                            if let Some(t) = m.tasks.get_mut(ti) {
                                                if let Some(seg) = t.segments.first_mut() {
                                                    seg.max = Some(seg.max.unwrap_or(1.0) + 1.0);
                                                }
                                            }
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .text_color(theme::text_muted())
                                    .child(if dl > 0.0 { format!("D={dl:.0}") } else { "D=-".to_string() }),
                            )
                            .child(
                                Button::new(SharedString::from(format!("t-isr-{ti}")))
                                    .xsmall()
                                    .ghost()
                                    .label(if is_isr { "->Task" } else { "->ISR" })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(m) = &mut this.system_model {
                                            if let Some(t) = m.tasks.get_mut(ti) {
                                                t.is_isr = !t.is_isr;
                                                if t.is_isr {
                                                    t.kind = "interrupt".to_string();
                                                    t.irq_priority = Some(t.priority.unwrap_or(200));
                                                } else {
                                                    t.kind = "periodic".to_string();
                                                }
                                            }
                                        }
                                        cx.notify();
                                    })),
                            )
                            .when(model.tasks.len() > 1, |d| {
                                d.child(
                                    Button::new(SharedString::from(format!("t-del-{ti}")))
                                        .xsmall()
                                        .danger()
                                        .label("×")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(m) = &mut this.system_model {
                                                if ti < m.tasks.len() {
                                                    let removed = m.tasks.remove(ti).id;
                                                    m.edges.retain(|e| {
                                                        !e.sources.contains(&removed)
                                                            && !e.targets.contains(&removed)
                                                    });
                                                }
                                            }
                                            cx.notify();
                                        })),
                                )
                            }),
                    ),
            );
        }

        root.child(tasks_card)
    }

    fn make_pannable_canvas(
        &self,
        id: &'static str,
        edge_canvas: impl IntoElement,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(theme::bg_canvas())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                    this.dragging = true;
                    this.last_drag_pos = Some(ev.position);
                    window.focus(&this.focus_handle, cx);
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.dragging = false;
                    this.last_drag_pos = None;
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                if this.dragging {
                    if let Some(prev) = this.last_drag_pos {
                        this.pan_x += f32::from(ev.position.x - prev.x);
                        this.pan_y += f32::from(ev.position.y - prev.y);
                    }
                    this.last_drag_pos = Some(ev.position);
                    cx.notify();
                }
            }))
            .on_scroll(cx.listener(|this, ev: &ScrollEvent, _, cx| {
                let dy = match ev.delta {
                    ScrollDelta::Lines(pt) => pt.y,
                    ScrollDelta::Pixels(pt) => f32::from(pt.y) / 40.0,
                };
                if dy.abs() > 0.001 {
                    let factor = if dy > 0.0 { 1.1 } else { 0.91 };
                    this.zoom = (this.zoom * factor).clamp(0.35, 2.5);
                    cx.notify();
                }
            }))
            .child(edge_canvas)
    }

    fn render_gantt(&self, snap: Option<&SimViewSnapshot>) -> impl IntoElement + use<> {
        let zh = self.zh;
        let slices = snap.map(|s| s.gantt_slices.clone()).unwrap_or_default();
        let sim_time = snap.map(|s| s.sim_time).unwrap_or(0.0);

        let mut cores: Vec<i64> = slices.iter().map(|s| s.core).collect();
        cores.sort_unstable();
        cores.dedup();
        if cores.is_empty() {
            cores.push(0);
        }

        let max_t = slices
            .iter()
            .map(|s| s.end_time)
            .fold(sim_time.max(10.0), f64::max) as f32;

        let cores_for_paint = cores.clone();
        let slices_for_paint = slices.clone();
        let sim_t_f32 = sim_time as f32;

        let gantt_canvas = canvas(
            |_bounds, _window, _cx| (),
            move |bounds, _, window, _cx| {
                let left_pad = 68.0f32;
                let right_pad = 18.0f32;
                let w = (f32::from(bounds.size.width) - left_pad - right_pad).max(40.0);
                let ox = f32::from(bounds.origin.x) + left_pad;
                let oy = f32::from(bounds.origin.y) + 8.0;
                let lane_h = 24.0f32;

                for tick in 0..=5 {
                    let gx = ox + w * (tick as f32 / 5.0);
                    let line_b = Bounds::new(
                        point(px(gx), px(oy)),
                        size(px(1.0), px(cores_for_paint.len() as f32 * lane_h)),
                    );
                    window.paint_quad(fill(line_b, theme::border_subtle()));
                }

                for slice in &slices_for_paint {
                    let Some(lane_idx) = cores_for_paint.iter().position(|&c| c == slice.core)
                    else {
                        continue;
                    };
                    let x0 = ox + (slice.start_time as f32 / max_t) * w;
                    let x1 = ox + (slice.end_time as f32 / max_t) * w;
                    let bar_w = (x1 - x0).max(4.0);
                    let y0 = oy + lane_idx as f32 * lane_h + 3.0;
                    let bar_b = Bounds::new(point(px(x0), px(y0)), size(px(bar_w), px(lane_h - 6.0)));
                    window.paint_quad(fill(bar_b, theme::core_color(slice.core)));
                }

                let px_head = ox + (sim_t_f32 / max_t).clamp(0.0, 1.0) * w;
                let head_b = Bounds::new(
                    point(px(px_head), px(oy - 4.0)),
                    size(px(2.0), px(cores_for_paint.len() as f32 * lane_h + 8.0)),
                );
                window.paint_quad(fill(head_b, theme::accent_amber()));
            },
        )
        .size_full();

        let mut lane_labels = div().absolute().left(px(8.0)).top(px(8.0)).flex().flex_col();
        for c in &cores {
            lane_labels = lane_labels.child(
                div()
                    .h(px(24.0))
                    .flex()
                    .items_center()
                    .text_xs()
                    .text_color(theme::text_secondary())
                    .child(if *c < 0 {
                        "CTL".to_string()
                    } else {
                        format!("Core {c}")
                    }),
            );
        }

        div()
            .h(px(150.0))
            .w_full()
            .bg(theme::bg_panel())
            .border_t_1()
            .border_color(theme::border_subtle())
            .flex()
            .flex_col()
            .child(
                div()
                    .px_3()
                    .py_1()
                    .border_b_1()
                    .border_color(theme::border_subtle())
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_xs()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::text_secondary())
                            .child(if zh {
                                format!("实时执行甘特时间轴 ({} 片段)", slices.len())
                            } else {
                                format!("LIVE EXECUTION GANTT ({} slices)", slices.len())
                            }),
                    )
                    .child(
                        div()
                            .text_color(theme::accent_amber())
                            .child(format!("t = {:.1} / horizon {:.1}", sim_time, max_t)),
                    ),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .overflow_hidden()
                    .child(gantt_canvas)
                    .child(lane_labels),
            )
    }

    fn render_inspector(
        &self,
        snap: Option<&SimViewSnapshot>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let zh = self.zh;

        let mut right = div()
            .w(px(340.0))
            .h_full()
            .flex()
            .flex_col()
            .bg(theme::bg_panel())
            .border_l_1()
            .border_color(theme::border_subtle());

        // Selected Node Detail Card (if user clicked a Place or Transition on the canvas)
        if let (Some(sel_id), Some(res)) = (&self.selected_node_id, &self.analysis) {
            let detail_line = if let Some(p) = res.net.places.iter().find(|p| &p.id == sel_id) {
                let live_tok = snap
                    .and_then(|s| s.place_tokens.get(&p.id).copied())
                    .unwrap_or(0);
                Some(format!(
                    "Place `{}` · live tokens={live_tok} (init={}, cap={})",
                    p.id, p.tokens, p.capacity
                ))
            } else {
                res.net.transitions.iter().find(|t| &t.id == sel_id).map(|t| {
                    format!(
                        "Transition `{}` · core={} · prio={} · I=[{:.1},{:.1}] · susp={}",
                        t.id, t.core, t.priority, t.interval_min, t.interval_max, t.suspendable
                    )
                })
            };
            if let Some(info) = detail_line {
                right = right.child(
                    div()
                        .px_2p5()
                        .py_1p5()
                        .bg(theme::bg_elevated())
                        .border_b_1()
                        .border_color(theme::border_strong())
                        .text_xs()
                        .text_color(theme::accent_cyan())
                        .child(info),
                );
            }
        }

        // 1. Clickable Fireable Transitions / SCG Branches
        let mut fire_section = div()
            .p_2p5()
            .border_b_1()
            .border_color(theme::border_subtle())
            .flex()
            .flex_col()
            .gap_1p5()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::accent_green())
                    .child(if zh {
                        "可触发变迁 / 合法分支（点按或按 1-9 执行）"
                    } else {
                        "FIREABLE ACTIONS (CLICK OR PRESS 1-9)"
                    }),
            );

        if let Some(s) = snap {
            if s.fireable_options.is_empty() {
                fire_section = fire_section.child(
                    div()
                        .text_xs()
                        .text_color(theme::accent_red())
                        .child(if zh {
                            "无使能变迁（到达死锁或终止状态）"
                        } else {
                            "No enabled transitions (deadlock / sink reached)"
                        }),
                );
            } else {
                for (slot, opt) in s.fireable_options.iter().take(9).enumerate() {
                    let action_id = opt.action_id;
                    let can_fire = opt.can_fire_now;
                    fire_section = fire_section.child(
                        div()
                            .id(SharedString::from(format!("fire-opt-{action_id}")))
                            .px_2()
                            .py_1p5()
                            .rounded_md()
                            .border_1()
                            .border_color(if opt.leads_to_deadlock {
                                theme::accent_red()
                            } else if can_fire {
                                theme::accent_green()
                            } else {
                                theme::border_subtle()
                            })
                            .bg(theme::bg_elevated())
                            .when(can_fire, |d| d.cursor_pointer().hover(|h| h.bg(theme::bg_hover())))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                window.focus(&this.focus_handle, cx);
                                if can_fire {
                                    this.fire_action(action_id, cx);
                                }
                            }))
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .text_xs()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme::text_primary())
                                            .child(format!("[{}] ▶ {}", slot + 1, opt.transition_name)),
                                    )
                                    .child(
                                        div()
                                            .text_color(if opt.leads_to_deadlock {
                                                theme::accent_red()
                                            } else {
                                                theme::accent_cyan()
                                            })
                                            .child(if opt.leads_to_deadlock {
                                                format!("{} [DEADLOCK]", opt.target_label)
                                            } else {
                                                opt.target_label.clone()
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme::text_muted())
                                    .child(opt.window_label.clone()),
                            ),
                    );
                }
            }

            fire_section = fire_section.child(
                div()
                    .mt_1()
                    .text_xs()
                    .text_color(theme::text_secondary())
                    .child(format!(
                        "E_pri: {}  |  Susp: {}",
                        if s.active_transitions.is_empty() {
                            "-".to_string()
                        } else {
                            s.active_transitions.join(", ")
                        },
                        if s.suspended_transitions.is_empty() {
                            "-".to_string()
                        } else {
                            s.suspended_transitions.join(", ")
                        }
                    )),
            );
        }
        right = right.child(fire_section);

        // 2. WCRT Summary from `ptpn` metrics
        if let Some(res) = &self.analysis {
            if let Some(tasks) = res.metrics.get("tasks").and_then(|v| v.as_array()) {
                let mut metrics_box = div()
                    .p_2p5()
                    .border_b_1()
                    .border_color(theme::border_subtle())
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::text_secondary())
                            .child(if zh { "任务 WCRT 摘要" } else { "TASK WCRT SUMMARY" }),
                    );
                for task in tasks.iter().take(6) {
                    let name = task.get("name").and_then(|v| v.as_str()).unwrap_or("?");
                    let wcrt = task
                        .get("wcrt")
                        .and_then(|v| v.as_f64())
                        .map(|n| format!("{n:.1}"))
                        .unwrap_or_else(|| "-".to_string());
                    let deadline = task
                        .get("deadline")
                        .and_then(|v| v.as_f64())
                        .filter(|&d| d > 0.0)
                        .map(|d| format!("/{d:.0}"))
                        .unwrap_or_default();
                    let missed = task
                        .get("deadline_missed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    metrics_box = metrics_box.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_xs()
                            .child(div().text_color(theme::text_primary()).child(name.to_string()))
                            .child(
                                div()
                                    .text_color(if missed {
                                        theme::accent_red()
                                    } else {
                                        theme::accent_teal()
                                    })
                                    .child(format!(
                                        "WCRT {wcrt}{deadline}{}",
                                        if missed { " MISS" } else { "" }
                                    )),
                            ),
                    );
                }
                right = right.child(metrics_box);
            }
        }

        // 3. Interactive Trace History
        let trace_len = snap.map(|s| s.trace_log.len()).unwrap_or(0);
        let trace_entries = snap.map(|s| s.trace_log.clone()).unwrap_or_default();
        let active_step = snap.map(|s| s.step_index).unwrap_or(0);

        let trace_list = uniform_list(
            "sim-trace-list",
            trace_len,
            cx.processor(move |_this, range: Range<usize>, _window, cx| {
                let mut rows = Vec::with_capacity(range.len());
                for i in range {
                    let entry = &trace_entries[i];
                    let is_curr = i == active_step;
                    rows.push(
                        div()
                            .id(SharedString::from(format!("tr-step-{i}")))
                            .h(px(24.0))
                            .px_2()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_1()
                            .cursor_pointer()
                            .bg(if is_curr {
                                theme::bg_selected()
                            } else {
                                theme::bg_panel()
                            })
                            .hover(|h| h.bg(theme::bg_hover()))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.playing = false;
                                match this.sim_mode {
                                    SimMode::ScgExact => {
                                        if let Some(s) = &mut this.scg_sim {
                                            s.jump_to(i);
                                        }
                                    }
                                    SimMode::TokenGame => {
                                        if let Some(s) = &mut this.token_sim {
                                            s.jump_to(i);
                                        }
                                    }
                                }
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .text_xs()
                                    .truncate()
                                    .text_color(if is_curr {
                                        theme::accent_cyan()
                                    } else {
                                        theme::text_primary()
                                    })
                                    .child(format!("#{} {}", entry.step, entry.transition)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme::text_muted())
                                    .child(format!("t={:.1}", entry.time)),
                            ),
                    );
                }
                rows
            }),
        )
        .track_scroll(&self.trace_scroll)
        .size_full();

        right.child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .overflow_hidden()
                .child(
                    div()
                        .px_2p5()
                        .py_1p5()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::text_secondary())
                        .child(if zh {
                            format!("执行轨迹历史 ({trace_len} 步)")
                        } else {
                            format!("EXECUTION TRACE ({trace_len} steps)")
                        }),
                )
                .child(div().flex_1().overflow_hidden().child(trace_list)),
        )
    }
}

fn paint_graph_edges(
    edges_layout: LayoutGraph,
    pan_x: f32,
    pan_y: f32,
    zoom: f32,
    active_ids: HashSet<String>,
    hot_id: Option<String>,
) -> impl IntoElement {
    canvas(
        |_bounds, _window, _cx| (),
        move |bounds, _, window, _cx| {
            let ox = f32::from(bounds.origin.x);
            let oy = f32::from(bounds.origin.y);

            for edge in &edges_layout.edges {
                let Some(src) = edges_layout.nodes.get(edge.from) else {
                    continue;
                };
                let Some(dst) = edges_layout.nodes.get(edge.to) else {
                    continue;
                };
                let (sx, sy) = if edge.is_back_edge {
                    (src.x + src.width * 0.5, src.y)
                } else {
                    (src.x + src.width, src.y + src.height * 0.5)
                };
                let (dx, dy) = if edge.is_back_edge {
                    (dst.x + dst.width * 0.5, dst.y)
                } else {
                    (dst.x, dst.y + dst.height * 0.5)
                };

                let p0 = point(px(ox + pan_x + sx * zoom), px(oy + pan_y + sy * zoom));
                let p3 = point(px(ox + pan_x + dx * zoom), px(oy + pan_y + dy * zoom));

                let (c1, c2) = if edge.is_back_edge {
                    let lift = (44.0 * zoom).max(18.0);
                    let top = f32::from(p0.y).min(f32::from(p3.y)) - lift;
                    (point(p0.x, px(top)), point(p3.x, px(top)))
                } else {
                    let span =
                        ((f32::from(p3.x) - f32::from(p0.x)).abs() * 0.45).max(24.0 * zoom);
                    (
                        point(px(f32::from(p0.x) + span), p0.y),
                        point(px(f32::from(p3.x) - span), p3.y),
                    )
                };

                let is_hot = hot_id.as_deref() == Some(src.id.as_str())
                    || hot_id.as_deref() == Some(dst.id.as_str());
                let is_active_arc = active_ids.contains(&src.id) || active_ids.contains(&dst.id);

                let stroke_color: Hsla = if is_hot {
                    theme::accent_cyan().into()
                } else if is_active_arc {
                    theme::accent_teal().into()
                } else if edge.is_back_edge {
                    rgba(0xf59e0b88).into()
                } else {
                    rgb(0x364d68).into()
                };

                let width = if is_hot {
                    px(2.4)
                } else if is_active_arc {
                    px(1.8)
                } else {
                    px(1.25)
                };
                let mut pb = PathBuilder::stroke(width);
                pb.move_to(p0);
                pb.cubic_bezier_to(p3, c1, c2);
                if let Ok(path) = pb.build() {
                    window.paint_path(path, stroke_color);
                }

                let vx = f32::from(p3.x) - f32::from(c2.x);
                let vy = f32::from(p3.y) - f32::from(c2.y);
                let len = (vx * vx + vy * vy).sqrt().max(0.001);
                let ux = vx / len;
                let uy = vy / len;
                let ah = 7.0 * zoom.clamp(0.65, 1.3);
                let aw = 4.0 * zoom.clamp(0.65, 1.3);
                let base_x = f32::from(p3.x) - ux * ah;
                let base_y = f32::from(p3.y) - uy * ah;
                let left = point(px(base_x - uy * aw), px(base_y + ux * aw));
                let right = point(px(base_x + uy * aw), px(base_y - ux * aw));

                let mut arrow = PathBuilder::fill();
                arrow.move_to(p3);
                arrow.line_to(left);
                arrow.line_to(right);
                arrow.line_to(p3);
                if let Ok(ap) = arrow.build() {
                    window.paint_path(ap, stroke_color);
                }
            }
        },
    )
    .size_full()
}
