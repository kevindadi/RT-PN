//! Complete 4-step Firmware Timing Pipeline (ELF) workspace in native GPUI.
//!
//! Steps:
//!   1. Target & Hardware   — presets, managed/external board profile, solver, loop bounds, memory, overrides
//!   2. Code & Control Flow — Overview, Functions, interactive GPU CFG & Disassembly, Memory Map, Report Inspector
//!   3. Timing & WCET       — Entry WCET summary, Caches & Microarch, Profile A/B Compare, Run History Diff
//!   4. Task Bridge         — Promote ELF roots/locks/deps into PTPN SystemModel (or sync cycles in-place)

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::Sizable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rt_pn_core::binary::{
    self, BinaryFunctionCfg, BinaryOptions, ElfSystemCandidates, ElfWorkflow, HardwareConfigMode,
    HardwareSetupState, InstructionCostOverride, LoopBoundRow, MappingTimeUnit, MemoryRegionRow,
    QuickPresetId, TaskMappingEdgeDraft, TaskMappingRootDraft, CPU_MODELS, INSTRUCTION_CLASSES,
};
use rt_pn_core::project;
use rt_pn_core::system_model::SystemModel;
use rt_pn_core::{list_binary_profiles, workspace, BinaryProfile};
use serde_json::Value;

