//! Workspace 1: High-Speed Categorized Text Triage Workbench
//!
//! Optimized for 10,000–200,000+ lines of firmware CFG/WCET reports
//! (`elf2tdg --view cfg --format text`), `ptpn` reports, and arbitrary `.txt`
//! artifacts using GPUI's `uniform_list` virtualization, keyboard-first triage
//! shortcuts, inline review notes, session persistence, report diffing, and
//! 1-click ELF -> P-TPN promotion.

use std::ops::Range;
use std::path::PathBuf;
use std::time::Instant;

use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::Sizable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rt_pn_core::binary::{self, BinaryOptions, ElfSystemCandidates, ElfWorkflow};
use rt_pn_core::triage::{
    LineSeverity, ReviewFilter, ReviewMark, TriageCategory, TriageDocument, TriageFilter,
};
use rt_pn_core::{BinaryProfile, examples_directory, list_binary_profiles};

use crate::theme;

pub struct BridgeElfEvent {
    pub candidates: ElfSystemCandidates,
}

impl EventEmitter<BridgeElfEvent> for TriageView {}

pub struct TriageView {
    pub doc: TriageDocument,
    pub filter: TriageFilter,
    pub filtered_indices: Vec<usize>,
    pub selected_line: Option<usize>,
    pub last_filter_ms: f64,
    pub last_index_ms: f64,
    pub filter_error: Option<String>,
    pub busy: bool,
    pub status_msg: String,

    // ELF workflow integration
    pub profiles: Vec<BinaryProfile>,
    pub selected_profile_idx: Option<usize>,
    pub all_functions: bool,
    pub use_ipet: bool,
    pub elf_workflow: Option<ElfWorkflow>,
    pub elf_candidates: Option<ElfSystemCandidates>,
    pub zh: bool,

    focus_handle: FocusHandle,
    search_input: Entity<InputState>,
    note_input: Entity<InputState>,
    syncing_note: bool,
    list_scroll: UniformListScrollHandle,
    outline_scroll: UniformListScrollHandle,
    _subs: Vec<Subscription>,
}

