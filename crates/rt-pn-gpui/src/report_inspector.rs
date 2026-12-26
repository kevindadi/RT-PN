//! High-speed virtualized Report Inspector for large structured text outputs
//! (`elf2tdg --view cfg --format text`, `ptpn` stages/reports, and arbitrary logs).
//!
//! Uses zero-copy `Arc<str>` indexing + GPUI `uniform_list` for 60 FPS scrolling
//! and keyboard-driven categorized review across tens of thousands of lines.

use std::path::PathBuf;
use std::time::Instant;

use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::Sizable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rt_pn_core::triage::{
    LineSeverity, ReviewFilter, ReviewMark, TriageCategory, TriageDocument, TriageFilter,
};

use crate::theme;

const ROW_HEIGHT: f32 = 22.0;

pub struct ReportInspectorView {
    doc: TriageDocument,
    baseline_doc: Option<TriageDocument>,
    filter: TriageFilter,
    visible_lines: Vec<usize>,
    selected_pos: Option<usize>,
    filter_ms: f64,
    index_ms: f64,
    regex_error: Option<String>,
    status_line: String,
    search_input: Entity<InputState>,
    note_input: Entity<InputState>,
    focus_handle: FocusHandle,
    list_scroll: UniformListScrollHandle,
    _subs: Vec<Subscription>,
}