use crate::report_inspector::ReportInspectorView;
use crate::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryStep {
    Hardware,
    Code,
    Timing,
    Bridge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryCodeTab {
    Overview,
    Functions,
    Cfg,
    MemoryMap,
    ReportInspector,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryTimingTab {
    Summary,
    Microarch,
    ProfileCompare,
    RunDiff,
}

#[derive(Clone, Debug)]
pub enum BinaryWorkspaceEvent {
    PromoteModel(SystemModel),
    SyncElfCycles(ElfSystemCandidates),
    SwitchToScheduling,
    HistoryChanged,
    StatusMessage(String),
    TitleChanged(String),
}

pub struct BinaryWorkspaceView {
    pub step: BinaryStep,
    pub code_tab: BinaryCodeTab,
    pub timing_tab: BinaryTimingTab,
    pub elf_path: Option<PathBuf>,
    pub workflow: Option<ElfWorkflow>,
    pub options: BinaryOptions,
    pub setup: HardwareSetupState,
    pub profiles: Vec<BinaryProfile>,
    pub config_dirty: bool,
    pub busy: bool,
    pub busy_label: String,
    pub uses_stored_run: bool,
    pub last_error: Option<String>,
    pub engine_logs: Vec<String>,
    pub pass_plan_output: Option<String>,
    pub show_pass_plan: bool,
    pub show_overrides: bool,
    pub show_concurrency_list: bool,

    // Step 2: Functions & CFG Explorer
    pub fn_query: String,
    pub fn_kind_filter: String,
    pub fn_search_input: Entity<InputState>,
    pub active_fn_selector: Option<String>,
    pub active_fn_cfg: Option<BinaryFunctionCfg>,
    pub cfg_linear_mode: bool,
    pub selected_block_id: Option<String>,
    pub highlighted_wcet_blocks: HashSet<String>,
    pub highlighted_wcet_label: Option<String>,
    pub cfg_zoom: f32,
    pub cfg_pan: Point<f32>,
    pub cfg_dragging: bool,
    pub cfg_last_mouse: Point<f32>,

    // Step 1/2 Loop Bound & Override Inputs
    pub loop_addr_input: Entity<InputState>,
    pub loop_bound_input: Entity<InputState>,
    pub block_loop_input: Entity<InputState>,
    pub ov_selector_input: Entity<InputState>,
    pub ov_min_input: Entity<InputState>,
    pub ov_max_input: Entity<InputState>,
    pub ov_kind_mnemonic: bool,
    pub core_mhz_input: Entity<InputState>,
    pub default_loop_input: Entity<InputState>,

    // Step 2e: Embedded High-Speed Virtualized Report Inspector
    pub report_inspector: Entity<ReportInspectorView>,
    pub text_report_all_fns: bool,

    // Step 3: Profile A/B Compare & Run History Diff
    pub compare_profile_a: String,
    pub compare_profile_b: String,
    pub compare_busy: bool,
    pub compare_result: Option<(String, ElfWorkflow, String, ElfWorkflow)>,
    pub run_diff_result: Option<(String, ElfWorkflow, String, ElfWorkflow)>,

    // Step 4: Task Mapping Bridge
    pub candidates: Option<ElfSystemCandidates>,
    pub mapping_unit: MappingTimeUnit,
    pub mapping_cores: u32,
    pub mapping_roots: Vec<TaskMappingRootDraft>,
    pub mapping_edges: Vec<TaskMappingEdgeDraft>,

    // Cross-workspace awareness
    pub promoted_task_count: usize,
    pub has_existing_elf_tasks: bool,

    _subs: Vec<Subscription>,
}

impl EventEmitter<BinaryWorkspaceEvent> for BinaryWorkspaceView {}

impl BinaryWorkspaceView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let profiles = list_binary_profiles().unwrap_or_default();
        let fn_search_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Search function name, demangled symbol, or hex address...")
        });
        let loop_addr_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Loop header hex address (e.g. 0x080001a4)")
        });
        let loop_bound_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("Iterations");
            s.set_value("16", window, cx);
            s
        });
        let block_loop_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("Loop bound");
            s.set_value("16", window, cx);
            s
        });
        let ov_selector_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Class (alu/load) or mnemonic (ldr/sdiv)")
        });
        let ov_min_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("Min");
            s.set_value("1", window, cx);
            s
        });
        let ov_max_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("Max");
            s.set_value("2", window, cx);
            s
        });
        let core_mhz_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("MHz");
            s.set_value("168", window, cx);
            s
        });
        let default_loop_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("Default loop bound");
            s.set_value("8", window, cx);
            s
        });

        let report_inspector = cx.new(|cx| ReportInspectorView::new(window, cx));

        let sub_fn = cx.subscribe(&fn_search_input, |this, state, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change | InputEvent::PressEnter { .. }) {
                this.fn_query = state.read(cx).value().to_string();
                cx.notify();
            }
        });
        let sub_mhz = cx.subscribe(&core_mhz_input, |this, state, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change | InputEvent::PressEnter { .. } | InputEvent::Blur) {
                if let Ok(v) = state.read(cx).value().trim().parse::<f64>() {
                    if v > 0.0 && v.is_finite() {
                        this.setup.core_mhz = v;
                        this.config_dirty = true;
                        cx.notify();
                    }
                }
            }
        });
        let sub_dlb = cx.subscribe(&default_loop_input, |this, state, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change | InputEvent::PressEnter { .. } | InputEvent::Blur) {
                if let Ok(v) = state.read(cx).value().trim().parse::<u32>() {
                    if v >= 1 {
                        this.setup.default_loop_bound = v;
                        this.config_dirty = true;
                        cx.notify();
                    }
                }
            }
        });

        let first_prof = profiles
            .first()
            .map(|p| p.path.clone())
            .unwrap_or_default();
        let second_prof = profiles
            .get(1)
            .map(|p| p.path.clone())
            .unwrap_or_else(|| first_prof.clone());

        Self {
            step: BinaryStep::Hardware,
            code_tab: BinaryCodeTab::Overview,
            timing_tab: BinaryTimingTab::Summary,
            elf_path: None,
            workflow: None,
            options: BinaryOptions::default(),
            setup: HardwareSetupState::default(),
            profiles,
            config_dirty: false,
            busy: false,
            busy_label: String::new(),
            uses_stored_run: false,
            last_error: None,
            engine_logs: Vec::new(),
            pass_plan_output: None,
            show_pass_plan: false,
            show_overrides: false,
            show_concurrency_list: false,

            fn_query: String::new(),
            fn_kind_filter: String::new(),
            fn_search_input,
            active_fn_selector: None,
            active_fn_cfg: None,
            cfg_linear_mode: false,
            selected_block_id: None,
            highlighted_wcet_blocks: HashSet::new(),
            highlighted_wcet_label: None,
            cfg_zoom: 1.0,
            cfg_pan: point(24.0, 24.0),
            cfg_dragging: false,
            cfg_last_mouse: Point::default(),

            loop_addr_input,
            loop_bound_input,
            block_loop_input,
            ov_selector_input,
            ov_min_input,
            ov_max_input,
            ov_kind_mnemonic: false,
            core_mhz_input,
            default_loop_input,

            report_inspector,
            text_report_all_fns: false,

            compare_profile_a: first_prof,
            compare_profile_b: second_prof,
            compare_busy: false,
            compare_result: None,
            run_diff_result: None,

            candidates: None,
            mapping_unit: MappingTimeUnit::Ms,
            mapping_cores: 1,
            mapping_roots: Vec::new(),
            mapping_edges: Vec::new(),

            promoted_task_count: 0,
            has_existing_elf_tasks: false,

            _subs: vec![sub_fn, sub_mhz, sub_dlb],
        }
    }

    pub fn display_name(&self) -> String {
        self.elf_path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("No ELF loaded")
            .to_string()
    }

    pub fn detected_arch(&self) -> String {
        self.workflow
            .as_ref()
            .and_then(|w| w.image.get("arch").and_then(Value::as_str))
            .unwrap_or("unknown")
            .to_string()
    }

    pub fn active_cpu_label(&self) -> Option<String> {
        let from_analysis = self
            .workflow
            .as_ref()
            .and_then(|w| w.analysis.model.get("id").and_then(Value::as_str))
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        from_analysis
            .or_else(|| self.options.cpu.clone().filter(|s| !s.is_empty()))
            .or_else(|| (!self.setup.cpu.is_empty()).then(|| self.setup.cpu.clone()))
    }

    pub fn wcet_roots_count(&self) -> usize {
        self.workflow
            .as_ref()
            .and_then(|w| w.analysis.wcet.as_ref())
            .and_then(|wc| wc.get("roots"))
            .and_then(Value::as_array)
            .map(|a| a.len())
            .unwrap_or(0)
    }

    pub fn open_elf_file(
        &mut self,
        path: PathBuf,
        initial_options: Option<BinaryOptions>,
        target_step: BinaryStep,
        cx: &mut Context<Self>,
    ) {
        self.elf_path = Some(path.clone());
        self.uses_stored_run = false;
        self.active_fn_cfg = None;
        self.active_fn_selector = None;
        self.selected_block_id = None;
        self.highlighted_wcet_blocks.clear();
        self.candidates = None;
        self.mapping_roots.clear();
        self.mapping_edges.clear();
        if let Some(opts) = initial_options {
            self.options = opts.clone();
            self.setup = binary::hardware_setup_from_options(&opts, &self.profiles);
        }
        self.step = target_step;
        let name = self.display_name();
        cx.emit(BinaryWorkspaceEvent::TitleChanged(name));
        self.run_analysis(target_step, cx);
    }

    pub fn open_bundled_example(&mut self, cx: &mut Context<Self>) {
        let Some(base) = rt_pn_core::examples_directory() else {
            self.last_error = Some("Examples directory not found.".to_string());
            cx.notify();
            return;
        };
        let elf = base.join("elf2tdg/rust-concurrency/artifacts/rust-concurrency-analysis.elf");
        let profile = base.join("elf2tdg/profiles/cortex-m7-wcet.toml");
        if !elf.is_file() {
            self.last_error = Some(format!("Example ELF missing: {}", elf.display()));
            cx.notify();
            return;
        }
        let opts = BinaryOptions {
            cpu: Some("cortex-m7".to_string()),
            board_profile: profile.is_file().then(|| profile.display().to_string()),
            path_analysis: Some("longest-path".to_string()),
            ..Default::default()
        };
        self.open_elf_file(elf, Some(opts), BinaryStep::Timing, cx);
    }

    pub fn restore_cached_project(&mut self, project_id: String, cx: &mut Context<Self>) {
        self.busy = true;
        self.busy_label = "Restoring cached firmware analysis...".to_string();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { workspace::open_project(&project_id) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.busy = false;
                view.busy_label.clear();
                match res {
                    Ok(val) => view.apply_restored_workspace_value(val, cx),
                    Err(err) => view.last_error = Some(err),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn compare_cached_runs(
        &mut self,
        project_id: String,
        run_a: String,
        run_b: String,
        cx: &mut Context<Self>,
    ) {
        self.busy = true;
        self.busy_label = "Loading historical runs for comparison...".to_string();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move {
                    let a = workspace::open_run(&project_id, &run_a)?;
                    let b = workspace::open_run(&project_id, &run_b)?;
                    let wf_a: ElfWorkflow = serde_json::from_value(a["payload"].clone())
                        .map_err(|e| format!("invalid run A payload: {e}"))?;
                    let wf_b: ElfWorkflow = serde_json::from_value(b["payload"].clone())
                        .map_err(|e| format!("invalid run B payload: {e}"))?;
                    Ok::<_, String>((run_a, wf_a, run_b, wf_b, b))
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.busy = false;
                view.busy_label.clear();
                match res {
                    Ok((la, wf_a, lb, wf_b, latest_val)) => {
                        view.apply_restored_workspace_value(latest_val, cx);
                        view.run_diff_result = Some((la, wf_a, lb, wf_b));
                        view.step = BinaryStep::Timing;
                        view.timing_tab = BinaryTimingTab::RunDiff;
                    }
                    Err(err) => view.last_error = Some(err),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn apply_restored_workspace_value(&mut self, val: Value, cx: &mut Context<Self>) {
        if let Some(elf_str) = val.pointer("/project/elf_path").and_then(Value::as_str) {
            if !elf_str.is_empty() {
                self.elf_path = Some(PathBuf::from(elf_str));
            }
        }
        if let Some(opts_val) = val.pointer("/project/options") {
            if let Ok(opts) = serde_json::from_value::<BinaryOptions>(opts_val.clone()) {
                self.options = opts.clone();
                self.setup = binary::hardware_setup_from_options(&opts, &self.profiles);
            }
        }
        match serde_json::from_value::<ElfWorkflow>(val["payload"].clone()) {
            Ok(wf) => {
                if self.elf_path.is_none() && !wf.elf_path.as_os_str().is_empty() {
                    self.elf_path = Some(wf.elf_path.clone());
                }
                let cfg_text = wf.cfg_text.clone();
                let name = self.display_name();
                self.workflow = Some(wf);
                self.uses_stored_run = true;
                self.config_dirty = false;
                self.step = BinaryStep::Code;
                self.code_tab = BinaryCodeTab::Overview;
                self.report_inspector.update(cx, |ri, cx| {
                    ri.load_document(format!("{name} · CFG Summary"), None, cfg_text, cx);
                });
                cx.emit(BinaryWorkspaceEvent::TitleChanged(name));
                cx.emit(BinaryWorkspaceEvent::StatusMessage(
                    "Restored cached firmware analysis.".to_string(),
                ));
                self.extract_mapping_candidates(cx);
            }
            Err(err) => {
                self.last_error = Some(format!("Failed to decode cached firmware payload: {err}"));
            }
        }
    }

    pub fn run_analysis(&mut self, land_on: BinaryStep, cx: &mut Context<Self>) {
        let Some(elf) = self.elf_path.clone() else {
            self.last_error = Some("Open an ELF binary first.".to_string());
            cx.notify();
            return;
        };
        let resolved_opts = match binary::resolve_binary_options_from_setup(&self.setup, &self.profiles) {
            Ok(o) => o,
            Err(err) => {
                self.last_error = Some(err);
                cx.notify();
                return;
            }
        };
        self.options = resolved_opts.clone();
        self.busy = true;
        self.busy_label = format!(
            "Analyzing {} ({})...",
            self.display_name(),
            resolved_opts.cpu.as_deref().unwrap_or("CFG only")
        );
        self.last_error = None;
        self.engine_logs
            .push(format!("Running elf2tdg on {}", elf.display()));
        cx.notify();

        let all_fns = self.text_report_all_fns;
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move {
                    let wf = binary::analyze(&elf, &resolved_opts)?;
                    // Also export structured full text report for the virtualized Report Inspector
                    let text_rep = binary::export_text_report(&elf, &resolved_opts, all_fns)
                        .ok()
                        .map(|(_, t)| t);
                    // Save into SQLite workspace history
                    let stem = elf
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("firmware")
                        .to_string();
                    if let (Ok(opt_val), Ok(wf_val)) =
                        (serde_json::to_value(&resolved_opts), serde_json::to_value(&wf))
                    {
                        let _ = workspace::save_project(
                            &stem,
                            &elf.display().to_string(),
                            &opt_val,
                            &wf_val,
                        );
                    }
                    Ok::<_, String>((wf, text_rep))
                })
                .await;

            let _ = this.update(cx, |view, cx| {
                view.busy = false;
                view.busy_label.clear();
                match res {
                    Ok((wf, text_rep)) => {
                        let name = view.display_name();
                        let report_body = text_rep.unwrap_or_else(|| wf.cfg_text.clone());
                        view.engine_logs.push(format!(
                            "Completed: {} functions, {} blocks, {} roots",
                            wf.functions,
                            wf.blocks,
                            wf.roots.len()
                        ));
                        for w in &wf.warnings {
                            view.engine_logs.push(format!("[warn] {w}"));
                        }
                        view.workflow = Some(wf);
                        view.uses_stored_run = false;
                        view.config_dirty = false;
                        view.active_fn_cfg = None;
                        view.step = land_on;
                        view.report_inspector.update(cx, |ri, cx| {
                            ri.load_document(format!("{name} · CFG Report"), None, report_body, cx);
                        });
                        cx.emit(BinaryWorkspaceEvent::HistoryChanged);
                        cx.emit(BinaryWorkspaceEvent::StatusMessage(format!(
                            "Firmware timing analysis completed for {name}."
                        )));
                        view.extract_mapping_candidates(cx);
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

    pub fn regenerate_text_report(&mut self, all_functions: bool, cx: &mut Context<Self>) {
        let Some(elf) = self.elf_path.clone() else {
            return;
        };
        self.text_report_all_fns = all_functions;
        let opts = self.options.clone();
        self.busy = true;
        self.busy_label = "Exporting structured CFG text report...".to_string();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { binary::export_text_report(&elf, &opts, all_functions) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.busy = false;
                view.busy_label.clear();
                match res {
                    Ok((path, text)) => {
                        let name = view.display_name();
                        view.report_inspector.update(cx, |ri, cx| {
                            ri.load_document(
                                format!("{name} · Full Text Report"),
                                Some(path),
                                text,
                                cx,
                            );
                        });
                    }
                    Err(err) => view.last_error = Some(err),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn open_function_cfg(
        &mut self,
        selector: String,
        highlight_blocks: Option<(String, Vec<String>)>,
        cx: &mut Context<Self>,
    ) {
        self.step = BinaryStep::Code;
        self.code_tab = BinaryCodeTab::Cfg;
        self.active_fn_selector = Some(selector.clone());
        if let Some((lbl, blocks)) = highlight_blocks {
            self.highlighted_wcet_blocks = blocks.into_iter().collect();
            self.highlighted_wcet_label = Some(lbl);
        } else {
            self.highlighted_wcet_blocks.clear();
            self.highlighted_wcet_label = None;
        }
        let Some(wf) = &self.workflow else {
            return;
        };
        let cfg_artifact = wf
            .artifacts
            .iter()
            .find(|a| a.ends_with(".cfg.json"))
            .cloned();
        let use_saved = self.uses_stored_run || !self.highlighted_wcet_blocks.is_empty();
        let elf = self.elf_path.clone();
        let opts = self.options.clone();

        self.busy = true;
        self.busy_label = format!("Loading CFG for {selector}...");
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move {
                    if use_saved {
                        if let Some(ref art) = cfg_artifact {
                            if let Ok(cfg) = binary::function_cfg_from_run(Path::new(art), &selector) {
                                return Ok(cfg);
                            }
                        }
                    }
                    if let Some(elf_path) = elf {
                        binary::function_cfg(&elf_path, &selector, &opts)
                    } else if let Some(ref art) = cfg_artifact {
                        binary::function_cfg_from_run(Path::new(art), &selector)
                    } else {
                        Err("No ELF binary or CFG artifact available.".to_string())
                    }
                })
                .await;

            let _ = this.update(cx, |view, cx| {
                view.busy = false;
                view.busy_label.clear();
                match res {
                    Ok(cfg) => {
                        view.selected_block_id = cfg
                            .entry
                            .clone()
                            .or_else(|| {
                                cfg.blocks
                                    .first()
                                    .and_then(|b| b.get("id").and_then(Value::as_str))
                                    .map(str::to_string)
                            });
                        view.cfg_pan = point(24.0, 24.0);
                        view.cfg_zoom = 1.0;
                        view.active_fn_cfg = Some(cfg);
                    }
                    Err(err) => view.last_error = Some(err),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn ensure_default_cfg_loaded(&mut self, cx: &mut Context<Self>) {
        if self.active_fn_cfg.is_some() || self.busy {
            return;
        }
        let selector = self.workflow.as_ref().and_then(|wf| {
            wf.roots
                .first()
                .and_then(|r| {
                    r.get("function")
                        .or_else(|| r.get("name"))
                        .and_then(Value::as_str)
                })
                .or_else(|| {
                    wf.function_rows
                        .first()
                        .and_then(|f| f.get("name").or_else(|| f.get("id")).and_then(Value::as_str))
                })
                .map(str::to_string)
        });
        if let Some(sel) = selector {
            self.open_function_cfg(sel, None, cx);
        }
    }

    fn extract_mapping_candidates(&mut self, cx: &mut Context<Self>) {
        let Some(wf) = &self.workflow else {
            return;
        };
        let Some(art) = wf.artifacts.iter().find(|a| a.ends_with(".cfg.json")).cloned() else {
            return;
        };
        let elf = self.elf_path.as_ref().map(|p| p.display().to_string());
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move {
                    binary::extract_system_candidates_from_artifact(Path::new(&art), elf.as_deref())
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                if let Ok(cand) = res {
                    let unit = if cand.frequency_hz.unwrap_or(0.0) > 0.0 {
                        MappingTimeUnit::Ms
                    } else {
                        MappingTimeUnit::Cycles
                    };
                    let (roots, edges) = binary::build_mapping_drafts(&cand, unit);
                    view.mapping_unit = unit;
                    view.mapping_cores = cand.cores.max(1);
                    view.mapping_roots = roots;
                    view.mapping_edges = edges;
                    view.candidates = Some(cand);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn run_profile_ab_compare(&mut self, cx: &mut Context<Self>) {
        let Some(elf) = self.elf_path.clone() else {
            return;
        };
        let pa = self.compare_profile_a.clone();
        let pb = self.compare_profile_b.clone();
        let label_a = self
            .profiles
            .iter()
            .find(|p| p.path == pa)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| {
                if pa.is_empty() {
                    "No Profile (CPU table)".to_string()
                } else {
                    pa.clone()
                }
            });
        let label_b = self
            .profiles
            .iter()
            .find(|p| p.path == pb)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| {
                if pb.is_empty() {
                    "No Profile (CPU table)".to_string()
                } else {
                    pb.clone()
                }
            });
        let opt_a = BinaryOptions {
            board_profile: (!pa.is_empty()).then_some(pa),
            cpu: self.options.cpu.clone(),
            path_analysis: self.options.path_analysis.clone(),
            ..Default::default()
        };
        let opt_b = BinaryOptions {
            board_profile: (!pb.is_empty()).then_some(pb),
            cpu: self.options.cpu.clone(),
            path_analysis: self.options.path_analysis.clone(),
            ..Default::default()
        };

        self.compare_busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { binary::compare_profiles(&elf, &opt_a, &opt_b) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.compare_busy = false;
                match res {
                    Ok((ra, rb)) => {
                        view.compare_result = Some((label_a, ra, label_b, rb));
                    }
                    Err(err) => view.last_error = Some(err),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn export_managed_toml(&mut self, cx: &mut Context<Self>) {
        let toml = binary::build_hardware_profile_toml(&self.setup);
        if toml.is_empty() {
            self.last_error = Some("Select a target CPU before exporting .toml.".to_string());
            cx.notify();
            return;
        }
        if let Some(target) = rfd::FileDialog::new()
            .set_title("Export Managed Board Profile (.toml)")
            .set_file_name(format!("{}.toml", self.setup.profile_name))
            .add_filter("TOML", &["toml"])
            .save_file()
        {
            match std::fs::write(&target, toml) {
                Ok(_) => cx.emit(BinaryWorkspaceEvent::StatusMessage(format!(
                    "Exported board profile to {}",
                    target.display()
                ))),
                Err(e) => self.last_error = Some(format!("Write failed: {e}")),
            }
            cx.notify();
        }
    }

    pub fn export_timing_report(&mut self, markdown: bool, cx: &mut Context<Self>) {
        let Some(wf) = &self.workflow else {
            return;
        };
        let stem = self.display_name();
        let (ext, title) = if markdown {
            ("md", "Export Firmware Timing Report (Markdown)")
        } else {
            ("json", "Export Firmware Timing Report (JSON)")
        };
        let Some(target) = rfd::FileDialog::new()
            .set_title(title)
            .set_file_name(format!("{stem}.timing.{ext}"))
            .add_filter(ext.to_uppercase(), &[ext])
            .save_file()
        else {
            return;
        };
        let content = if markdown {
            Ok(project::build_binary_markdown_report(wf, &self.options))
        } else {
            project::build_binary_json_report(wf, &self.options)
        };
        match content.and_then(|c| {
            std::fs::write(&target, c).map_err(|e| format!("cannot write {}: {e}", target.display()))
        }) {
            Ok(_) => cx.emit(BinaryWorkspaceEvent::StatusMessage(format!(
                "Exported timing report to {}",
                target.display()
            ))),
            Err(err) => self.last_error = Some(err),
        }
        cx.notify();
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let cpu_badge = self.active_cpu_label();
        let fn_count = self.workflow.as_ref().map(|w| w.functions).unwrap_or(0);
        let root_count = self.wcet_roots_count();

        let steps = [
            (
                BinaryStep::Hardware,
                "1. Target & Hardware",
                "CPU core, clock, caches & loop bounds",
                match &cpu_badge {
                    Some(c) => (c.clone(), theme::accent_green(), theme::tint_green()),
                    None => ("Pick CPU".to_string(), theme::accent_amber(), theme::tint_amber()),
                },
            ),
            (
                BinaryStep::Code,
                "2. Code & Control Flow",
                "Overview, functions, CFG & reports",
                (
                    if fn_count > 0 {
                        format!("{fn_count} fn")
                    } else {
                        String::new()
                    },
                    theme::text_secondary(),
                    theme::bg_elevated(),
                ),
            ),
            (
                BinaryStep::Timing,
                "3. Timing & WCET",
                "Entry WCET bounds, caches & compare",
                (
                    if root_count > 0 {
                        format!("{root_count} roots")
                    } else {
                        String::new()
                    },
                    theme::accent_teal(),
                    theme::tint_green(),
                ),
            ),
            (
                BinaryStep::Bridge,
                "4. Task Bridge",
                "Convert units & promote to PTPN",
                (
                    if !self.mapping_roots.is_empty() {
                        format!("{} tasks", self.mapping_roots.iter().filter(|r| r.include).count())
                    } else {
                        String::new()
                    },
                    theme::accent_cyan(),
                    theme::tint_cyan(),
                ),
            ),
        ];

        let mut list = div().flex().flex_col().gap_2();
        for (st, title, hint, (badge, bcol, bbg)) in steps {
            let active = self.step == st;
            list = list.child(
                div()
                    .id(SharedString::from(format!("elf-step-{}", st as usize)))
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
                        theme::accent_teal()
                    } else {
                        theme::border_subtle()
                    })
                    .hover(|s| s.bg(theme::bg_hover()))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.step = st;
                        if st == BinaryStep::Code && this.code_tab == BinaryCodeTab::Cfg {
                            this.ensure_default_cfg_loaded(cx);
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
                            .when(!badge.is_empty(), |this| {
                                this.child(
                                    div()
                                        .px_1p5()
                                        .py_0p5()
                                        .rounded_sm()
                                        .bg(bbg)
                                        .text_xs()
                                        .text_color(bcol)
                                        .child(badge),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme::text_muted())
                            .child(hint),
                    ),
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
                            .text_color(theme::accent_teal())
                            .child("FIRMWARE TIMING PIPELINE (ELF)"),
                    )
                    .child(list),
            )
            .when(self.promoted_task_count > 0, |this| {
                this.child(
                    div()
                        .pt_3()
                        .border_t_1()
                        .border_color(theme::border_subtle())
                        .child(
                            Button::new("elf-switch-ptpn")
                                .small()
                                .outline()
                                .label(format!(
                                    "Open Promoted Model ({})",
                                    self.promoted_task_count
                                ))
                                .on_click(cx.listener(|_, _, _, cx| {
                                    cx.emit(BinaryWorkspaceEvent::SwitchToScheduling);
                                })),
                        ),
                )
            })
            .into_any_element()
    }

    fn render_step1_hardware(&self, cx: &mut Context<Self>) -> AnyElement {
        let arch = self.detected_arch();
        let presets = binary::recommended_presets_for_arch(&arch);
        let is_managed = self.setup.mode == HardwareConfigMode::Managed;

        let mut root = div()
            .id("elf-hw-scroll")
            .size_full()
            .min_w_0()
            .overflow_y_scroll()
            .overflow_x_hidden()
            .p_4()
            .flex()
            .flex_col()
            .gap_4();

        // Card 1: Quick Target Preset Hero
        let mut preset_row = div().flex().flex_wrap().items_center().gap_2();
        for (idx, preset) in presets.iter().copied().enumerate() {
            let active = self.setup.cpu
                == match preset {
                    QuickPresetId::M4Quick => "cortex-m4",
                    QuickPresetId::M7Cache => "cortex-m7",
                    QuickPresetId::RiscvQuick => "riscv32-bounded",
                    QuickPresetId::Aarch64Quick => "aarch64-bounded",
                    QuickPresetId::X86Quick => "x86-64",
                };
            preset_row = preset_row.child(
                Button::new(SharedString::from(format!("hw-preset-{idx}")))
                    .small()
                    .with_variant(if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Secondary
                    })
                    .label(preset.label())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.setup = binary::apply_quick_preset(&this.setup, preset);
                        this.config_dirty = true;
                        let mhz_s = format!("{}", this.setup.core_mhz);
                        this.core_mhz_input.update(cx, |i, cx| i.set_value(mhz_s, window, cx));
                        this.run_analysis(BinaryStep::Timing, cx);
                    })),
            );
        }

        root = root.child(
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
                                .child("Step 1: Select Target CPU & Timing Model for This Firmware"),
                        )
                        .child(
                            div()
                                .px_2()
                                .py_0p5()
                                .rounded_sm()
                                .bg(theme::tint_cyan())
                                .text_xs()
                                .text_color(theme::accent_cyan())
                                .child(format!("Detected ELF architecture: {arch}")),
                        ),
                )
                .child(preset_row)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            Button::new("hw-run-now")
                                .small()
                                .with_variant(ButtonVariant::Primary)
                                .label("Apply & Run Timing Analysis")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.run_analysis(BinaryStep::Timing, cx);
                                })),
                        )
                        .child(
                            Button::new("hw-browse-cfg")
                                .small()
                                .ghost()
                                .label("Browse CFG Without Timing First")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.step = BinaryStep::Code;
                                    this.code_tab = BinaryCodeTab::Overview;
                                    cx.notify();
                                })),
                        )
                        .when(is_managed, |this| {
                            this.child(
                                Button::new("hw-export-toml")
                                    .small()
                                    .outline()
                                    .label("Export Config as .toml")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.export_managed_toml(cx);
                                    })),
                            )
                        }),
                ),
        );

        // Card 2: Mode Switcher + CPU / External Profile + WCET Path Solver
        let mut cpu_chips = div().flex().flex_wrap().gap_1p5();
        cpu_chips = cpu_chips.child(
            Button::new("cpu-auto")
                .xsmall()
                .with_variant(if self.setup.cpu.is_empty() {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Ghost
                })
                .label("Auto-detect")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.setup.cpu.clear();
                    this.config_dirty = true;
                    cx.notify();
                })),
        );
        for cpu in CPU_MODELS {
            let active = self.setup.cpu == cpu;
            cpu_chips = cpu_chips.child(
                Button::new(SharedString::from(format!("cpu-{cpu}")))
                    .xsmall()
                    .with_variant(if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .label(cpu)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.setup.cpu = cpu.to_string();
                        this.setup.profile_name = format!("{cpu}-custom");
                        this.config_dirty = true;
                        cx.notify();
                    })),
            );
        }

        let mut ext_profiles_row = div().flex().flex_wrap().items_center().gap_1p5();
        ext_profiles_row = ext_profiles_row.child(
            Button::new("ext-prof-none")
                .xsmall()
                .with_variant(if self.setup.external_profile_path.is_empty() {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Ghost
                })
                .label("None (CPU table only)")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.setup.external_profile_path.clear();
                    this.config_dirty = true;
                    cx.notify();
                })),
        );
        for (idx, prof) in self.profiles.iter().enumerate() {
            let active = self.setup.external_profile_path == prof.path;
            let ppath = prof.path.clone();
            let pcpu = prof.cpu.clone();
            ext_profiles_row = ext_profiles_row.child(
                Button::new(SharedString::from(format!("ext-prof-{idx}")))
                    .xsmall()
                    .with_variant(if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Secondary
                    })
                    .label(prof.name.clone())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.setup.external_profile_path = ppath.clone();
                        if let Some(c) = &pcpu {
                            this.setup.cpu = c.clone();
                        }
                        this.config_dirty = true;
                        cx.notify();
                    })),
            );
        }

        let mut ff_pills = div().flex().flex_wrap().items_center().gap_1p5();
        for (idx, ff) in self.setup.flowfacts.iter().enumerate() {
            let fname = Path::new(ff)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(ff)
                .to_string();
            ff_pills = ff_pills.child(
                Button::new(SharedString::from(format!("ff-rm-{idx}")))
                    .xsmall()
                    .outline()
                    .label(format!("{fname} x"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if idx < this.setup.flowfacts.len() {
                            this.setup.flowfacts.remove(idx);
                            this.config_dirty = true;
                            cx.notify();
                        }
                    })),
            );
        }

        root = root.child(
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
                                .child("Target Hardware & WCET Solver Setup"),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .child(
                                    Button::new("hw-mode-managed")
                                        .xsmall()
                                        .with_variant(if is_managed {
                                            ButtonVariant::Primary
                                        } else {
                                            ButtonVariant::Ghost
                                        })
                                        .label("Visual Configurator (Auto-staged)")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.setup.mode = HardwareConfigMode::Managed;
                                            this.config_dirty = true;
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("hw-mode-ext")
                                        .xsmall()
                                        .with_variant(if !is_managed {
                                            ButtonVariant::Primary
                                        } else {
                                            ButtonVariant::Ghost
                                        })
                                        .label("External / Bundled .toml Profile")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.setup.mode = HardwareConfigMode::External;
                                            this.config_dirty = true;
                                            cx.notify();
                                        })),
                                ),
                        ),
                )
                .when(is_managed, |this| {
                    this.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme::text_muted())
                                    .child("Target CPU Timing Model"),
                            )
                            .child(cpu_chips)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme::text_secondary())
                                            .child("Core Clock (MHz):"),
                                    )
                                    .child(div().w(px(110.0)).child(Input::new(&self.core_mhz_input).xsmall())),
                            ),
                    )
                })
                .when(!is_managed, |this| {
                    this.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme::text_muted())
                                    .child("Board Profile (.toml)"),
                            )
                            .child(ext_profiles_row)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        Button::new("ext-browse")
                                            .xsmall()
                                            .outline()
                                            .label("Browse .toml File...")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                if let Some(p) = rfd::FileDialog::new()
                                                    .set_title("Select Board Profile (.toml)")
                                                    .add_filter("TOML", &["toml"])
                                                    .pick_file()
                                                {
                                                    this.setup.external_profile_path =
                                                        p.display().to_string();
                                                    this.config_dirty = true;
                                                    cx.notify();
                                                }
                                            })),
                                    )
                                    .child(
                                        Button::new("ext-reload")
                                            .xsmall()
                                            .ghost()
                                            .label("Reload Profiles")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.profiles =
                                                    list_binary_profiles().unwrap_or_default();
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    )
                })
                .child(
                    div()
                        .pt_2()
                        .border_t_1()
                        .border_color(theme::border_subtle())
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme::text_secondary())
                                .child("WCET Path Solver:"),
                        )
                        .child(
                            Button::new("solver-lp")
                                .xsmall()
                                .with_variant(if self.setup.path_analysis != "ipet" && !self.setup.require_safe {
                                    ButtonVariant::Primary
                                } else {
                                    ButtonVariant::Ghost
                                })
                                .label("CFG Longest Path")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.setup.path_analysis = "longest-path".to_string();
                                    this.setup.require_safe = false;
                                    this.config_dirty = true;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("solver-ipet")
                                .xsmall()
                                .with_variant(if self.setup.path_analysis == "ipet" || self.setup.require_safe {
                                    ButtonVariant::Primary
                                } else {
                                    ButtonVariant::Ghost
                                })
                                .label("IPET / ILP (microlp)")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.setup.path_analysis = "ipet".to_string();
                                    this.config_dirty = true;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("solver-safe")
                                .xsmall()
                                .with_variant(if self.setup.require_safe {
                                    ButtonVariant::Primary
                                } else {
                                    ButtonVariant::Secondary
                                })
                                .label(if self.setup.require_safe {
                                    "[x] Require Safe Upper Bounds (--require-safe)"
                                } else {
                                    "[ ] Require Safe Upper Bounds (--require-safe)"
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.setup.require_safe = !this.setup.require_safe;
                                    if this.setup.require_safe {
                                        this.setup.path_analysis = "ipet".to_string();
                                    }
                                    this.config_dirty = true;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("attach-ff")
                                .xsmall()
                                .outline()
                                .label("Attach Flow Facts (.ff/.ffx)")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(p) = rfd::FileDialog::new()
                                        .set_title("Attach Flow Facts")
                                        .add_filter("Flow Facts", &["ff", "ffx", "f4", "txt"])
                                        .pick_file()
                                    {
                                        let s = p.display().to_string();
                                        if !this.setup.flowfacts.contains(&s) {
                                            this.setup.flowfacts.push(s);
                                            this.config_dirty = true;
                                            cx.notify();
                                        }
                                    }
                                })),
                        )
                        .child(ff_pills),
                ),
        );

        // Card 3: Loop Iteration Bounds (Always Visible)
        let mut lb_pills = div().flex().flex_wrap().gap_1p5();
        for (idx, lb) in self.setup.loop_bounds.iter().enumerate() {
            lb_pills = lb_pills.child(
                Button::new(SharedString::from(format!("lb-rm-{idx}")))
                    .xsmall()
                    .outline()
                    .label(format!("{} -> max {}x  [x]", lb.header, lb.bound))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if idx < this.setup.loop_bounds.len() {
                            this.setup.loop_bounds.remove(idx);
                            this.config_dirty = true;
                            cx.notify();
                        }
                    })),
            );
        }

        root = root.child(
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
                        .child("Loop Iteration Bounds"),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme::text_secondary())
                                .child("Default loop bound:"),
                        )
                        .child(
                            div()
                                .w(px(80.0))
                                .child(Input::new(&self.default_loop_input).xsmall()),
                        )
                        .child(
                            Button::new("lb-nonterm")
                                .xsmall()
                                .with_variant(if self.setup.bound_nonterminating {
                                    ButtonVariant::Primary
                                } else {
                                    ButtonVariant::Secondary
                                })
                                .label(if self.setup.bound_nonterminating {
                                    "[x] Cap non-terminating RTOS superloops (single activation)"
                                } else {
                                    "[ ] Cap non-terminating RTOS superloops"
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.setup.bound_nonterminating =
                                        !this.setup.bound_nonterminating;
                                    this.config_dirty = true;
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .w(px(285.0))
                                .child(Input::new(&self.loop_addr_input).xsmall()),
                        )
                        .child(
                            div()
                                .w(px(90.0))
                                .child(Input::new(&self.loop_bound_input).xsmall()),
                        )
                        .child(
                            Button::new("lb-add")
                                .xsmall()
                                .outline()
                                .label("Add Per-Loop Bound")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    let hdr = this.loop_addr_input.read(cx).value().trim().to_string();
                                    let bnd = this
                                        .loop_bound_input
                                        .read(cx)
                                        .value()
                                        .trim()
                                        .parse::<u32>()
                                        .unwrap_or(16)
                                        .max(1);
                                    if !hdr.is_empty() {
                                        let norm = binary::normalize_hex_address(&hdr);
                                        if let Some(ex) = this
                                            .setup
                                            .loop_bounds
                                            .iter_mut()
                                            .find(|r| r.header.eq_ignore_ascii_case(&norm))
                                        {
                                            ex.bound = bnd;
                                        } else {
                                            this.setup.loop_bounds.push(LoopBoundRow {
                                                header: norm,
                                                bound: bnd,
                                            });
                                        }
                                        this.setup.enable_wcet = true;
                                        this.config_dirty = true;
                                        this.loop_addr_input.update(cx, |i, cx| {
                                            i.set_value("", window, cx);
                                        });
                                        cx.notify();
                                    }
                                })),
                        ),
                )
                .when(!self.setup.loop_bounds.is_empty(), |this| this.child(lb_pills)),
        );

        // Card 4: Managed Microarchitecture & Memory Regions
        if is_managed {
            let mut regions_table = div().flex().flex_col().gap_1p5();
            for (ri, r) in self.setup.regions.iter().enumerate() {
                regions_table = regions_table.child(
                    div()
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .bg(theme::bg_elevated())
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .text_xs()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .child(
                                    div()
                                        .w(px(80.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme::text_primary())
                                        .child(r.name.clone()),
                                )
                                .child(
                                    div()
                                        .w(px(70.0))
                                        .text_color(theme::accent_cyan())
                                        .child(r.kind.clone()),
                                )
                                .child(
                                    div()
                                        .text_color(theme::text_secondary())
                                        .child(format!("{} (+{})", r.start, r.size)),
                                )
                                .child(
                                    div()
                                        .text_color(theme::text_muted())
                                        .child(format!(
                                            "wait F/R/W: {}/{}/{}",
                                            r.fetch_wait, r.read_wait, r.write_wait
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    Button::new(SharedString::from(format!("reg-fw-{ri}")))
                                        .xsmall()
                                        .ghost()
                                        .label("Fetch+1")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(reg) = this.setup.regions.get_mut(ri) {
                                                reg.fetch_wait = (reg.fetch_wait + 1) % 8;
                                                this.config_dirty = true;
                                                cx.notify();
                                            }
                                        })),
                                )
                                .child(
                                    Button::new(SharedString::from(format!("reg-del-{ri}")))
                                        .xsmall()
                                        .ghost()
                                        .label("Remove")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if ri < this.setup.regions.len() {
                                                this.setup.regions.remove(ri);
                                                this.config_dirty = true;
                                                cx.notify();
                                            }
                                        })),
                                ),
                        ),
                );
            }

            let br_models = ["none", "btfn", "bimodal", "static-not-taken", "static-taken"];
            let mut br_row = div().flex().flex_wrap().items_center().gap_1p5();
            br_row = br_row.child(
                div()
                    .text_xs()
                    .text_color(theme::text_secondary())
                    .child("Branch Predictor:"),
            );
            for bm in br_models {
                let active = self.setup.branch_model == bm;
                br_row = br_row.child(
                    Button::new(SharedString::from(format!("br-{bm}")))
                        .xsmall()
                        .with_variant(if active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Ghost
                        })
                        .label(bm)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.setup.branch_model = bm.to_string();
                            this.config_dirty = true;
                            cx.notify();
                        })),
                );
            }

            root = root.child(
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
                            .child("Microarchitecture Modules & Memory Map"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("mod-wcet")
                                    .xsmall()
                                    .with_variant(if self.setup.enable_wcet {
                                        ButtonVariant::Primary
                                    } else {
                                        ButtonVariant::Secondary
                                    })
                                    .label(if self.setup.enable_wcet {
                                        "[x] Entry WCET ([wcet])"
                                    } else {
                                        "[ ] Entry WCET ([wcet])"
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.setup.enable_wcet = !this.setup.enable_wcet;
                                        this.config_dirty = true;
                                        cx.notify();
                                    })),
                            )
                            .when(self.setup.cpu == "cortex-m4", |this| {
                                this.child(
                                    Button::new("mod-pipe")
                                        .xsmall()
                                        .with_variant(if self.setup.enable_pipeline {
                                            ButtonVariant::Primary
                                        } else {
                                            ButtonVariant::Secondary
                                        })
                                        .label(if self.setup.enable_pipeline {
                                            "[x] Cortex-M4 Pipeline"
                                        } else {
                                            "[ ] Cortex-M4 Pipeline"
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.setup.enable_pipeline = !this.setup.enable_pipeline;
                                            this.config_dirty = true;
                                            cx.notify();
                                        })),
                                )
                            })
                            .child(
                                Button::new("mod-icache")
                                    .xsmall()
                                    .with_variant(if self.setup.enable_icache {
                                        ButtonVariant::Primary
                                    } else {
                                        ButtonVariant::Secondary
                                    })
                                    .label(if self.setup.enable_icache {
                                        format!(
                                            "[x] I-Cache ({} KB, +{} cy)",
                                            self.setup.icache_size / 1024,
                                            self.setup.icache_penalty
                                        )
                                    } else {
                                        "[ ] LRU I-Cache".to_string()
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.setup.enable_icache = !this.setup.enable_icache;
                                        this.config_dirty = true;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("mod-dcache")
                                    .xsmall()
                                    .with_variant(if self.setup.enable_dcache {
                                        ButtonVariant::Primary
                                    } else {
                                        ButtonVariant::Secondary
                                    })
                                    .label(if self.setup.enable_dcache {
                                        format!(
                                            "[x] D-Cache ({} KB, +{} cy)",
                                            self.setup.dcache_size / 1024,
                                            self.setup.dcache_penalty
                                        )
                                    } else {
                                        "[ ] LRU D-Cache".to_string()
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.setup.enable_dcache = !this.setup.enable_dcache;
                                        this.config_dirty = true;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("mod-mc")
                                    .xsmall()
                                    .with_variant(if self.setup.enable_multicore {
                                        ButtonVariant::Primary
                                    } else {
                                        ButtonVariant::Secondary
                                    })
                                    .label(if self.setup.enable_multicore {
                                        format!(
                                            "[x] Multicore Bus ({} cores, c{})",
                                            self.setup.mc_cores, self.setup.mc_core_id
                                        )
                                    } else {
                                        "[ ] Multicore Bus Interference".to_string()
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.setup.enable_multicore = !this.setup.enable_multicore;
                                        this.config_dirty = true;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(br_row)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::text_secondary())
                                    .child("Memory Regions & Wait States"),
                            )
                            .child(
                                Button::new("reg-add")
                                    .xsmall()
                                    .outline()
                                    .label("Add Memory Region")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let idx = this.setup.regions.len() + 1;
                                        this.setup.regions.push(MemoryRegionRow {
                                            name: format!("region_{idx}"),
                                            kind: "ram".to_string(),
                                            start: "0x20080000".to_string(),
                                            size: "0x00040000".to_string(),
                                            executable: false,
                                            fetch_wait: 0,
                                            read_wait: 0,
                                            write_wait: 0,
                                        });
                                        this.config_dirty = true;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(regions_table),
            );
        }

        // Card 5: Advanced Instruction Coverage, Overrides & Pass Plan
        let mut ov_pills = div().flex().flex_wrap().gap_1p5();
        for (idx, ov) in self.setup.instruction_overrides.iter().enumerate() {
            ov_pills = ov_pills.child(
                Button::new(SharedString::from(format!("ov-rm-{idx}")))
                    .xsmall()
                    .outline()
                    .label(format!(
                        "{}:{} = [{}..{}] cy  [x]",
                        ov.kind, ov.selector, ov.min, ov.max
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if idx < this.setup.instruction_overrides.len() {
                            this.setup.instruction_overrides.remove(idx);
                            this.config_dirty = true;
                            cx.notify();
                        }
                    })),
            );
        }

        root = root.child(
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
                            Button::new("toggle-overrides")
                                .xsmall()
                                .ghost()
                                .label(if self.show_overrides {
                                    "v Instruction Coverage & Custom Cycle Overrides"
                                } else {
                                    "> Instruction Coverage & Custom Cycle Overrides"
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.show_overrides = !this.show_overrides;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("btn-pass-plan")
                                .xsmall()
                                .ghost()
                                .label("Inspect Active elf2tdg Pass Plan")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.show_pass_plan = !this.show_pass_plan;
                                    if this.show_pass_plan {
                                        let bp = this.options.board_profile.clone();
                                        cx.spawn(async move |this, cx| {
                                            let res = cx
                                                .background_spawn(async move {
                                                    binary::list_passes(bp.as_deref())
                                                })
                                                .await;
                                            let _ = this.update(cx, |v, cx| {
                                                v.pass_plan_output = Some(match res {
                                                    Ok(t) => t,
                                                    Err(e) => format!("Error: {e}"),
                                                });
                                                cx.notify();
                                            });
                                        })
                                        .detach();
                                    }
                                    cx.notify();
                                })),
                        ),
                )
                .when(self.show_overrides, |this| {
                    let cov = self.workflow.as_ref().map(|w| &w.coverage);
                    let mut class_bars = div().flex().flex_wrap().gap_1p5();
                    if let Some(c) = cov {
                        for item in c.classes.iter().take(10) {
                            let cls = item.get("class").and_then(Value::as_str).unwrap_or("other");
                            let cnt = item.get("count").and_then(Value::as_u64).unwrap_or(0);
                            class_bars = class_bars.child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded_sm()
                                    .bg(theme::bg_elevated())
                                    .text_xs()
                                    .text_color(theme::text_secondary())
                                    .child(format!("{cls}: {cnt}")),
                            );
                        }
                    }
                    let mut cls_quick = div().flex().flex_wrap().gap_1();
                    for cls in INSTRUCTION_CLASSES {
                        cls_quick = cls_quick.child(
                            Button::new(SharedString::from(format!("icls-{cls}")))
                                .xsmall()
                                .ghost()
                                .label(cls)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.ov_kind_mnemonic = false;
                                    this.ov_selector_input.update(cx, |i, cx| {
                                        i.set_value(cls, window, cx);
                                    });
                                    cx.notify();
                                })),
                        );
                    }
                    this.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .when_some(cov, |d, c| {
                                d.child(
                                    div()
                                        .text_xs()
                                        .text_color(theme::text_secondary())
                                        .child(format!(
                                            "Static instructions: {} · Active classes: {} · Fallback mnemonics: {}",
                                            c.total_instructions,
                                            c.classes.len(),
                                            c.unknown_mnemonics
                                        )),
                                )
                                .child(class_bars)
                            })
                            .child(cls_quick)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        Button::new("ov-kind")
                                            .xsmall()
                                            .outline()
                                            .label(if self.ov_kind_mnemonic {
                                                "Kind: Mnemonic"
                                            } else {
                                                "Kind: Class"
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.ov_kind_mnemonic = !this.ov_kind_mnemonic;
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div()
                                            .w(px(200.0))
                                            .child(Input::new(&self.ov_selector_input).xsmall()),
                                    )
                                    .child(
                                        div()
                                            .w(px(70.0))
                                            .child(Input::new(&self.ov_min_input).xsmall()),
                                    )
                                    .child(
                                        div()
                                            .w(px(70.0))
                                            .child(Input::new(&self.ov_max_input).xsmall()),
                                    )
                                    .child(
                                        Button::new("ov-add")
                                            .xsmall()
                                            .outline()
                                            .label("Add Cycle Override")
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                let sel = this
                                                    .ov_selector_input
                                                    .read(cx)
                                                    .value()
                                                    .trim()
                                                    .to_ascii_lowercase();
                                                if sel.is_empty() {
                                                    return;
                                                }
                                                let lo = this
                                                    .ov_min_input
                                                    .read(cx)
                                                    .value()
                                                    .trim()
                                                    .parse::<u32>()
                                                    .unwrap_or(1);
                                                let hi = this
                                                    .ov_max_input
                                                    .read(cx)
                                                    .value()
                                                    .trim()
                                                    .parse::<u32>()
                                                    .unwrap_or(lo)
                                                    .max(lo);
                                                this.setup.instruction_overrides.push(
                                                    InstructionCostOverride {
                                                        kind: if this.ov_kind_mnemonic {
                                                            "mnemonic".to_string()
                                                        } else {
                                                            "class".to_string()
                                                        },
                                                        selector: sel,
                                                        min: lo,
                                                        max: hi,
                                                    },
                                                );
                                                this.config_dirty = true;
                                                this.ov_selector_input.update(cx, |i, cx| {
                                                    i.set_value("", window, cx);
                                                });
                                                cx.notify();
                                            })),
                                    ),
                            )
                            .child(ov_pills),
                    )
                })
                .when(self.show_pass_plan, |this| {
                    this.child(
                        div()
                            .p_2p5()
                            .rounded_md()
                            .bg(theme::bg_canvas())
                            .border_1()
                            .border_color(theme::border_subtle())
                            .text_xs()
                            .text_color(theme::text_secondary())
                            .child(
                                self.pass_plan_output
                                    .clone()
                                    .unwrap_or_else(|| "Loading pass plan...".to_string()),
                            ),
                    )
                }),
        );

        root.into_any_element()
    }

    fn render_step2_code(&self, cx: &mut Context<Self>) -> AnyElement {
        let tabs = [
            (BinaryCodeTab::Overview, "Overview"),
            (BinaryCodeTab::Functions, "Functions"),
            (BinaryCodeTab::Cfg, "CFG & Disassembly"),
            (BinaryCodeTab::MemoryMap, "Memory Map"),
            (BinaryCodeTab::ReportInspector, "Report Inspector"),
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
                        let active = self.code_tab == tab;
                        Button::new(SharedString::from(format!("code-tab-{}", tab as usize)))
                            .xsmall()
                            .with_variant(if active {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Ghost
                            })
                            .label(lbl)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.code_tab = tab;
                                if tab == BinaryCodeTab::Cfg {
                                    this.ensure_default_cfg_loaded(cx);
                                }
                                cx.notify();
                            }))
                    })),
            )
            .when(self.code_tab == BinaryCodeTab::ReportInspector, |this| {
                this.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child(
                            Button::new("ri-all-fns")
                                .xsmall()
                                .outline()
                                .label(if self.text_report_all_fns {
                                    "Scope: All Functions"
                                } else {
                                    "Scope: Primary Functions"
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let next = !this.text_report_all_fns;
                                    this.regenerate_text_report(next, cx);
                                })),
                        ),
                )
            });

        let body: AnyElement = match self.code_tab {
            BinaryCodeTab::Overview => self.render_code_overview(cx),
            BinaryCodeTab::Functions => self.render_code_functions(cx),
            BinaryCodeTab::Cfg => self.render_code_cfg(cx),
            BinaryCodeTab::MemoryMap => self.render_code_memory_map(),
            BinaryCodeTab::ReportInspector => self.report_inspector.clone().into_any_element(),
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .child(tab_bar)
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }

    fn render_code_overview(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(wf) = &self.workflow else {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(theme::text_muted())
                .child("Open an ELF binary to inspect image layout, functions, and control flow.")
                .into_any_element();
        };

        let arch = wf.image.get("arch").and_then(Value::as_str).unwrap_or("-");
        let entry = wf.image.get("entry").and_then(Value::as_str).unwrap_or("-");
        let kind = wf.image.get("kind").and_then(Value::as_str).unwrap_or("ELF");
        let has_debug = wf
            .image
            .get("has_debug_info")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let has_syms = wf
            .image
            .get("has_symbols")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let cpu = self
            .active_cpu_label()
            .unwrap_or_else(|| "No CPU timing model selected".to_string());
        let profile_id = wf
            .analysis
            .profile
            .get("board_profile_id")
            .and_then(Value::as_str)
            .unwrap_or("Built-in instruction table only");

        // Heaviest single basic blocks
        let mut heaviest: Vec<&Value> = wf.function_rows.iter().collect();
        heaviest.sort_by(|a, b| {
            let ca = a.get("cycles_max").and_then(Value::as_f64).unwrap_or(0.0);
            let cb = b.get("cycles_max").and_then(Value::as_f64).unwrap_or(0.0);
            cb.total_cmp(&ca)
        });

        let mut roots_rows = div().flex().flex_col().gap_1();
        for (idx, r) in wf.roots.iter().enumerate() {
            let name = r
                .get("name")
                .or_else(|| r.get("function"))
                .and_then(Value::as_str)
                .unwrap_or("-")
                .to_string();
            let sel = r
                .get("function")
                .or_else(|| r.get("name"))
                .and_then(Value::as_str)
                .unwrap_or(&name)
                .to_string();
            let rkind = r.get("kind").and_then(Value::as_str).unwrap_or("root");
            let conf = r.get("confidence").and_then(Value::as_str).unwrap_or("-");
            roots_rows = roots_rows.child(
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
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .w(px(220.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::text_primary())
                                    .truncate()
                                    .child(name),
                            )
                            .child(
                                div()
                                    .w(px(90.0))
                                    .text_color(theme::accent_cyan())
                                    .child(rkind.to_string()),
                            )
                            .child(
                                div()
                                    .text_color(theme::text_muted())
                                    .child(format!("confidence: {conf}")),
                            ),
                    )
                    .child(
                        Button::new(SharedString::from(format!("ov-root-cfg-{idx}")))
                            .xsmall()
                            .outline()
                            .label("Inspect CFG")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_function_cfg(sel.clone(), None, cx);
                            })),
                    ),
            );
        }

        let mut heavy_rows = div().flex().flex_col().gap_1();
        for (idx, f) in heaviest.iter().take(10).enumerate() {
            let fname = f
                .get("demangled_name")
                .or_else(|| f.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("-")
                .to_string();
            let sel = f
                .get("name")
                .or_else(|| f.get("id"))
                .and_then(Value::as_str)
                .unwrap_or(&fname)
                .to_string();
            let addr = f.get("address").and_then(Value::as_str).unwrap_or("-");
            let blocks = f.get("blocks").and_then(Value::as_u64).unwrap_or(0);
            let cy = f
                .get("cycles_max")
                .and_then(Value::as_f64)
                .map(|c| format!("{c:.0} cy"))
                .unwrap_or_else(|| "-".to_string());
            heavy_rows = heavy_rows.child(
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
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .w(px(240.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::text_primary())
                                    .truncate()
                                    .child(fname),
                            )
                            .child(
                                div()
                                    .w(px(95.0))
                                    .text_color(theme::text_muted())
                                    .child(addr.to_string()),
                            )
                            .child(
                                div()
                                    .w(px(70.0))
                                    .text_color(theme::text_secondary())
                                    .child(format!("{blocks} blk")),
                            )
                            .child(
                                div()
                                    .w(px(80.0))
                                    .text_color(theme::accent_amber())
                                    .child(cy),
                            ),
                    )
                    .child(
                        Button::new(SharedString::from(format!("ov-heavy-cfg-{idx}")))
                            .xsmall()
                            .ghost()
                            .label("Open CFG")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_function_cfg(sel.clone(), None, cx);
                            })),
                    ),
            );
        }

        div()
            .id("elf-overview-scroll")
            .size_full()
            .min_w_0()
            .overflow_y_scroll()
            .overflow_x_hidden()
            .p_4()
            .flex()
            .flex_col()
            .gap_4()
            .when(!has_debug, |this| {
                this.child(
                    div()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .bg(theme::tint_amber())
                        .border_1()
                        .border_color(theme::accent_amber())
                        .text_xs()
                        .text_color(theme::accent_amber())
                        .child("Note: DWARF debug info is absent from this ELF binary; disassembly remains available without source file:line annotations."),
                )
            })
            .child(
                div()
                    .w_full()
                    .grid()
                    .grid_cols(3)
                    .gap_3()
                    .child(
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
                            .text_xs()
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme::accent_cyan())
                                    .child("FIRMWARE IMAGE"),
                            )
                            .child(kv_line("Architecture", arch))
                            .child(kv_line("Entry address", entry))
                            .child(kv_line("Format", kind))
                            .child(kv_line(
                                "Symbols / DWARF",
                                &format!(
                                    "{} / {}",
                                    if has_syms { "Present" } else { "Missing" },
                                    if has_debug { "Present" } else { "Absent" }
                                ),
                            ))
                            .child(kv_line("File size", &format!("{} KB", wf.file_size / 1024))),
                    )
                    .child(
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
                            .text_xs()
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme::accent_teal())
                                    .child("ACTIVE HARDWARE TIMING MODEL"),
                            )
                            .child(kv_line("Target core", &cpu))
                            .child(kv_line("Core clock", &format!("{:.0} MHz", self.setup.core_mhz)))
                            .child(kv_line("Board profile", profile_id))
                            .child(
                                div().pt_1().child(
                                    Button::new("ov-cfg-cpu")
                                        .xsmall()
                                        .outline()
                                        .label("Configure Target CPU in Step 1")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.step = BinaryStep::Hardware;
                                            cx.notify();
                                        })),
                                ),
                            ),
                    )
                    .child(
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
                            .text_xs()
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme::accent_violet())
                                    .child("RECOVERED PROGRAM STRUCTURE"),
                            )
                            .child(kv_line("Functions", &wf.functions.to_string()))
                            .child(kv_line("Basic blocks", &wf.blocks.to_string()))
                            .child(kv_line("Call sites", &wf.calls.to_string()))
                            .child(kv_line("Execution roots", &wf.roots.len().to_string()))
                            .child(kv_line(
                                "Concurrency / Diagnostics",
                                &format!("{} / {}", wf.concurrency.len(), wf.diagnostics),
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
                                    .child(format!(
                                        "Recovered Execution Roots ({})",
                                        wf.roots.len()
                                    )),
                            )
                            .child(
                                Button::new("ov-go-step3")
                                    .xsmall()
                                    .with_variant(ButtonVariant::Primary)
                                    .label("Go to Step 3: Entry-Point WCET ->")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.step = BinaryStep::Timing;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(roots_rows),
            )
            .when(!wf.concurrency.is_empty(), |this| {
                let mut conc_rows = div().flex().flex_col().gap_1();
                if self.show_concurrency_list {
                    for ev in wf.concurrency.iter().take(50) {
                        let prim = ev.get("kind").or_else(|| ev.get("primitive")).and_then(Value::as_str).unwrap_or("event");
                        let api = ev.get("api").and_then(Value::as_str).unwrap_or("-");
                        let site = ev.get("site").or_else(|| ev.get("address")).and_then(Value::as_str).unwrap_or("-");
                        let target = ev.get("target").or_else(|| ev.get("lock")).and_then(Value::as_str).unwrap_or("-");
                        conc_rows = conc_rows.child(
                            div()
                                .px_2()
                                .py_0p5()
                                .rounded_sm()
                                .bg(theme::bg_elevated())
                                .text_xs()
                                .text_color(theme::text_secondary())
                                .child(format!("{prim} · api={api} · site={site} · target={target}")),
                        );
                    }
                }
                this.child(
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
                            Button::new("ov-conc-toggle")
                                .xsmall()
                                .ghost()
                                .label(format!(
                                    "{} Recovered Concurrency & Lock Call Sites ({})",
                                    if self.show_concurrency_list { "v" } else { ">" },
                                    wf.concurrency.len()
                                ))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.show_concurrency_list = !this.show_concurrency_list;
                                    cx.notify();
                                })),
                        )
                        .when(self.show_concurrency_list, |d| d.child(conc_rows)),
                )
            })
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
                            .child("Heaviest Basic Blocks (Top 10 by Max Block Cycles)"),
                    )
                    .child(heavy_rows),
            )
            .into_any_element()
    }

    fn render_code_functions(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(wf) = &self.workflow else {
            return div().into_any_element();
        };
        let q = self.fn_query.trim().to_ascii_lowercase();
        let filtered: Vec<&Value> = wf
            .function_rows
            .iter()
            .filter(|f| {
                if !self.fn_kind_filter.is_empty() {
                    let k = f.get("kind").and_then(Value::as_str).unwrap_or("");
                    if k != self.fn_kind_filter {
                        return false;
                    }
                }
                if q.is_empty() {
                    return true;
                }
                let hay = format!(
                    "{} {} {}",
                    f.get("name").and_then(Value::as_str).unwrap_or(""),
                    f.get("demangled_name").and_then(Value::as_str).unwrap_or(""),
                    f.get("address").and_then(Value::as_str).unwrap_or("")
                )
                .to_ascii_lowercase();
                hay.contains(&q)
            })
            .collect();

        let mut rows = div().flex().flex_col().gap_1();
        for (idx, f) in filtered.iter().take(250).enumerate() {
            let name = f
                .get("demangled_name")
                .or_else(|| f.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("-")
                .to_string();
            let sel = f
                .get("name")
                .or_else(|| f.get("id"))
                .and_then(Value::as_str)
                .unwrap_or(&name)
                .to_string();
            let addr = f.get("address").and_then(Value::as_str).unwrap_or("-");
            let kind = f.get("kind").and_then(Value::as_str).unwrap_or("-");
            let size = f.get("size").and_then(Value::as_u64).unwrap_or(0);
            let blocks = f.get("blocks").and_then(Value::as_u64).unwrap_or(0);
            let calls = f.get("calls").and_then(Value::as_u64).unwrap_or(0);
            let cy = f
                .get("cycles_max")
                .and_then(Value::as_f64)
                .map(|c| format!("{c:.0} cy"))
                .unwrap_or_else(|| "-".to_string());

            rows = rows.child(
                div()
                    .px_2p5()
                    .py_1()
                    .rounded_sm()
                    .bg(if idx % 2 == 0 {
                        theme::bg_panel()
                    } else {
                        theme::bg_elevated()
                    })
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::text_primary())
                            .child(name),
                    )
                    .child(div().w(px(95.0)).text_color(theme::text_muted()).child(addr.to_string()))
                    .child(div().w(px(80.0)).text_color(theme::accent_cyan()).child(kind.to_string()))
                    .child(div().w(px(64.0)).text_color(theme::text_secondary()).child(format!("{size} B")))
                    .child(div().w(px(60.0)).text_color(theme::text_secondary()).child(format!("{blocks} blk")))
                    .child(div().w(px(60.0)).text_color(theme::text_secondary()).child(format!("{calls} call")))
                    .child(div().w(px(74.0)).text_color(theme::accent_amber()).child(cy))
                    .child(
                        Button::new(SharedString::from(format!("fn-cfg-{idx}")))
                            .xsmall()
                            .outline()
                            .label("Open CFG")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_function_cfg(sel.clone(), None, cx);
                            })),
                    ),
            );
        }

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
                    .gap_3()
                    .child(
                        div()
                            .w(px(360.0))
                            .child(Input::new(&self.fn_search_input).cleanable(true).xsmall()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme::text_secondary())
                            .child(format!(
                                "Showing {} / {} functions",
                                filtered.len().min(250),
                                wf.function_rows.len()
                            )),
                    ),
            )
            .child(
                div()
                    .id("elf-fns-scroll")
                    .flex_1()
                    .min_w_0()
                    .w_full()
                    .overflow_y_scroll()
                    .overflow_x_hidden()
                    .child(rows),
            )
            .into_any_element()
    }

    fn render_code_cfg(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(cfg) = &self.active_fn_cfg else {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(theme::text_muted())
                .child("Select a function from Overview or Functions to inspect its CFG and disassembly.")
                .into_any_element();
        };

        let header = div()
            .px_4()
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
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::text_primary())
                            .child(format!("{} @ {}", cfg.name, cfg.address)),
                    )
                    .child(
                        div()
                            .text_color(theme::text_secondary())
                            .child(format!(
                                "{} blocks · {} edges",
                                cfg.blocks.len(),
                                cfg.edges.len()
                            )),
                    )
                    .when_some(self.highlighted_wcet_label.clone(), |this, lbl| {
                        this.child(
                            div()
                                .px_2()
                                .py_0p5()
                                .rounded_sm()
                                .bg(theme::tint_amber())
                                .text_color(theme::accent_amber())
                                .child(format!("WCET Path: {lbl}")),
                        )
                        .child(
                            Button::new("cfg-clear-hl")
                                .xsmall()
                                .ghost()
                                .label("Clear Highlight")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.highlighted_wcet_blocks.clear();
                                    this.highlighted_wcet_label = None;
                                    cx.notify();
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
                        Button::new("cfg-mode-graph")
                            .xsmall()
                            .with_variant(if !self.cfg_linear_mode {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Ghost
                            })
                            .label("Interactive CFG")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.cfg_linear_mode = false;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("cfg-mode-asm")
                            .xsmall()
                            .with_variant(if self.cfg_linear_mode {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Ghost
                            })
                            .label("Linear Assembly")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.cfg_linear_mode = true;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("cfg-reload")
                            .xsmall()
                            .outline()
                            .label("Reload Function")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(sel) = this.active_fn_selector.clone() {
                                    this.uses_stored_run = false;
                                    this.open_function_cfg(sel, None, cx);
                                }
                            })),
                    ),
            );

        if self.cfg_linear_mode {
            let mut text = String::new();
            text.push_str(&format!("; {} @ {} ({} bytes)\n\n", cfg.name, cfg.address, cfg.size));
            for blk in &cfg.blocks {
                let bid = blk.get("id").and_then(Value::as_str).unwrap_or("bb");
                let baddr = blk.get("address").and_then(Value::as_str).unwrap_or("");
                let term = blk.get("terminator").and_then(Value::as_str).unwrap_or("");
                text.push_str(&format!("{bid} ({baddr}) [{term}]:\n"));
                if let Some(insns) = blk.get("instructions").and_then(Value::as_array) {
                    for ins in insns {
                        let ia = ins.get("address").and_then(Value::as_str).unwrap_or("");
                        let it = ins
                            .get("text")
                            .and_then(Value::as_str)
                            .map(str::to_string)
                            .unwrap_or_else(|| {
                                format!(
                                    "{} {}",
                                    ins.get("mnemonic").and_then(Value::as_str).unwrap_or(""),
                                    ins.get("operands").and_then(Value::as_str).unwrap_or("")
                                )
                            });
                        text.push_str(&format!("  {ia:<12} {it}\n"));
                    }
                }
                text.push('\n');
            }
            return div()
                .size_full()
                .flex()
                .flex_col()
                .child(header)
                .child(
                    div()
                        .id("cfg-linear-scroll")
                        .flex_1()
                        .overflow_y_scroll()
                        .p_4()
                        .text_xs()
                        .text_color(theme::text_primary())
                        .child(text),
                )
                .into_any_element();
        }

        // Compute layered BFS layout for blocks
        let (positions, block_rects) = compute_cfg_layout(cfg);
        let entry_id = cfg.entry.clone().unwrap_or_default();
        let selected_id = self.selected_block_id.clone().unwrap_or_default();
        let hl = self.highlighted_wcet_blocks.clone();
        let zoom = self.cfg_zoom;
        let pan = self.cfg_pan;
        let edges_draw: Vec<(Point<f32>, Point<f32>, Rgba, bool)> = cfg
            .edges
            .iter()
            .filter_map(|e| {
                let f = e.get("from")?.as_str()?;
                let t = e.get("to")?.as_str()?;
                let &(fx, fy) = positions.get(f)?;
                let &(tx, ty) = positions.get(t)?;
                let kind = e.get("kind").and_then(Value::as_str).unwrap_or("fallthrough");
                let on_hl = hl.contains(f) && hl.contains(t);
                let col = if on_hl {
                    theme::accent_amber()
                } else {
                    match kind {
                        "call" => theme::accent_cyan(),
                        "branch" => theme::accent_violet(),
                        "return" => theme::accent_green(),
                        _ => theme::border_strong(),
                    }
                };
                Some((
                    point(fx + 95.0, fy + 62.0),
                    point(tx + 95.0, ty),
                    col,
                    on_hl,
                ))
            })
            .collect();

        // Interactive Canvas with GPU edges + clickable block cards
        let mut block_layer = div().size_full().relative();
        for blk in &cfg.blocks {
            let bid = blk
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("bb")
                .to_string();
            let Some(&(bx, by)) = positions.get(&bid) else {
                continue;
            };
            let sx = bx * zoom + f32::from(pan.x);
            let sy = by * zoom + f32::from(pan.y);
            let is_sel = bid == selected_id;
            let is_entry = bid == entry_id;
            let is_hl = hl.contains(&bid);
            let baddr = blk
                .get("address")
                .and_then(Value::as_str)
                .unwrap_or(&bid)
                .to_string();
            let term = blk
                .get("terminator")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let cy_lo = blk.pointer("/cycles/min").and_then(Value::as_f64);
            let cy_hi = blk.pointer("/cycles/max").and_then(Value::as_f64);
            let cy_str = match (cy_lo, cy_hi) {
                (Some(a), Some(b)) => format!("{a:.0}..{b:.0} cy"),
                _ => "-".to_string(),
            };
            let n_insn = blk
                .get("instructions")
                .and_then(Value::as_array)
                .map(|a| a.len())
                .unwrap_or(0);
            let loop_bnd = self
                .setup
                .loop_bounds
                .iter()
                .find(|l| l.header.eq_ignore_ascii_case(&baddr))
                .map(|l| l.bound);

            let bid_click = bid.clone();
            block_layer = block_layer.child(
                div()
                    .id(SharedString::from(format!("cfg-blk-{bid}")))
                    .absolute()
                    .left(px(sx))
                    .top(px(sy))
                    .w(px(190.0 * zoom))
                    .h(px(62.0 * zoom))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(if is_sel {
                        theme::bg_selected()
                    } else if is_hl {
                        theme::tint_amber()
                    } else {
                        theme::bg_panel()
                    })
                    .border_1()
                    .border_color(if is_sel {
                        theme::accent_cyan()
                    } else if is_hl {
                        theme::accent_amber()
                    } else if is_entry {
                        theme::accent_green()
                    } else {
                        theme::border_strong()
                    })
                    .flex()
                    .flex_col()
                    .justify_between()
                    .text_xs()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected_block_id = Some(bid_click.clone());
                        cx.notify();
                    }))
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
                                    .child(baddr),
                            )
                            .when(is_entry, |d| {
                                d.child(
                                    div()
                                        .px_1()
                                        .rounded_sm()
                                        .bg(theme::tint_green())
                                        .text_color(theme::accent_green())
                                        .child("ENTRY"),
                                )
                            })
                            .when_some(loop_bnd, |d, lb| {
                                d.child(
                                    div()
                                        .px_1()
                                        .rounded_sm()
                                        .bg(theme::tint_cyan())
                                        .text_color(theme::accent_cyan())
                                        .child(format!("x{lb}")),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_color(theme::text_secondary())
                            .child(cy_str)
                            .child(format!("{n_insn} insn · {term}")),
                    ),
            );
        }

        let _ = block_rects;
        let edge_canvas = canvas(
            |_bounds, _window, _cx| {},
            move |bounds, _, window, _cx| {
                for (p0, p1, col, bold) in &edges_draw {
                    let x0 = bounds.origin.x + px(p0.x * zoom + pan.x);
                    let y0 = bounds.origin.y + px(p0.y * zoom + pan.y);
                    let x1 = bounds.origin.x + px(p1.x * zoom + pan.x);
                    let y1 = bounds.origin.y + px(p1.y * zoom + pan.y);
                    let mut pb = PathBuilder::stroke(px(if *bold { 2.5 } else { 1.4 }));
                    pb.move_to(point(x0, y0));
                    let mid_y = (y0 + y1) * 0.5;
                    pb.cubic_bezier_to(point(x1, y1), point(x0, mid_y), point(x1, mid_y));
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, theme::hsla_from(*col));
                    }
                }
            },
        )
        .size_full();

        let cfg_pane = div()
            .id("cfg-canvas-wrap")
            .flex_1()
            .h_full()
            .overflow_hidden()
            .relative()
            .bg(theme::bg_canvas())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, _, _| {
                    this.cfg_dragging = true;
                    this.cfg_last_mouse = point(f32::from(ev.position.x), f32::from(ev.position.y));
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| {
                    this.cfg_dragging = false;
                }),
            )
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                if this.cfg_dragging {
                    let cur = point(f32::from(ev.position.x), f32::from(ev.position.y));
                    let dx = cur.x - this.cfg_last_mouse.x;
                    let dy = cur.y - this.cfg_last_mouse.y;
                    this.cfg_last_mouse = cur;
                    this.cfg_pan = point(this.cfg_pan.x + dx, this.cfg_pan.y + dy);
                    cx.notify();
                }
            }))
            .child(div().absolute().inset_0().child(edge_canvas))
            .child(div().absolute().inset_0().child(block_layer));

        // Right Selected Block Disassembly Inspector
        let selected_blk = cfg
            .blocks
            .iter()
            .find(|b| b.get("id").and_then(Value::as_str) == Some(selected_id.as_str()))
            .or_else(|| cfg.blocks.first());

        let mut ins_rows = div().flex().flex_col().gap_0p5();
        let mut outgoing_calls = div().flex().flex_wrap().gap_1p5();
        let mut blk_header_addr = String::new();
        let mut blk_meta = String::new();

        if let Some(blk) = selected_blk {
            blk_header_addr = blk
                .get("address")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let term = blk.get("terminator").and_then(Value::as_str).unwrap_or("-");
            let size = blk.get("size").and_then(Value::as_u64).unwrap_or(0);
            let cy_lo = blk.pointer("/cycles/min").and_then(Value::as_f64).unwrap_or(0.0);
            let cy_hi = blk.pointer("/cycles/max").and_then(Value::as_f64).unwrap_or(0.0);
            blk_meta = format!("{term} · {size} B · {cy_lo:.0}..{cy_hi:.0} cy");

            if let Some(insns) = blk.get("instructions").and_then(Value::as_array) {
                for ins in insns {
                    let ia = ins.get("address").and_then(Value::as_str).unwrap_or("");
                    let it = ins
                        .get("text")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                        .unwrap_or_else(|| {
                            format!(
                                "{} {}",
                                ins.get("mnemonic").and_then(Value::as_str).unwrap_or(""),
                                ins.get("operands").and_then(Value::as_str).unwrap_or("")
                            )
                        });
                    let src = ins.get("source").and_then(|s| {
                        let f = s.get("file").and_then(Value::as_str)?;
                        let l = s.get("line").and_then(Value::as_u64)?;
                        Some(format!("{f}:{l}"))
                    });
                    let col = if ins.get("is_call").and_then(Value::as_bool).unwrap_or(false) {
                        theme::accent_cyan()
                    } else if ins.get("is_return").and_then(Value::as_bool).unwrap_or(false) {
                        theme::accent_green()
                    } else if ins.get("is_jump").and_then(Value::as_bool).unwrap_or(false) {
                        theme::accent_violet()
                    } else {
                        theme::text_primary()
                    };
                    ins_rows = ins_rows.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .text_xs()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .w(px(78.0))
                                            .text_color(theme::text_muted())
                                            .child(ia.to_string()),
                                    )
                                    .child(div().text_color(col).child(it)),
                            )
                            .when_some(src, |d, s| {
                                d.child(
                                    div()
                                        .text_color(theme::text_muted())
                                        .truncate()
                                        .child(s),
                                )
                            }),
                    );
                }
            }
            if let Some(calls) = blk.get("calls").and_then(Value::as_array) {
                for (ci, c) in calls.iter().enumerate() {
                    if let Some(target) = c
                        .get("target_name")
                        .or_else(|| c.get("target_function"))
                        .or_else(|| c.get("target"))
                        .and_then(Value::as_str)
                    {
                        let t_owned = target.to_string();
                        outgoing_calls = outgoing_calls.child(
                            Button::new(SharedString::from(format!("blk-call-{ci}")))
                                .xsmall()
                                .outline()
                                .label(format!("-> {target}"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_function_cfg(t_owned.clone(), None, cx);
                                })),
                        );
                    }
                }
            }
        }

        let blk_addr_for_stage = blk_header_addr.clone();
        let inspector = div()
            .w(px(360.0))
            .flex_shrink_0()
            .h_full()
            .bg(theme::bg_panel())
            .border_l_1()
            .border_color(theme::border_subtle())
            .flex()
            .flex_col()
            .child(
                div()
                    .p_3()
                    .border_b_1()
                    .border_color(theme::border_subtle())
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::accent_cyan())
                            .child("SELECTED BASIC BLOCK DISASSEMBLY"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::text_primary())
                            .child(format!("{blk_header_addr}  ·  {blk_meta}")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div()
                                    .w(px(90.0))
                                    .child(Input::new(&self.block_loop_input).xsmall()),
                            )
                            .child(
                                Button::new("blk-stage-loop")
                                    .xsmall()
                                    .outline()
                                    .label("Stage Loop Bound")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if blk_addr_for_stage.is_empty() {
                                            return;
                                        }
                                        let bnd = this
                                            .block_loop_input
                                            .read(cx)
                                            .value()
                                            .trim()
                                            .parse::<u32>()
                                            .unwrap_or(16)
                                            .max(1);
                                        let norm = binary::normalize_hex_address(&blk_addr_for_stage);
                                        if let Some(ex) = this
                                            .setup
                                            .loop_bounds
                                            .iter_mut()
                                            .find(|r| r.header.eq_ignore_ascii_case(&norm))
                                        {
                                            ex.bound = bnd;
                                        } else {
                                            this.setup.loop_bounds.push(LoopBoundRow {
                                                header: norm,
                                                bound: bnd,
                                            });
                                        }
                                        this.setup.enable_wcet = true;
                                        this.config_dirty = true;
                                        cx.emit(BinaryWorkspaceEvent::StatusMessage(format!(
                                            "Loop bound {bnd}x staged for {blk_addr_for_stage}; click Re-run Timing to apply."
                                        )));
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .id("blk-ins-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(ins_rows)
                    .child(outgoing_calls),
            );

        div()
            .size_full()
            .flex()
            .flex_col()
            .child(header)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(cfg_pane)
                    .child(inspector),
            )
            .into_any_element()
    }

    fn render_code_memory_map(&self) -> AnyElement {
        let content = self
            .workflow
            .as_ref()
            .map(|w| {
                if !w.elf_view.is_empty() {
                    w.elf_view.clone()
                } else {
                    w.elf_mermaid.clone()
                }
            })
            .unwrap_or_else(|| "No ELF memory map loaded.".to_string());
        let clipped: String = content.chars().take(120_000).collect();
        div()
            .id("elf-memmap-scroll")
            .size_full()
            .min_w_0()
            .overflow_y_scroll()
            .overflow_x_hidden()
            .p_4()
            .text_xs()
            .text_color(theme::text_primary())
            .child(clipped)
            .into_any_element()
    }

    fn render_step3_timing(&self, cx: &mut Context<Self>) -> AnyElement {
        let tabs = [
            (BinaryTimingTab::Summary, "Entry WCET Summary"),
            (BinaryTimingTab::Microarch, "Caches & Microarch"),
            (BinaryTimingTab::ProfileCompare, "Profile A/B Compare"),
            (BinaryTimingTab::RunDiff, "Run History Diff"),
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
                        let active = self.timing_tab == tab;
                        Button::new(SharedString::from(format!("timing-tab-{}", tab as usize)))
                            .xsmall()
                            .with_variant(if active {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Ghost
                            })
                            .label(lbl)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.timing_tab = tab;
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
                        Button::new("tim-exp-md")
                            .xsmall()
                            .outline()
                            .label("Export Markdown")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.export_timing_report(true, cx);
                            })),
                    )
                    .child(
                        Button::new("tim-exp-json")
                            .xsmall()
                            .ghost()
                            .label("Export JSON")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.export_timing_report(false, cx);
                            })),
                    ),
            );

        let body: AnyElement = match self.timing_tab {
            BinaryTimingTab::Summary => self.render_timing_summary(cx),
            BinaryTimingTab::Microarch => self.render_timing_microarch(cx),
            BinaryTimingTab::ProfileCompare => self.render_timing_profile_compare(cx),
            BinaryTimingTab::RunDiff => self.render_timing_run_diff(),
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .child(tab_bar)
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }

    fn render_timing_summary(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(wf) = &self.workflow else {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(theme::text_muted())
                .child("Run firmware timing analysis in Step 1 to view entry-point WCET bounds.")
                .into_any_element();
        };

        let has_cpu = self.active_cpu_label().is_some();
        let has_wcet = wf.analysis.wcet.is_some();

        let banner = if !has_cpu {
            div()
                .p_3()
                .rounded_lg()
                .bg(theme::tint_amber())
                .border_1()
                .border_color(theme::accent_amber())
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::accent_amber())
                        .child("No CPU instruction timing model configured. Select a target CPU in Step 1."),
                )
                .child(
                    Button::new("tim-go-s1")
                        .xsmall()
                        .with_variant(ButtonVariant::Primary)
                        .label("Configure Target CPU")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.step = BinaryStep::Hardware;
                            cx.notify();
                        })),
                )
        } else if !has_wcet {
            div()
                .p_3()
                .rounded_lg()
                .bg(theme::tint_amber())
                .border_1()
                .border_color(theme::accent_amber())
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::accent_amber())
                        .child("Block cycles computed, but entry-point WCET aggregation is disabled."),
                )
                .child(
                    Button::new("tim-enable-wcet")
                        .xsmall()
                        .with_variant(ButtonVariant::Primary)
                        .label("Enable Entry WCET & Re-run Now")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.setup.mode = HardwareConfigMode::Managed;
                            this.setup.enable_wcet = true;
                            this.run_analysis(BinaryStep::Timing, cx);
                        })),
                )
        } else {
            div()
                .p_3()
                .rounded_lg()
                .bg(theme::tint_green())
                .border_1()
                .border_color(theme::accent_green())
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::accent_green())
                        .child(format!(
                            "Static timing & entry-point WCET bounds ready ({} @ {:.0} MHz)",
                            self.active_cpu_label().unwrap_or_default(),
                            self.setup.core_mhz
                        )),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            Button::new("tim-edit-hw")
                                .xsmall()
                                .outline()
                                .label("Edit Hardware & Loops")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.step = BinaryStep::Hardware;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("tim-next-bridge")
                                .xsmall()
                                .with_variant(ButtonVariant::Primary)
                                .label("Next: Bridge to PTPN Task Model ->")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.step = BinaryStep::Bridge;
                                    cx.notify();
                                })),
                        ),
                )
        };

        let mut root_rows = div().flex().flex_col().gap_1p5();
        if let Some(roots) = wf
            .analysis
            .wcet
            .as_ref()
            .and_then(|w| w.get("roots"))
            .and_then(Value::as_array)
        {
            for (idx, r) in roots.iter().enumerate() {
                let name = r.get("name").and_then(Value::as_str).unwrap_or("-").to_string();
                let fn_sel = r
                    .get("function")
                    .or_else(|| r.get("name"))
                    .and_then(Value::as_str)
                    .unwrap_or(&name)
                    .to_string();
                let kind = r.get("kind").and_then(Value::as_str).unwrap_or("root");
                let status = r.get("status").and_then(Value::as_str).unwrap_or("unknown");
                let cycles = r.get("cycles").and_then(Value::as_f64);
                let time_us = r.get("time_us").and_then(Value::as_f64);
                let path_blocks: Vec<String> = r
                    .get("worst_path")
                    .or_else(|| r.get("path"))
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| {
                                v.as_str()
                                    .or_else(|| v.get("block").and_then(Value::as_str))
                                    .map(str::to_string)
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let (st_col, st_bg) = match status {
                    "bounded" => (theme::accent_green(), theme::tint_green()),
                    "loop-capped" | "partial" => (theme::accent_amber(), theme::tint_amber()),
                    _ => (theme::accent_red(), theme::tint_red()),
                };
                let time_str = match time_us {
                    Some(us) if us >= 1000.0 => format!("{:.2} ms", us / 1000.0),
                    Some(us) if us >= 1.0 => format!("{us:.2} us"),
                    Some(us) => format!("{:.0} ns", us * 1000.0),
                    None => "-".to_string(),
                };
                let path_len = path_blocks.len();
                let name_for_hl = name.clone();

                root_rows = root_rows.child(
                    div()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .bg(theme::bg_elevated())
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .text_xs()
                        .child(
                            div()
                                .w(px(220.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::text_primary())
                                .truncate()
                                .child(name),
                        )
                        .child(div().w(px(76.0)).text_color(theme::text_secondary()).child(kind.to_string()))
                        .child(
                            div()
                                .w(px(110.0))
                                .child(
                                    div()
                                        .px_2()
                                        .py_0p5()
                                        .rounded_sm()
                                        .bg(st_bg)
                                        .text_color(st_col)
                                        .child(status.to_string()),
                                ),
                        )
                        .child(
                            div()
                                .w(px(100.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::accent_cyan())
                                .child(
                                    cycles
                                        .map(|c| format!("{c:.0} cy"))
                                        .unwrap_or_else(|| "-".to_string()),
                                ),
                        )
                        .child(div().w(px(90.0)).text_color(theme::text_secondary()).child(time_str))
                        .child(
                            Button::new(SharedString::from(format!("wcet-hl-{idx}")))
                                .xsmall()
                                .outline()
                                .label(if path_len > 0 {
                                    format!("Highlight Path ({path_len})")
                                } else {
                                    "Inspect CFG".to_string()
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let hl = (!path_blocks.is_empty())
                                        .then(|| (name_for_hl.clone(), path_blocks.clone()));
                                    this.open_function_cfg(fn_sel.clone(), hl, cx);
                                })),
                        ),
                );
            }
        }

        div()
            .id("tim-sum-scroll")
            .size_full()
            .min_w_0()
            .overflow_y_scroll()
            .overflow_x_hidden()
            .p_4()
            .flex()
            .flex_col()
            .gap_4()
            .child(banner)
            .child(
                div()
                    .w_full()
                    .grid()
                    .grid_cols(4)
                    .gap_3()
                    .child(kpi_card("Functions", wf.functions.to_string(), theme::accent_cyan()))
                    .child(kpi_card(
                        "Static Instructions",
                        wf.coverage.total_instructions.to_string(),
                        theme::text_primary(),
                    ))
                    .child(kpi_card(
                        "Fallback Mnemonics",
                        wf.coverage.unknown_mnemonics.to_string(),
                        if wf.coverage.unknown_mnemonics > 0 {
                            theme::accent_amber()
                        } else {
                            theme::accent_green()
                        },
                    ))
                    .child(kpi_card(
                        "Execution Roots",
                        wf.roots.len().to_string(),
                        theme::accent_teal(),
                    )),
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
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::text_primary())
                            .child("Static Entry-Point WCET Summary"),
                    )
                    .child(root_rows),
            )
            .when(!wf.caveats.is_empty() || !wf.analysis.caveats.is_empty(), |this| {
                let all_cav: Vec<String> = wf
                    .caveats
                    .iter()
                    .chain(wf.analysis.caveats.iter())
                    .cloned()
                    .collect();
                this.child(
                    div()
                        .p_3()
                        .rounded_lg()
                        .bg(theme::bg_panel())
                        .border_1()
                        .border_color(theme::border_subtle())
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme::text_muted())
                                .child("STATIC TIMING MODEL SCOPE & CAVEATS"),
                        )
                        .children(all_cav.into_iter().map(|c| {
                            div()
                                .text_xs()
                                .text_color(theme::text_secondary())
                                .child(format!("- {c}"))
                        })),
                )
            })
            .into_any_element()
    }

    fn render_timing_microarch(&self, _cx: &mut Context<Self>) -> AnyElement {
        let Some(wf) = &self.workflow else {
            return div().into_any_element();
        };
        let a = &wf.analysis;
        let sections: [(&str, Option<&Value>); 7] = [
            ("Entry WCET Solver Details", a.wcet.as_ref()),
            ("Instruction Cache (I-Cache)", a.cache.as_ref()),
            ("Data Cache (D-Cache)", a.data_cache.as_ref()),
            ("Data Memory Wait States", a.data_memory.as_ref()),
            ("Branch Prediction", a.branch_prediction.as_ref()),
            ("Multicore Bus Interference", a.multicore.as_ref()),
            ("Coarse System Relaxation", a.system_model.as_ref()),
        ];

        let mut root = div()
            .id("tim-micro-scroll")
            .size_full()
            .min_w_0()
            .overflow_y_scroll()
            .overflow_x_hidden()
            .p_4()
            .flex()
            .flex_col()
            .gap_3();

        let mut any = false;
        for (title, val_opt) in sections {
            let Some(val) = val_opt else {
                continue;
            };
            any = true;
            let pretty = serde_json::to_string_pretty(val).unwrap_or_default();
            let clipped: String = pretty.chars().take(6000).collect();
            root = root.child(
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
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::accent_cyan())
                            .child(title),
                    )
                    .child(
                        div()
                            .p_2()
                            .rounded_md()
                            .bg(theme::bg_canvas())
                            .text_xs()
                            .text_color(theme::text_secondary())
                            .child(clipped),
                    ),
            );
        }
        if !any {
            root = root.child(
                div()
                    .text_sm()
                    .text_color(theme::text_muted())
                    .child("Enable cache, memory wait, branch prediction, or multicore modules in Step 1 to inspect microarchitecture results."),
            );
        }
        root.into_any_element()
    }

    fn render_timing_profile_compare(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut prof_a_row = div().flex().flex_wrap().gap_1();
        let mut prof_b_row = div().flex().flex_wrap().gap_1();
        for (idx, prof) in self.profiles.iter().enumerate() {
            let p1 = prof.path.clone();
            let p2 = prof.path.clone();
            prof_a_row = prof_a_row.child(
                Button::new(SharedString::from(format!("cmp-a-{idx}")))
                    .xsmall()
                    .with_variant(if self.compare_profile_a == prof.path {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .label(prof.name.clone())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.compare_profile_a = p1.clone();
                        cx.notify();
                    })),
            );
            prof_b_row = prof_b_row.child(
                Button::new(SharedString::from(format!("cmp-b-{idx}")))
                    .xsmall()
                    .with_variant(if self.compare_profile_b == prof.path {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .label(prof.name.clone())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.compare_profile_b = p2.clone();
                        cx.notify();
                    })),
            );
        }

        let mut root = div()
            .id("tim-ab-scroll")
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
                                    .child("A/B Board Profile Timing Comparison"),
                            )
                            .child(
                                Button::new("run-ab-cmp")
                                    .xsmall()
                                    .with_variant(ButtonVariant::Primary)
                                    .label(if self.compare_busy {
                                        "Comparing..."
                                    } else {
                                        "Run A/B Comparison"
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if !this.compare_busy {
                                            this.run_profile_ab_compare(cx);
                                        }
                                    })),
                            ),
                    )
                    .child(div().text_xs().text_color(theme::text_muted()).child("Baseline Profile A:"))
                    .child(prof_a_row)
                    .child(div().text_xs().text_color(theme::text_muted()).child("Candidate Profile B:"))
                    .child(prof_b_row),
            );

        if let Some((la, ra, lb, rb)) = &self.compare_result {
            let la_exp = la.clone();
            let lb_exp = lb.clone();
            root = root.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("ab-exp-md")
                            .xsmall()
                            .outline()
                            .label("Export Comparison Markdown")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some((_, ref a, _, ref b)) = this.compare_result {
                                    if let Some(target) = rfd::FileDialog::new()
                                        .set_file_name("profile-compare.md")
                                        .add_filter("Markdown", &["md"])
                                        .save_file()
                                    {
                                        let md = project::build_profile_compare_markdown(
                                            &la_exp, a, &lb_exp, b,
                                        );
                                        let _ = std::fs::write(&target, md);
                                        cx.emit(BinaryWorkspaceEvent::StatusMessage(format!(
                                            "Exported A/B comparison to {}",
                                            target.display()
                                        )));
                                    }
                                }
                            })),
                    ),
            );
            root = root.child(render_workflow_diff_table(la, ra, lb, rb));
        }

        root.into_any_element()
    }

    fn render_timing_run_diff(&self) -> AnyElement {
        if let Some((la, ra, lb, rb)) = &self.run_diff_result {
            div()
                .id("tim-rundiff-scroll")
                .size_full()
                .min_w_0()
                .overflow_y_scroll()
                .overflow_x_hidden()
                .p_4()
                .child(render_workflow_diff_table(la, ra, lb, rb))
                .into_any_element()
        } else {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(theme::text_muted())
                .child("Use 'Compare Last 2' on a project card in Home to compare cached historical runs.")
                .into_any_element()
        }
    }

    fn render_step4_bridge(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(cand) = &self.candidates else {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(theme::text_muted())
                .child("Run firmware timing analysis first to extract candidate tasks, ISRs, and locks.")
                .into_any_element();
        };

        let has_unbounded = self
            .mapping_roots
            .iter()
            .any(|r| r.include && r.status != "bounded");
        let has_locked = self
            .mapping_roots
            .iter()
            .any(|r| r.include && !r.locks_csv.trim().is_empty());

        let mut root_rows = div().flex().flex_col().gap_1p5();
        for (idx, r) in self.mapping_roots.iter().enumerate() {
            let period_cy = self.mapping_unit.to_cycles(r.period_display, cand.frequency_hz);
            let deadline_cy = self.mapping_unit.to_cycles(r.deadline_display, cand.frequency_hz);
            let us_str = cand
                .frequency_hz
                .filter(|&hz| hz > 0.0)
                .map(|hz| format!("{:.1} us", r.wcet_cycles / (hz / 1_000_000.0)))
                .unwrap_or_else(|| "-".to_string());

            root_rows = root_rows.child(
                div()
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .bg(if r.include {
                        theme::bg_elevated()
                    } else {
                        theme::bg_panel()
                    })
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
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new(SharedString::from(format!("map-inc-{idx}")))
                                    .xsmall()
                                    .with_variant(if r.include {
                                        ButtonVariant::Primary
                                    } else {
                                        ButtonVariant::Ghost
                                    })
                                    .label(if r.include { "[x]" } else { "[ ]" })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(item) = this.mapping_roots.get_mut(idx) {
                                            item.include = !item.include;
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(
                                div()
                                    .w(px(160.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::text_primary())
                                    .truncate()
                                    .child(r.task_id.clone()),
                            )
                            .child(
                                div()
                                    .w(px(130.0))
                                    .text_color(theme::accent_cyan())
                                    .child(format!(
                                        "{:.0}..{:.0} cy ({us_str})",
                                        r.bcet_cycles.unwrap_or(r.wcet_cycles),
                                        r.wcet_cycles
                                    )),
                            )
                            .child(
                                div()
                                    .w(px(74.0))
                                    .text_color(if r.status == "bounded" {
                                        theme::accent_green()
                                    } else {
                                        theme::accent_amber()
                                    })
                                    .child(r.status.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(
                                Button::new(SharedString::from(format!("map-kind-{idx}")))
                                    .xsmall()
                                    .outline()
                                    .label(r.activation_kind.clone())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(item) = this.mapping_roots.get_mut(idx) {
                                            item.activation_kind = match item.activation_kind.as_str() {
                                                "periodic" => "aperiodic".into(),
                                                "aperiodic" => "normal".into(),
                                                "normal" => "interrupt".into(),
                                                _ => "periodic".into(),
                                            };
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(
                                Button::new(SharedString::from(format!("map-core-{idx}")))
                                    .xsmall()
                                    .ghost()
                                    .label(format!("c{}", r.core))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let cores = this.mapping_cores.max(1) as i64;
                                        if let Some(item) = this.mapping_roots.get_mut(idx) {
                                            item.core = (item.core + 1) % cores;
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(
                                Button::new(SharedString::from(format!("map-prio-d-{idx}")))
                                    .xsmall()
                                    .ghost()
                                    .label("-")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(item) = this.mapping_roots.get_mut(idx) {
                                            item.priority = (item.priority - 10).max(1);
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(
                                div()
                                    .text_color(theme::text_secondary())
                                    .child(format!("P={}", r.priority)),
                            )
                            .child(
                                Button::new(SharedString::from(format!("map-prio-u-{idx}")))
                                    .xsmall()
                                    .ghost()
                                    .label("+")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(item) = this.mapping_roots.get_mut(idx) {
                                            item.priority += 10;
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(
                                div()
                                    .text_color(theme::text_muted())
                                    .child(format!(
                                        "T={:.0}{} ({:.0}cy) D={:.0}{}",
                                        r.period_display,
                                        self.mapping_unit.label(),
                                        period_cy,
                                        r.deadline_display,
                                        self.mapping_unit.label(),
                                    )),
                            )
                            .when(deadline_cy > 0.0, |d| {
                                d.child(
                                    Button::new(SharedString::from(format!("map-pd-{idx}")))
                                        .xsmall()
                                        .ghost()
                                        .label("T/D x2")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(item) = this.mapping_roots.get_mut(idx) {
                                                item.period_display *= 2.0;
                                                item.deadline_display *= 2.0;
                                                cx.notify();
                                            }
                                        })),
                                )
                            }),
                    ),
            );
        }

        let mut edge_rows = div().flex().flex_col().gap_1();
        for (idx, e) in self.mapping_edges.iter().enumerate() {
            edge_rows = edge_rows.child(
                div()
                    .px_3()
                    .py_1()
                    .rounded_sm()
                    .bg(theme::bg_elevated())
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
                                Button::new(SharedString::from(format!("map-edge-{idx}")))
                                    .xsmall()
                                    .with_variant(if e.include {
                                        ButtonVariant::Primary
                                    } else {
                                        ButtonVariant::Ghost
                                    })
                                    .label(if e.include { "[x]" } else { "[ ]" })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(ed) = this.mapping_edges.get_mut(idx) {
                                            ed.include = !ed.include;
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(
                                div()
                                    .text_color(theme::accent_cyan())
                                    .child(format!("{} -> {}", e.from_function, e.to_function)),
                            )
                            .child(
                                div()
                                    .text_color(theme::text_muted())
                                    .child(format!("{} · {} ({})", e.kind, e.runtime_api, e.confidence)),
                            ),
                    ),
            );
        }

        div()
            .id("elf-bridge-scroll")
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
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme::text_primary())
                                    .child("Step 4: Promote Firmware Local WCET into a PTPN Scheduling Model"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme::text_secondary())
                                    .child("Review candidate roots, units, cores, priorities, and dependencies, then build a unified SystemModel."),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("bridge-promote")
                                    .small()
                                    .with_variant(ButtonVariant::Primary)
                                    .label("Build Task Model & Verify in PTPN")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(c) = &this.candidates {
                                            let model = binary::promote_mapping_drafts_to_model(
                                                c,
                                                &this.mapping_roots,
                                                &this.mapping_edges,
                                                this.mapping_unit,
                                                this.mapping_cores,
                                            );
                                            cx.emit(BinaryWorkspaceEvent::PromoteModel(model));
                                        }
                                    })),
                            )
                            .when(self.has_existing_elf_tasks, |this| {
                                this.child(
                                    Button::new("bridge-sync")
                                        .small()
                                        .outline()
                                        .label("Sync Updated ELF Cycles into Existing Model")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if let Some(c) = this.candidates.clone() {
                                                cx.emit(BinaryWorkspaceEvent::SyncElfCycles(c));
                                            }
                                        })),
                                )
                            }),
                    ),
            )
            .when(has_unbounded, |this| {
                this.child(
                    div()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .bg(theme::tint_amber())
                        .border_1()
                        .border_color(theme::accent_amber())
                        .text_xs()
                        .text_color(theme::accent_amber())
                        .child("Some selected entry points lack a converged WCET bound; refine loop bounds in Step 1 or Step 2 for tighter estimates."),
                )
            })
            .when(has_locked, |this| {
                this.child(
                    div()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .bg(theme::tint_cyan())
                        .border_1()
                        .border_color(theme::accent_cyan())
                        .text_xs()
                        .text_color(theme::accent_cyan())
                        .child("Locked tasks are split into 2*L+1 timing segments; refine critical-section bounds in PTPN Task Inspector."),
                )
            })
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
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::text_primary())
                                    .child(format!(
                                        "Candidate Execution Roots ({})",
                                        self.mapping_roots.len()
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme::text_muted())
                                            .child("Unit:"),
                                    )
                                    .children([
                                        MappingTimeUnit::Ms,
                                        MappingTimeUnit::Us,
                                        MappingTimeUnit::Cycles,
                                    ]
                                    .into_iter()
                                    .map(|u| {
                                        Button::new(SharedString::from(format!("mu-{}", u.label())))
                                            .xsmall()
                                            .with_variant(if self.mapping_unit == u {
                                                ButtonVariant::Primary
                                            } else {
                                                ButtonVariant::Ghost
                                            })
                                            .label(u.label())
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.mapping_unit = u;
                                                cx.notify();
                                            }))
                                    }))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme::text_muted())
                                            .child(format!("Target Cores: {}", self.mapping_cores)),
                                    )
                                    .child(
                                        Button::new("mc-minus")
                                            .xsmall()
                                            .ghost()
                                            .label("-")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.mapping_cores =
                                                    this.mapping_cores.saturating_sub(1).max(1);
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new("mc-plus")
                                            .xsmall()
                                            .ghost()
                                            .label("+")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.mapping_cores =
                                                    (this.mapping_cores + 1).min(64);
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    )
                    .child(root_rows),
            )
            .when(!self.mapping_edges.is_empty(), |this| {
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
                                .child(format!(
                                    "Recovered Concurrency & Spawn Dependencies ({})",
                                    self.mapping_edges.len()
                                )),
                        )
                        .child(edge_rows),
                )
            })
            .into_any_element()
    }
}