impl TriageView {
    pub fn new(zh: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        let search_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Filter text / regex (e.g. partial|unbounded|fn_00)")
        });
        let note_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Add triage note for selected line...")
        });

        let search_sub = cx.subscribe_in(
            &search_input,
            window,
            |this, state, ev: &InputEvent, _window, cx| {
                if matches!(ev, InputEvent::Change | InputEvent::PressEnter { .. }) {
                    this.filter.query = state.read(cx).value().to_string();
                    this.recompute_filter(cx);
                }
            },
        );
        let note_sub = cx.subscribe_in(
            &note_input,
            window,
            |this, state, ev: &InputEvent, _window, cx| {
                if this.syncing_note {
                    return;
                }
                if matches!(ev, InputEvent::Change | InputEvent::PressEnter { .. }) {
                    if let Some(line_idx) = this.selected_line {
                        let val = state.read(cx).value().to_string();
                        if val.trim().is_empty() {
                            this.doc.notes.remove(&line_idx);
                        } else {
                            this.doc.notes.insert(line_idx, val);
                        }
                        cx.notify();
                    }
                }
            },
        );

        let profiles = list_binary_profiles().unwrap_or_default();
        let selected_profile_idx = profiles
            .iter()
            .position(|p| p.name.contains("cortex-m4-pipeline"))
            .or_else(|| (!profiles.is_empty()).then_some(0));

        // Seed with a 25,000-line realistic firmware WCET report so the user can
        // immediately experience full-speed categorized triage on launch.
        let t0 = Instant::now();
        let initial_text = TriageDocument::generate_stress_fixture(500);
        let doc = TriageDocument::from_text("demo-25k-firmware-wcet.txt", None, initial_text);
        let last_index_ms = t0.elapsed().as_secs_f64() * 1000.0;

        let filter = TriageFilter::default();
        let t1 = Instant::now();
        let filtered_indices = doc.filter(&filter).unwrap_or_default();
        let last_filter_ms = t1.elapsed().as_secs_f64() * 1000.0;

        Self {
            selected_line: filtered_indices.first().copied(),
            doc,
            filter,
            filtered_indices,
            last_filter_ms,
            last_index_ms,
            filter_error: None,
            busy: false,
            status_msg: "Ready — Keys: j/k move · n/N next/prev warn · e next err · 1=OK 2=Issue 3=Pin · h fold insns"
                .to_string(),
            profiles,
            selected_profile_idx,
            all_functions: false,
            use_ipet: false,
            elf_workflow: None,
            elf_candidates: None,
            zh,
            focus_handle,
            search_input,
            note_input,
            syncing_note: false,
            list_scroll: UniformListScrollHandle::new(),
            outline_scroll: UniformListScrollHandle::new(),
            _subs: vec![search_sub, note_sub],
        }
    }

    pub fn load_document(
        &mut self,
        name: String,
        path: Option<PathBuf>,
        text: String,
        cx: &mut Context<Self>,
    ) {
        let t0 = Instant::now();
        self.doc = TriageDocument::from_text(name.clone(), path, text);
        self.last_index_ms = t0.elapsed().as_secs_f64() * 1000.0;
        self.filter.section_filter = None;
        self.recompute_filter(cx);
        self.selected_line = self.filtered_indices.first().copied();
        self.list_scroll.scroll_to_item(0, ScrollStrategy::Top);
        self.status_msg = format!(
            "Loaded {name} ({} lines indexed in {:.1} ms)",
            self.doc.line_count(),
            self.last_index_ms
        );
        cx.notify();
    }

    pub fn recompute_filter(&mut self, cx: &mut Context<Self>) {
        let t0 = Instant::now();
        match self.doc.filter(&self.filter) {
            Ok(indices) => {
                self.filtered_indices = indices;
                self.filter_error = None;
            }
            Err(err) => {
                self.filter_error = Some(err);
            }
        }
        self.last_filter_ms = t0.elapsed().as_secs_f64() * 1000.0;
        cx.notify();
    }

    fn select_line(&mut self, line_idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.selected_line = Some(line_idx);
        let existing_note = self.doc.notes.get(&line_idx).cloned().unwrap_or_default();
        self.syncing_note = true;
        self.note_input.update(cx, |input, cx| {
            input.set_value(existing_note, window, cx);
        });
        self.syncing_note = false;
        cx.notify();
    }

    fn jump_to_line(&mut self, target_line: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.select_line(target_line, window, cx);
        if let Ok(pos) = self.filtered_indices.binary_search(&target_line) {
            self.list_scroll.scroll_to_item(pos, ScrollStrategy::Center);
        } else if let Some(pos) = self
            .filtered_indices
            .iter()
            .position(|&idx| idx >= target_line)
        {
            self.list_scroll.scroll_to_item(pos, ScrollStrategy::Top);
        }
    }

    fn move_selection(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        if self.filtered_indices.is_empty() {
            return;
        }
        let curr_pos = self
            .selected_line
            .and_then(|ln| self.filtered_indices.binary_search(&ln).ok())
            .unwrap_or(0);
        let next_pos = (curr_pos as isize + delta)
            .clamp(0, (self.filtered_indices.len() - 1) as isize) as usize;
        let next_line = self.filtered_indices[next_pos];
        self.select_line(next_line, window, cx);
        self.list_scroll
            .scroll_to_item(next_pos, ScrollStrategy::Nearest);
    }

    fn jump_next_severity(
        &mut self,
        target_sev: LineSeverity,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.filtered_indices.is_empty() {
            return;
        }
        let current = self.selected_line.unwrap_or(0);
        let found = if forward {
            self.filtered_indices
                .iter()
                .copied()
                .find(|&idx| idx > current && self.doc.lines[idx].severity >= target_sev)
                .or_else(|| {
                    self.filtered_indices
                        .iter()
                        .copied()
                        .find(|&idx| self.doc.lines[idx].severity >= target_sev)
                })
        } else {
            self.filtered_indices
                .iter()
                .rev()
                .copied()
                .find(|&idx| idx < current && self.doc.lines[idx].severity >= target_sev)
                .or_else(|| {
                    self.filtered_indices
                        .iter()
                        .rev()
                        .copied()
                        .find(|&idx| self.doc.lines[idx].severity >= target_sev)
                })
        };
        if let Some(line_idx) = found {
            self.jump_to_line(line_idx, window, cx);
        }
    }

    fn handle_key_down(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // Don't hijack typing while search or note input has focus.
        if self.search_input.read(cx).focus_handle(cx).is_focused(window)
            || self.note_input.read(cx).focus_handle(cx).is_focused(window)
        {
            if ev.keystroke.key == "escape" {
                window.focus(&self.focus_handle, cx);
            }
            return;
        }

        let key = ev.keystroke.key.as_str();
        let shift = ev.keystroke.modifiers.shift;
        match key {
            "j" | "down" => self.move_selection(1, window, cx),
            "k" | "up" => self.move_selection(-1, window, cx),
            "pagedown" => self.move_selection(25, window, cx),
            "pageup" => self.move_selection(-25, window, cx),
            "home" => {
                if let Some(&first) = self.filtered_indices.first() {
                    self.jump_to_line(first, window, cx);
                }
            }
            "end" => {
                if let Some(&last) = self.filtered_indices.last() {
                    self.jump_to_line(last, window, cx);
                }
            }
            "g" => {
                if shift {
                    if let Some(&last) = self.filtered_indices.last() {
                        self.jump_to_line(last, window, cx);
                    }
                } else if let Some(&first) = self.filtered_indices.first() {
                    self.jump_to_line(first, window, cx);
                }
            }
            "n" => self.jump_next_severity(LineSeverity::Warn, !shift, window, cx),
            "e" => self.jump_next_severity(LineSeverity::Error, !shift, window, cx),
            "1" => {
                if let Some(ln) = self.selected_line {
                    self.doc.toggle_mark(ln, ReviewMark::Reviewed);
                    self.recompute_filter(cx);
                    self.move_selection(1, window, cx);
                }
            }
            "2" => {
                if let Some(ln) = self.selected_line {
                    self.doc.toggle_mark(ln, ReviewMark::Flagged);
                    self.recompute_filter(cx);
                    self.move_selection(1, window, cx);
                }
            }
            "3" => {
                if let Some(ln) = self.selected_line {
                    self.doc.toggle_mark(ln, ReviewMark::Bookmarked);
                    self.recompute_filter(cx);
                }
            }
            "h" => {
                self.filter.hide_instructions = !self.filter.hide_instructions;
                self.recompute_filter(cx);
            }
            "c" => {
                if let Some(ln) = self.selected_line {
                    let txt = self.doc.line_text(ln).to_string();
                    cx.write_to_clipboard(ClipboardItem::new_string(txt));
                    self.status_msg = format!("Copied line #{} to clipboard", self.doc.lines[ln].line_no);
                    cx.notify();
                }
            }
            "/" => {
                let handle = self.search_input.read(cx).focus_handle(cx);
                window.focus(&handle, cx);
            }
            _ => {}
        }
    }

    fn open_text_file(&mut self, cx: &mut Context<Self>) {
        let picked = rfd::FileDialog::new()
            .set_title("Open Text Report / Log / DOT / Mermaid")
            .add_filter(
                "Text & Analysis Outputs",
                &["txt", "log", "md", "json", "dot", "mmd", "rtsl"],
            )
            .add_filter("All Files", &["*"])
            .pick_file();
        let Some(path) = picked else {
            return;
        };
        self.busy = true;
        self.status_msg = format!("Reading {}...", path.display());
        cx.notify();

        let path_clone = path.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { std::fs::read_to_string(&path_clone) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.busy = false;
                match result {
                    Ok(text) => {
                        let name = path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("report.txt")
                            .to_string();
                        view.elf_workflow = None;
                        view.elf_candidates = None;
                        view.load_document(name, Some(path), text, cx);
                    }
                    Err(err) => {
                        view.status_msg = format!("Read error: {err}");
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    fn compare_baseline_file(&mut self, cx: &mut Context<Self>) {
        let picked = rfd::FileDialog::new()
            .set_title("Pick Baseline Text Report to Diff Against Current")
            .add_filter("Text Reports", &["txt", "log", "md"])
            .add_filter("All Files", &["*"])
            .pick_file();
        let Some(path) = picked else {
            return;
        };
        let current_doc = self.doc.clone();
        self.busy = true;
        self.status_msg = format!("Diffing against {}...", path.display());
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move {
                    let base_text = std::fs::read_to_string(&path)
                        .map_err(|e| format!("cannot read baseline: {e}"))?;
                    let base_name = path
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("baseline.txt")
                        .to_string();
                    let baseline = TriageDocument::from_text(base_name.clone(), Some(path), base_text);
                    let diff_text = current_doc.build_diff_report(&baseline);
                    Ok::<(String, String), String>((
                        format!("diff({} vs {base_name}).txt", current_doc.source_name),
                        diff_text,
                    ))
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.busy = false;
                match res {
                    Ok((name, diff_text)) => view.load_document(name, None, diff_text, cx),
                    Err(e) => {
                        view.status_msg = format!("Diff failed: {e}");
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    fn run_elf_analysis(&mut self, elf_path: PathBuf, cx: &mut Context<Self>) {
        let board_profile = self
            .selected_profile_idx
            .and_then(|i| self.profiles.get(i))
            .map(|p| p.path.clone());
        let all_functions = self.all_functions;
        let options = BinaryOptions {
            board_profile,
            path_analysis: self.use_ipet.then(|| "ipet".to_string()),
            ..Default::default()
        };

        self.busy = true;
        self.status_msg = format!(
            "Running elf2tdg (text report + CFG/WCET JSON) on {}...",
            elf_path.display()
        );
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move {
                    let (report_path, text) =
                        binary::export_text_report(&elf_path, &options, all_functions)?;
                    let workflow = binary::analyze(&elf_path, &options).ok();
                    let candidates = workflow.as_ref().and_then(|wf| {
                        let cfg_json = wf.artifacts.iter().find(|p| p.ends_with(".cfg.json"))?;
                        binary::extract_system_candidates_from_artifact(
                            std::path::Path::new(cfg_json),
                            Some(&elf_path.display().to_string()),
                        )
                        .ok()
                    });
                    Ok::<(PathBuf, String, Option<ElfWorkflow>, Option<ElfSystemCandidates>), String>(
                        (report_path, text, workflow, candidates),
                    )
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.busy = false;
                match res {
                    Ok((report_path, text, workflow, candidates)) => {
                        let name = report_path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("cfg-report.txt")
                            .to_string();
                        view.elf_workflow = workflow;
                        view.elf_candidates = candidates;
                        view.load_document(name, Some(report_path), text, cx);
                    }
                    Err(err) => {
                        view.status_msg = format!("elf2tdg error: {err}");
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    fn open_elf_dialog(&mut self, cx: &mut Context<Self>) {
        let picked = rfd::FileDialog::new()
            .set_title("Open Embedded ELF Image")
            .add_filter("ELF Firmware", &["elf", "out", "axf"])
            .add_filter("All Files", &["*"])
            .pick_file();
        if let Some(path) = picked {
            self.run_elf_analysis(path, cx);
        }
    }

    fn open_sample_elf(&mut self, cx: &mut Context<Self>) {
        let Some(base) = examples_directory() else {
            self.status_msg = "examples/ directory not found".to_string();
            cx.notify();
            return;
        };
        let elf = base
            .join("elf2tdg")
            .join("rust-concurrency")
            .join("artifacts")
            .join("rust-concurrency-analysis.elf");
        if !elf.is_file() {
            self.status_msg = format!("Sample ELF not found: {}", elf.display());
            cx.notify();
            return;
        }
        self.run_elf_analysis(elf, cx);
    }

    fn load_stress_50k(&mut self, cx: &mut Context<Self>) {
        self.busy = true;
        self.status_msg = "Generating 50,000+ line stress report...".to_string();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let text = cx
                .background_spawn(async move { TriageDocument::generate_stress_fixture(1100) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.busy = false;
                view.elf_workflow = None;
                view.elf_candidates = None;
                view.load_document("stress-50k-firmware.txt".to_string(), None, text, cx);
            });
        })
        .detach();
    }

    fn export_triage(&mut self, cx: &mut Context<Self>) {
        let md = self.doc.export_triage_markdown();
        let target = rfd::FileDialog::new()
            .set_title("Export Triage Summary Markdown")
            .set_file_name("rt-pn-triage-summary.md")
            .add_filter("Markdown", &["md"])
            .save_file();
        if let Some(path) = target {
            match std::fs::write(&path, md) {
                Ok(()) => self.status_msg = format!("Exported triage summary to {}", path.display()),
                Err(e) => self.status_msg = format!("Export failed: {e}"),
            }
            cx.notify();
        }
    }

    fn save_session(&mut self, cx: &mut Context<Self>) {
        let Ok(json) = self.doc.to_session_json() else {
            return;
        };
        let target = rfd::FileDialog::new()
            .set_title("Save Triage Marks & Notes (.triage.json)")
            .set_file_name("session.triage.json")
            .add_filter("Triage Session", &["json"])
            .save_file();
        if let Some(path) = target {
            match std::fs::write(&path, json) {
                Ok(()) => self.status_msg = format!("Saved session to {}", path.display()),
                Err(e) => self.status_msg = format!("Save failed: {e}"),
            }
            cx.notify();
        }
    }

    fn load_session(&mut self, cx: &mut Context<Self>) {
        let picked = rfd::FileDialog::new()
            .set_title("Load Triage Session (.triage.json)")
            .add_filter("Triage Session", &["json"])
            .pick_file();
        let Some(path) = picked else {
            return;
        };
        match std::fs::read_to_string(&path).and_then(|s| {
            self.doc
                .apply_session_json(&s)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
        }) {
            Ok(n) => {
                self.status_msg = format!("Restored {n} triage marks from {}", path.display());
                self.recompute_filter(cx);
            }
            Err(e) => {
                self.status_msg = format!("Load session failed: {e}");
                cx.notify();
            }
        }
    }

    fn cycle_profile(&mut self, cx: &mut Context<Self>) {
        if self.profiles.is_empty() {
            return;
        }
        self.selected_profile_idx = match self.selected_profile_idx {
            None => Some(0),
            Some(i) if i + 1 < self.profiles.len() => Some(i + 1),
            Some(_) => None,
        };
        cx.notify();
    }
}

impl Render for TriageView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let zh = self.zh;
        let total_lines = self.doc.line_count();
        let matched_lines = self.filtered_indices.len();
        let warn_total = self.doc.severity_counts[LineSeverity::Warn as usize];
        let err_total = self.doc.severity_counts[LineSeverity::Error as usize];
        let (reviewed_n, flagged_n, bookmarked_n) = self.doc.mark_counts();
        let (alerts_total, alerts_done) = self.doc.alert_triage_progress();

        let active_profile_label = self
            .selected_profile_idx
            .and_then(|i| self.profiles.get(i))
            .map(|p| p.name.clone())
            .unwrap_or_else(|| if zh { "无板级配置" } else { "No profile" }.to_string());

        // Top toolbar
        let toolbar = div()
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
                Button::new("open-elf")
                    .xsmall()
                    .primary()
                    .label(if zh { "分析 ELF → TXT" } else { "Analyze ELF -> TXT" })
                    .on_click(cx.listener(|this, _, _, cx| this.open_elf_dialog(cx))),
            )
            .child(
                Button::new("sample-elf")
                    .xsmall()
                    .label(if zh { "示例 ELF" } else { "Sample ELF" })
                    .on_click(cx.listener(|this, _, _, cx| this.open_sample_elf(cx))),
            )
            .child(
                Button::new("open-txt")
                    .xsmall()
                    .label(if zh { "打开 TXT" } else { "Open TXT" })
                    .on_click(cx.listener(|this, _, _, cx| this.open_text_file(cx))),
            )
            .child(
                Button::new("diff-baseline")
                    .xsmall()
                    .ghost()
                    .label(if zh { "对比基线" } else { "Diff Baseline" })
                    .on_click(cx.listener(|this, _, _, cx| this.compare_baseline_file(cx))),
            )
            .child(
                Button::new("stress-50k")
                    .xsmall()
                    .ghost()
                    .label(if zh { "5万行压测" } else { "50k Stress" })
                    .on_click(cx.listener(|this, _, _, cx| this.load_stress_50k(cx))),
            )
            .child(
                Button::new("cycle-profile")
                    .xsmall()
                    .ghost()
                    .label(format!("Profile: {active_profile_label}"))
                    .on_click(cx.listener(|this, _, _, cx| this.cycle_profile(cx))),
            )
            .child(
                Button::new("toggle-ipet")
                    .xsmall()
                    .with_variant(if self.use_ipet {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .label(if self.use_ipet { "Solver: IPET" } else { "Solver: LongestPath" })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.use_ipet = !this.use_ipet;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("toggle-all-fn")
                    .xsmall()
                    .ghost()
                    .label(if self.all_functions {
                        "All-Fn: ON"
                    } else {
                        "All-Fn: OFF"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.all_functions = !this.all_functions;
                        cx.notify();
                    })),
            )
            .child(div().flex_1())
            .when(self.elf_candidates.is_some(), |d| {
                d.child(
                    Button::new("bridge-elf-to-ptpn")
                        .xsmall()
                        .success()
                        .label(if zh { "桥接到 P-TPN 模拟器 →" } else { "Bridge ELF -> P-TPN ->" })
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(cands) = this.elf_candidates.clone() {
                                cx.emit(BridgeElfEvent { candidates: cands });
                            }
                        })),
                )
            })
            .child(
                Button::new("save-session")
                    .xsmall()
                    .ghost()
                    .label(if zh { "存标注" } else { "Save Marks" })
                    .on_click(cx.listener(|this, _, _, cx| this.save_session(cx))),
            )
            .child(
                Button::new("load-session")
                    .xsmall()
                    .ghost()
                    .label(if zh { "载标注" } else { "Load Marks" })
                    .on_click(cx.listener(|this, _, _, cx| this.load_session(cx))),
            )
            .child(
                Button::new("export-triage")
                    .xsmall()
                    .label(if zh { "导出 MD" } else { "Export MD" })
                    .on_click(cx.listener(|this, _, _, cx| this.export_triage(cx))),
            );

        // Optional ELF summary banner when an ELF was analyzed
        let elf_banner = self.elf_workflow.as_ref().map(|wf| {
            let arch = wf
                .image
                .get("arch")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown");
            let roots_n = wf.roots.len();
            let cand_n = self.elf_candidates.as_ref().map(|c| c.tasks.len()).unwrap_or(0);
            div()
                .px_3()
                .py_1()
                .bg(theme::tint_cyan())
                .border_b_1()
                .border_color(theme::border_strong())
                .flex()
                .items_center()
                .justify_between()
                .text_xs()
                .child(
                    div()
                        .text_color(theme::text_primary())
                        .child(format!(
                            "ELF: {}  |  arch={arch}  |  {} funcs · {} blocks · {} calls · {} roots ({} bridgeable tasks)",
                            wf.elf_path.file_name().and_then(|s| s.to_str()).unwrap_or("firmware.elf"),
                            wf.functions,
                            wf.blocks,
                            wf.calls,
                            roots_n,
                            cand_n
                        )),
                )
                .child(
                    div()
                        .text_color(theme::accent_cyan())
                        .child(format!("Schema {} · {} insns", wf.schema, wf.coverage.total_instructions)),
                )
        });

        // Filter bar: search input + severity + review + hide-insns + jump next/prev warn/err
        let filter_bar = div()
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
                div()
                    .w(px(260.0))
                    .child(Input::new(&self.search_input).cleanable(true).xsmall()),
            )
            .child(
                Button::new("toggle-regex")
                    .xsmall()
                    .with_variant(if self.filter.use_regex {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .label(".* Regex")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.filter.use_regex = !this.filter.use_regex;
                        this.recompute_filter(cx);
                    })),
            )
            .child(
                Button::new("toggle-hide-insns")
                    .xsmall()
                    .with_variant(if self.filter.hide_instructions {
                        ButtonVariant::Warning
                    } else {
                        ButtonVariant::Ghost
                    })
                    .label(if zh {
                        if self.filter.hide_instructions { "已折叠指令 [h]" } else { "折叠指令 [h]" }
                    } else if self.filter.hide_instructions {
                        "Insns Hidden [h]"
                    } else {
                        "Hide Insns [h]"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.filter.hide_instructions = !this.filter.hide_instructions;
                        this.recompute_filter(cx);
                    })),
            )
            .child(
                Button::new("sev-all")
                    .xsmall()
                    .with_variant(if self.filter.min_severity == LineSeverity::Info {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .label(if zh { "全部" } else { "All" })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.filter.min_severity = LineSeverity::Info;
                        this.recompute_filter(cx);
                    })),
            )
            .child(
                Button::new("sev-warn")
                    .xsmall()
                    .with_variant(if self.filter.min_severity == LineSeverity::Warn {
                        ButtonVariant::Warning
                    } else {
                        ButtonVariant::Ghost
                    })
                    .label(format!("Warn+ ({})", warn_total + err_total))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.filter.min_severity = LineSeverity::Warn;
                        this.recompute_filter(cx);
                    })),
            )
            .child(
                Button::new("sev-err")
                    .xsmall()
                    .with_variant(if self.filter.min_severity == LineSeverity::Error {
                        ButtonVariant::Danger
                    } else {
                        ButtonVariant::Ghost
                    })
                    .label(format!("Err ({err_total})"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.filter.min_severity = LineSeverity::Error;
                        this.recompute_filter(cx);
                    })),
            )
            .child(
                Button::new("prev-warn")
                    .xsmall()
                    .ghost()
                    .label("↑ [N]")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.jump_next_severity(LineSeverity::Warn, false, window, cx);
                    })),
            )
            .child(
                Button::new("next-warn")
                    .xsmall()
                    .ghost()
                    .label(if zh { "告警 ↓ [n]" } else { "Warn ↓ [n]" })
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.jump_next_severity(LineSeverity::Warn, true, window, cx);
                    })),
            )
            .child(
                Button::new("next-err")
                    .xsmall()
                    .ghost()
                    .label(if zh { "错误 ↓ [e]" } else { "Err ↓ [e]" })
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.jump_next_severity(LineSeverity::Error, true, window, cx);
                    })),
            )
            .child(div().flex_1())
            .child(
                div()
                    .text_xs()
                    .text_color(theme::text_secondary())
                    .child(format!(
                        "{matched_lines}/{total_lines} · {:.2}ms · Alerts {alerts_done}/{alerts_total}",
                        self.last_filter_ms
                    )),
            )
            .child(
                Button::new("rev-filter")
                    .xsmall()
                    .ghost()
                    .label(match self.filter.review_filter {
                        ReviewFilter::All => format!("Marks: {flagged_n}! {bookmarked_n}★ {reviewed_n}✓"),
                        ReviewFilter::Unreviewed => "Only: Unreviewed".to_string(),
                        ReviewFilter::Flagged => format!("Only: Flagged ({flagged_n})"),
                        ReviewFilter::Bookmarked => format!("Only: Bookmarked ({bookmarked_n})"),
                        ReviewFilter::Reviewed => format!("Only: Reviewed ({reviewed_n})"),
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.filter.review_filter = match this.filter.review_filter {
                            ReviewFilter::All => ReviewFilter::Flagged,
                            ReviewFilter::Flagged => ReviewFilter::Bookmarked,
                            ReviewFilter::Bookmarked => ReviewFilter::Reviewed,
                            ReviewFilter::Reviewed => ReviewFilter::Unreviewed,
                            ReviewFilter::Unreviewed => ReviewFilter::All,
                        };
                        this.recompute_filter(cx);
                    })),
            );

        // Category chips strip
        let mut cat_strip = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .px_3()
            .py_1()
            .bg(theme::bg_panel())
            .border_b_1()
            .border_color(theme::border_subtle());

        for cat in TriageCategory::ALL {
            let count = self.doc.category_counts[cat as usize];
            if count == 0 && cat == TriageCategory::Other {
                continue;
            }
            let enabled = self.filter.is_category_enabled(cat);
            let color = theme::category_color(cat);
            let label = if zh { cat.label_zh() } else { cat.label_en() };
            cat_strip = cat_strip.child(
                div()
                    .id(SharedString::from(format!("cat-chip-{}", cat as u8)))
                    .px_2()
                    .py_0p5()
                    .rounded_sm()
                    .text_xs()
                    .cursor_pointer()
                    .border_1()
                    .border_color(if enabled { color } else { theme::border_subtle() })
                    .bg(if enabled {
                        theme::bg_elevated()
                    } else {
                        theme::bg_canvas()
                    })
                    .text_color(if enabled { color } else { theme::text_muted() })
                    .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
                        if ev.modifiers().shift {
                            this.filter.solo_category(cat);
                        } else {
                            this.filter.toggle_category(cat);
                        }
                        this.recompute_filter(cx);
                    }))
                    .child(format!("{label} ({count})")),
            );
        }
        cat_strip = cat_strip.child(
            div()
                .id("cat-reset")
                .px_2()
                .py_0p5()
                .text_xs()
                .cursor_pointer()
                .text_color(theme::text_muted())
                .on_click(cx.listener(|this, _, _, cx| {
                    this.filter.category_mask = TriageCategory::all_mask();
                    this.filter.section_filter = None;
                    this.filter.min_severity = LineSeverity::Info;
                    this.filter.review_filter = ReviewFilter::All;
                    this.recompute_filter(cx);
                }))
                .child(if zh {
                    "重置 (Shift+点按独显)"
                } else {
                    "Reset (Shift=Solo)"
                }),
        );

        // Left pane: virtualized outline tree
        let sec_count = self.doc.sections.len();
        let outline_list = uniform_list(
            "triage-outline",
            sec_count,
            cx.processor(|this, range: Range<usize>, _window, cx| {
                let mut rows = Vec::with_capacity(range.len());
                for sec_idx in range {
                    let sec = &this.doc.sections[sec_idx];
                    let active = this.filter.section_filter == Some(sec_idx);
                    let cat_color = theme::category_color(sec.category);
                    let title = sec.title.clone();
                    let line_span = sec.end_line.saturating_sub(sec.start_line);
                    let errs = sec.error_count;
                    let warns = sec.warn_count;
                    let start_line = sec.start_line;
                    let indent = if sec.depth > 0 { px(14.0) } else { px(6.0) };

                    rows.push(
                        div()
                            .id(SharedString::from(format!("sec-{sec_idx}")))
                            .h(px(24.0))
                            .pl(indent)
                            .pr_2()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_1()
                            .cursor_pointer()
                            .bg(if active {
                                theme::bg_selected()
                            } else {
                                theme::bg_panel()
                            })
                            .hover(|s| s.bg(theme::bg_hover()))
                            .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                                if ev.modifiers().shift {
                                    this.filter.section_filter =
                                        if this.filter.section_filter == Some(sec_idx) {
                                            None
                                        } else {
                                            Some(sec_idx)
                                        };
                                    this.recompute_filter(cx);
                                } else {
                                    this.filter.section_filter = None;
                                    this.recompute_filter(cx);
                                    this.jump_to_line(start_line, window, cx);
                                }
                                window.focus(&this.focus_handle, cx);
                            }))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .overflow_hidden()
                                    .child(div().w(px(6.0)).h(px(6.0)).rounded_full().bg(cat_color))
                                    .child(
                                        div()
                                            .text_xs()
                                            .truncate()
                                            .text_color(if active {
                                                theme::text_primary()
                                            } else {
                                                theme::text_secondary()
                                            })
                                            .child(title),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .text_xs()
                                    .when(errs > 0, |d| {
                                        d.child(
                                            div()
                                                .px_1()
                                                .rounded_sm()
                                                .bg(theme::tint_red())
                                                .text_color(theme::accent_red())
                                                .child(format!("{errs}E")),
                                        )
                                    })
                                    .when(warns > 0, |d| {
                                        d.child(
                                            div()
                                                .px_1()
                                                .rounded_sm()
                                                .bg(theme::tint_amber())
                                                .text_color(theme::accent_amber())
                                                .child(format!("{warns}W")),
                                        )
                                    })
                                    .child(
                                        div()
                                            .text_color(theme::text_muted())
                                            .child(format!("{line_span}")),
                                    ),
                            ),
                    );
                }
                rows
            }),
        )
        .track_scroll(&self.outline_scroll)
        .size_full();

        let left_pane = div()
            .w(px(260.0))
            .h_full()
            .flex()
            .flex_col()
            .bg(theme::bg_panel())
            .border_r_1()
            .border_color(theme::border_subtle())
            .child(
                div()
                    .px_2p5()
                    .py_1p5()
                    .border_b_1()
                    .border_color(theme::border_subtle())
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::text_secondary())
                            .child(if zh {
                                format!("章节/函数大纲 ({sec_count})")
                            } else {
                                format!("OUTLINE ({sec_count})")
                            }),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme::text_muted())
                            .child(if zh { "Shift=限定" } else { "Shift=Scope" }),
                    ),
            )
            .child(div().flex_1().overflow_hidden().child(outline_list));

        // Center pane: ultra-fast virtualized line stream (uniform_list)
        let row_count = self.filtered_indices.len();
        let lines_list = uniform_list(
            "triage-lines",
            row_count,
            cx.processor(|this, range: Range<usize>, _window, cx| {
                let mut rows = Vec::with_capacity(range.len());
                for visible_pos in range {
                    let line_idx = this.filtered_indices[visible_pos];
                    let entry = this.doc.lines[line_idx];
                    let text = this.doc.line_text(line_idx).to_string();
                    let is_selected = this.selected_line == Some(line_idx);
                    let mark = this.doc.marks.get(&line_idx).copied();
                    let has_note = this.doc.notes.contains_key(&line_idx);
                    let cat_color = theme::category_color(entry.category);

                    let row_bg = if is_selected {
                        theme::bg_selected()
                    } else if entry.severity == LineSeverity::Error {
                        theme::tint_red()
                    } else if entry.severity == LineSeverity::Warn {
                        theme::tint_amber()
                    } else if visible_pos % 2 == 1 {
                        rgb(0x0d131c)
                    } else {
                        theme::bg_canvas()
                    };

                    let text_col = match entry.severity {
                        LineSeverity::Error => rgb(0xffa4b4),
                        LineSeverity::Warn => rgb(0xfcd34d),
                        LineSeverity::Ok => rgb(0x86efac),
                        LineSeverity::Info => {
                            if entry.category == TriageCategory::Instruction {
                                theme::text_secondary()
                            } else {
                                theme::text_primary()
                            }
                        }
                    };

                    rows.push(
                        div()
                            .id(SharedString::from(format!("ln-{line_idx}")))
                            .h(px(22.0))
                            .px_2()
                            .flex()
                            .items_center()
                            .gap_2()
                            .bg(row_bg)
                            .border_l_2()
                            .border_color(if is_selected {
                                theme::accent_cyan()
                            } else if entry.severity >= LineSeverity::Warn {
                                theme::severity_color(entry.severity)
                            } else {
                                theme::bg_canvas()
                            })
                            .hover(|s| s.bg(theme::bg_hover()))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.select_line(line_idx, window, cx);
                                window.focus(&this.focus_handle, cx);
                            }))
                            .child(
                                div()
                                    .w(px(56.0))
                                    .text_xs()
                                    .text_color(theme::text_muted())
                                    .child(format!("{:>6}", entry.line_no)),
                            )
                            .child(
                                div()
                                    .w(px(34.0))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cat_color)
                                    .child(entry.category.short_tag()),
                            )
                            .when_some(mark, |d, m| {
                                d.child(
                                    div()
                                        .px_1()
                                        .rounded_sm()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .bg(theme::bg_elevated())
                                        .text_color(theme::mark_color(m))
                                        .child(m.short_tag()),
                                )
                            })
                            .when(has_note, |d| {
                                d.child(
                                    div()
                                        .text_xs()
                                        .text_color(theme::accent_cyan())
                                        .child("✎"),
                                )
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .text_xs()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_color(text_col)
                                    .child(text),
                            ),
                    );
                }
                rows
            }),
        )
        .track_scroll(&self.list_scroll)
        .size_full();

        let center_pane = div()
            .flex_1()
            .h_full()
            .flex()
            .flex_col()
            .bg(theme::bg_canvas())
            .overflow_hidden()
            .when_some(self.filter_error.clone(), |d, err| {
                d.child(
                    div()
                        .px_3()
                        .py_1()
                        .bg(theme::tint_red())
                        .text_xs()
                        .text_color(theme::accent_red())
                        .child(err),
                )
            })
            .child(div().flex_1().overflow_hidden().child(lines_list));

        let right_pane = self.render_inspector(cx);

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
            .child(format!(
                "Keys: j/k · n/N warn · e err · 1✓ 2! 3★ · h insns · / search · c copy  |  {:.1} KB",
                self.doc.byte_len() as f64 / 1024.0
            ));

        div()
            .id("triage-root")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::bg_canvas())
            .text_color(theme::text_primary())
            .child(toolbar)
            .when_some(elf_banner, |d, b| d.child(b))
            .child(filter_bar)
            .child(cat_strip)
            .child(
                div()
                    .flex_1()
                    .flex()
                    .overflow_hidden()
                    .child(left_pane)
                    .child(center_pane)
                    .child(right_pane),
            )
            .child(footer)
    }
}

