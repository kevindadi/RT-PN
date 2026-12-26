//! Complete 4-step Scheduling Verification Pipeline (PTPN) workspace in native GPUI.
//!
//! Steps:
//!   1. System Modeling     — Task Table + Inspector + Segment Editor, Dependencies DAG, Cores & Locks + Allocation, DSL Source, Problems
//!   2. Policy & Solver     — 11 Policies, Tie-breaking, 3 Presets, Budgets, Advanced Formal Solver Options
//!   3. Verdict & Benchmark — Verdict & WCRT + R=Q+C+S Decomposition + Run Diff, Timing Windows, Policy Sweep + Formal Semantics
//!   4. Replay & Evidence   — Dual-mode P-TPN Token-Game + Exact SCG Witness Replay, Policy Compare, Petri Net, State Space, DAG, Report Inspector

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::Sizable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rt_pn_core::binary::ElfSystemCandidates;
use rt_pn_core::cli::{
    self, AllocateOptions, AllocationReport, PolicyCompareLane, PolicySweepRow, RunOptions,
    SCHEDULING_POLICIES,
};
use rt_pn_core::graph::Graph;
use rt_pn_core::layout::{LayoutDirection, LayoutGraph};
use rt_pn_core::project::{self, AnalysisPayload};
use rt_pn_core::simulator::{
    self, AutoStepStrategy, ScgSimulator, SimMode, SimViewSnapshot, TokenGameSimulator,
};
use rt_pn_core::system_model::{self, AllowedCores, ModelDiagnostic, SystemModel, TimingSource};