impl ReportInspectorView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Filter text or regex... (/)"));
        let note_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Add review note for selected line...")
        });
        let focus_handle = cx.focus_handle();

        let sub_search = cx.subscribe(&search_input, |this, state, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change | InputEvent::PressEnter { .. }) {
                let text = state.read(cx).value().to_string();
                this.filter.query = text;
                this.recompute_filter(cx);
            }
        });
        let sub_note = cx.subscribe(&note_input, |this, state, event: &InputEvent, cx| {
            if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                let text = state.read(cx).value().to_string();
                this.save_note_for_selected(text, cx);
            }
        });

        let doc = TriageDocument::from_text(
            "No report loaded",
            None,
            "Open a text report (.txt / .log) or run ELF / PTPN analysis to inspect structured output here.\n"
                .to_string(),
        );
        let filter = TriageFilter::default();
        let visible_lines = doc.filter(&filter).unwrap_or_default();

        Self {
            doc,
            baseline_doc: None,
            filter,
            visible_lines,
            selected_pos: None,
            filter_ms: 0.0,
            index_ms: 0.0,
            regex_error: None,
            status_line: "Ready — open a text file or generate a report from Binary / Scheduling analysis.".to_string(),
            search_input,
            note_input,
            focus_handle,
            list_scroll: UniformListScrollHandle::new(),
            _subs: vec![sub_search, sub_note],
        }
    }

    pub fn load_document(
        &mut self,
        title: String,
        path: Option<PathBuf>,
        text: String,
        cx: &mut Context<Self>,
    ) {
        let t0 = Instant::now();
        self.doc = TriageDocument::from_text(title.clone(), path, text);
        self.index_ms = t0.elapsed().as_secs_f64() * 1000.0;
        self.filter.section_filter = None;
        self.selected_pos = None;
        self.status_line = format!(
            "Loaded {} — {} lines, {} sections, {} warnings, {} errors (indexed in {:.1} ms)",
            title,
            self.doc.line_count(),
            self.doc.sections.len(),
            self.doc.severity_counts[LineSeverity::Warn as usize],
            self.doc.severity_counts[LineSeverity::Error as usize],
            self.index_ms
        );
        self.recompute_filter(cx);
    }

    pub fn open_file_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let title = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("report.txt")
            .to_string();
        match std::fs::read_to_string(&path) {
            Ok(text) => self.load_document(title, Some(path), text, cx),
            Err(err) => {
                self.status_line = format!("Failed to read {}: {err}", path.display());
                cx.notify();
            }
        }
    }

    fn open_file_dialog(&mut self, cx: &mut Context<Self>) {
        let picked = rfd::FileDialog::new()
            .set_title("Open Text Report or Log")
            .add_filter("Text & Reports", &["txt", "log", "md", "json", "dot", "rtsl"])
            .add_filter("All Files", &["*"])
            .pick_file();
        if let Some(path) = picked {
            self.open_file_path(path, cx);
        }
    }

    fn save_session(&mut self, cx: &mut Context<Self>) {
        let Some(target) = rfd::FileDialog::new()
            .set_title("Save Review Session")
            .set_file_name("review-session.json")
            .add_filter("JSON", &["json"])
            .save_file()
        else {
            return;
        };
        match self.doc.to_session_json() {
            Ok(json) => match std::fs::write(&target, json) {
                Ok(_) => self.status_line = format!("Saved review session to {}", target.display()),
                Err(err) => self.status_line = format!("Write failed: {err}"),
            },
            Err(err) => self.status_line = err,
        }
        cx.notify();
    }

    fn load_session(&mut self, cx: &mut Context<Self>) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Load Review Session")
            .add_filter("JSON", &["json"])
            .pick_file()
        else {
            return;
        };
        match std::fs::read_to_string(&path).and_then(|s| {
            self.doc
                .apply_session_json(&s)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
        }) {
            Ok(count) => {
                self.status_line =
                    format!("Applied {count} review marks from {}", path.display());
                self.recompute_filter(cx);
            }
            Err(err) => {
                self.status_line = format!("Failed to load session: {err}");
                cx.notify();
            }
        }
    }

    fn compare_baseline(&mut self, cx: &mut Context<Self>) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Select Baseline Report to Compare")
            .add_filter("Text & Reports", &["txt", "log", "md", "json"])
            .add_filter("All Files", &["*"])
            .pick_file()
        else {
            return;
        };
        match std::fs::read_to_string(&path) {
            Ok(base_text) => {
                let base_name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("baseline.txt")
                    .to_string();
                let base_doc = TriageDocument::from_text(base_name.clone(), Some(path), base_text);
                let diff_text = self.doc.build_diff_report(&base_doc);
                self.baseline_doc = Some(base_doc);
                let title = format!("Diff: {} vs {}", base_name, self.doc.source_name);
                self.load_document(title, None, diff_text, cx);
            }
            Err(err) => {
                self.status_line = format!("Failed to read baseline: {err}");
                cx.notify();
            }
        }
    }

    fn export_markdown(&mut self, cx: &mut Context<Self>) {
        let Some(target) = rfd::FileDialog::new()
            .set_title("Export Review Summary (Markdown)")
            .set_file_name("report-review.md")
            .add_filter("Markdown", &["md"])
            .save_file()
        else {
            return;
        };
        let md = self.doc.export_triage_markdown();
        match std::fs::write(&target, md) {
            Ok(_) => self.status_line = format!("Exported review summary to {}", target.display()),
            Err(err) => self.status_line = format!("Export failed: {err}"),
        }
        cx.notify();
    }

    fn recompute_filter(&mut self, cx: &mut Context<Self>) {
        let t0 = Instant::now();
        match self.doc.filter(&self.filter) {
            Ok(indices) => {
                self.visible_lines = indices;
                self.regex_error = None;
                self.filter_ms = t0.elapsed().as_secs_f64() * 1000.0;
                if let Some(pos) = self.selected_pos {
                    if pos >= self.visible_lines.len() {
                        self.selected_pos = (!self.visible_lines.is_empty()).then_some(0);
                    }
                }
            }
            Err(err) => {
                self.regex_error = Some(err);
            }
        }
        cx.notify();
    }

    fn selected_line_index(&self) -> Option<usize> {
        let pos = self.selected_pos?;
        self.visible_lines.get(pos).copied()
    }

    fn select_pos(&mut self, pos: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.visible_lines.is_empty() {
            self.selected_pos = None;
            return;
        }
        let clamped = pos.min(self.visible_lines.len() - 1);
        self.selected_pos = Some(clamped);
        self.list_scroll
            .scroll_to_item(clamped, ScrollStrategy::Center);
        let note = self
            .selected_line_index()
            .and_then(|idx| self.doc.notes.get(&idx))
            .cloned()
            .unwrap_or_default();
        self.note_input.update(cx, |input, cx| {
            input.set_value(note, window, cx);
        });
        cx.notify();
    }

    fn save_note_for_selected(&mut self, text: String, cx: &mut Context<Self>) {
        let Some(line_idx) = self.selected_line_index() else {
            return;
        };
        let trimmed = text.trim().to_string();
        if trimmed.is_empty() {
            self.doc.notes.remove(&line_idx);
        } else {
            self.doc.notes.insert(line_idx, trimmed);
        }
        cx.notify();
    }

    fn mark_selected(&mut self, mark: ReviewMark, advance: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(line_idx) = self.selected_line_index() else {
            return;
        };
        self.doc.toggle_mark(line_idx, mark);
        if advance {
            let next = self.selected_pos.map(|p| p + 1).unwrap_or(0);
            if next < self.visible_lines.len() {
                self.select_pos(next, window, cx);
                return;
            }
        }
        cx.notify();
    }

    fn jump_alert(&mut self, min_sev: LineSeverity, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let n = self.visible_lines.len();
        if n == 0 {
            return;
        }
        let start = self.selected_pos.unwrap_or(0);
        for step in 1..=n {
            let pos = if forward {
                (start + step) % n
            } else {
                (start + n - (step % n)) % n
            };
            let line_idx = self.visible_lines[pos];
            if self.doc.lines[line_idx].severity >= min_sev {
                self.select_pos(pos, window, cx);
                return;
            }
        }
    }

    fn copy_selected_line(&mut self, cx: &mut Context<Self>) {
        if let Some(idx) = self.selected_line_index() {
            let text = self.doc.line_text(idx).to_string();
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            self.status_line = format!("Copied line {} to clipboard", idx + 1);
            cx.notify();
        }
    }

    fn handle_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.search_input.read(cx).focus_handle(cx).is_focused(window)
            || self.note_input.read(cx).focus_handle(cx).is_focused(window)
        {
            if event.keystroke.key == "escape" {
                window.focus(&self.focus_handle, cx);
            }
            return;
        }
        let key = event.keystroke.key.as_str();
        let shift = event.keystroke.modifiers.shift;
        match key {
            "j" | "down" => {
                let next = self.selected_pos.map(|p| p + 1).unwrap_or(0);
                self.select_pos(next, window, cx);
            }
            "k" | "up" => {
                let prev = self.selected_pos.unwrap_or(0).saturating_sub(1);
                self.select_pos(prev, window, cx);
            }
            "pagedown" => {
                let next = self.selected_pos.unwrap_or(0) + 30;
                self.select_pos(next, window, cx);
            }
            "pageup" => {
                let prev = self.selected_pos.unwrap_or(0).saturating_sub(30);
                self.select_pos(prev, window, cx);
            }
            "g" => {
                if shift {
                    let last = self.visible_lines.len().saturating_sub(1);
                    self.select_pos(last, window, cx);
                } else {
                    self.select_pos(0, window, cx);
                }
            }
            "n" => self.jump_alert(LineSeverity::Warn, !shift, window, cx),
            "e" => self.jump_alert(LineSeverity::Error, true, window, cx),
            "1" => self.mark_selected(ReviewMark::Reviewed, true, window, cx),
            "2" => self.mark_selected(ReviewMark::Flagged, true, window, cx),
            "3" => self.mark_selected(ReviewMark::Bookmarked, false, window, cx),
            "h" => {
                self.filter.hide_instructions = !self.filter.hide_instructions;
                self.recompute_filter(cx);
            }
            "/" => {
                let h = self.search_input.read(cx).focus_handle(cx);
                window.focus(&h, cx);
            }
            "c" => self.copy_selected_line(cx),
            _ => {}
        }
    }
}