impl TriageView {
    fn render_inspector(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let zh = self.zh;
        let selected = self.selected_line;

        let mut panel = div()
            .w(px(310.0))
            .h_full()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .bg(theme::bg_panel())
            .border_l_1()
            .border_color(theme::border_subtle())
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::text_secondary())
                    .child(if zh { "审查详情与批注" } else { "TRIAGE INSPECTOR" }),
            );

        if let Some(line_idx) = selected.filter(|&i| i < self.doc.lines.len()) {
            let entry = self.doc.lines[line_idx];
            let text = self.doc.line_text(line_idx).to_string();
            let copy_text = text.clone();
            let sec_title = self
                .doc
                .sections
                .get(entry.section_idx as usize)
                .map(|s| s.title.clone())
                .unwrap_or_else(|| "-".to_string());
            let mark = self.doc.marks.get(&line_idx).copied();

            panel = panel
                .child(
                    div()
                        .p_2()
                        .rounded_md()
                        .bg(theme::bg_elevated())
                        .border_1()
                        .border_color(theme::border_subtle())
                        .flex()
                        .flex_col()
                        .gap_1()
                        .text_xs()
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .child(
                                    div()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme::accent_cyan())
                                        .child(format!("Line #{}", entry.line_no)),
                                )
                                .child(
                                    div()
                                        .text_color(theme::severity_color(entry.severity))
                                        .child(entry.severity.label()),
                                ),
                        )
                        .child(
                            div()
                                .text_color(theme::text_secondary())
                                .child(format!(
                                    "{}: {}",
                                    if zh { "分类" } else { "Category" },
                                    if zh {
                                        entry.category.label_zh()
                                    } else {
                                        entry.category.label_en()
                                    }
                                )),
                        )
                        .child(
                            div()
                                .text_color(theme::text_muted())
                                .child(format!(
                                    "{}: {sec_title}",
                                    if zh { "所属章节" } else { "Section" }
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_1p5()
                        .child(
                            Button::new("mark-ok")
                                .xsmall()
                                .with_variant(if mark == Some(ReviewMark::Reviewed) {
                                    ButtonVariant::Success
                                } else {
                                    ButtonVariant::Secondary
                                })
                                .label(if zh { "✓ 已审 [1]" } else { "✓ OK [1]" })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.doc.toggle_mark(line_idx, ReviewMark::Reviewed);
                                    this.recompute_filter(cx);
                                })),
                        )
                        .child(
                            Button::new("mark-flag")
                                .xsmall()
                                .with_variant(if mark == Some(ReviewMark::Flagged) {
                                    ButtonVariant::Danger
                                } else {
                                    ButtonVariant::Secondary
                                })
                                .label(if zh { "! 存疑 [2]" } else { "! Issue [2]" })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.doc.toggle_mark(line_idx, ReviewMark::Flagged);
                                    this.recompute_filter(cx);
                                })),
                        )
                        .child(
                            Button::new("mark-pin")
                                .xsmall()
                                .with_variant(if mark == Some(ReviewMark::Bookmarked) {
                                    ButtonVariant::Warning
                                } else {
                                    ButtonVariant::Secondary
                                })
                                .label(if zh { "★ 书签 [3]" } else { "★ Pin [3]" })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.doc.toggle_mark(line_idx, ReviewMark::Bookmarked);
                                    this.recompute_filter(cx);
                                })),
                        )
                        .child(
                            Button::new("copy-line")
                                .xsmall()
                                .ghost()
                                .label(if zh { "复制 [c]" } else { "Copy [c]" })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        copy_text.clone(),
                                    ));
                                    this.status_msg =
                                        format!("Copied line #{} to clipboard", entry.line_no);
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme::text_muted())
                                .child(if zh { "批注（自动写入导出报告）" } else { "Review Note" }),
                        )
                        .child(Input::new(&self.note_input).xsmall()),
                )
                .child(
                    div()
                        .p_2()
                        .rounded_md()
                        .bg(theme::bg_canvas())
                        .border_1()
                        .border_color(theme::border_subtle())
                        .text_xs()
                        .text_color(theme::text_primary())
                        .child(text),
                );

            // Context window (+/- 4 lines)
            let ctx_start = line_idx.saturating_sub(3);
            let ctx_end = (line_idx + 4).min(self.doc.lines.len());
            let mut ctx_box = div()
                .flex_1()
                .p_2()
                .rounded_md()
                .bg(theme::bg_canvas())
                .border_1()
                .border_color(theme::border_subtle())
                .flex()
                .flex_col()
                .gap_0p5()
                .overflow_hidden()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::text_muted())
                        .mb_1()
                        .child(if zh { "上下文预览" } else { "Context Window" }),
                );
            for i in ctx_start..ctx_end {
                let is_curr = i == line_idx;
                ctx_box = ctx_box.child(
                    div()
                        .text_xs()
                        .truncate()
                        .px_1()
                        .bg(if is_curr {
                            theme::bg_selected()
                        } else {
                            theme::bg_canvas()
                        })
                        .text_color(if is_curr {
                            theme::accent_cyan()
                        } else {
                            theme::text_secondary()
                        })
                        .child(format!(
                            "{:>5} {}",
                            self.doc.lines[i].line_no,
                            self.doc.line_text(i)
                        )),
                );
            }
            panel = panel.child(ctx_box);
        } else {
            panel = panel.child(
                div()
                    .text_xs()
                    .text_color(theme::text_muted())
                    .child(if zh {
                        "点击任意行或按 j/k 即可全速审查与标注。"
                    } else {
                        "Click any line or press j/k to review at full speed."
                    }),
            );
        }

        panel
    }
}