use crate::model_store::ModelStore;
use crate::ptpn_canvas;
use crate::ptpn_metrics_panel;
use crate::ptpn_modeling::{self, TaskSort};
use crate::report_inspector::ReportInspectorView;
use crate::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PtpnStep {
    Modeling,
    Solver,
    Results,
    Evidence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelingTab {
    TaskTable,
    Dependencies,
    CoresLocks,
    DslSource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultsTab {
    Verdict,
    TimingWindows,
    Benchmark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceTab {
    Simulator,
    PolicyCompare,
    PetriNet,
    StateSpace,
    LoweredDag,
    ReportInspector,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DslFormat {
    Rtsl,
    Json,
    Dot,
}

impl DslFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Rtsl => "rtsl",
            Self::Json => "json",
            Self::Dot => "dot",
        }
    }
}

#[derive(Clone, Debug)]
pub enum SchedulingWorkspaceEvent {
    InspectElfFunction(String),
    SwitchToBinary,
    StatusMessage(String),
    TitleChanged(String),
    ModelChanged(usize, bool), // (task_count, has_elf_tasks)
}

pub struct SchedulingWorkspaceView {
    pub step: PtpnStep,
    pub modeling_tab: ModelingTab,
    pub results_tab: ResultsTab,
    pub evidence_tab: EvidenceTab,

    // Core model store & diagnostics
    pub store: ModelStore,
    pub diagnostics: Vec<ModelDiagnostic>,
    pub problems_expanded: bool,
    pub has_linked_elf: bool,

    // Step 1 UI state
    pub task_query: String,
    pub task_core_filter: Option<i64>,
    pub task_issues_only: bool,
    pub task_sort: TaskSort,
    pub selected_task_id: Option<String>,
    pub selected_edge_id: Option<String>,
    pub batch_selected: HashSet<String>,
    pub task_search_input: Entity<InputState>,
    pub rename_input: Entity<InputState>,
    pub edge_src_input: Entity<InputState>,
    pub edge_dst_input: Entity<InputState>,
    pub edge_kind: String,
    pub lock_name_input: Entity<InputState>,
    pub lock_kind_spin: bool,
    pub chain_id_input: Entity<InputState>,
    pub chain_tasks_input: Entity<InputState>,
    pub chain_dl_input: Entity<InputState>,
    pub dsl_format: DslFormat,
    pub dsl_text: String,
    pub dsl_input: Entity<TextareaState>,
    pub dsl_edited: bool,
    pub allocation_busy: bool,
    pub allocation_report: Option<AllocationReport>,

    // Step 2 Solver Options
    pub options: RunOptions,
    pub show_advanced_solver: bool,
    pub max_states_input: Entity<InputState>,
    pub timeout_input: Entity<InputState>,
    pub memory_input: Entity<InputState>,

    // Analysis Execution & Logs
    pub busy: bool,
    pub cancel_flag: Arc<AtomicBool>,
    pub payload: Option<AnalysisPayload>,
    pub last_error: Option<String>,
    pub engine_logs: Vec<String>,

    // Step 3 Results & Benchmark
    pub expanded_wcrt_tasks: HashSet<String>,
    pub show_run_diff: bool,
    pub show_ascii_timeline: bool,
    pub sweep_rows: Vec<PolicySweepRow>,
    pub sweep_busy: bool,
    pub describe_text: Option<String>,
    pub firing_phase: usize,

    // Step 4 Simulator, Replay, Policy Compare, Canvases & Report Inspector
    pub sim_mode: SimMode,
    pub scg_sim: Option<ScgSimulator>,
    pub tok_sim: Option<TokenGameSimulator>,
    pub auto_strategy: AutoStepStrategy,
    pub playing: bool,
    pub play_speed_ms: u64,
    pub petri_layout: Option<LayoutGraph>,
    pub scg_layout: Option<LayoutGraph>,
    pub canvas_zoom: f32,
    pub canvas_pan: Point<f32>,
    pub dragging_canvas: bool,
    pub last_mouse: Point<f32>,
    pub show_petri_text: bool,
    pub show_scg_text: bool,
    pub compare_policies: Vec<String>,
    pub compare_lanes: Vec<PolicyCompareLane>,
    pub compare_busy: bool,
    pub compare_step: usize,
    pub report_inspector: Entity<ReportInspectorView>,
    pub report_stage: &'static str,

    focus_handle: FocusHandle,
    _subs: Vec<Subscription>,
}

impl EventEmitter<SchedulingWorkspaceEvent> for SchedulingWorkspaceView {}

impl SchedulingWorkspaceView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let task_search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Filter tasks or locks..."));
        let rename_input = cx.new(|cx| InputState::new(window, cx).placeholder("Task ID"));
        let edge_src_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Source task(s), comma-separated"));
        let edge_dst_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Target task(s), comma-separated"));
        let lock_name_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Lock name (e.g. mutex_bus)"));
        let chain_id_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Chain ID (e.g. e2e_ctrl)"));
        let chain_tasks_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Tasks: sensor, control"));
        let chain_dl_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Deadline (optional)"));
        let dsl_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("RTSL / TDG JSON / DOT source")
        });
        let max_states_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("20000");
            s.set_value("20000", window, cx);
            s
        });
        let timeout_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("120");
            s.set_value("120", window, cx);
            s
        });
        let memory_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("2048");
            s.set_value("2048", window, cx);
            s
        });
        let report_inspector = cx.new(|cx| ReportInspectorView::new(window, cx));
        let focus_handle = cx.focus_handle();

        let sub_search = cx.subscribe(&task_search_input, |this, st, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change | InputEvent::PressEnter { .. }) {
                this.task_query = st.read(cx).value().to_string();
                cx.notify();
            }
        });
        let sub_rename = cx.subscribe(&rename_input, |this, st, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                let new_id = st.read(cx).value().trim().to_string();
                if let Some(old_id) = this.selected_task_id.clone() {
                    if !new_id.is_empty() && new_id != old_id && this.store.rename_task(&old_id, &new_id) {
                        this.selected_task_id = Some(new_id);
                        this.on_model_mutated(cx);
                    }
                }
            }
        });
        let sub_dsl = cx.subscribe(&dsl_input, |this, st, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                this.dsl_text = st.read(cx).value().to_string();
                this.dsl_edited = true;
                cx.notify();
            }
        });
        let sub_ms = cx.subscribe(&max_states_input, |this, st, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change | InputEvent::Blur | InputEvent::PressEnter { .. }) {
                if let Ok(v) = st.read(cx).value().trim().parse::<u64>() {
                    this.options.max_states = v;
                    cx.notify();
                }
            }
        });
        let sub_to = cx.subscribe(&timeout_input, |this, st, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change | InputEvent::Blur | InputEvent::PressEnter { .. }) {
                if let Ok(v) = st.read(cx).value().trim().parse::<u64>() {
                    this.options.timeout_secs = v;
                    cx.notify();
                }
            }
        });
        let sub_mem = cx.subscribe(&memory_input, |this, st, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change | InputEvent::Blur | InputEvent::PressEnter { .. }) {
                if let Ok(v) = st.read(cx).value().trim().parse::<u64>() {
                    this.options.max_memory_mb = v;
                    cx.notify();
                }
            }
        });

        let options = RunOptions {
            max_states: 20_000,
            timeout_secs: 120,
            max_memory_mb: 2_048,
            policy: String::new(),
            tie: "fifo".to_string(),
            reduction: "none".to_string(),
            canonicalization: "equality".to_string(),
            ..Default::default()
        };

        Self {
            step: PtpnStep::Modeling,
            modeling_tab: ModelingTab::TaskTable,
            results_tab: ResultsTab::Verdict,
            evidence_tab: EvidenceTab::Simulator,

            store: ModelStore::default(),
            diagnostics: Vec::new(),
            problems_expanded: false,
            has_linked_elf: false,

            task_query: String::new(),
            task_core_filter: None,
            task_issues_only: false,
            task_sort: TaskSort::Id,
            selected_task_id: None,
            selected_edge_id: None,
            batch_selected: HashSet::new(),
            task_search_input,
            rename_input,
            edge_src_input,
            edge_dst_input,
            edge_kind: "seq".to_string(),
            lock_name_input,
            lock_kind_spin: false,
            chain_id_input,
            chain_tasks_input,
            chain_dl_input,
            dsl_format: DslFormat::Rtsl,
            dsl_text: String::new(),
            dsl_input,
            dsl_edited: false,
            allocation_busy: false,
            allocation_report: None,

            options,
            show_advanced_solver: false,
            max_states_input,
            timeout_input,
            memory_input,

            busy: false,
            cancel_flag: Arc::new(AtomicBool::new(false)),
            payload: None,
            last_error: None,
            engine_logs: Vec::new(),

            expanded_wcrt_tasks: HashSet::new(),
            show_run_diff: false,
            show_ascii_timeline: false,
            sweep_rows: Vec::new(),
            sweep_busy: false,
            describe_text: None,
            firing_phase: 0,

            sim_mode: SimMode::TokenGame,
            scg_sim: None,
            tok_sim: None,
            auto_strategy: AutoStepStrategy::Earliest,
            playing: false,
            play_speed_ms: 550,
            petri_layout: None,
            scg_layout: None,
            canvas_zoom: 1.0,
            canvas_pan: point(28.0, 28.0),
            dragging_canvas: false,
            last_mouse: Point::default(),
            show_petri_text: false,
            show_scg_text: false,
            compare_policies: vec![
                "fixed_prior_with_resume".into(),
                "pcp".into(),
                "pip".into(),
            ],
            compare_lanes: Vec::new(),
            compare_busy: false,
            compare_step: 0,
            report_inspector,
            report_stage: "report",

            focus_handle,
            _subs: vec![sub_search, sub_rename, sub_dsl, sub_ms, sub_to, sub_mem],
        }
    }

    pub fn effective_policy(&self) -> String {
        if !self.options.policy.is_empty() {
            self.options.policy.clone()
        } else {
            self.store
                .model
                .as_ref()
                .map(|m| m.policy.clone())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "fixed_prior_with_resume".to_string())
        }
    }

    pub fn blocking_error_count(&self) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == "error")
            .count()
    }

    pub fn new_blank_model(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.store.new_blank();
        self.payload = None;
        self.scg_sim = None;
        self.tok_sim = None;
        self.step = PtpnStep::Modeling;
        self.modeling_tab = ModelingTab::TaskTable;
        self.selected_task_id = self
            .store
            .model
            .as_ref()
            .and_then(|m| m.tasks.first().map(|t| t.id.clone()));
        self.sync_rename_input(window, cx);
        self.sync_dsl_text(window, cx);
        self.on_model_mutated(cx);
    }

    pub fn load_system_model(
        &mut self,
        model: SystemModel,
        path: Option<PathBuf>,
        auto_verify: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.options.policy = model.policy.clone();
        self.store.load(model, path);
        self.payload = None;
        self.scg_sim = None;
        self.tok_sim = None;
        self.sweep_rows.clear();
        self.compare_lanes.clear();
        self.selected_task_id = self
            .store
            .model
            .as_ref()
            .and_then(|m| m.tasks.first().map(|t| t.id.clone()));
        self.sync_rename_input(window, cx);
        self.sync_dsl_text(window, cx);
        self.on_model_mutated(cx);
        if auto_verify {
            self.step = PtpnStep::Results;
            self.results_tab = ResultsTab::Verdict;
            self.run_verification(cx);
        } else {
            self.step = PtpnStep::Modeling;
            self.modeling_tab = ModelingTab::TaskTable;
            cx.notify();
        }
    }

    pub fn open_model_file(
        &mut self,
        path: PathBuf,
        auto_verify: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext == "ptpn" {
            match std::fs::read_to_string(&path) {
                Ok(text) => {
                    self.store.load_raw_ptpn(path, text.clone());
                    self.dsl_text = text.clone();
                    self.dsl_input.update(cx, |i, cx| i.set_value(text, window, cx));
                    self.step = PtpnStep::Modeling;
                    self.modeling_tab = ModelingTab::DslSource;
                    self.on_model_mutated(cx);
                    if auto_verify {
                        self.run_verification(cx);
                    }
                }
                Err(e) => {
                    self.last_error = Some(format!("Cannot read file: {e}"));
                    cx.notify();
                }
            }
            return;
        }
        match system_model::import_file(&path) {
            Ok(model) => self.load_system_model(model, Some(path), auto_verify, window, cx),
            Err(err) => {
                self.last_error = Some(err);
                cx.notify();
            }
        }
    }

    pub fn open_bundled_example(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(base) = rt_pn_core::examples_directory() else {
            self.last_error = Some("Examples directory not found.".to_string());
            cx.notify();
            return;
        };
        let demo = base.join("ptpn/introduction/demo-filled.rtsl");
        if demo.is_file() {
            self.open_model_file(demo, true, window, cx);
        } else {
            let fallback = base.join("ptpn/motivating-examples/hw.json");
            if fallback.is_file() {
                self.open_model_file(fallback, true, window, cx);
            } else {
                self.last_error = Some("Bundled scheduling example not found.".to_string());
                cx.notify();
            }
        }
    }

    pub fn refresh_elf_cycles(
        &mut self,
        candidates: &ElfSystemCandidates,
        cx: &mut Context<Self>,
    ) {
        let updated = self.store.refresh_elf_timings(candidates);
        self.on_model_mutated(cx);
        cx.emit(SchedulingWorkspaceEvent::StatusMessage(format!(
            "Updated ELF cycle bounds on {updated} task(s) without overwriting periods or priorities."
        )));
    }

    fn sync_rename_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let val = self.selected_task_id.clone().unwrap_or_default();
        self.rename_input.update(cx, |i, cx| i.set_value(val, window, cx));
    }

    fn sync_dsl_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(m) = &self.store.model {
            let text = match self.dsl_format {
                DslFormat::Rtsl => system_model::to_rtsl(m),
                DslFormat::Dot => system_model::to_dot(m),
                DslFormat::Json => system_model::to_tdg_json(m, true)
                    .and_then(|v| serde_json::to_string_pretty(&v).map_err(|e| e.to_string()))
                    .unwrap_or_default(),
            };
            self.dsl_text = text.clone();
            self.dsl_edited = false;
            self.dsl_input.update(cx, |i, cx| i.set_value(text, window, cx));
        }
    }

    fn on_model_mutated(&mut self, cx: &mut Context<Self>) {
        let eff = self.effective_policy();
        if let Some(m) = &self.store.model {
            self.diagnostics = system_model::validate_model_local(m, &eff);
            cx.emit(SchedulingWorkspaceEvent::ModelChanged(
                m.tasks.len(),
                self.store.has_elf_tasks(),
            ));
        } else {
            self.diagnostics.clear();
            cx.emit(SchedulingWorkspaceEvent::ModelChanged(0, false));
        }
        let name = format!(
            "{}{}",
            self.store.display_name(),
            if self.store.dirty { " *" } else { "" }
        );
        cx.emit(SchedulingWorkspaceEvent::TitleChanged(name));
        cx.notify();
    }

    pub fn undo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.store.undo() {
            self.sync_rename_input(window, cx);
            self.sync_dsl_text(window, cx);
            self.on_model_mutated(cx);
        }
    }

    pub fn redo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.store.redo() {
            self.sync_rename_input(window, cx);
            self.sync_dsl_text(window, cx);
            self.on_model_mutated(cx);
        }
    }

    pub fn check_model_backend(&mut self, cx: &mut Context<Self>) {
        let Some(model) = self.store.model.clone() else {
            return;
        };
        let eff = self.effective_policy();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move {
                    let local = system_model::validate_model_local(&model, &eff);
                    let remote = system_model::validate_model(&model, Some(&eff)).unwrap_or_default();
                    system_model::merge_diagnostics(local, remote)
                })
                .await;
            let _ = this.update(cx, |v, cx| {
                let errs = res.iter().filter(|d| d.severity == "error").count();
                v.diagnostics = res;
                if errs > 0 {
                    v.problems_expanded = true;
                }
                cx.emit(SchedulingWorkspaceEvent::StatusMessage(format!(
                    "Model check complete: {} issue(s), {errs} blocking error(s).",
                    v.diagnostics.len()
                )));
                cx.notify();
            });
        })
        .detach();
    }

    pub fn cancel_verification(&mut self, cx: &mut Context<Self>) {
        self.cancel_flag.store(true, Ordering::Relaxed);
        cx.emit(SchedulingWorkspaceEvent::StatusMessage(
            "Canceling verification run...".to_string(),
        ));
        cx.notify();
    }

    pub fn run_verification(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let model_opt = self.store.model.clone();
        let path_opt = self.store.source_path.clone();
        if model_opt.is_none() && path_opt.is_none() {
            self.last_error = Some("Load or create a task model before running verification.".to_string());
            cx.notify();
            return;
        }
        let mut opts = self.options.clone();
        if opts.policy.is_empty() {
            opts.policy = self.effective_policy();
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel_flag = cancel.clone();
        self.busy = true;
        self.last_error = None;
        self.engine_logs.clear();
        self.engine_logs.push(format!(
            "Starting ptpn verification (policy={}, tie={}, max-states={})",
            opts.policy, opts.tie, opts.max_states
        ));
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move {
                    let mut collected_logs = Vec::new();
                    let payload = if let Some(m) = model_opt {
                        project::analyze_system_model_full(&m, &opts, &cancel, |line| {
                            collected_logs.push(line.to_string());
                        })?
                    } else if let Some(p) = path_opt {
                        project::analyze_model_path_full(&p, &opts, &cancel, |line| {
                            collected_logs.push(line.to_string());
                        })?
                    } else {
                        return Err("No model loaded.".to_string());
                    };
                    Ok::<_, String>((payload, collected_logs, opts))
                })
                .await;

            let _ = this.update(cx, |view, cx| {
                view.busy = false;
                match res {
                    Ok((pay, logs, used_opts)) => {
                        view.engine_logs.extend(logs);
                        view.store.record_run(
                            used_opts.policy.clone(),
                            used_opts.tie.clone(),
                            used_opts.max_states,
                            &pay,
                        );
                        // Rebuild simulators & graph layouts immediately
                        view.scg_sim = pay
                            .result
                            .scg
                            .valid
                            .then(|| ScgSimulator::from_analysis(&pay.result));
                        view.tok_sim = pay
                            .result
                            .net
                            .valid
                            .then(|| TokenGameSimulator::from_petri(&pay.result.net));
                        view.petri_layout = pay.result.net.valid.then(|| {
                            LayoutGraph::compute(
                                &Graph::from_petri(&pay.result.net),
                                LayoutDirection::LeftToRight,
                            )
                        });
                        view.scg_layout = pay.result.scg.valid.then(|| {
                            LayoutGraph::compute(
                                &Graph::from_state(&pay.result.scg),
                                LayoutDirection::LeftToRight,
                            )
                        });
                        view.canvas_zoom = 1.0;
                        view.canvas_pan = point(28.0, 28.0);

                        // Feed Report Inspector with the full report
                        let rep_text = pay.docs.report.clone();
                        let title = format!("{} · Full Report", view.store.display_name());
                        view.report_inspector.update(cx, |ri, cx| {
                            ri.load_document(title, None, rep_text, cx);
                        });
                        view.report_stage = "report";

                        view.payload = Some(pay);
                        view.step = PtpnStep::Results;
                        view.results_tab = ResultsTab::Verdict;
                        cx.emit(SchedulingWorkspaceEvent::StatusMessage(
                            "Scheduling verification complete.".to_string(),
                        ));
                    }
                    Err(err) => {
                        view.engine_logs.push(format!("[error] {err}"));
                        view.last_error = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn run_core_allocation(&mut self, cx: &mut Context<Self>) {
        if self.allocation_busy {
            return;
        }
        let model_opt = self.store.model.clone();
        let path_opt = self.store.source_path.clone();
        let max_st = self.options.max_states.min(20_000);
        self.allocation_busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move {
                    let opts = Some(AllocateOptions {
                        max_candidates: Some(32),
                        candidate_max_states: Some(max_st),
                        objective: None,
                        require_certified_wcet: None,
                    });
                    if let Some(m) = model_opt {
                        cli::allocate_system_model(&m, opts)
                    } else if let Some(p) = path_opt {
                        cli::allocate_cores(&p, opts)
                    } else {
                        Err("No model loaded.".to_string())
                    }
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.allocation_busy = false;
                match res {
                    Ok(rep) => {
                        view.allocation_report = Some(rep);
                        cx.emit(SchedulingWorkspaceEvent::StatusMessage(
                            "Core allocation search complete.".to_string(),
                        ));
                    }
                    Err(err) => view.last_error = Some(err),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn run_policy_sweep(&mut self, cx: &mut Context<Self>) {
        if self.sweep_busy {
            return;
        }
        let model_opt = self.store.model.clone();
        let path_opt = self.store.source_path.clone();
        let tie = self.options.tie.clone();
        let max_st = self.options.max_states.min(8_000);
        let to = if self.options.timeout_secs == 0 {
            30
        } else {
            self.options.timeout_secs.min(30)
        };
        self.sweep_busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move {
                    let cli = cli::resolve_cli().ok_or_else(|| "ptpn CLI not found.".to_string())?;
                    let input = if let Some(m) = model_opt {
                        system_model::write_model_tdg_artifact(&m, false, "sweep")?
                    } else if let Some(p) = path_opt {
                        p
                    } else {
                        return Err("No model loaded.".to_string());
                    };
                    Ok::<_, String>(cli::run_policy_sweep(
                        &cli,
                        &input,
                        &SCHEDULING_POLICIES,
                        &tie,
                        max_st,
                        to,
                    ))
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.sweep_busy = false;
                match res {
                    Ok(rows) => view.sweep_rows = rows,
                    Err(err) => view.last_error = Some(err),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn refresh_describe(&mut self, cx: &mut Context<Self>) {
        let model_opt = self.store.model.clone();
        let path_opt = self.store.source_path.clone();
        let pol = self.effective_policy();
        let tie = self.options.tie.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move {
                    if let Some(m) = model_opt {
                        let desc = system_model::describe_system_model(&m, Some(&pol), Some(&tie))?;
                        Ok::<_, String>(desc.description)
                    } else if let Some(p) = path_opt {
                        cli::describe_model_file(&p, Some(&pol), Some(&tie))
                    } else {
                        Err("No model loaded.".to_string())
                    }
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.describe_text = Some(match res {
                    Ok(t) => t,
                    Err(e) => format!("Error: {e}"),
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub fn run_policy_compare(&mut self, cx: &mut Context<Self>) {
        if self.compare_busy || self.compare_policies.is_empty() {
            return;
        }
        let model_opt = self.store.model.clone();
        let path_opt = self.store.source_path.clone();
        let pols = self.compare_policies.clone();
        let tie = self.options.tie.clone();
        let max_st = self.options.max_states.min(5_000);
        let to = if self.options.timeout_secs == 0 {
            20
        } else {
            self.options.timeout_secs.min(20)
        };
        self.compare_busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move {
                    let cli = cli::resolve_cli().ok_or_else(|| "ptpn CLI not found.".to_string())?;
                    let input = if let Some(m) = model_opt {
                        system_model::write_model_tdg_artifact(&m, false, "compare")?
                    } else if let Some(p) = path_opt {
                        p
                    } else {
                        return Err("No model loaded.".to_string());
                    };
                    Ok::<_, String>(cli::run_policy_compare_lanes(
                        &cli, &input, &pols, &tie, max_st, to,
                    ))
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.compare_busy = false;
                match res {
                    Ok(lanes) => {
                        view.compare_lanes = lanes;
                        view.compare_step = 0;
                    }
                    Err(err) => view.last_error = Some(err),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn export_report(&mut self, markdown: bool, cx: &mut Context<Self>) {
        let Some(pay) = &self.payload else {
            self.last_error = Some("Run verification before exporting a report.".to_string());
            cx.notify();
            return;
        };
        let stem = self.store.display_name();
        let (ext, title) = if markdown {
            ("md", "Export Verification Report (Markdown)")
        } else {
            ("json", "Export Verification Report (JSON)")
        };
        let Some(target) = rfd::FileDialog::new()
            .set_title(title)
            .set_file_name(format!("{stem}-report.{ext}"))
            .add_filter(ext.to_uppercase(), &[ext])
            .save_file()
        else {
            return;
        };
        let content = if markdown {
            Ok(project::build_scheduling_markdown_report(
                &stem,
                pay,
                &self.options,
                &self.sweep_rows,
            ))
        } else {
            project::build_scheduling_json_report(&stem, pay, &self.options, &self.sweep_rows)
        };
        match content.and_then(|c| {
            std::fs::write(&target, c).map_err(|e| format!("cannot write {}: {e}", target.display()))
        }) {
            Ok(_) => cx.emit(SchedulingWorkspaceEvent::StatusMessage(format!(
                "Exported report to {}",
                target.display()
            ))),
            Err(err) => self.last_error = Some(err),
        }
        cx.notify();
    }

    fn export_single_replay(&mut self, html: bool, cx: &mut Context<Self>) {
        let Some(scg) = &self.scg_sim else {
            return;
        };
        let steps = scg.export_trace_steps();
        let name = self.store.display_name();
        let pol = self.effective_policy();
        let tie = self.options.tie.clone();
        let (ext, title) = if html {
            ("html", "Export Offline Replay Player (.replay.html)")
        } else {
            ("json", "Export Replay Trace (.replay.json)")
        };
        let Some(target) = rfd::FileDialog::new()
            .set_title(title)
            .set_file_name(format!("{name}.replay.{ext}"))
            .add_filter(ext.to_uppercase(), &[ext])
            .save_file()
        else {
            return;
        };
        let content = if html {
            Ok(project::build_single_replay_html(
                &name,
                &pol,
                &tie,
                "SCG Exact Trace",
                &steps,
            ))
        } else {
            project::build_single_replay_json(&name, &pol, &tie, "SCG Exact Trace", &steps)
        };
        if let Ok(c) = content {
            let _ = std::fs::write(&target, c);
            cx.emit(SchedulingWorkspaceEvent::StatusMessage(format!(
                "Exported replay to {}",
                target.display()
            )));
        }
    }

    fn export_compare_replay(&mut self, html: bool, cx: &mut Context<Self>) {
        if self.compare_lanes.is_empty() {
            return;
        }
        let name = self.store.display_name();
        let tie = self.options.tie.clone();
        let (ext, title) = if html {
            ("html", "Export Policy Comparison Player (.compare.html)")
        } else {
            ("json", "Export Policy Comparison (.compare.json)")
        };
        let Some(target) = rfd::FileDialog::new()
            .set_title(title)
            .set_file_name(format!("{name}.compare.{ext}"))
            .add_filter(ext.to_uppercase(), &[ext])
            .save_file()
        else {
            return;
        };
        let content = if html {
            Ok(project::build_policy_compare_html(
                &name,
                &tie,
                &self.compare_lanes,
            ))
        } else {
            project::build_policy_compare_json(&name, &tie, &self.compare_lanes)
        };
        if let Ok(c) = content {
            let _ = std::fs::write(&target, c);
            cx.emit(SchedulingWorkspaceEvent::StatusMessage(format!(
                "Exported policy comparison to {}",
                target.display()
            )));
        }
    }

    fn sim_snapshot(&self) -> Option<SimViewSnapshot> {
        match self.sim_mode {
            SimMode::TokenGame => self.tok_sim.as_ref().map(|s| s.snapshot()),
            SimMode::ScgExact => self.scg_sim.as_ref().map(|s| s.snapshot()),
        }
    }

    fn sim_step_forward(&mut self, cx: &mut Context<Self>) -> bool {
        let moved = match self.sim_mode {
            SimMode::TokenGame => self.tok_sim.as_mut().is_some_and(|s| {
                s.step_forward_history() || s.auto_step(self.auto_strategy)
            }),
            SimMode::ScgExact => self
                .scg_sim
                .as_mut()
                .is_some_and(|s| s.step_forward_history() || s.auto_step()),
        };
        cx.notify();
        moved
    }

    fn sim_step_back(&mut self, cx: &mut Context<Self>) {
        match self.sim_mode {
            SimMode::TokenGame => {
                if let Some(s) = &mut self.tok_sim {
                    s.step_back();
                }
            }
            SimMode::ScgExact => {
                if let Some(s) = &mut self.scg_sim {
                    s.step_back();
                }
            }
        }
        cx.notify();
    }

    fn sim_reset(&mut self, cx: &mut Context<Self>) {
        self.playing = false;
        match self.sim_mode {
            SimMode::TokenGame => {
                if let Some(s) = &mut self.tok_sim {
                    s.reset();
                }
            }
            SimMode::ScgExact => {
                if let Some(s) = &mut self.scg_sim {
                    s.reset();
                }
            }
        }
        cx.notify();
    }

    fn sim_fire_action(&mut self, action_id: usize, cx: &mut Context<Self>) {
        match self.sim_mode {
            SimMode::TokenGame => {
                if let Some(s) = &mut self.tok_sim {
                    s.fire_transition(action_id);
                }
            }
            SimMode::ScgExact => {
                if let Some(s) = &mut self.scg_sim {
                    s.fire_edge(action_id);
                }
            }
        }
        cx.notify();
    }

    fn toggle_play(&mut self, cx: &mut Context<Self>) {
        self.playing = !self.playing;
        if self.playing {
            let speed = self.play_speed_ms;
            cx.spawn(async move |this, cx| loop {
                cx.background_executor()
                    .timer(Duration::from_millis(speed))
                    .await;
                let cont = this
                    .update(cx, |v, cx| {
                        if !v.playing {
                            return false;
                        }
                        let moved = v.sim_step_forward(cx);
                        if !moved {
                            v.playing = false;
                            cx.notify();
                        }
                        moved
                    })
                    .unwrap_or(false);
                if !cont {
                    break;
                }
            })
            .detach();
        }
        cx.notify();
    }

    fn load_witness_and_open_replay(&mut self, witness_id: String, cx: &mut Context<Self>) {
        self.sim_mode = SimMode::ScgExact;
        if let Some(scg) = &mut self.scg_sim {
            if let Some(idx) = scg.witnesses.iter().position(|w| w.id == witness_id) {
                scg.load_witness(idx);
            }
        }
        self.step = PtpnStep::Evidence;
        self.evidence_tab = EvidenceTab::Simulator;
        cx.notify();
    }

    fn handle_key_down(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let mod_ctrl = ev.keystroke.modifiers.control || ev.keystroke.modifiers.platform;
        if mod_ctrl && ev.keystroke.key == "z" {
            if ev.keystroke.modifiers.shift {
                self.redo(window, cx);
            } else {
                self.undo(window, cx);
            }
            return;
        }
        if mod_ctrl && ev.keystroke.key == "y" {
            self.redo(window, cx);
            return;
        }
        if self.step == PtpnStep::Evidence && self.evidence_tab == EvidenceTab::Simulator {
            match ev.keystroke.key.as_str() {
                "space" => self.toggle_play(cx),
                "right" => {
                    self.sim_step_forward(cx);
                }
                "left" => self.sim_step_back(cx),
                "r" => self.sim_reset(cx),
                "t" => {
                    self.sim_mode = if self.sim_mode == SimMode::TokenGame {
                        SimMode::ScgExact
                    } else {
                        SimMode::TokenGame
                    };
                    cx.notify();
                }
                "f" => {
                    self.canvas_zoom = 1.0;
                    self.canvas_pan = point(28.0, 28.0);
                    cx.notify();
                }
                k if k.len() == 1 && k.chars().next().is_some_and(|c| ('1'..='9').contains(&c)) => {
                    let idx = (k.as_bytes()[0] - b'1') as usize;
                    if let Some(opt) = self
                        .sim_snapshot()
                        .and_then(|s| s.fireable_options.get(idx).cloned())
                    {
                        self.sim_fire_action(opt.action_id, cx);
                    }
                }
                _ => {}
            }
        }
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let errs = self.blocking_error_count();
        let (t_cnt, c_cnt) = self
            .store
            .model
            .as_ref()
            .map(|m| (m.tasks.len(), m.cores))
            .unwrap_or((0, 0));
        let has_res = self.payload.as_ref().is_some_and(|p| p.result.ok);

        let steps = [
            (
                PtpnStep::Modeling,
                "1. System Modeling",
                "Tasks, dependencies, cores/locks & DSL",
                if errs > 0 {
                    (format!("{errs} err"), theme::accent_red(), theme::tint_red())
                } else if t_cnt > 0 {
                    (
                        format!("{t_cnt}T / {c_cnt}C"),
                        theme::text_secondary(),
                        theme::bg_elevated(),
                    )
                } else {
                    (String::new(), theme::text_muted(), theme::bg_elevated())
                },
            ),
            (
                PtpnStep::Solver,
                "2. Policy & Solver",
                "Scheduler protocol, presets & budgets",
                (
                    self.effective_policy(),
                    theme::accent_cyan(),
                    theme::tint_cyan(),
                ),
            ),
            (
                PtpnStep::Results,
                "3. Verdict & Benchmark",
                "Deadlocks, WCRT breakdown & sweep",
                if has_res {
                    ("Ready".to_string(), theme::accent_green(), theme::tint_green())
                } else {
                    (String::new(), theme::text_muted(), theme::bg_elevated())
                },
            ),
            (
                PtpnStep::Evidence,
                "4. Replay & Evidence",
                "Simulator, traces, Petri net & reports",
                (String::new(), theme::text_muted(), theme::bg_elevated()),
            ),
        ];

        let mut list = div().flex().flex_col().gap_2();
        for (st, title, hint, (badge, bcol, bbg)) in steps {
            let active = self.step == st;
            list = list.child(
                div()
                    .id(SharedString::from(format!("ptpn-step-{}", st as usize)))
                    .p_2p5()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(if active {
                        theme::bg_selected()
                    } else {
                        theme::bg_elevated()
                    })
                    .border_1()
                    .border_color(if active {
                        theme::accent_cyan()
                    } else {
                        theme::border_subtle()
                    })
                    .hover(|s| s.bg(theme::bg_hover()))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.step = st;
                        if st == PtpnStep::Modeling && this.modeling_tab == ModelingTab::DslSource {
                            this.sync_dsl_text(window, cx);
                        }
                        cx.notify();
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
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(if active {
                                        theme::text_primary()
                                    } else {
                                        theme::text_secondary()
                                    })
                                    .child(title),
                            )
                            .when(!badge.is_empty(), |d| {
                                d.child(
                                    div()
                                        .px_1p5()
                                        .py_0p5()
                                        .rounded_sm()
                                        .bg(bbg)
                                        .text_xs()
                                        .text_color(bcol)
                                        .truncate()
                                        .child(badge),
                                )
                            }),
                    )
                    .child(div().text_xs().text_color(theme::text_muted()).child(hint)),
            );
        }

        div()
            .w(px(236.0))
            .flex_shrink_0()
            .h_full()
            .p_3()
            .bg(theme::bg_panel())
            .border_r_1()
            .border_color(theme::border_subtle())
            .flex()
            .flex_col()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::accent_cyan())
                            .child("SCHEDULING PIPELINE (PTPN)"),
                    )
                    .child(list),
            )
            .when(self.has_linked_elf, |d| {
                d.child(
                    div()
                        .pt_3()
                        .border_t_1()
                        .border_color(theme::border_subtle())
                        .child(
                            Button::new("ptpn-switch-elf")
                                .small()
                                .outline()
                                .label("Switch to Linked ELF")
                                .on_click(cx.listener(|_, _, _, cx| {
                                    cx.emit(SchedulingWorkspaceEvent::SwitchToBinary);
                                })),
                        ),
                )
            })
            .into_any_element()
    }

    // -----------------------------------------------------------------------
    // Step 1: System Modeling
    // -----------------------------------------------------------------------

    fn render_step1_modeling(&self, cx: &mut Context<Self>) -> AnyElement {
        let tabs = [
            (ModelingTab::TaskTable, "Task Table"),
            (ModelingTab::Dependencies, "Dependencies"),
            (ModelingTab::CoresLocks, "Cores & Locks"),
            (ModelingTab::DslSource, "DSL Source"),
        ];
        let tab_bar = div()
            .px_4()
            .py_2()
            .bg(theme::bg_panel())
            .border_b_1()
            .border_color(theme::border_subtle())
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .children(tabs.into_iter().map(|(tab, lbl)| {
                        Button::new(SharedString::from(format!("mod-tab-{}", tab as usize)))
                            .xsmall()
                            .with_variant(if self.modeling_tab == tab {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Ghost
                            })
                            .label(lbl)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.modeling_tab = tab;
                                if tab == ModelingTab::DslSource {
                                    this.sync_dsl_text(window, cx);
                                }
                                cx.notify();
                            }))
                    })),
            )
            .child(
                Button::new("mod-next-solver")
                    .xsmall()
                    .outline()
                    .label("Next: Policy & Solver ->")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.step = PtpnStep::Solver;
                        cx.notify();
                    })),
            );

        let body: AnyElement = match self.modeling_tab {
            ModelingTab::TaskTable => self.render_modeling_task_table(cx),
            ModelingTab::Dependencies => self.render_modeling_dependencies(cx),
            ModelingTab::CoresLocks => self.render_modeling_cores_locks(cx),
            ModelingTab::DslSource => self.render_modeling_dsl_source(cx),
        };

        let probs_el = ptpn_modeling::render_problems_panel(
            &self.diagnostics,
            self.problems_expanded,
            cx.listener(|this, _, _, cx| {
                this.problems_expanded = !this.problems_expanded;
                cx.notify();
            }),
            {
                let view = cx.entity().downgrade();
                move |tid: Option<String>, field: Option<String>, window: &mut Window, app: &mut App| {
                    let _ = view.update(app, |this, cx| {
                        if field.as_deref() == Some("edges") {
                            this.modeling_tab = ModelingTab::Dependencies;
                        } else if let Some(t) = tid {
                            this.modeling_tab = ModelingTab::TaskTable;
                            this.selected_task_id = Some(t);
                            this.sync_rename_input(window, cx);
                        }
                        cx.notify();
                    });
                }
            },
        );

        div()
            .size_full()
            .flex()
            .flex_col()
            .child(tab_bar)
            .child(div().flex_1().min_h_0().child(body))
            .child(probs_el)
            .into_any_element()
    }

    fn render_modeling_task_table(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(model) = &self.store.model else {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(theme::text_muted())
                .child("Open a task model or create a New Blank Model to edit tasks.")
                .into_any_element();
        };

        let wcrt_map = ptpn_modeling::task_wcrt_map(self.payload.as_ref());
        let indices = ptpn_modeling::filtered_sorted_task_indices(
            model,
            &self.task_query,
            self.task_core_filter,
            self.task_issues_only,
            &self.diagnostics,
            self.task_sort,
            &wcrt_map,
        );

        let mut core_chips = div().flex().items_center().gap_1();
        core_chips = core_chips.child(
            Button::new("cf-all")
                .xsmall()
                .with_variant(if self.task_core_filter.is_none() {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Ghost
                })
                .label(format!("All ({})", model.cores))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.task_core_filter = None;
                    cx.notify();
                })),
        );
        for c in 0..(model.cores.min(8) as i64) {
            core_chips = core_chips.child(
                Button::new(SharedString::from(format!("cf-c{c}")))
                    .xsmall()
                    .with_variant(if self.task_core_filter == Some(c) {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .label(format!("c{c}"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.task_core_filter = Some(c);
                        cx.notify();
                    })),
            );
        }

        let mut rows = div().flex().flex_col().gap_1();
        for ti in indices {
            let task = &model.tasks[ti];
            let tid = task.id.clone();
            let tid_sel = tid.clone();
            let tid_chk = tid.clone();
            let is_sel = self.selected_task_id.as_deref() == Some(tid.as_str());
            let is_checked = self.batch_selected.contains(&tid);
            let core_str = if matches!(&task.placement.allowed, Some(AllowedCores::Any(_))) {
                "any".to_string()
            } else {
                format!("c{}", task.placement.core.unwrap_or(0))
            };
            let exec_max: f64 = task.segments.iter().filter_map(|s| s.max).sum();
            let has_pending = task.segments.iter().any(|s| s.min.is_none() || s.max.is_none());
            let src_badge = ptpn_modeling::task_source_badge(task);
            let wcrt_cell = wcrt_map.get(&tid).map(|(w, sl, missed)| {
                let s_txt = sl.map(|s| format!(" ({s:+.1})")).unwrap_or_default();
                (format!("{w:.1}{s_txt}"), *missed)
            });

            rows = rows.child(
                div()
                    .id(SharedString::from(format!("tt-row-{ti}")))
                    .px_2p5()
                    .py_1p5()
                    .rounded_sm()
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
                        theme::border_subtle()
                    })
                    .hover(|s| s.bg(theme::bg_hover()))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .text_xs()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.selected_task_id = Some(tid_sel.clone());
                        this.selected_edge_id = None;
                        this.sync_rename_input(window, cx);
                        cx.notify();
                    }))
                    .child(
                        Button::new(SharedString::from(format!("tt-chk-{ti}")))
                            .xsmall()
                            .ghost()
                            .label(if is_checked { "[x]" } else { "[ ]" })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.batch_selected.remove(&tid_chk) {
                                    this.batch_selected.insert(tid_chk.clone());
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .w(px(130.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::text_primary())
                            .truncate()
                            .child(if task.activation.start {
                                format!("{} [start]", task.id)
                            } else {
                                task.id.clone()
                            }),
                    )
                    .child(
                        div()
                            .w(px(76.0))
                            .text_color(if task.is_isr || task.kind == "interrupt" {
                                theme::accent_amber()
                            } else {
                                theme::text_secondary()
                            })
                            .child(task.kind.clone()),
                    )
                    .child(
                        div()
                            .w(px(44.0))
                            .text_color(theme::core_color(task.placement.core.unwrap_or(-1)))
                            .child(core_str),
                    )
                    .child(
                        div()
                            .w(px(50.0))
                            .text_color(theme::text_secondary())
                            .child(
                                task.priority
                                    .map(|p| format!("P={p}"))
                                    .unwrap_or_else(|| "auto".into()),
                            ),
                    )
                    .child(
                        div()
                            .w(px(66.0))
                            .text_color(theme::text_muted())
                            .child(
                                task.activation
                                    .period
                                    .map(|p| format!("T={p:.0}"))
                                    .unwrap_or_else(|| "-".into()),
                            ),
                    )
                    .child(
                        div()
                            .w(px(66.0))
                            .text_color(theme::text_muted())
                            .child(
                                task.deadline
                                    .map(|d| format!("D={d:.0}"))
                                    .unwrap_or_else(|| "-".into()),
                            ),
                    )
                    .child(
                        div()
                            .w(px(72.0))
                            .text_color(if has_pending {
                                theme::accent_amber()
                            } else {
                                theme::accent_cyan()
                            })
                            .child(if has_pending {
                                "pending".to_string()
                            } else {
                                format!("{exec_max:.1} {}", model.time_unit)
                            }),
                    )
                    .child(
                        div()
                            .w(px(74.0))
                            .text_color(theme::text_muted())
                            .truncate()
                            .child(src_badge),
                    )
                    .child(
                        div()
                            .w(px(94.0))
                            .text_right()
                            .text_color(match &wcrt_cell {
                                Some((_, true)) => theme::accent_red(),
                                Some((_, false)) => theme::accent_green(),
                                None => theme::text_muted(),
                            })
                            .child(
                                wcrt_cell
                                    .map(|(s, _)| s)
                                    .unwrap_or_else(|| "-".to_string()),
                            ),
                    ),
            );
        }

        let batch_bar = if !self.batch_selected.is_empty() {
            let count = self.batch_selected.len();
            Some(
                div()
                    .px_3()
                    .py_1p5()
                    .rounded_md()
                    .bg(theme::tint_cyan())
                    .border_1()
                    .border_color(theme::accent_cyan())
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_xs()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::accent_cyan())
                            .child(format!("{count} task(s) selected")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(
                                Button::new("batch-dl-eq-p")
                                    .xsmall()
                                    .outline()
                                    .label("Deadline = Period")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let set = this.batch_selected.clone();
                                        this.store.mutate(|m| {
                                            for t in &mut m.tasks {
                                                if set.contains(&t.id) {
                                                    if let Some(p) = t.activation.period {
                                                        t.deadline = Some(p);
                                                    }
                                                }
                                            }
                                        });
                                        this.on_model_mutated(cx);
                                    })),
                            )
                            .child(
                                Button::new("batch-c0")
                                    .xsmall()
                                    .outline()
                                    .label("Assign Core 0")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let set = this.batch_selected.clone();
                                        this.store.mutate(|m| {
                                            for t in &mut m.tasks {
                                                if set.contains(&t.id) {
                                                    t.placement.core = Some(0);
                                                    t.placement.allowed = None;
                                                }
                                            }
                                        });
                                        this.on_model_mutated(cx);
                                    })),
                            )
                            .child(
                                Button::new("batch-del")
                                    .xsmall()
                                    .ghost()
                                    .label("Delete Selected")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let ids: Vec<String> =
                                            this.batch_selected.drain().collect();
                                        this.store.delete_tasks(&ids);
                                        this.selected_task_id = this
                                            .store
                                            .model
                                            .as_ref()
                                            .and_then(|m| m.tasks.first().map(|t| t.id.clone()));
                                        this.sync_rename_input(window, cx);
                                        this.on_model_mutated(cx);
                                    })),
                            ),
                    ),
            )
        } else {
            None
        };

        let left = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .p_3()
            .flex()
            .flex_col()
            .gap_2p5()
            .child(
                div()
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
                            .child(
                                div()
                                    .w(px(220.0))
                                    .child(Input::new(&self.task_search_input).cleanable(true).xsmall()),
                            )
                            .child(core_chips),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(
                                Button::new("tt-sort")
                                    .xsmall()
                                    .ghost()
                                    .label(format!("Sort: {}", self.task_sort.label()))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.task_sort = this.task_sort.next();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("tt-issues")
                                    .xsmall()
                                    .with_variant(if self.task_issues_only {
                                        ButtonVariant::Primary
                                    } else {
                                        ButtonVariant::Ghost
                                    })
                                    .label("Issues Only")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.task_issues_only = !this.task_issues_only;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("tt-add")
                                    .xsmall()
                                    .with_variant(ButtonVariant::Primary)
                                    .label("+ Add Task")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        if let Some(id) = this.store.add_task() {
                                            this.selected_task_id = Some(id);
                                            this.sync_rename_input(window, cx);
                                            this.on_model_mutated(cx);
                                        }
                                    })),
                            ),
                    ),
            )
            .when_some(batch_bar, |d, b| d.child(b))
            .child(
                div()
                    .px_2p5()
                    .py_1()
                    .border_b_1()
                    .border_color(theme::border_subtle())
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme::text_muted())
                    .child(div().w(px(28.0)).child(""))
                    .child(div().w(px(130.0)).child("TASK"))
                    .child(div().w(px(76.0)).child("KIND"))
                    .child(div().w(px(44.0)).child("CORE"))
                    .child(div().w(px(50.0)).child("PRIO"))
                    .child(div().w(px(66.0)).child("PERIOD"))
                    .child(div().w(px(66.0)).child("DEADLINE"))
                    .child(div().w(px(72.0)).child("EXEC"))
                    .child(div().w(px(74.0)).child("SOURCE"))
                    .child(div().w(px(94.0)).text_right().child("WCRT / SLACK")),
            )
            .child(
                div()
                    .id("tt-list-scroll")
                    .flex_1()
                    .min_w_0()
                    .w_full()
                    .overflow_y_scroll()
                    .overflow_x_hidden()
                    .child(rows),
            );

        div()
            .size_full()
            .flex()
            .child(left)
            .child(self.render_right_inspector(cx))
            .into_any_element()
    }

    fn render_right_inspector(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(model) = &self.store.model else {
            return div().into_any_element();
        };

        // Dependency Inspector when an edge is selected
        if let Some(eid) = &self.selected_edge_id {
            if let Some(edge) = model.edges.iter().find(|e| &e.id == eid) {
                let eid_del = eid.clone();
                return div()
                    .w(px(340.0))
                    .h_full()
                    .p_3()
                    .bg(theme::bg_panel())
                    .border_l_1()
                    .border_color(theme::border_subtle())
                    .flex()
                    .flex_col()
                    .gap_3()
                    .text_xs()
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::accent_cyan())
                            .child("DEPENDENCY INSPECTOR"),
                    )
                    .child(
                        div()
                            .text_color(theme::text_primary())
                            .child(format!(
                                "Kind: {} | {} -> {}",
                                edge.kind,
                                edge.sources.join(", "),
                                edge.targets.join(", ")
                            )),
                    )
                    .child(
                        Button::new("dep-del")
                            .xsmall()
                            .outline()
                            .label("Remove Dependency")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.store.delete_edge(&eid_del);
                                this.selected_edge_id = None;
                                this.on_model_mutated(cx);
                            })),
                    )
                    .into_any_element();
            }
        }

        let Some(tid) = self.selected_task_id.clone() else {
            return div()
                .w(px(340.0))
                .h_full()
                .p_4()
                .bg(theme::bg_panel())
                .border_l_1()
                .border_color(theme::border_subtle())
                .text_xs()
                .text_color(theme::text_muted())
                .child("Select a task to inspect and edit its parameters, locks, and timing segments.")
                .into_any_element();
        };
        let Some(task) = model.tasks.iter().find(|t| t.id == tid) else {
            return div().into_any_element();
        };

        let unit = model.time_unit.clone();
        let cores = model.cores.max(1) as i64;
        let is_any = matches!(&task.placement.allowed, Some(AllowedCores::Any(_)));
        let tid_del = tid.clone();
        let tid_kind = tid.clone();
        let tid_core = tid.clone();
        let tid_any = tid.clone();
        let tid_pd = tid.clone();
        let tid_pu = tid.clone();
        let tid_td = tid.clone();
        let tid_tu = tid.clone();
        let tid_dd = tid.clone();
        let tid_du = tid.clone();
        let tid_st = tid.clone();
        let tid_en = tid.clone();
        let tid_pre = tid.clone();

        // Segments Editor (2*L + 1)
        let mut seg_rows = div().flex().flex_col().gap_1p5();
        for (si, seg) in task.segments.iter().enumerate() {
            let tid_lo_m = tid.clone();
            let tid_lo_p = tid.clone();
            let tid_hi_m = tid.clone();
            let tid_hi_p = tid.clone();
            let lo = seg.min.unwrap_or(0.0);
            let hi = seg.max.unwrap_or(0.0);
            let pending = seg.min.is_none() || seg.max.is_none();

            seg_rows = seg_rows.child(
                div()
                    .p_2()
                    .rounded_sm()
                    .bg(theme::bg_elevated())
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::text_primary())
                                    .child(format!("#{} {}", si + 1, seg.label)),
                            )
                            .child(
                                div()
                                    .text_color(if pending {
                                        theme::accent_amber()
                                    } else {
                                        theme::accent_cyan()
                                    })
                                    .child(if pending {
                                        "pending".to_string()
                                    } else {
                                        format!("[{lo:.1}, {hi:.1}] {unit}")
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                Button::new(SharedString::from(format!("seg-lm-{si}")))
                                    .xsmall()
                                    .ghost()
                                    .label("min-")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.store.mutate(|m| {
                                            if let Some(t) = m.tasks.iter_mut().find(|x| x.id == tid_lo_m) {
                                                if let Some(s) = t.segments.get_mut(si) {
                                                    let next = (s.min.unwrap_or(1.0) - 1.0).max(0.0);
                                                    s.min = Some(next);
                                                    if s.max.unwrap_or(next) < next {
                                                        s.max = Some(next);
                                                    }
                                                }
                                            }
                                        });
                                        this.on_model_mutated(cx);
                                    })),
                            )
                            .child(
                                Button::new(SharedString::from(format!("seg-lp-{si}")))
                                    .xsmall()
                                    .ghost()
                                    .label("min+")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.store.mutate(|m| {
                                            if let Some(t) = m.tasks.iter_mut().find(|x| x.id == tid_lo_p) {
                                                if let Some(s) = t.segments.get_mut(si) {
                                                    let next = s.min.unwrap_or(0.0) + 1.0;
                                                    s.min = Some(next);
                                                    if s.max.unwrap_or(0.0) < next {
                                                        s.max = Some(next);
                                                    }
                                                }
                                            }
                                        });
                                        this.on_model_mutated(cx);
                                    })),
                            )
                            .child(
                                Button::new(SharedString::from(format!("seg-hm-{si}")))
                                    .xsmall()
                                    .ghost()
                                    .label("max-")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.store.mutate(|m| {
                                            if let Some(t) = m.tasks.iter_mut().find(|x| x.id == tid_hi_m) {
                                                if let Some(s) = t.segments.get_mut(si) {
                                                    let lo_v = s.min.unwrap_or(0.0);
                                                    let next = (s.max.unwrap_or(1.0) - 1.0).max(lo_v);
                                                    s.max = Some(next);
                                                    s.min = Some(lo_v);
                                                }
                                            }
                                        });
                                        this.on_model_mutated(cx);
                                    })),
                            )
                            .child(
                                Button::new(SharedString::from(format!("seg-hp-{si}")))
                                    .xsmall()
                                    .ghost()
                                    .label("max+")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.store.mutate(|m| {
                                            if let Some(t) = m.tasks.iter_mut().find(|x| x.id == tid_hi_p) {
                                                if let Some(s) = t.segments.get_mut(si) {
                                                    let lo_v = s.min.unwrap_or(1.0);
                                                    let next = s.max.unwrap_or(lo_v) + 1.0;
                                                    s.min = Some(lo_v);
                                                    s.max = Some(next);
                                                    if matches!(t.timing, TimingSource::Pending { .. }) {
                                                        t.timing = TimingSource::Manual {
                                                            provenance: "measured".into(),
                                                            method: Some("user-filled".into()),
                                                            artifact: None,
                                                        };
                                                    }
                                                }
                                            }
                                        });
                                        this.on_model_mutated(cx);
                                    })),
                            ),
                    ),
            );
        }

        // Locks on this task
        let mut lock_pills = div().flex().flex_wrap().gap_1();
        for (li, l) in task.locks.iter().enumerate() {
            let tid_rl = tid.clone();
            let l_rm = l.clone();
            lock_pills = lock_pills.child(
                Button::new(SharedString::from(format!("ins-lk-{li}")))
                    .xsmall()
                    .outline()
                    .label(format!("{l} [x]"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.store.mutate(|m| {
                            if let Some(t) = m.tasks.iter_mut().find(|x| x.id == tid_rl) {
                                t.locks.retain(|x| x != &l_rm);
                                system_model::normalize_task_segments(t);
                            }
                        });
                        this.on_model_mutated(cx);
                    })),
            );
        }

        let elf_card = match &task.timing {
            TimingSource::Elf2tdg {
                root,
                wcet_cycles,
                status,
                ..
            } => {
                let fn_sel = root.clone();
                Some(
                    div()
                        .p_2p5()
                        .rounded_md()
                        .bg(theme::tint_cyan())
                        .border_1()
                        .border_color(theme::accent_cyan())
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            div()
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme::accent_cyan())
                                .child("ELF STATIC TIMING PROVENANCE"),
                        )
                        .child(
                            div()
                                .text_color(theme::text_primary())
                                .child(format!("Root: {root} · {wcet_cycles:.0} cy ({status})")),
                        )
                        .child(
                            Button::new("ins-elf-cfg")
                                .xsmall()
                                .with_variant(ButtonVariant::Primary)
                                .label("Inspect Function CFG in Binary Workspace")
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(SchedulingWorkspaceEvent::InspectElfFunction(
                                        fn_sel.clone(),
                                    ));
                                })),
                        ),
                )
            }
            _ => None,
        };

        div()
            .id("task-inspector-scroll")
            .w(px(340.0))
            .flex_shrink_0()
            .h_full()
            .overflow_y_scroll()
            .overflow_x_hidden()
            .p_3()
            .bg(theme::bg_panel())
            .border_l_1()
            .border_color(theme::border_subtle())
            .flex()
            .flex_col()
            .gap_3()
            .text_xs()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::accent_cyan())
                            .child("TASK INSPECTOR"),
                    )
                    .child(
                        Button::new("ins-del-task")
                            .xsmall()
                            .ghost()
                            .label("Delete Task")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.store.delete_tasks(&[tid_del.clone()]);
                                this.selected_task_id = this
                                    .store
                                    .model
                                    .as_ref()
                                    .and_then(|m| m.tasks.first().map(|t| t.id.clone()));
                                this.sync_rename_input(window, cx);
                                this.on_model_mutated(cx);
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_color(theme::text_muted()).child("Task ID (Enter to rename)"))
                    .child(Input::new(&self.rename_input).xsmall()),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1p5()
                    .child(
                        Button::new("ins-kind")
                            .xsmall()
                            .outline()
                            .label(format!("Kind: {}", task.kind))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.store.mutate(|m| {
                                    if let Some(t) = m.tasks.iter_mut().find(|x| x.id == tid_kind) {
                                        t.kind = match t.kind.as_str() {
                                            "periodic" => "aperiodic".into(),
                                            "aperiodic" => "normal".into(),
                                            "normal" => "interrupt".into(),
                                            "interrupt" => "sporadic".into(),
                                            _ => "periodic".into(),
                                        };
                                        t.is_isr = t.kind == "interrupt";
                                        if t.kind == "periodic" && t.activation.period.is_none() {
                                            t.activation.period = Some(100.0);
                                        }
                                    }
                                });
                                this.on_model_mutated(cx);
                            })),
                    )
                    .child(
                        Button::new("ins-start")
                            .xsmall()
                            .with_variant(if task.activation.start {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Ghost
                            })
                            .label("Start (t=0)")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.store.mutate(|m| {
                                    if let Some(t) = m.tasks.iter_mut().find(|x| x.id == tid_st) {
                                        t.activation.start = !t.activation.start;
                                    }
                                });
                                this.on_model_mutated(cx);
                            })),
                    )
                    .child(
                        Button::new("ins-end")
                            .xsmall()
                            .with_variant(if task.activation.end {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Ghost
                            })
                            .label("Sink (end)")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.store.mutate(|m| {
                                    if let Some(t) = m.tasks.iter_mut().find(|x| x.id == tid_en) {
                                        t.activation.end = !t.activation.end;
                                    }
                                });
                                this.on_model_mutated(cx);
                            })),
                    )
                    .child(
                        Button::new("ins-preempt")
                            .xsmall()
                            .ghost()
                            .label(match task.preemptible {
                                Some(true) => "Preempt: T_S",
                                Some(false) => "Preempt: T_NS",
                                None => "Preempt: Auto",
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.store.mutate(|m| {
                                    if let Some(t) = m.tasks.iter_mut().find(|x| x.id == tid_pre) {
                                        t.preemptible = match t.preemptible {
                                            None => Some(true),
                                            Some(true) => Some(false),
                                            Some(false) => None,
                                        };
                                    }
                                });
                                this.on_model_mutated(cx);
                            })),
                    ),
            )
            .child(
                div()
                    .p_2()
                    .rounded_md()
                    .bg(theme::bg_elevated())
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_color(theme::text_secondary()).child("Core Placement"))
                            .child(
                                div()
                                    .flex()
                                    .gap_1()
                                    .child(
                                        Button::new("ins-core-cyc")
                                            .xsmall()
                                            .outline()
                                            .label(if is_any {
                                                "core any".to_string()
                                            } else {
                                                format!("Core {}", task.placement.core.unwrap_or(0))
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.store.mutate(|m| {
                                                    if let Some(t) = m.tasks.iter_mut().find(|x| x.id == tid_core) {
                                                        let next = (t.placement.core.unwrap_or(0) + 1) % cores;
                                                        t.placement.core = Some(next);
                                                        t.placement.allowed = None;
                                                    }
                                                });
                                                this.on_model_mutated(cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("ins-core-any")
                                            .xsmall()
                                            .with_variant(if is_any {
                                                ButtonVariant::Primary
                                            } else {
                                                ButtonVariant::Ghost
                                            })
                                            .label("Any")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.store.mutate(|m| {
                                                    if let Some(t) = m.tasks.iter_mut().find(|x| x.id == tid_any) {
                                                        if matches!(&t.placement.allowed, Some(AllowedCores::Any(_))) {
                                                            t.placement.allowed = None;
                                                            t.placement.core = Some(0);
                                                        } else {
                                                            t.placement.allowed = Some(AllowedCores::Any("any".into()));
                                                            t.placement.core = None;
                                                        }
                                                    }
                                                });
                                                this.on_model_mutated(cx);
                                            })),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_color(theme::text_secondary()).child(format!(
                                "Priority: {}",
                                task.priority.unwrap_or(0)
                            )))
                            .child(
                                div()
                                    .flex()
                                    .gap_1()
                                    .child(Button::new("ins-pm").xsmall().ghost().label("-10").on_click(cx.listener(move |this, _, _, cx| {
                                        this.store.mutate(|m| {
                                            if let Some(t) = m.tasks.iter_mut().find(|x| x.id == tid_pd) {
                                                t.priority = Some((t.priority.unwrap_or(50) - 10).max(1));
                                            }
                                        });
                                        this.on_model_mutated(cx);
                                    })))
                                    .child(Button::new("ins-pp").xsmall().ghost().label("+10").on_click(cx.listener(move |this, _, _, cx| {
                                        this.store.mutate(|m| {
                                            if let Some(t) = m.tasks.iter_mut().find(|x| x.id == tid_pu) {
                                                t.priority = Some(t.priority.unwrap_or(50) + 10);
                                            }
                                        });
                                        this.on_model_mutated(cx);
                                    }))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_color(theme::text_secondary()).child(format!(
                                "Period: {} {unit}",
                                task.activation.period.map(|v| format!("{v:.0}")).unwrap_or_else(|| "-".into())
                            )))
                            .child(
                                div()
                                    .flex()
                                    .gap_1()
                                    .child(Button::new("ins-tm").xsmall().ghost().label("-10").on_click(cx.listener(move |this, _, _, cx| {
                                        this.store.mutate(|m| {
                                            if let Some(t) = m.tasks.iter_mut().find(|x| x.id == tid_td) {
                                                let cur = t.activation.period.unwrap_or(100.0);
                                                t.activation.period = Some((cur - 10.0).max(1.0));
                                            }
                                        });
                                        this.on_model_mutated(cx);
                                    })))
                                    .child(Button::new("ins-tp").xsmall().ghost().label("+10").on_click(cx.listener(move |this, _, _, cx| {
                                        this.store.mutate(|m| {
                                            if let Some(t) = m.tasks.iter_mut().find(|x| x.id == tid_tu) {
                                                let cur = t.activation.period.unwrap_or(100.0);
                                                t.activation.period = Some(cur + 10.0);
                                            }
                                        });
                                        this.on_model_mutated(cx);
                                    }))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_color(theme::text_secondary()).child(format!(
                                "Deadline: {} {unit}",
                                task.deadline.map(|v| format!("{v:.0}")).unwrap_or_else(|| "-".into())
                            )))
                            .child(
                                div()
                                    .flex()
                                    .gap_1()
                                    .child(Button::new("ins-dm").xsmall().ghost().label("-10").on_click(cx.listener(move |this, _, _, cx| {
                                        this.store.mutate(|m| {
                                            if let Some(t) = m.tasks.iter_mut().find(|x| x.id == tid_dd) {
                                                let cur = t.deadline.unwrap_or(100.0);
                                                t.deadline = Some((cur - 10.0).max(1.0));
                                            }
                                        });
                                        this.on_model_mutated(cx);
                                    })))
                                    .child(Button::new("ins-dp").xsmall().ghost().label("+10").on_click(cx.listener(move |this, _, _, cx| {
                                        this.store.mutate(|m| {
                                            if let Some(t) = m.tasks.iter_mut().find(|x| x.id == tid_du) {
                                                let cur = t.deadline.unwrap_or(100.0);
                                                t.deadline = Some(cur + 10.0);
                                            }
                                        });
                                        this.on_model_mutated(cx);
                                    }))),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::text_secondary())
                            .child(format!(
                                "EXECUTION SEGMENTS ({} = 2*{} + 1)",
                                task.segments.len(),
                                task.locks.len()
                            )),
                    )
                    .child(seg_rows),
            )
            .when(!task.locks.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme::text_secondary())
                                .child("HELD LOCKS"),
                        )
                        .child(lock_pills),
                )
            })
            .when_some(elf_card, |d, c| d.child(c))
            .into_any_element()
    }

    fn render_modeling_dependencies(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(model) = &self.store.model else {
            return div().into_any_element();
        };
        let eff = self.effective_policy();
        let deps_disabled = matches!(eff.as_str(), "fifo" | "llf");
        let view_t = cx.entity().downgrade();
        let view_e = cx.entity().downgrade();

        let dag = ptpn_canvas::paint_dependency_dag(
            model,
            self.selected_task_id.as_deref(),
            self.selected_edge_id.as_deref(),
            move |tid, window, app| {
                let _ = view_t.update(app, |this, cx| {
                    this.selected_task_id = Some(tid);
                    this.selected_edge_id = None;
                    this.sync_rename_input(window, cx);
                    cx.notify();
                });
            },
            move |eid, _window, app| {
                let _ = view_e.update(app, |this, cx| {
                    this.selected_edge_id = Some(eid);
                    cx.notify();
                });
            },
        );

        let toolbar = div()
            .px_3()
            .py_2()
            .bg(theme::bg_elevated())
            .border_b_1()
            .border_color(theme::border_subtle())
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                Button::new("dep-kind-btn")
                    .xsmall()
                    .outline()
                    .label(match self.edge_kind.as_str() {
                        "fork" => "AND Fork (A -> B, C)",
                        "join" => "AND Join (A, B -> C)",
                        "alt" => "XOR Branch (A -> B | C)",
                        _ => "Sequential (A -> B)",
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.edge_kind = match this.edge_kind.as_str() {
                            "seq" => "fork".into(),
                            "fork" => "join".into(),
                            "join" => "alt".into(),
                            _ => "seq".into(),
                        };
                        cx.notify();
                    })),
            )
            .child(div().w(px(190.0)).child(Input::new(&self.edge_src_input).xsmall()))
            .child(div().text_xs().text_color(theme::text_muted()).child("->"))
            .child(div().w(px(190.0)).child(Input::new(&self.edge_dst_input).xsmall()))
            .child(
                Button::new("dep-add-btn")
                    .xsmall()
                    .with_variant(ButtonVariant::Primary)
                    .label("Add Edge")
                    .on_click(cx.listener(|this, _, window, cx| {
                        let srcs: Vec<String> = this
                            .edge_src_input
                            .read(cx)
                            .value()
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        let dsts: Vec<String> = this
                            .edge_dst_input
                            .read(cx)
                            .value()
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        if !srcs.is_empty() && !dsts.is_empty() {
                            let kind = this.edge_kind.clone();
                            this.store.add_edge(kind, srcs, dsts);
                            this.edge_src_input.update(cx, |i, cx| i.set_value("", window, cx));
                            this.edge_dst_input.update(cx, |i, cx| i.set_value("", window, cx));
                            this.on_model_mutated(cx);
                        }
                    })),
            );

        div()
            .size_full()
            .flex()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .when(deps_disabled, |d| {
                        d.child(
                            div()
                                .px_3()
                                .py_1p5()
                                .bg(theme::tint_amber())
                                .text_xs()
                                .text_color(theme::accent_amber())
                                .child(format!(
                                    "Dependencies are disabled under policy `{eff}`."
                                )),
                        )
                    })
                    .child(toolbar)
                    .child(div().flex_1().min_h_0().child(dag)),
            )
            .child(self.render_right_inspector(cx))
            .into_any_element()
    }

    fn render_modeling_cores_locks(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(model) = &self.store.model else {
            return div().into_any_element();
        };

        // Per-core utilization lanes
        let mut lanes = div().flex().flex_wrap().gap_3();
        for c in 0..(model.cores.max(1) as i64) {
            let util = ptpn_modeling::core_utilization_pct(model, c);
            let col = theme::core_color(c);
            let core_pol = model
                .core_policies
                .get(&c.to_string())
                .cloned()
                .unwrap_or_default();
            let mut task_chips = div().flex().flex_wrap().gap_1();
            let core_tasks: Vec<String> = model
                .tasks
                .iter()
                .filter(|t| t.placement.core == Some(c))
                .map(|t| t.id.clone())
                .collect();
            for (ti, tid) in core_tasks.iter().enumerate() {
                let tid_mv = tid.clone();
                let next_c = (c + 1) % (model.cores.max(1) as i64);
                task_chips = task_chips.child(
                    Button::new(SharedString::from(format!("cl-c{c}-t{ti}")))
                        .xsmall()
                        .outline()
                        .label(format!("{tid} -> c{next_c}"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.store.mutate(|m| {
                                if let Some(t) = m.tasks.iter_mut().find(|x| x.id == tid_mv) {
                                    t.placement.core = Some(next_c);
                                    t.placement.allowed = None;
                                }
                            });
                            this.on_model_mutated(cx);
                        })),
                );
            }

            lanes = lanes.child(
                div()
                    .w(px(260.0))
                    .p_3()
                    .rounded_md()
                    .bg(theme::bg_elevated())
                    .border_1()
                    .border_color(if util > 100.0 {
                        theme::accent_red()
                    } else {
                        theme::border_subtle()
                    })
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
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(col)
                                    .child(format!("Core {c}")),
                            )
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if util > 100.0 {
                                        theme::accent_red()
                                    } else {
                                        theme::text_secondary()
                                    })
                                    .child(format!("Periodic util: {util:.1}%")),
                            ),
                    )
                    .child(
                        Button::new(SharedString::from(format!("cl-pol-{c}")))
                            .xsmall()
                            .ghost()
                            .label(if core_pol.is_empty() {
                                format!("Policy: default ({})", model.policy)
                            } else {
                                format!("Policy: {core_pol}")
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.store.mutate(|m| {
                                    let key = c.to_string();
                                    let cur = m.core_policies.get(&key).cloned().unwrap_or_default();
                                    if cur.is_empty() {
                                        m.core_policies.insert(key, "fixed_prior_with_resume".into());
                                    } else {
                                        let next = ptpn_modeling::next_policy_id(&cur);
                                        if next == SCHEDULING_POLICIES[0] {
                                            m.core_policies.remove(&key);
                                        } else {
                                            m.core_policies.insert(key, next);
                                        }
                                    }
                                });
                                this.on_model_mutated(cx);
                            })),
                    )
                    .child(if core_tasks.is_empty() {
                        div().text_color(theme::text_muted()).child("Idle core").into_any_element()
                    } else {
                        task_chips.into_any_element()
                    }),
            );
        }

        // Lock Matrix
        let lock_ids = ptpn_modeling::all_lock_ids(model);
        let mut lock_rows = div().flex().flex_col().gap_1p5();
        for (li, lid) in lock_ids.iter().enumerate() {
            let ceil = ptpn_modeling::priority_ceiling(model, lid)
                .map(|p| format!("Ceiling P={p}"))
                .unwrap_or_else(|| "Unused".into());
            let mut task_toggles = div().flex().flex_wrap().gap_1();
            for (ti, t) in model.tasks.iter().enumerate() {
                let held = t.locks.iter().any(|l| l == lid);
                let tid = t.id.clone();
                let lid_t = lid.clone();
                task_toggles = task_toggles.child(
                    Button::new(SharedString::from(format!("lm-{li}-{ti}")))
                        .xsmall()
                        .with_variant(if held {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Ghost
                        })
                        .label(t.id.clone())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.store.mutate(|m| {
                                if let Some(task) = m.tasks.iter_mut().find(|x| x.id == tid) {
                                    if task.locks.iter().any(|x| x == &lid_t) {
                                        task.locks.retain(|x| x != &lid_t);
                                    } else {
                                        task.locks.push(lid_t.clone());
                                    }
                                    system_model::normalize_task_segments(task);
                                }
                            });
                            this.on_model_mutated(cx);
                        })),
                );
            }
            let lid_del = lid.clone();
            lock_rows = lock_rows.child(
                div()
                    .p_2()
                    .rounded_sm()
                    .bg(theme::bg_elevated())
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().font_weight(FontWeight::BOLD).text_color(theme::text_primary()).child(lid.clone()))
                            .child(div().text_color(theme::accent_amber()).child(ceil)),
                    )
                    .child(task_toggles)
                    .child(
                        Button::new(SharedString::from(format!("lm-del-{li}")))
                            .xsmall()
                            .ghost()
                            .label("Remove")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.store.delete_lock(&lid_del);
                                this.on_model_mutated(cx);
                            })),
                    ),
            );
        }

        // Chains Table
        let mut chain_rows = div().flex().flex_col().gap_1();
        for (ci, ch) in model.chains.iter().enumerate() {
            let cid_del = ch.id.clone();
            chain_rows = chain_rows.child(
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
                                "{}: {}  (D={})",
                                ch.id,
                                ch.tasks.join(" -> "),
                                ch.deadline
                                    .map(|d| format!("{d:.0}"))
                                    .unwrap_or_else(|| "-".into())
                            )),
                    )
                    .child(
                        Button::new(SharedString::from(format!("ch-del-{ci}")))
                            .xsmall()
                            .ghost()
                            .label("Delete")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.store.delete_chain(&cid_del);
                                this.on_model_mutated(cx);
                            })),
                    ),
            );
        }

        let alloc_view = self.allocation_report.as_ref().map(|rep| {
            let weak = cx.entity().downgrade();
            ptpn_modeling::render_allocation_report(rep, move |assign, _win, app| {
                let _ = weak.update(app, |this, cx| {
                    let n = this.store.apply_allocation(&assign);
                    this.on_model_mutated(cx);
                    cx.emit(SchedulingWorkspaceEvent::StatusMessage(format!(
                        "Adopted core allocation for {n} task(s)."
                    )));
                });
            })
        });

        div()
            .id("cl-scroll")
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
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .text_xs()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::text_primary())
                                    .child("System & Architecture"),
                            )
                            .child(
                                div()
                                    .text_color(theme::text_secondary())
                                    .child(format!("CPU Cores: {}", model.cores)),
                            )
                            .child(Button::new("sys-cm").xsmall().ghost().label("-").on_click(cx.listener(|this, _, _, cx| {
                                this.store.mutate(|m| m.cores = m.cores.saturating_sub(1).max(1));
                                this.on_model_mutated(cx);
                            })))
                            .child(Button::new("sys-cp").xsmall().ghost().label("+").on_click(cx.listener(|this, _, _, cx| {
                                this.store.mutate(|m| m.cores = (m.cores + 1).min(64));
                                this.on_model_mutated(cx);
                            })))
                            .child(
                                Button::new("sys-unit")
                                    .xsmall()
                                    .outline()
                                    .label(format!("Unit: {}", model.time_unit))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.store.mutate(|m| {
                                            m.time_unit = match m.time_unit.as_str() {
                                                "ms" => "us".into(),
                                                "us" => "cycles".into(),
                                                "cycles" => "s".into(),
                                                _ => "ms".into(),
                                            };
                                        });
                                        this.on_model_mutated(cx);
                                    })),
                            ),
                    )
                    .child(
                        Button::new("cl-explore-alloc")
                            .small()
                            .with_variant(ButtonVariant::Primary)
                            .label(if self.allocation_busy {
                                "Searching Allocations..."
                            } else {
                                "Explore Allocations"
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.run_core_allocation(cx);
                            })),
                    ),
            )
            .child(lanes)
            .when_some(alloc_view, |d, av| d.child(av))
            .child(
                div()
                    .p_4()
                    .rounded_lg()
                    .bg(theme::bg_panel())
                    .border_1()
                    .border_color(theme::border_subtle())
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::text_primary())
                            .child("Shared Synchronization Locks & Priority Ceilings"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("lk-kind")
                                    .xsmall()
                                    .outline()
                                    .label(if self.lock_kind_spin { "spin" } else { "mutex" })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.lock_kind_spin = !this.lock_kind_spin;
                                        cx.notify();
                                    })),
                            )
                            .child(div().w(px(220.0)).child(Input::new(&self.lock_name_input).xsmall()))
                            .child(
                                Button::new("lk-declare")
                                    .xsmall()
                                    .outline()
                                    .label("Declare Lock")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let raw = this.lock_name_input.read(cx).value().trim().to_string();
                                        if !raw.is_empty() {
                                            let kind = if this.lock_kind_spin { "spin" } else { "mutex" };
                                            let id = if raw.starts_with("mutex") || raw.starts_with("spin") {
                                                raw
                                            } else {
                                                format!("{kind}_{raw}")
                                            };
                                            this.store.upsert_lock(id, kind.into());
                                            this.lock_name_input.update(cx, |i, cx| i.set_value("", window, cx));
                                            this.on_model_mutated(cx);
                                        }
                                    })),
                            ),
                    )
                    .child(lock_rows),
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
                    .gap_2p5()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::text_primary())
                            .child("End-to-End Task Chains"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(div().w(px(150.0)).child(Input::new(&self.chain_id_input).xsmall()))
                            .child(div().w(px(230.0)).child(Input::new(&self.chain_tasks_input).xsmall()))
                            .child(div().w(px(120.0)).child(Input::new(&self.chain_dl_input).xsmall()))
                            .child(
                                Button::new("ch-add")
                                    .xsmall()
                                    .outline()
                                    .label("Add Chain")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let id = this.chain_id_input.read(cx).value().trim().to_string();
                                        let tasks: Vec<String> = this
                                            .chain_tasks_input
                                            .read(cx)
                                            .value()
                                            .split(',')
                                            .map(|s| s.trim().to_string())
                                            .filter(|s| !s.is_empty())
                                            .collect();
                                        let dl = this
                                            .chain_dl_input
                                            .read(cx)
                                            .value()
                                            .trim()
                                            .parse::<f64>()
                                            .ok();
                                        if !id.is_empty() && tasks.len() >= 2 {
                                            this.store.upsert_chain(id, tasks, dl);
                                            this.chain_id_input.update(cx, |i, cx| i.set_value("", window, cx));
                                            this.chain_tasks_input.update(cx, |i, cx| i.set_value("", window, cx));
                                            this.chain_dl_input.update(cx, |i, cx| i.set_value("", window, cx));
                                            this.on_model_mutated(cx);
                                        }
                                    })),
                            ),
                    )
                    .child(chain_rows),
            )
            .into_any_element()
    }

    fn render_modeling_dsl_source(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .size_full()
            .p_4()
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
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .children([
                                (DslFormat::Rtsl, "RTSL v1"),
                                (DslFormat::Json, "TDG JSON"),
                                (DslFormat::Dot, "Graphviz DOT"),
                            ]
                            .into_iter()
                            .map(|(fmt, lbl)| {
                                Button::new(SharedString::from(format!("dsl-{}", fmt.as_str())))
                                    .xsmall()
                                    .with_variant(if self.dsl_format == fmt {
                                        ButtonVariant::Primary
                                    } else {
                                        ButtonVariant::Ghost
                                    })
                                    .label(lbl)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.dsl_format = fmt;
                                        this.sync_dsl_text(window, cx);
                                        cx.notify();
                                    }))
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(
                                Button::new("dsl-copy")
                                    .xsmall()
                                    .ghost()
                                    .label("Copy")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            this.dsl_text.clone(),
                                        ));
                                        cx.emit(SchedulingWorkspaceEvent::StatusMessage(
                                            "Copied DSL source to clipboard.".into(),
                                        ));
                                    })),
                            )
                            .child(
                                Button::new("dsl-export")
                                    .xsmall()
                                    .outline()
                                    .label(format!("Export .{}", self.dsl_format.as_str()))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let ext = this.dsl_format.as_str();
                                        let stem = this.store.display_name();
                                        if let Some(target) = rfd::FileDialog::new()
                                            .set_file_name(format!("{stem}.{ext}"))
                                            .add_filter(ext.to_uppercase(), &[ext])
                                            .save_file()
                                        {
                                            let _ = std::fs::write(&target, &this.dsl_text);
                                            cx.emit(SchedulingWorkspaceEvent::StatusMessage(
                                                format!("Exported to {}", target.display()),
                                            ));
                                        }
                                    })),
                            )
                            .child(
                                Button::new("dsl-apply")
                                    .xsmall()
                                    .with_variant(if self.dsl_edited {
                                        ButtonVariant::Primary
                                    } else {
                                        ButtonVariant::Secondary
                                    })
                                    .label("Apply Edits to Model")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let src = this.dsl_input.read(cx).value().to_string();
                                        let fmt = this.dsl_format.as_str();
                                        let name = this.store.display_name();
                                        match system_model::import_text(&src, fmt, None, &name) {
                                            Ok(m) => {
                                                this.load_system_model(
                                                    m,
                                                    this.store.source_path.clone(),
                                                    false,
                                                    window,
                                                    cx,
                                                );
                                            }
                                            Err(err) => {
                                                this.last_error = Some(err);
                                                cx.notify();
                                            }
                                        }
                                    })),
                            ),
                    ),
            )
            .child(div().flex_1().min_h_0().child(Textarea::new(&self.dsl_input).h_full()))
            .into_any_element()
    }

    // -----------------------------------------------------------------------
    // Step 2: Policy & Solver Setup
    // -----------------------------------------------------------------------

    fn render_step2_solver(&self, cx: &mut Context<Self>) -> AnyElement {
        let active_pol = self.effective_policy();
        let meta = cli::policy_meta(&active_pol);

        let groups: [(&str, &[&str]); 3] = [
            ("Real-Time Lock Protocols", &["pip", "pcp", "srp"]),
            (
                "Fixed-Priority",
                &["fixed", "fixed_prior_with_resume", "fixed_prior_with_restart"],
            ),
            ("Rate / Deadline / Dynamic", &["rm", "dm", "edf", "llf", "fifo"]),
        ];

        let mut pol_groups = div().flex().flex_col().gap_2p5();
        for (gname, ids) in groups {
            let mut row = div().flex().flex_wrap().gap_1p5();
            for &pid in ids {
                let pmeta = cli::policy_meta(pid);
                row = row.child(
                    Button::new(SharedString::from(format!("pol-{pid}")))
                        .xsmall()
                        .with_variant(if active_pol == pid {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Secondary
                        })
                        .label(pmeta.label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.options.policy = pid.to_string();
                            if let Some(m) = &mut this.store.model {
                                m.policy = pid.to_string();
                            }
                            this.on_model_mutated(cx);
                        })),
                );
            }
            pol_groups = pol_groups.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_xs().text_color(theme::text_muted()).child(gname))
                    .child(row),
            );
        }

        let is_exact_preset = self.options.reduction == "none"
            && self.options.canonicalization == "equality"
            && !self.options.extrapolation
            && !self.options.stop_on_miss;
        let is_fast_preset = self.options.reduction == "upper-bound"
            && self.options.canonicalization == "max-lower"
            && self.options.extrapolation;
        let is_bug_preset = self.options.stop_on_miss && self.options.reduction == "none";

        div()
            .id("solver-scroll")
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
                    .border_color(theme::border_strong())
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
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme::text_primary())
                                    .child("Step 2: Real-Time Scheduling Policy & Lock Protocol"),
                            )
                            .child(
                                Button::new("solver-run-top")
                                    .small()
                                    .with_variant(ButtonVariant::Primary)
                                    .label("Run Scheduling & Deadlock Verification Now")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.run_verification(cx);
                                    })),
                            ),
                    )
                    .child(pol_groups)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_xs()
                            .child(
                                div()
                                    .text_color(theme::text_secondary())
                                    .child("Equal-Priority Tie-Breaking:"),
                            )
                            .child(
                                Button::new("tie-fifo")
                                    .xsmall()
                                    .with_variant(if self.options.tie != "arbitrary" {
                                        ButtonVariant::Primary
                                    } else {
                                        ButtonVariant::Ghost
                                    })
                                    .label("Tie: FIFO")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.options.tie = "fifo".into();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("tie-arb")
                                    .xsmall()
                                    .with_variant(if self.options.tie == "arbitrary" {
                                        ButtonVariant::Primary
                                    } else {
                                        ButtonVariant::Ghost
                                    })
                                    .label("Tie: Arbitrary")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.options.tie = "arbitrary".into();
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .p_2p5()
                            .rounded_md()
                            .bg(theme::bg_canvas())
                            .text_xs()
                            .text_color(theme::text_secondary())
                            .child(format!(
                                "{} — {}  ({})",
                                meta.label, meta.firing_rule, meta.preemption_locks
                            )),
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
                    .gap_3()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::text_primary())
                            .child("Verification Presets & Exploration Resource Budgets"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                Button::new("preset-exact")
                                    .small()
                                    .with_variant(if is_exact_preset {
                                        ButtonVariant::Primary
                                    } else {
                                        ButtonVariant::Secondary
                                    })
                                    .label("Exact Certified (Recommended)")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.options.reduction = "none".into();
                                        this.options.canonicalization = "equality".into();
                                        this.options.extrapolation = false;
                                        this.options.stop_on_miss = false;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("preset-fast")
                                    .small()
                                    .with_variant(if is_fast_preset {
                                        ButtonVariant::Primary
                                    } else {
                                        ButtonVariant::Secondary
                                    })
                                    .label("Fast Over-Approximation")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.options.reduction = "upper-bound".into();
                                        this.options.canonicalization = "max-lower".into();
                                        this.options.extrapolation = true;
                                        this.options.stop_on_miss = false;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("preset-bug")
                                    .small()
                                    .with_variant(if is_bug_preset {
                                        ButtonVariant::Primary
                                    } else {
                                        ButtonVariant::Secondary
                                    })
                                    .label("Quick Bug Hunt (Stop on Miss)")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.options.reduction = "none".into();
                                        this.options.canonicalization = "equality".into();
                                        this.options.extrapolation = false;
                                        this.options.stop_on_miss = true;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_4()
                            .text_xs()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().text_color(theme::text_secondary()).child("Max State Classes:"))
                                    .child(div().w(px(100.0)).child(Input::new(&self.max_states_input).xsmall())),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().text_color(theme::text_secondary()).child("Timeout (s, 0=off):"))
                                    .child(div().w(px(80.0)).child(Input::new(&self.timeout_input).xsmall())),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().text_color(theme::text_secondary()).child("Memory Limit (MB):"))
                                    .child(div().w(px(90.0)).child(Input::new(&self.memory_input).xsmall())),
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
                    .gap_2p5()
                    .child(
                        Button::new("solver-adv-toggle")
                            .xsmall()
                            .ghost()
                            .label(if self.show_advanced_solver {
                                "v Advanced Formal Solver Options (Reductions, Canonicalization, Suspension)"
                            } else {
                                "> Advanced Formal Solver Options (Reductions, Canonicalization, Suspension)"
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_advanced_solver = !this.show_advanced_solver;
                                cx.notify();
                            })),
                    )
                    .when(self.show_advanced_solver, |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .text_xs()
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap_1p5()
                                        .child(div().text_color(theme::text_muted()).child("Reduction:"))
                                        .children(
                                            ["none", "upper-bound", "cone", "symmetry", "screen"]
                                                .into_iter()
                                                .map(|r| {
                                                    Button::new(SharedString::from(format!("red-{r}")))
                                                        .xsmall()
                                                        .with_variant(if self.options.reduction == r {
                                                            ButtonVariant::Primary
                                                        } else {
                                                            ButtonVariant::Ghost
                                                        })
                                                        .label(r)
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            this.options.reduction = r.into();
                                                            cx.notify();
                                                        }))
                                                }),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap_1p5()
                                        .child(div().text_color(theme::text_muted()).child("Canonicalization:"))
                                        .children(
                                            ["equality", "max-lower", "intersection"]
                                                .into_iter()
                                                .map(|c| {
                                                    Button::new(SharedString::from(format!("can-{c}")))
                                                        .xsmall()
                                                        .with_variant(
                                                            if self.options.canonicalization == c {
                                                                ButtonVariant::Primary
                                                            } else {
                                                                ButtonVariant::Ghost
                                                            },
                                                        )
                                                        .label(c)
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            this.options.canonicalization = c.into();
                                                            cx.notify();
                                                        }))
                                                }),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            Button::new("opt-extrap")
                                                .xsmall()
                                                .with_variant(if self.options.extrapolation {
                                                    ButtonVariant::Primary
                                                } else {
                                                    ButtonVariant::Secondary
                                                })
                                                .label("k-Extrapolation")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.options.extrapolation = !this.options.extrapolation;
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            Button::new("opt-stop")
                                                .xsmall()
                                                .with_variant(if self.options.stop_on_miss {
                                                    ButtonVariant::Primary
                                                } else {
                                                    ButtonVariant::Secondary
                                                })
                                                .label("Stop on First Miss")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.options.stop_on_miss = !this.options.stop_on_miss;
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            Button::new("opt-cert")
                                                .xsmall()
                                                .with_variant(if self.options.certify_periodic {
                                                    ButtonVariant::Primary
                                                } else {
                                                    ButtonVariant::Secondary
                                                })
                                                .label("Certify Periodic Non-Completion")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.options.certify_periodic =
                                                        !this.options.certify_periodic;
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            Button::new("opt-susp")
                                                .xsmall()
                                                .with_variant(if self.options.check_max_suspension {
                                                    ButtonVariant::Primary
                                                } else {
                                                    ButtonVariant::Secondary
                                                })
                                                .label("Evaluate Max Continuous Suspension")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.options.check_max_suspension =
                                                        !this.options.check_max_suspension;
                                                    cx.notify();
                                                })),
                                        ),
                                ),
                        )
                    }),
            )
            .into_any_element()
    }

    // -----------------------------------------------------------------------
    // Step 3: Verdict & Benchmark
    // -----------------------------------------------------------------------

    fn render_step3_results(&self, cx: &mut Context<Self>) -> AnyElement {
        let tabs = [
            (ResultsTab::Verdict, "Verdict & WCRT"),
            (ResultsTab::TimingWindows, "Timing Windows"),
            (ResultsTab::Benchmark, "Policy Benchmark & Rules"),
        ];
        let tab_bar = div()
            .px_4()
            .py_2()
            .bg(theme::bg_panel())
            .border_b_1()
            .border_color(theme::border_subtle())
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .children(tabs.into_iter().map(|(tab, lbl)| {
                        Button::new(SharedString::from(format!("res-tab-{}", tab as usize)))
                            .xsmall()
                            .with_variant(if self.results_tab == tab {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Ghost
                            })
                            .label(lbl)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.results_tab = tab;
                                cx.notify();
                            }))
                    })),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .child(
                        Button::new("res-exp-md")
                            .xsmall()
                            .outline()
                            .label("Export Markdown")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.export_report(true, cx);
                            })),
                    )
                    .child(
                        Button::new("res-exp-json")
                            .xsmall()
                            .ghost()
                            .label("Export JSON")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.export_report(false, cx);
                            })),
                    ),
            );

        let body: AnyElement = match self.results_tab {
            ResultsTab::Verdict => {
                let w1 = cx.entity().downgrade();
                let w2 = cx.entity().downgrade();
                let w3 = cx.entity().downgrade();
                ptpn_metrics_panel::render_verdict_and_wcrt(
                    self.payload.as_ref(),
                    &self.expanded_wcrt_tasks,
                    &self.store.run_history,
                    self.show_run_diff,
                    move |task, _, app| {
                        let _ = w1.update(app, |this, cx| {
                            if !this.expanded_wcrt_tasks.remove(&task) {
                                this.expanded_wcrt_tasks.insert(task);
                            }
                            cx.notify();
                        });
                    },
                    move |task, window, app| {
                        let _ = w2.update(app, |this, cx| {
                            this.step = PtpnStep::Modeling;
                            this.modeling_tab = ModelingTab::TaskTable;
                            this.selected_task_id = Some(task);
                            this.sync_rename_input(window, cx);
                            cx.notify();
                        });
                    },
                    move |wid, _, app| {
                        let _ = w3.update(app, |this, cx| {
                            this.load_witness_and_open_replay(wid, cx);
                        });
                    },
                    cx.listener(|this, _, _, cx| {
                        this.results_tab = ResultsTab::Benchmark;
                        cx.notify();
                    }),
                    cx.listener(|this, _, _, cx| {
                        this.step = PtpnStep::Solver;
                        cx.notify();
                    }),
                    cx.listener(|this, _, _, cx| {
                        this.show_run_diff = !this.show_run_diff;
                        cx.notify();
                    }),
                )
            }
            ResultsTab::TimingWindows => ptpn_metrics_panel::render_timing_windows(
                self.payload.as_ref(),
                self.show_ascii_timeline,
                cx.listener(|this, _, _, cx| {
                    this.show_ascii_timeline = !this.show_ascii_timeline;
                    cx.notify();
                }),
            ),
            ResultsTab::Benchmark => {
                let eff = self.effective_policy();
                let w_ad = cx.entity().downgrade();
                let w_ph = cx.entity().downgrade();
                ptpn_metrics_panel::render_policy_benchmark_and_semantics(
                    &eff,
                    &self.sweep_rows,
                    self.sweep_busy,
                    self.describe_text.as_deref(),
                    self.firing_phase,
                    cx.listener(|this, _, _, cx| {
                        this.run_policy_sweep(cx);
                    }),
                    move |pol, _, app| {
                        let _ = w_ad.update(app, |this, cx| {
                            this.options.policy = pol.clone();
                            if let Some(m) = &mut this.store.model {
                                m.policy = pol;
                            }
                            this.on_model_mutated(cx);
                        });
                    },
                    cx.listener(|this, _, _, cx| {
                        this.refresh_describe(cx);
                    }),
                    move |ph, _, app| {
                        let _ = w_ph.update(app, |this, cx| {
                            this.firing_phase = ph;
                            cx.notify();
                        });
                    },
                )
            }
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .child(tab_bar)
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }

    // -----------------------------------------------------------------------
    // Step 4: Replay & Evidence
    // -----------------------------------------------------------------------

    fn render_step4_evidence(&self, cx: &mut Context<Self>) -> AnyElement {
        let tabs = [
            (EvidenceTab::Simulator, "Simulator & Replay"),
            (EvidenceTab::PolicyCompare, "Policy Compare"),
            (EvidenceTab::PetriNet, "Petri Net"),
            (EvidenceTab::StateSpace, "State Space"),
            (EvidenceTab::LoweredDag, "Lowered DAG"),
            (EvidenceTab::ReportInspector, "Report Inspector"),
        ];
        let tab_bar = div()
            .px_4()
            .py_2()
            .bg(theme::bg_panel())
            .border_b_1()
            .border_color(theme::border_subtle())
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .children(tabs.into_iter().map(|(tab, lbl)| {
                        Button::new(SharedString::from(format!("ev-tab-{}", tab as usize)))
                            .xsmall()
                            .with_variant(if self.evidence_tab == tab {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Ghost
                            })
                            .label(lbl)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.evidence_tab = tab;
                                cx.notify();
                            }))
                    })),
            )
            .when(self.evidence_tab == EvidenceTab::ReportInspector, |d| {
                let stages = [
                    ("report", "Full Report"),
                    ("dag", "DAG"),
                    ("ptpn", "PTPN"),
                    ("state", "State Space"),
                    ("timeline", "Timeline"),
                ];
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .children(stages.into_iter().map(|(key, lbl)| {
                            Button::new(SharedString::from(format!("ev-st-{key}")))
                                .xsmall()
                                .with_variant(if self.report_stage == key {
                                    ButtonVariant::Primary
                                } else {
                                    ButtonVariant::Ghost
                                })
                                .label(lbl)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.report_stage = key;
                                    if let Some(pay) = &this.payload {
                                        let text = match key {
                                            "dag" => pay.docs.dag.clone(),
                                            "ptpn" => pay.docs.ptpn.clone(),
                                            "state" => pay.docs.state.clone(),
                                            "timeline" => pay.docs.timeline.clone(),
                                            _ => pay.docs.report.clone(),
                                        };
                                        let name = format!("{} · {lbl}", this.store.display_name());
                                        this.report_inspector.update(cx, |ri, cx| {
                                            ri.load_document(name, None, text, cx);
                                        });
                                    }
                                    cx.notify();
                                }))
                        })),
                )
            });

        let body: AnyElement = match self.evidence_tab {
            EvidenceTab::Simulator => self.render_evidence_simulator(cx),
            EvidenceTab::PolicyCompare => self.render_evidence_policy_compare(cx),
            EvidenceTab::PetriNet => self.render_evidence_petri_net(cx),
            EvidenceTab::StateSpace => self.render_evidence_state_space(cx),
            EvidenceTab::LoweredDag => self.render_evidence_dag(),
            EvidenceTab::ReportInspector => self.report_inspector.clone().into_any_element(),
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .child(tab_bar)
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }

    fn render_evidence_simulator(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(snap) = self.sim_snapshot() else {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(theme::text_muted())
                .child("Run verification first to launch the interactive P-TPN Simulator & Trace Replay.")
                .into_any_element();
        };

        let last_tr = snap
            .last_fired_transition
            .as_deref()
            .unwrap_or("INIT");
        let sem_banner = simulator::semantic_event_description(
            last_tr,
            snap.step_index == 0,
            snap.is_deadlock,
        );

        let has_witnesses = self
            .scg_sim
            .as_ref()
            .is_some_and(|s| !s.witnesses.is_empty());
        let mut witness_row = div().flex().flex_wrap().items_center().gap_1p5();
        if let Some(scg) = &self.scg_sim {
            for (wi, w) in scg.witnesses.iter().enumerate() {
                witness_row = witness_row.child(
                    Button::new(SharedString::from(format!("wit-{wi}")))
                        .xsmall()
                        .outline()
                        .label(w.label.clone())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.sim_mode = SimMode::ScgExact;
                            if let Some(s) = &mut this.scg_sim {
                                s.load_witness(wi);
                            }
                            cx.notify();
                        })),
                );
            }
        }

        let mut fire_list = div().flex().flex_col().gap_1();
        for (idx, opt) in snap.fireable_options.iter().enumerate() {
            let aid = opt.action_id;
            let key_hint = if idx < 9 { format!("[{}] ", idx + 1) } else { String::new() };
            fire_list = fire_list.child(
                Button::new(SharedString::from(format!("fire-{idx}")))
                    .xsmall()
                    .with_variant(if opt.leads_to_deadlock {
                        ButtonVariant::Danger
                    } else if opt.can_fire_now {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .label(format!(
                        "{key_hint}{}  ·  {}  ({})",
                        opt.transition_name, opt.window_label, opt.target_label
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.sim_fire_action(aid, cx);
                    })),
            );
        }

        let canvas_el = if let Some(layout) = &self.petri_layout {
            ptpn_canvas::paint_petri_canvas(
                layout,
                &snap,
                None,
                self.canvas_zoom,
                self.canvas_pan,
            )
        } else {
            div().into_any_element()
        };

        let controls = div()
            .px_3()
            .py_2()
            .bg(theme::bg_elevated())
            .border_b_1()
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
                    .gap_1p5()
                    .child(
                        Button::new("sim-mode-tok")
                            .xsmall()
                            .with_variant(if self.sim_mode == SimMode::TokenGame {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Ghost
                            })
                            .label("Token-Game (Stopwatch)")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.sim_mode = SimMode::TokenGame;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("sim-mode-scg")
                            .xsmall()
                            .with_variant(if self.sim_mode == SimMode::ScgExact {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Ghost
                            })
                            .label("Exact SCG Replay")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.sim_mode = SimMode::ScgExact;
                                cx.notify();
                            })),
                    )
                    .child(div().w(px(1.0)).h(px(16.0)).bg(theme::border_strong()))
                    .child(Button::new("sim-rst").xsmall().ghost().label("Reset (r)").on_click(cx.listener(|this, _, _, cx| this.sim_reset(cx))))
                    .child(Button::new("sim-prev").xsmall().ghost().label("Prev (<-)").on_click(cx.listener(|this, _, _, cx| this.sim_step_back(cx))))
                    .child(
                        Button::new("sim-play")
                            .xsmall()
                            .with_variant(ButtonVariant::Primary)
                            .label(if self.playing { "Pause (Space)" } else { "Play (Space)" })
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_play(cx))),
                    )
                    .child(Button::new("sim-next").xsmall().ghost().label("Step (->)").on_click(cx.listener(|this, _, _, cx| { this.sim_step_forward(cx); })))
                    .when(self.sim_mode == SimMode::TokenGame, |d| {
                        d.child(
                            Button::new("sim-elapse")
                                .xsmall()
                                .outline()
                                .label("Advance Time")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(tok) = &mut this.tok_sim {
                                        let dt = tok.snapshot().next_event_dt.unwrap_or(1.0).max(0.5);
                                        tok.advance_time(dt);
                                        cx.notify();
                                    }
                                })),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::accent_cyan())
                            .child(format!(
                                "{}  |  step {}/{}",
                                snap.current_state_label,
                                snap.step_index + 1,
                                snap.history_len.max(1)
                            )),
                    )
                    .child(
                        Button::new("sim-exp-html")
                            .xsmall()
                            .outline()
                            .label("Export HTML Player")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.export_single_replay(true, cx);
                            })),
                    )
                    .child(
                        Button::new("sim-exp-json")
                            .xsmall()
                            .ghost()
                            .label("Export JSON")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.export_single_replay(false, cx);
                            })),
                    ),
            );

        let right_panel = div()
            .w(px(320.0))
            .flex_shrink_0()
            .h_full()
            .p_3()
            .bg(theme::bg_panel())
            .border_l_1()
            .border_color(theme::border_subtle())
            .flex()
            .flex_col()
            .gap_3()
            .text_xs()
            .child(
                div()
                    .p_2()
                    .rounded_md()
                    .bg(if snap.is_deadlock {
                        theme::tint_red()
                    } else {
                        theme::tint_cyan()
                    })
                    .text_color(if snap.is_deadlock {
                        theme::accent_red()
                    } else {
                        theme::accent_cyan()
                    })
                    .child(sem_banner),
            )
            .when(has_witnesses, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().font_weight(FontWeight::BOLD).text_color(theme::text_muted()).child("WITNESS TRACES"))
                        .child(witness_row),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::text_secondary())
                            .child(format!(
                                "ENABLED TRANSITIONS ({})",
                                snap.fireable_options.len()
                            )),
                    )
                    .child(
                        div()
                            .id("sim-fire-scroll")
                            .max_h(px(220.0))
                            .overflow_y_scroll()
                            .child(fire_list),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::text_muted())
                            .child(format!(
                                "ACTIVE: {}  |  SUSPENDED: {}",
                                snap.active_transitions.len(),
                                snap.suspended_transitions.len()
                            )),
                    )
                    .child(
                        div()
                            .text_color(theme::accent_green())
                            .child(if snap.active_transitions.is_empty() {
                                "Active: none".to_string()
                            } else {
                                format!("E_pri: {}", snap.active_transitions.join(", "))
                            }),
                    )
                    .when(!snap.suspended_transitions.is_empty(), |d| {
                        d.child(
                            div()
                                .text_color(theme::accent_amber())
                                .child(format!(
                                    "Suspended: {}",
                                    snap.suspended_transitions.join(", ")
                                )),
                        )
                    }),
            );

        div()
            .size_full()
            .flex()
            .flex_col()
            .child(controls)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .id("sim-canvas-wrap")
                                    .flex_1()
                                    .min_h_0()
                                    .overflow_hidden()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, ev: &MouseDownEvent, _, _| {
                                            this.dragging_canvas = true;
                                            this.last_mouse = point(
                                                f32::from(ev.position.x),
                                                f32::from(ev.position.y),
                                            );
                                        }),
                                    )
                                    .on_mouse_up(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, _| {
                                            this.dragging_canvas = false;
                                        }),
                                    )
                                    .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                                        if this.dragging_canvas {
                                            let cur = point(
                                                f32::from(ev.position.x),
                                                f32::from(ev.position.y),
                                            );
                                            let dx = cur.x - this.last_mouse.x;
                                            let dy = cur.y - this.last_mouse.y;
                                            this.last_mouse = cur;
                                            this.canvas_pan = point(
                                                this.canvas_pan.x + dx,
                                                this.canvas_pan.y + dy,
                                            );
                                            cx.notify();
                                        }
                                    }))
                                    .child(canvas_el),
                            )
                            .child(
                                div()
                                    .p_2()
                                    .border_t_1()
                                    .border_color(theme::border_subtle())
                                    .child(ptpn_canvas::render_gantt_strip(
                                        &snap.gantt_slices,
                                        snap.sim_time,
                                    )),
                            ),
                    )
                    .child(right_panel),
            )
            .into_any_element()
    }

    fn render_evidence_policy_compare(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut pol_chips = div().flex().flex_wrap().gap_1p5();
        for &pid in &SCHEDULING_POLICIES {
            let selected = self.compare_policies.iter().any(|p| p == pid);
            pol_chips = pol_chips.child(
                Button::new(SharedString::from(format!("pc-p-{pid}")))
                    .xsmall()
                    .with_variant(if selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Secondary
                    })
                    .label(pid)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.compare_policies.iter().any(|p| p == pid) {
                            this.compare_policies.retain(|p| p != pid);
                        } else {
                            this.compare_policies.push(pid.to_string());
                        }
                        cx.notify();
                    })),
            );
        }

        let max_steps = self
            .compare_lanes
            .iter()
            .map(|l| l.steps.len())
            .max()
            .unwrap_or(1)
            .max(1);

        let mut lane_grid = div().flex().flex_wrap().gap_3();
        for lane in &self.compare_lanes {
            let step_idx = self.compare_step.min(lane.steps.len().saturating_sub(1));
            let cur = lane.steps.get(step_idx);
            let st_col = match lane.status.as_str() {
                "DEADLOCK" | "ERROR" => theme::accent_red(),
                "PARTIAL" => theme::accent_amber(),
                _ => theme::accent_green(),
            };
            lane_grid = lane_grid.child(
                div()
                    .w(px(340.0))
                    .p_3()
                    .rounded_lg()
                    .bg(theme::bg_panel())
                    .border_1()
                    .border_color(theme::border_strong())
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
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme::text_primary())
                                    .child(lane.label.clone()),
                            )
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(st_col)
                                    .child(lane.status.clone()),
                            ),
                    )
                    .child(
                        div()
                            .text_color(theme::text_muted())
                            .child(format!(
                                "{} · {} states · max WCRT: {}",
                                lane.mode,
                                lane.states,
                                lane.max_wcrt
                                    .map(|w| format!("{w:.1}"))
                                    .unwrap_or_else(|| "-".into())
                            )),
                    )
                    .when_some(cur, |d, s| {
                        d.child(
                            div()
                                .p_2()
                                .rounded_md()
                                .bg(theme::bg_canvas())
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_color(theme::accent_cyan())
                                        .child(format!(
                                            "Step {}/{} · {} · {} · t={}",
                                            step_idx + 1,
                                            lane.steps.len(),
                                            s.state,
                                            if s.transition.is_empty() {
                                                "INIT"
                                            } else {
                                                &s.transition
                                            },
                                            s.elapsed
                                        )),
                                )
                                .child(
                                    div()
                                        .text_color(theme::text_secondary())
                                        .child(format!("Marking: {}", s.marking)),
                                )
                                .child(
                                    div()
                                        .text_color(theme::accent_green())
                                        .child(format!("Active E_pri: {}", s.active)),
                                ),
                        )
                    })
                    .when(!lane.error.is_empty(), |d| {
                        d.child(div().text_color(theme::accent_red()).child(lane.error.clone()))
                    }),
            );
        }

        div()
            .id("pc-scroll")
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
                                    .child("Policy-Aware Side-by-Side Replay"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(
                                        Button::new("pc-run")
                                            .small()
                                            .with_variant(ButtonVariant::Primary)
                                            .label(if self.compare_busy {
                                                "Running Comparison..."
                                            } else {
                                                "Run Policy Comparison"
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.run_policy_compare(cx);
                                            })),
                                    )
                                    .when(!self.compare_lanes.is_empty(), |d| {
                                        d.child(
                                            Button::new("pc-exp-html")
                                                .xsmall()
                                                .outline()
                                                .label("Export HTML")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.export_compare_replay(true, cx);
                                                })),
                                        )
                                        .child(
                                            Button::new("pc-exp-json")
                                                .xsmall()
                                                .ghost()
                                                .label("Export JSON")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.export_compare_replay(false, cx);
                                                })),
                                        )
                                    }),
                            ),
                    )
                    .child(pol_chips),
            )
            .when(!self.compare_lanes.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(Button::new("pc-first").xsmall().ghost().label("First").on_click(cx.listener(|this, _, _, cx| { this.compare_step = 0; cx.notify(); })))
                        .child(Button::new("pc-prev").xsmall().ghost().label("Prev").on_click(cx.listener(|this, _, _, cx| { this.compare_step = this.compare_step.saturating_sub(1); cx.notify(); })))
                        .child(Button::new("pc-next").xsmall().ghost().label("Next").on_click(cx.listener(move |this, _, _, cx| { this.compare_step = (this.compare_step + 1).min(max_steps - 1); cx.notify(); })))
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme::accent_cyan())
                                .child(format!(
                                    "Synchronized Step {} / {max_steps}",
                                    self.compare_step + 1
                                )),
                        ),
                )
                .child(lane_grid)
            })
            .into_any_element()
    }

    fn render_evidence_petri_net(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(pay) = &self.payload else {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(theme::text_muted())
                .child("Run verification to inspect the Priority Timed Petri Net structure.")
                .into_any_element();
        };
        let bar = div()
            .px_4()
            .py_2()
            .bg(theme::bg_elevated())
            .border_b_1()
            .border_color(theme::border_subtle())
            .flex()
            .items_center()
            .gap_2()
            .child(
                Button::new("pn-view-graph")
                    .xsmall()
                    .with_variant(if !self.show_petri_text {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .label("Interactive Graph")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_petri_text = false;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("pn-view-text")
                    .xsmall()
                    .with_variant(if self.show_petri_text {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .label("Structured Analyzer Text")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_petri_text = true;
                        cx.notify();
                    })),
            );

        let body: AnyElement = if self.show_petri_text {
            div()
                .id("pn-txt-scroll")
                .size_full()
                .min_w_0()
                .overflow_y_scroll()
                .overflow_x_hidden()
                .p_4()
                .text_xs()
                .text_color(theme::text_primary())
                .child(pay.docs.ptpn.clone())
                .into_any_element()
        } else if let (Some(layout), Some(snap)) = (&self.petri_layout, self.sim_snapshot()) {
            ptpn_canvas::paint_petri_canvas(layout, &snap, None, self.canvas_zoom, self.canvas_pan)
        } else {
            div().into_any_element()
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .child(bar)
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }

    fn render_evidence_state_space(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(pay) = &self.payload else {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(theme::text_muted())
                .child("Run verification to inspect the explored State-Class Graph.")
                .into_any_element();
        };
        let bar = div()
            .px_4()
            .py_2()
            .bg(theme::bg_elevated())
            .border_b_1()
            .border_color(theme::border_subtle())
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("scg-view-graph")
                            .xsmall()
                            .with_variant(if !self.show_scg_text {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Ghost
                            })
                            .label(format!(
                                "Interactive State-Class Graph ({})",
                                pay.result.scg.nodes.len()
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_scg_text = false;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("scg-view-text")
                            .xsmall()
                            .with_variant(if self.show_scg_text {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Ghost
                            })
                            .label("Structured Analyzer Text")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_scg_text = true;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme::text_muted())
                    .child("Click any reachable state class node to step or load shortest path"),
            );

        let body: AnyElement = if self.show_scg_text {
            div()
                .id("scg-txt-scroll")
                .size_full()
                .min_w_0()
                .overflow_y_scroll()
                .overflow_x_hidden()
                .p_4()
                .text_xs()
                .text_color(theme::text_primary())
                .child(pay.docs.state.clone())
                .into_any_element()
        } else if let (Some(layout), Some(scg)) = (&self.scg_layout, &self.scg_sim) {
            let weak = cx.entity().downgrade();
            ptpn_canvas::paint_scg_canvas(
                layout,
                scg.current_vertex(),
                &scg.visited_vertices(),
                scg.deadlock_vertices(),
                self.canvas_zoom,
                self.canvas_pan,
                move |vidx, _, app| {
                    let _ = weak.update(app, |this, cx| {
                        this.sim_mode = SimMode::ScgExact;
                        if let Some(s) = &mut this.scg_sim {
                            if !s.fire_to_vertex(vidx) {
                                s.load_shortest_path_to(vidx);
                            }
                        }
                        cx.notify();
                    });
                },
            )
        } else {
            div().into_any_element()
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .child(bar)
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }

    fn render_evidence_dag(&self) -> AnyElement {
        let text = self
            .payload
            .as_ref()
            .map(|p| p.docs.dag.clone())
            .unwrap_or_else(|| "Run verification to inspect the analyzer-lowered TDG.".to_string());
        div()
            .id("ev-dag-scroll")
            .size_full()
            .min_w_0()
            .overflow_y_scroll()
            .overflow_x_hidden()
            .p_4()
            .text_xs()
            .text_color(theme::text_primary())
            .child(text)
            .into_any_element()
    }
}

impl Render for SchedulingWorkspaceView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content: AnyElement = match self.step {
            PtpnStep::Modeling => self.render_step1_modeling(cx),
            PtpnStep::Solver => self.render_step2_solver(cx),
            PtpnStep::Results => self.render_step3_results(cx),
            PtpnStep::Evidence => self.render_step4_evidence(cx),
        };

        div()
            .id("ptpn-workspace-root")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .size_full()
            .overflow_hidden()
            .bg(theme::bg_canvas())
            .flex()
            .child(self.render_sidebar(cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .when(
                        self.store.is_stale()
                            && matches!(self.step, PtpnStep::Results | PtpnStep::Evidence),
                        |d| {
                            d.child(
                                div()
                                    .px_4()
                                    .py_1p5()
                                    .bg(theme::tint_amber())
                                    .border_b_1()
                                    .border_color(theme::accent_amber())
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .text_xs()
                                    .child(
                                        div()
                                            .text_color(theme::accent_amber())
                                            .child("Task model was edited after this run. Re-run verification to refresh results."),
                                    )
                                    .child(
                                        Button::new("ptpn-stale-rerun")
                                            .xsmall()
                                            .with_variant(ButtonVariant::Primary)
                                            .label("Re-run Verification")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.run_verification(cx);
                                            })),
                                    ),
                            )
                        },
                    )
                    .when_some(self.last_error.clone(), |d, err| {
                        d.child(
                            div()
                                .px_4()
                                .py_1p5()
                                .bg(theme::tint_red())
                                .border_b_1()
                                .border_color(theme::accent_red())
                                .flex()
                                .items_center()
                                .justify_between()
                                .text_xs()
                                .child(div().text_color(theme::accent_red()).child(err))
                                .child(
                                    Button::new("ptpn-err-dismiss")
                                        .xsmall()
                                        .ghost()
                                        .label("Dismiss")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.last_error = None;
                                            cx.notify();
                                        })),
                                ),
                        )
                    })
                    .child(div().flex_1().min_h_0().child(content)),
            )
    }
}