impl Render for ReportInspectorView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let total_lines = self.doc.line_count();
        let visible_count = self.visible_lines.len();
        let (total_alerts, triaged_alerts) = self.doc.alert_triage_progress();
        let (rev_cnt, flag_cnt, bmk_cnt) = self.doc.mark_counts();

        // Top Action & Filter Toolbar
        let toolbar = div()
            .px_3()
            .py_2()
            .bg(theme::bg_panel())
            .border_b_1()
            .border_color(theme::border_subtle())
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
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
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::text_primary())
                                    .child(self.doc.source_name.clone()),
                            )
                            .child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded_sm()
                                    .bg(theme::bg_elevated())
                                    .text_xs()
                                    .text_color(theme::text_secondary())
                                    .child(format!(
                                        "{visible_count} / {total_lines} lines · {:.1} ms",
                                        self.filter_ms
                                    )),
                            )
                            .when(total_alerts > 0, |this| {
                                this.child(
                                    div()
                                        .px_2()
                                        .py_0p5()
                                        .rounded_sm()
                                        .bg(if triaged_alerts == total_alerts {
                                            theme::tint_green()
                                        } else {
                                            theme::tint_amber()
                                        })
                                        .text_xs()
                                        .text_color(if triaged_alerts == total_alerts {
                                            theme::accent_green()
                                        } else {
                                            theme::accent_amber()
                                        })
                                        .child(format!(
                                            "Alerts reviewed: {triaged_alerts} / {total_alerts}"
                                        )),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(
                                Button::new("ri-open")
                                    .xsmall()
                                    .outline()
                                    .label("Open File")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.open_file_dialog(cx);
                                    })),
                            )
                            .child(
                                Button::new("ri-diff")
                                    .xsmall()
                                    .ghost()
                                    .label("Compare Baseline")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.compare_baseline(cx);
                                    })),
                            )
                            .child(
                                Button::new("ri-save-sess")
                                    .xsmall()
                                    .ghost()
                                    .label("Save Session")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.save_session(cx);
                                    })),
                            )
                            .child(
                                Button::new("ri-load-sess")
                                    .xsmall()
                                    .ghost()
                                    .label("Load Session")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.load_session(cx);
                                    })),
                            )
                            .child(
                                Button::new("ri-export-md")
                                    .xsmall()
                                    .outline()
                                    .label("Export Markdown")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.export_markdown(cx);
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .w(px(280.0))
                            .child(Input::new(&self.search_input).cleanable(true).xsmall()),
                    )
                    .child(
                        Button::new("ri-regex")
                            .xsmall()
                            .with_variant(if self.filter.use_regex {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Ghost
                            })
                            .label("Regex")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.filter.use_regex = !this.filter.use_regex;
                                this.recompute_filter(cx);
                            })),
                    )
                    .child(
                        Button::new("ri-case")
                            .xsmall()
                            .with_variant(if self.filter.case_sensitive {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Ghost
                            })
                            .label("Case")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.filter.case_sensitive = !this.filter.case_sensitive;
                                this.recompute_filter(cx);
                            })),
                    )
                    .child(
                        Button::new("ri-hide-insn")
                            .xsmall()
                            .with_variant(if self.filter.hide_instructions {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Ghost
                            })
                            .label("Hide Disassembly (h)")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.filter.hide_instructions = !this.filter.hide_instructions;
                                this.recompute_filter(cx);
                            })),
                    )
                    .child(div().w(px(1.0)).h(px(16.0)).bg(theme::border_subtle()))
                    .children([
                        ("All", LineSeverity::Info),
                        ("Warn+", LineSeverity::Warn),
                        ("Errors", LineSeverity::Error),
                    ]
                    .into_iter()
                    .map(|(lbl, sev)| {
                        let active = self.filter.min_severity == sev;
                        Button::new(SharedString::from(format!("ri-sev-{lbl}")))
                            .xsmall()
                            .with_variant(if active {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Ghost
                            })
                            .label(lbl)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.filter.min_severity = sev;
                                this.recompute_filter(cx);
                            }))
                    }))
                    .child(div().w(px(1.0)).h(px(16.0)).bg(theme::border_subtle()))
                    .children([
                        ("All", ReviewFilter::All),
                        ("Unreviewed", ReviewFilter::Unreviewed),
                        ("Reviewed", ReviewFilter::Reviewed),
                        ("Flagged", ReviewFilter::Flagged),
                        ("Bookmarked", ReviewFilter::Bookmarked),
                    ]
                    .into_iter()
                    .map(|(lbl, rf)| {
                        let active = self.filter.review_filter == rf;
                        Button::new(SharedString::from(format!("ri-rev-{lbl}")))
                            .xsmall()
                            .with_variant(if active {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Ghost
                            })
                            .label(lbl)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.filter.review_filter = rf;
                                this.recompute_filter(cx);
                            }))
                    }))
                    .when_some(self.regex_error.clone(), |this, err| {
                        this.child(
                            div()
                                .text_xs()
                                .text_color(theme::accent_red())
                                .child(err),
                        )
                    }),
            );

        // Left Sidebar: Categories + Document Outline
        let mut cat_list = div().flex().flex_col().gap_0p5();
        for cat in TriageCategory::ALL {
            let count = self.doc.category_counts[cat as usize];
            let enabled = (self.filter.category_mask & cat.bit()) != 0;
            cat_list = cat_list.child(
                div()
                    .id(SharedString::from(format!("ri-cat-{}", cat as usize)))
                    .px_2()
                    .py_0p5()
                    .rounded_sm()
                    .cursor_pointer()
                    .bg(if enabled {
                        theme::bg_elevated()
                    } else {
                        theme::bg_panel()
                    })
                    .hover(|s| s.bg(theme::bg_hover()))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_xs()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.filter.category_mask ^= cat.bit();
                        this.recompute_filter(cx);
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div()
                                    .w(px(7.0))
                                    .h(px(7.0))
                                    .rounded_full()
                                    .bg(if enabled {
                                        theme::category_color(cat)
                                    } else {
                                        theme::border_strong()
                                    }),
                            )
                            .child(
                                div()
                                    .text_color(if enabled {
                                        theme::text_primary()
                                    } else {
                                        theme::text_muted()
                                    })
                                    .child(cat.label_en()),
                            ),
                    )
                    .child(
                        div()
                            .text_color(theme::text_muted())
                            .child(format!("{count}")),
                    ),
            );
        }

        let mut outline_list = div().flex().flex_col().gap_0p5();
        let all_sec_active = self.filter.section_filter.is_none();
        outline_list = outline_list.child(
            div()
                .id("ri-sec-all")
                .px_2()
                .py_1()
                .rounded_sm()
                .cursor_pointer()
                .bg(if all_sec_active {
                    theme::bg_selected()
                } else {
                    theme::bg_panel()
                })
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::text_primary())
                .on_click(cx.listener(|this, _, _, cx| {
                    this.filter.section_filter = None;
                    this.recompute_filter(cx);
                }))
                .child(format!("All Sections ({})", self.doc.sections.len())),
        );
        for sec in self.doc.sections.iter().take(400) {
            let sid = sec.id;
            let active = self.filter.section_filter == Some(sid);
            let title = sec.title.clone();
            let err_c = sec.error_count;
            let warn_c = sec.warn_count;
            outline_list = outline_list.child(
                div()
                    .id(SharedString::from(format!("ri-sec-{sid}")))
                    .pl(px(8.0 + (sec.depth as f32) * 10.0))
                    .pr_2()
                    .py_0p5()
                    .rounded_sm()
                    .cursor_pointer()
                    .bg(if active {
                        theme::bg_selected()
                    } else {
                        theme::bg_panel()
                    })
                    .hover(|s| s.bg(theme::bg_hover()))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_1()
                    .text_xs()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.filter.section_filter = if this.filter.section_filter == Some(sid) {
                            None
                        } else {
                            Some(sid)
                        };
                        this.recompute_filter(cx);
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(if active {
                                theme::text_primary()
                            } else {
                                theme::text_secondary()
                            })
                            .child(title),
                    )
                    .when(err_c > 0 || warn_c > 0, |this| {
                        this.child(
                            div()
                                .text_xs()
                                .text_color(if err_c > 0 {
                                    theme::accent_red()
                                } else {
                                    theme::accent_amber()
                                })
                                .child(if err_c > 0 {
                                    format!("{err_c}E")
                                } else {
                                    format!("{warn_c}W")
                                }),
                        )
                    }),
            );
        }

        let left_panel = div()
            .w(px(240.0))
            .flex_shrink_0()
            .h_full()
            .bg(theme::bg_panel())
            .border_r_1()
            .border_color(theme::border_subtle())
            .flex()
            .flex_col()
            .child(
                div()
                    .p_2()
                    .border_b_1()
                    .border_color(theme::border_subtle())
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
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme::text_muted())
                                    .child("CATEGORIES"),
                            )
                            .child(
                                Button::new("ri-cat-reset")
                                    .xsmall()
                                    .ghost()
                                    .label("All")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.filter.category_mask = TriageFilter::default().category_mask;
                                        this.recompute_filter(cx);
                                    })),
                            ),
                    )
                    .child(cat_list),
            )
            .child(
                div()
                    .id("ri-outline-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .p_2()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::text_muted())
                            .child("OUTLINE"),
                    )
                    .child(outline_list),
            );

        // Center Virtualized List
        let list_view = uniform_list(
            "report-inspector-lines",
            visible_count,
            cx.processor(
                |this: &mut Self,
                 range: std::ops::Range<usize>,
                 _window: &mut Window,
                 cx: &mut Context<Self>| {
                    range
                        .map(|row_pos| {
                            let line_idx = this.visible_lines[row_pos];
                            let entry = &this.doc.lines[line_idx];
                            let text = this.doc.line_text(line_idx).to_string();
                            let mark = this.doc.marks.get(&line_idx).copied();
                            let has_note = this.doc.notes.contains_key(&line_idx);
                            let selected = this.selected_pos == Some(row_pos);
                            let bg = if selected {
                                theme::bg_selected()
                            } else if entry.severity == LineSeverity::Error {
                                theme::tint_red()
                            } else if entry.severity == LineSeverity::Warn {
                                theme::tint_amber()
                            } else if row_pos % 2 == 1 {
                                rgb(0x0d141d)
                            } else {
                                theme::bg_canvas()
                            };
                            let text_col = match entry.severity {
                                LineSeverity::Error => theme::accent_red(),
                                LineSeverity::Warn => theme::accent_amber(),
                                LineSeverity::Ok => theme::accent_green(),
                                LineSeverity::Info => {
                                    if entry.category == TriageCategory::Instruction {
                                        theme::text_muted()
                                    } else {
                                        theme::text_primary()
                                    }
                                }
                            };

                            div()
                                .id(SharedString::from(format!("ri-row-{row_pos}")))
                                .h(px(ROW_HEIGHT))
                                .w_full()
                                .px_2()
                                .bg(bg)
                                .hover(|s| s.bg(theme::bg_hover()))
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_xs()
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.select_pos(row_pos, window, cx);
                                }))
                                .child(
                                    div()
                                        .w(px(54.0))
                                        .text_right()
                                        .text_color(theme::text_muted())
                                        .child(format!("{}", entry.line_no)),
                                )
                                .child(
                                    div()
                                        .w(px(6.0))
                                        .h(px(12.0))
                                        .rounded_sm()
                                        .bg(theme::category_color(entry.category)),
                                )
                                .child(
                                    div()
                                        .w(px(46.0))
                                        .text_color(mark.map(theme::mark_color).unwrap_or(theme::text_muted()))
                                        .font_weight(FontWeight::BOLD)
                                        .child(
                                            mark.map(|m| m.short_tag())
                                                .unwrap_or(if has_note { "NOTE" } else { "" }),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_color(text_col)
                                        .child(text),
                                )
                        })
                        .collect::<Vec<_>>()
                },
            ),
        )
        .track_scroll(&self.list_scroll)
        .size_full();

        // Bottom Review & Notes Bar
        let selected_summary = self
            .selected_line_index()
            .map(|idx| {
                let e = &self.doc.lines[idx];
                format!("Line {} · {} · {:?}", e.line_no, e.category.label_en(), e.severity)
            })
            .unwrap_or_else(|| "Select a line (j/k) to inspect, annotate, or mark review status".to_string());

        let bottom_bar = div()
            .px_3()
            .py_2()
            .bg(theme::bg_panel())
            .border_t_1()
            .border_color(theme::border_subtle())
            .flex()
            .flex_col()
            .gap_1p5()
            .child(
                div()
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
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::text_primary())
                                    .child(selected_summary),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme::text_muted())
                                    .child(format!(
                                        "Reviewed: {rev_cnt} · Flagged: {flag_cnt} · Bookmarked: {bmk_cnt}"
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                Button::new("ri-prev-warn")
                                    .xsmall()
                                    .ghost()
                                    .label("Prev Alert (N)")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.jump_alert(LineSeverity::Warn, false, window, cx);
                                    })),
                            )
                            .child(
                                Button::new("ri-next-warn")
                                    .xsmall()
                                    .ghost()
                                    .label("Next Alert (n)")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.jump_alert(LineSeverity::Warn, true, window, cx);
                                    })),
                            )
                            .child(
                                Button::new("ri-mark-ok")
                                    .xsmall()
                                    .outline()
                                    .label("Reviewed (1)")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.mark_selected(ReviewMark::Reviewed, true, window, cx);
                                    })),
                            )
                            .child(
                                Button::new("ri-mark-flag")
                                    .xsmall()
                                    .outline()
                                    .label("Flag Issue (2)")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.mark_selected(ReviewMark::Flagged, true, window, cx);
                                    })),
                            )
                            .child(
                                Button::new("ri-mark-pin")
                                    .xsmall()
                                    .ghost()
                                    .label("Bookmark (3)")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.mark_selected(ReviewMark::Bookmarked, false, window, cx);
                                    })),
                            )
                            .child(
                                Button::new("ri-copy")
                                    .xsmall()
                                    .ghost()
                                    .label("Copy (c)")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.copy_selected_line(cx);
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .child(Input::new(&self.note_input).xsmall()),
                    )
                    .child(
                        Button::new("ri-save-note")
                            .xsmall()
                            .outline()
                            .label("Save Note")
                            .on_click(cx.listener(|this, _, _, cx| {
                                let val = this.note_input.read(cx).value().to_string();
                                this.save_note_for_selected(val, cx);
                            })),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme::text_muted())
                            .truncate()
                            .child(self.status_line.clone()),
                    ),
            );

        div()
            .id("report-inspector-root")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .size_full()
            .overflow_hidden()
            .bg(theme::bg_canvas())
            .flex()
            .flex_col()
            .child(toolbar)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(left_panel)
                    .child(div().flex_1().min_w_0().h_full().child(list_view)),
            )
            .child(bottom_bar)
    }
}