impl Render for BinaryWorkspaceView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content: AnyElement = match self.step {
            BinaryStep::Hardware => self.render_step1_hardware(cx),
            BinaryStep::Code => self.render_step2_code(cx),
            BinaryStep::Timing => self.render_step3_timing(cx),
            BinaryStep::Bridge => self.render_step4_bridge(cx),
        };

        div()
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
                    .when(self.config_dirty && self.workflow.is_some(), |this| {
                        this.child(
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
                                        .child("Configuration updated since last run. Re-run timing analysis to refresh results."),
                                )
                                .child(
                                    Button::new("elf-stale-rerun")
                                        .xsmall()
                                        .with_variant(ButtonVariant::Primary)
                                        .label("Re-run Timing")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let st = this.step;
                                            this.run_analysis(st, cx);
                                        })),
                                ),
                        )
                    })
                    .when_some(self.last_error.clone(), |this, err| {
                        this.child(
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
                                    Button::new("elf-err-dismiss")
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

fn kv_line(k: &str, v: &str) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .child(div().text_color(theme::text_muted()).child(k.to_string()))
        .child(
            div()
                .text_color(theme::text_primary())
                .truncate()
                .child(v.to_string()),
        )
}

fn kpi_card(label: &str, value: String, color: Rgba) -> impl IntoElement {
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
                .text_lg()
                .font_weight(FontWeight::BOLD)
                .text_color(color)
                .child(value),
        )
}

fn compute_cfg_layout(
    cfg: &BinaryFunctionCfg,
) -> (HashMap<String, (f32, f32)>, Vec<(String, f32, f32, f32, f32)>) {
    let mut adj: HashMap<String, Vec<String>> = HashMap::new();
    for e in &cfg.edges {
        if let (Some(f), Some(t)) = (
            e.get("from").and_then(Value::as_str),
            e.get("to").and_then(Value::as_str),
        ) {
            adj.entry(f.to_string()).or_default().push(t.to_string());
        }
    }
    let mut layer: HashMap<String, usize> = HashMap::new();
    let mut q = VecDeque::new();
    let start = cfg
        .entry
        .clone()
        .or_else(|| {
            cfg.blocks
                .first()
                .and_then(|b| b.get("id").and_then(Value::as_str))
                .map(str::to_string)
        })
        .unwrap_or_default();
    if !start.is_empty() {
        layer.insert(start.clone(), 0);
        q.push_back(start);
    }
    while let Some(u) = q.pop_front() {
        let d = layer[&u];
        if let Some(nexts) = adj.get(&u) {
            for v in nexts {
                if !layer.contains_key(v) {
                    layer.insert(v.clone(), d + 1);
                    q.push_back(v.clone());
                }
            }
        }
    }
    let mut max_layer = layer.values().copied().max().unwrap_or(0);
    for b in &cfg.blocks {
        if let Some(id) = b.get("id").and_then(Value::as_str) {
            if !layer.contains_key(id) {
                max_layer += 1;
                layer.insert(id.to_string(), max_layer);
            }
        }
    }
    let mut buckets: HashMap<usize, Vec<String>> = HashMap::new();
    for b in &cfg.blocks {
        if let Some(id) = b.get("id").and_then(Value::as_str) {
            let l = layer.get(id).copied().unwrap_or(0);
            buckets.entry(l).or_default().push(id.to_string());
        }
    }
    let mut pos = HashMap::new();
    let mut rects = Vec::new();
    for (l, ids) in buckets {
        for (col, id) in ids.into_iter().enumerate() {
            let x = col as f32 * 224.0;
            let y = l as f32 * 96.0;
            pos.insert(id.clone(), (x, y));
            rects.push((id, x, y, 190.0, 62.0));
        }
    }
    (pos, rects)
}

fn render_workflow_diff_table(
    label_a: &str,
    ra: &ElfWorkflow,
    label_b: &str,
    rb: &ElfWorkflow,
) -> AnyElement {
    let mut roots_a: HashMap<String, (String, Option<f64>)> = HashMap::new();
    let mut roots_b: HashMap<String, (String, Option<f64>)> = HashMap::new();
    let mut names: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for (wf, map) in [(ra, &mut roots_a), (rb, &mut roots_b)] {
        if let Some(arr) = wf
            .analysis
            .wcet
            .as_ref()
            .and_then(|w| w.get("roots"))
            .and_then(Value::as_array)
        {
            for r in arr {
                let n = r.get("name").and_then(Value::as_str).unwrap_or("-").to_string();
                let st = r.get("status").and_then(Value::as_str).unwrap_or("-").to_string();
                let cy = r.get("cycles").and_then(Value::as_f64);
                names.insert(n.clone());
                map.insert(n, (st, cy));
            }
        }
    }

    let mut rows = div().flex().flex_col().gap_1();
    for n in names {
        let (sa, ca) = roots_a.get(&n).cloned().unwrap_or(("-".into(), None));
        let (sb, cb) = roots_b.get(&n).cloned().unwrap_or(("-".into(), None));
        let (delta_str, delta_col) = match (ca, cb) {
            (Some(a), Some(b)) => {
                let d = b - a;
                let col = if d > 0.5 {
                    theme::accent_red()
                } else if d < -0.5 {
                    theme::accent_green()
                } else {
                    theme::text_secondary()
                };
                (format!("{d:+.0} cy"), col)
            }
            _ => ("-".to_string(), theme::text_muted()),
        };
        rows = rows.child(
            div()
                .px_3()
                .py_1p5()
                .rounded_sm()
                .bg(theme::bg_elevated())
                .flex()
                .items_center()
                .justify_between()
                .text_xs()
                .child(
                    div()
                        .w(px(210.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::text_primary())
                        .truncate()
                        .child(n),
                )
                .child(div().w(px(140.0)).text_color(theme::text_secondary()).child(format!(
                    "{sa} · {}",
                    ca.map(|v| format!("{v:.0} cy")).unwrap_or_else(|| "-".into())
                )))
                .child(div().w(px(140.0)).text_color(theme::text_secondary()).child(format!(
                    "{sb} · {}",
                    cb.map(|v| format!("{v:.0} cy")).unwrap_or_else(|| "-".into())
                )))
                .child(
                    div()
                        .w(px(100.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(delta_col)
                        .child(delta_str),
                ),
        );
    }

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
                .child(format!("Comparison: A ({label_a})  vs  B ({label_b})")),
        )
        .child(
            div()
                .flex()
                .gap_4()
                .text_xs()
                .text_color(theme::text_secondary())
                .child(format!(
                    "Functions: {} -> {}",
                    ra.functions, rb.functions
                ))
                .child(format!(
                    "Instructions: {} -> {}",
                    ra.coverage.total_instructions, rb.coverage.total_instructions
                )),
        )
        .child(rows)
        .into_any_element()
}
