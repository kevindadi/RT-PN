//! High-speed categorized text triage engine for tens of thousands of lines of
//! real-time performance analysis reports (`elf2tdg --view cfg --format text`,
//! `ptpn` reports/logs, and arbitrary text artifacts).
//!
//! Designed for zero-copy line slicing (`Arc<str>`) and sub-millisecond
//! multi-facet filtering at 120 FPS in GPUI's virtualized list views.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum TriageCategory {
    HeaderOverview = 0,
    WcetTiming = 1,
    Function = 2,
    Block = 3,
    Instruction = 4,
    CallEdge = 5,
    ConcurrencyLock = 6,
    Diagnostic = 7,
    AlertViolation = 8,
    Other = 9,
}

impl TriageCategory {
    pub const ALL: [TriageCategory; 10] = [
        Self::HeaderOverview,
        Self::WcetTiming,
        Self::Function,
        Self::Block,
        Self::Instruction,
        Self::CallEdge,
        Self::ConcurrencyLock,
        Self::Diagnostic,
        Self::AlertViolation,
        Self::Other,
    ];

    #[inline]
    pub const fn bit(self) -> u16 {
        1u16 << (self as u8)
    }

    pub const fn all_mask() -> u16 {
        (1u16 << 10) - 1
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::HeaderOverview => "概览/配置",
            Self::WcetTiming => "WCET/时序",
            Self::Function => "函数/任务",
            Self::Block => "基本块/状态",
            Self::Instruction => "指令反汇编",
            Self::CallEdge => "调用/边",
            Self::ConcurrencyLock => "并发/锁/ISR",
            Self::Diagnostic => "诊断/假设",
            Self::AlertViolation => "告警/违规",
            Self::Other => "其他",
        }
    }

    pub const fn label_en(self) -> &'static str {
        match self {
            Self::HeaderOverview => "Overview",
            Self::WcetTiming => "WCET/Timing",
            Self::Function => "Functions",
            Self::Block => "Blocks/States",
            Self::Instruction => "Instructions",
            Self::CallEdge => "Calls/Edges",
            Self::ConcurrencyLock => "Locks/ISR",
            Self::Diagnostic => "Diagnostics",
            Self::AlertViolation => "Alerts",
            Self::Other => "Other",
        }
    }

    pub const fn short_tag(self) -> &'static str {
        match self {
            Self::HeaderOverview => "HDR",
            Self::WcetTiming => "TIM",
            Self::Function => "FN ",
            Self::Block => "BLK",
            Self::Instruction => "INS",
            Self::CallEdge => "EDG",
            Self::ConcurrencyLock => "LCK",
            Self::Diagnostic => "DGN",
            Self::AlertViolation => "ERR",
            Self::Other => "TXT",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum LineSeverity {
    Info = 0,
    Ok = 1,
    Warn = 2,
    Error = 3,
}

impl LineSeverity {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Ok => "OK",
            Self::Warn => "WARN",
            Self::Error => "ERR",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ReviewMark {
    Reviewed,
    Flagged,
    Bookmarked,
}

impl ReviewMark {
    pub const fn short_tag(self) -> &'static str {
        match self {
            Self::Reviewed => "OK",
            Self::Flagged => "ISSUE",
            Self::Bookmarked => "PIN",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewFilter {
    All,
    Unreviewed,
    Reviewed,
    Flagged,
    Bookmarked,
}

#[derive(Clone, Copy, Debug)]
pub struct IndexedLine {
    pub line_no: u32,
    pub byte_start: u32,
    pub byte_end: u32,
    pub section_idx: u16,
    pub category: TriageCategory,
    pub severity: LineSeverity,
}

#[derive(Clone, Debug)]
pub struct OutlineSection {
    pub id: usize,
    pub title: String,
    pub depth: u8,
    pub start_line: usize,
    pub end_line: usize,
    pub category: TriageCategory,
    pub warn_count: usize,
    pub error_count: usize,
}

#[derive(Clone, Debug)]
pub struct TriageFilter {
    pub category_mask: u16,
    pub hide_instructions: bool,
    pub min_severity: LineSeverity,
    pub review_filter: ReviewFilter,
    pub section_filter: Option<usize>,
    pub query: String,
    pub use_regex: bool,
    pub case_sensitive: bool,
}

impl Default for TriageFilter {
    fn default() -> Self {
        Self {
            category_mask: TriageCategory::all_mask(),
            hide_instructions: false,
            min_severity: LineSeverity::Info,
            review_filter: ReviewFilter::All,
            section_filter: None,
            query: String::new(),
            use_regex: false,
            case_sensitive: false,
        }
    }
}

impl TriageFilter {
    pub fn toggle_category(&mut self, cat: TriageCategory) {
        self.category_mask ^= cat.bit();
    }

    pub fn is_category_enabled(&self, cat: TriageCategory) -> bool {
        (self.category_mask & cat.bit()) != 0
    }

    pub fn solo_category(&mut self, cat: TriageCategory) {
        if self.category_mask == cat.bit() {
            self.category_mask = TriageCategory::all_mask();
        } else {
            self.category_mask = cat.bit();
        }
    }
}

#[derive(Clone, Debug)]
pub struct TriageDocument {
    pub source_name: String,
    pub source_path: Option<PathBuf>,
    raw: Arc<str>,
    pub lines: Vec<IndexedLine>,
    pub sections: Vec<OutlineSection>,
    pub category_counts: [usize; 10],
    pub severity_counts: [usize; 4],
    pub marks: HashMap<usize, ReviewMark>,
    pub notes: HashMap<usize, String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TriageSession {
    pub version: u32,
    pub source_name: String,
    pub marks: HashMap<usize, ReviewMark>,
    pub notes: HashMap<usize, String>,
}

impl TriageDocument {
    pub fn from_text(source_name: impl Into<String>, source_path: Option<PathBuf>, text: String) -> Self {
        let raw: Arc<str> = Arc::from(text);
        let bytes = raw.as_bytes();
        let mut lines = Vec::with_capacity((bytes.len() / 48).max(64));
        let mut sections: Vec<OutlineSection> = Vec::new();
        let mut category_counts = [0usize; 10];
        let mut severity_counts = [0usize; 4];

        // Seed root outline section so every line has a valid section_idx.
        sections.push(OutlineSection {
            id: 0,
            title: "Document Top".to_string(),
            depth: 0,
            start_line: 0,
            end_line: 0,
            category: TriageCategory::HeaderOverview,
            warn_count: 0,
            error_count: 0,
        });

        let mut current_section: usize = 0;
        let mut current_section_cat = TriageCategory::HeaderOverview;
        let mut pos: usize = 0;
        let mut line_no: u32 = 1;

        while pos <= bytes.len() {
            let start = pos;
            let mut end = start;
            while end < bytes.len() && bytes[end] != b'\n' {
                end += 1;
            }
            let mut trimmed_end = end;
            if trimmed_end > start && bytes[trimmed_end - 1] == b'\r' {
                trimmed_end -= 1;
            }
            let line_str = &raw[start..trimmed_end];
            let line_idx = lines.len();

            if let Some((title, depth, sec_cat)) = detect_outline_heading(line_str) {
                if let Some(prev) = sections.get_mut(current_section) {
                    prev.end_line = line_idx;
                }
                let next_id = sections.len();
                sections.push(OutlineSection {
                    id: next_id,
                    title,
                    depth,
                    start_line: line_idx,
                    end_line: line_idx,
                    category: sec_cat,
                    warn_count: 0,
                    error_count: 0,
                });
                current_section = next_id;
                current_section_cat = sec_cat;
            }

            let (category, severity) = classify_line(line_str, current_section_cat);
            category_counts[category as usize] += 1;
            severity_counts[severity as usize] += 1;

            if let Some(sec) = sections.get_mut(current_section) {
                sec.end_line = line_idx + 1;
                match severity {
                    LineSeverity::Warn => sec.warn_count += 1,
                    LineSeverity::Error => sec.error_count += 1,
                    _ => {}
                }
            }

            lines.push(IndexedLine {
                line_no,
                byte_start: start as u32,
                byte_end: trimmed_end as u32,
                section_idx: current_section.min(u16::MAX as usize) as u16,
                category,
                severity,
            });

            line_no += 1;
            if end >= bytes.len() {
                break;
            }
            pos = end + 1;
        }

        // Drop empty "Document Top" if line 0 immediately opened a real section.
        if sections.len() > 1 && sections[0].end_line == 0 {
            sections[0].title = sections[1].title.clone();
            sections[0].category = sections[1].category;
            sections[0].start_line = sections[1].start_line;
            sections[0].end_line = sections[1].end_line;
            sections[0].warn_count = sections[1].warn_count;
            sections[0].error_count = sections[1].error_count;
            sections.remove(1);
            for line in &mut lines {
                if line.section_idx > 0 {
                    line.section_idx -= 1;
                }
            }
            for (idx, sec) in sections.iter_mut().enumerate() {
                sec.id = idx;
            }
        }

        Self {
            source_name: source_name.into(),
            source_path,
            raw,
            lines,
            sections,
            category_counts,
            severity_counts,
            marks: HashMap::new(),
            notes: HashMap::new(),
        }
    }

    #[inline]
    pub fn line_text(&self, index: usize) -> &str {
        let Some(entry) = self.lines.get(index) else {
            return "";
        };
        &self.raw[entry.byte_start as usize..entry.byte_end as usize]
    }

    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    pub fn byte_len(&self) -> usize {
        self.raw.len()
    }

    pub fn set_mark(&mut self, line_idx: usize, mark: Option<ReviewMark>) {
        match mark {
            Some(m) => {
                self.marks.insert(line_idx, m);
            }
            None => {
                self.marks.remove(&line_idx);
            }
        }
    }

    pub fn toggle_mark(&mut self, line_idx: usize, mark: ReviewMark) {
        if self.marks.get(&line_idx) == Some(&mark) {
            self.marks.remove(&line_idx);
        } else {
            self.marks.insert(line_idx, mark);
        }
    }

    pub fn mark_counts(&self) -> (usize, usize, usize) {
        let mut reviewed = 0;
        let mut flagged = 0;
        let mut bookmarked = 0;
        for mark in self.marks.values() {
            match mark {
                ReviewMark::Reviewed => reviewed += 1,
                ReviewMark::Flagged => flagged += 1,
                ReviewMark::Bookmarked => bookmarked += 1,
            }
        }
        (reviewed, flagged, bookmarked)
    }

    /// Returns `(warn_and_error_total, warn_and_error_triaged)`.
    pub fn alert_triage_progress(&self) -> (usize, usize) {
        let mut total = 0usize;
        let mut done = 0usize;
        for (idx, line) in self.lines.iter().enumerate() {
            if line.severity >= LineSeverity::Warn {
                total += 1;
                if self.marks.contains_key(&idx) {
                    done += 1;
                }
            }
        }
        (total, done)
    }

    pub fn to_session_json(&self) -> Result<String, String> {
        let session = TriageSession {
            version: 1,
            source_name: self.source_name.clone(),
            marks: self.marks.clone(),
            notes: self.notes.clone(),
        };
        serde_json::to_string_pretty(&session).map_err(|e| format!("cannot serialize session: {e}"))
    }

    pub fn apply_session_json(&mut self, json_text: &str) -> Result<usize, String> {
        let session: TriageSession =
            serde_json::from_str(json_text).map_err(|e| format!("invalid triage session: {e}"))?;
        let mut applied = 0usize;
        for (line_idx, mark) in session.marks {
            if line_idx < self.lines.len() {
                self.marks.insert(line_idx, mark);
                applied += 1;
            }
        }
        for (line_idx, note) in session.notes {
            if line_idx < self.lines.len() && !note.trim().is_empty() {
                self.notes.insert(line_idx, note);
            }
        }
        Ok(applied)
    }

    /// Compute a compact categorized diff report comparing a baseline text document
    /// against `self`, focused on changed/added/removed lines across all sections.
    pub fn build_diff_report(&self, baseline: &TriageDocument) -> String {
        use std::collections::HashSet;
        let base_set: HashSet<&str> = (0..baseline.line_count())
            .map(|i| baseline.line_text(i).trim())
            .filter(|s| !s.is_empty())
            .collect();
        let curr_set: HashSet<&str> = (0..self.line_count())
            .map(|i| self.line_text(i).trim())
            .filter(|s| !s.is_empty())
            .collect();

        let mut added = Vec::new();
        for i in 0..self.line_count() {
            let line = self.line_text(i);
            let t = line.trim();
            if !t.is_empty() && !base_set.contains(t) {
                added.push((self.lines[i].line_no, line));
            }
        }
        let mut removed = Vec::new();
        for i in 0..baseline.line_count() {
            let line = baseline.line_text(i);
            let t = line.trim();
            if !t.is_empty() && !curr_set.contains(t) {
                removed.push((baseline.lines[i].line_no, line));
            }
        }

        let mut out = String::new();
        out.push_str("# REPORT DIFF SUMMARY\n\n");
        out.push_str(&format!(
            "baseline         {} ({} lines, {} warn, {} err)\n",
            baseline.source_name,
            baseline.line_count(),
            baseline.severity_counts[LineSeverity::Warn as usize],
            baseline.severity_counts[LineSeverity::Error as usize]
        ));
        out.push_str(&format!(
            "current          {} ({} lines, {} warn, {} err)\n",
            self.source_name,
            self.line_count(),
            self.severity_counts[LineSeverity::Warn as usize],
            self.severity_counts[LineSeverity::Error as usize]
        ));
        out.push_str(&format!(
            "delta            +{} added lines, -{} removed lines\n\n",
            added.len(),
            removed.len()
        ));

        out.push_str("## ADDED / CHANGED IN CURRENT\n");
        for (ln, text) in added.iter().take(20_000) {
            out.push_str(&format!("+ L{ln:<6} {text}\n"));
        }
        out.push_str("\n## REMOVED FROM BASELINE\n");
        for (ln, text) in removed.iter().take(20_000) {
            out.push_str(&format!("- L{ln:<6} {text}\n"));
        }
        out
    }

    /// Filter lines with O(N) cache-friendly scan. Returns matching 0-based line indices.
    pub fn filter(&self, filter: &TriageFilter) -> Result<Vec<usize>, String> {
        let query_trimmed = filter.query.trim();
        let compiled_regex: Option<Regex> = if !query_trimmed.is_empty() && filter.use_regex {
            Some(
                RegexBuilder::new(query_trimmed)
                    .case_insensitive(!filter.case_sensitive)
                    .build()
                    .map_err(|e| format!("invalid regex: {e}"))?,
            )
        } else {
            None
        };
        let needle_lower = if !query_trimmed.is_empty() && !filter.use_regex && !filter.case_sensitive {
            Some(query_trimmed.to_ascii_lowercase())
        } else {
            None
        };

        let mut out = Vec::with_capacity(self.lines.len().min(4096));
        let min_sev = filter.min_severity;
        let mask = filter.category_mask;

        for (idx, entry) in self.lines.iter().enumerate() {
            if let Some(sec_id) = filter.section_filter {
                if entry.section_idx as usize != sec_id {
                    continue;
                }
            }
            if filter.hide_instructions && entry.category == TriageCategory::Instruction {
                continue;
            }
            if (mask & entry.category.bit()) == 0 {
                continue;
            }
            if entry.severity < min_sev {
                continue;
            }
            match filter.review_filter {
                ReviewFilter::All => {}
                ReviewFilter::Unreviewed => {
                    if self.marks.contains_key(&idx) {
                        continue;
                    }
                }
                ReviewFilter::Reviewed => {
                    if self.marks.get(&idx) != Some(&ReviewMark::Reviewed) {
                        continue;
                    }
                }
                ReviewFilter::Flagged => {
                    if self.marks.get(&idx) != Some(&ReviewMark::Flagged) {
                        continue;
                    }
                }
                ReviewFilter::Bookmarked => {
                    if self.marks.get(&idx) != Some(&ReviewMark::Bookmarked) {
                        continue;
                    }
                }
            }
            if !query_trimmed.is_empty() {
                let text = &self.raw[entry.byte_start as usize..entry.byte_end as usize];
                if let Some(re) = &compiled_regex {
                    if !re.is_match(text) {
                        continue;
                    }
                } else if let Some(lower) = &needle_lower {
                    if !contains_ascii_icase(text, lower) {
                        continue;
                    }
                } else if !text.contains(query_trimmed) {
                    continue;
                }
            }
            out.push(idx);
        }
        Ok(out)
    }

    pub fn export_triage_markdown(&self) -> String {
        let (reviewed, flagged, bookmarked) = self.mark_counts();
        let mut out = String::new();
        out.push_str(&format!("# RT-PN Triage Report — {}\n\n", self.source_name));
        out.push_str(&format!(
            "- Lines: {}\n- Sections: {}\n- Warnings: {} | Errors: {}\n- Marks: {} flagged, {} bookmarked, {} reviewed\n\n",
            self.lines.len(),
            self.sections.len(),
            self.severity_counts[LineSeverity::Warn as usize],
            self.severity_counts[LineSeverity::Error as usize],
            flagged,
            bookmarked,
            reviewed
        ));

        let mut marked: Vec<(usize, ReviewMark)> = self.marks.iter().map(|(&k, &v)| (k, v)).collect();
        marked.sort_by_key(|(idx, _)| *idx);

        if !marked.is_empty() {
            out.push_str("## Marked Lines\n\n");
            for (idx, mark) in marked {
                let entry = &self.lines[idx];
                let sec_title = self
                    .sections
                    .get(entry.section_idx as usize)
                    .map(|s| s.title.as_str())
                    .unwrap_or("-");
                out.push_str(&format!(
                    "- **[{}]** L{} (`{}` · {}): `{}`\n",
                    mark.short_tag(),
                    entry.line_no,
                    sec_title,
                    entry.category.label_en(),
                    self.line_text(idx).trim()
                ));
                if let Some(note) = self.notes.get(&idx) {
                    if !note.trim().is_empty() {
                        out.push_str(&format!("  - Note: {}\n", note.trim()));
                    }
                }
            }
        }
        out
    }

    /// Generate a realistic multi-ten-thousand-line firmware CFG/WCET text report
    /// for stress testing and instant demonstration of categorized triage.
    pub fn generate_stress_fixture(num_functions: usize) -> String {
        let mut s = String::with_capacity(num_functions * 1600);
        s.push_str("Image\n=====\n");
        s.push_str("path             firmware-stress-demo.elf\n");
        s.push_str("arch             thumbv7em (Cortex-M4)\n");
        s.push_str("entry            0x08000100\n");
        s.push_str("cfg_schema       2.4\n\n");

        s.push_str("WCET\n====\n");
        s.push_str("backend          cfg-ipet (microlp)\n");
        s.push_str("frequency_hz     168000000\n");
        for i in 0..num_functions.min(24) {
            let status = if i % 11 == 0 {
                "unbounded (recursive-cycle)"
            } else if i % 5 == 0 {
                "partial (unresolved-indirect-call)"
            } else {
                "bounded"
            };
            s.push_str(&format!(
                "  root task_{i:03}  status={status}  cycles={}.0  time_us={:.2}\n",
                420 + i * 37,
                (420.0 + i as f64 * 37.0) / 168.0
            ));
        }

        s.push_str("\nLock events\n===========\n");
        for i in 0..(num_functions / 4).max(4) {
            s.push_str(&format!(
                "  @0x0800{:04x}  acquire mutex_bus_{}  in fn_{:04}  api=xSemaphoreTake\n",
                0x1000 + i * 16,
                i % 4,
                i * 3
            ));
        }

        s.push_str("\nDiagnostics\n===========\n");
        for i in 0..(num_functions / 6).max(6) {
            if i % 3 == 0 {
                s.push_str(&format!(
                    "  [error] unresolved-call at 0x0800{:04x} in fn_{:04}: indirect branch target unknown\n",
                    0x2000 + i * 24,
                    i * 5
                ));
            } else {
                s.push_str(&format!(
                    "  [warning] loop-bound-assumed at 0x0800{:04x} in fn_{:04}: default cap 32 applied\n",
                    0x2000 + i * 24,
                    i * 5
                ));
            }
        }
        s.push('\n');

        for f in 0..num_functions {
            let base = 0x0800_4000usize + f * 0x100;
            let status = if f % 29 == 0 {
                "unbounded"
            } else if f % 13 == 0 {
                "partial"
            } else {
                "bounded"
            };
            s.push_str(&format!("function fn_{f:04}\n"));
            s.push_str("----------------\n");
            s.push_str(&format!("id               fn:0x{base:08x}\n"));
            s.push_str(&format!("address          0x{base:08x} (96 bytes)\n"));
            s.push_str(&format!(
                "wcet             {status}, {}.0 cycle(s), {:.2} us\n",
                120 + (f % 40) * 11,
                (120.0 + (f % 40) as f64 * 11.0) / 168.0
            ));
            for b in 0..4usize {
                let bb = base + b * 0x20;
                s.push_str(&format!(
                    "  block bb:0x{bb:08x}  0x{bb:08x}  32B  cycles {}..{}  terminator={}\n",
                    6 + b * 2,
                    12 + b * 3,
                    if b == 3 { "return" } else if b == 1 { "call" } else { "branch" }
                ));
                s.push_str("    instructions:\n");
                for ins in 0..8usize {
                    let addr = bb + ins * 4;
                    let mnem = match (b + ins) % 6 {
                        0 => "push {r4, r5, lr}",
                        1 => "ldr r0, [r1, #4]",
                        2 => "add r0, r0, #1",
                        3 => "cmp r0, #32",
                        4 => "bl #0x08004100  [call]",
                        _ => "bne #0x08004020",
                    };
                    s.push_str(&format!("      0x{addr:08x}  4B  {mnem}\n"));
                }
                if b == 1 {
                    s.push_str(&format!(
                        "    calls:\n      @0x{:08x} -> fn_{:04}  [direct]\n",
                        bb + 16,
                        (f + 1) % num_functions.max(1)
                    ));
                }
                s.push_str(&format!(
                    "    edges:\n      -> bb:0x{:08x} fallthrough\n",
                    bb + 0x20
                ));
            }
            s.push('\n');
        }
        s
    }
}

#[inline]
fn contains_ascii_icase(haystack: &str, needle_lower: &str) -> bool {
    let h = haystack.as_bytes();
    let n = needle_lower.as_bytes();
    if n.is_empty() {
        return true;
    }
    if n.len() > h.len() {
        return false;
    }
    let first = n[0];
    let limit = h.len() - n.len();
    let mut i = 0;
    while i <= limit {
        if h[i].to_ascii_lowercase() == first {
            let mut matched = true;
            for j in 1..n.len() {
                if h[i + j].to_ascii_lowercase() != n[j] {
                    matched = false;
                    break;
                }
            }
            if matched {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn detect_outline_heading(line: &str) -> Option<(String, u8, TriageCategory)> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.len() > 120 {
        return None;
    }
    // elf2tdg `--format text` function headers: `function main`
    if let Some(rest) = trimmed.strip_prefix("function ") {
        if !rest.is_empty() && !line.starts_with(' ') {
            return Some((format!("fn {}", rest.trim()), 1, TriageCategory::Function));
        }
    }
    // Markdown headings
    if let Some(rest) = trimmed.strip_prefix("## ") {
        return Some((rest.trim().to_string(), 1, section_category_for_title(rest)));
    }
    if let Some(rest) = trimmed.strip_prefix("# ") {
        return Some((rest.trim().to_string(), 0, section_category_for_title(rest)));
    }
    // Known elf2tdg `--format text` top-level section titles
    if !line.starts_with(' ') {
        let lower = trimmed.to_ascii_lowercase();
        let known = match lower.as_str() {
            "image" | "program" | "elf layout" | "configuration" | "summary" => {
                Some(TriageCategory::HeaderOverview)
            }
            "execution roots" | "functions" | "tasks" => Some(TriageCategory::Function),
            "timing" | "analysis models" | "wcet" | "layered system model" | "timeline" => {
                Some(TriageCategory::WcetTiming)
            }
            "interprocedural call graph" | "control-flow graph" | "edges" => {
                Some(TriageCategory::CallEdge)
            }
            "concurrency annotations" | "lock events" | "locks" | "resources" => {
                Some(TriageCategory::ConcurrencyLock)
            }
            "diagnostics" | "caveats" | "assumptions" => Some(TriageCategory::Diagnostic),
            "deadlock" | "deadlocks" | "deadlock counterexample" => {
                Some(TriageCategory::AlertViolation)
            }
            _ => None,
        };
        if let Some(cat) = known {
            return Some((trimmed.to_string(), 0, cat));
        }
        // PTPN workbench all-caps headers like `TASK GRAPH  ·  ...`, `STATE SPACE`, `PTPN STRUCTURE`
        if trimmed.len() >= 4
            && trimmed
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || " /-_·:".contains(c))
            && trimmed.chars().any(|c| c.is_ascii_uppercase())
            && !trimmed.starts_with("0X")
        {
            return Some((trimmed.to_string(), 0, section_category_for_title(trimmed)));
        }
    }
    None
}

fn section_category_for_title(title: &str) -> TriageCategory {
    let lower = title.to_ascii_lowercase();
    if lower.contains("deadlock") || lower.contains("error") || lower.contains("miss") {
        TriageCategory::AlertViolation
    } else if lower.contains("wcet") || lower.contains("wcrt") || lower.contains("timing") || lower.contains("timeline") {
        TriageCategory::WcetTiming
    } else if lower.contains("lock") || lower.contains("concur") || lower.contains("isr") {
        TriageCategory::ConcurrencyLock
    } else if lower.contains("diag") || lower.contains("caveat") || lower.contains("assum") {
        TriageCategory::Diagnostic
    } else if lower.contains("call") || lower.contains("edge") || lower.contains("cfg") {
        TriageCategory::CallEdge
    } else if lower.contains("func") || lower.contains("task") || lower.contains("root") {
        TriageCategory::Function
    } else if lower.contains("state") || lower.contains("block") || lower.contains("ptpn") {
        TriageCategory::Block
    } else {
        TriageCategory::HeaderOverview
    }
}

fn classify_line(line: &str, section_cat: TriageCategory) -> (TriageCategory, LineSeverity) {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.chars().all(|c| c == '-' || c == '=' || c == '─') {
        return (section_cat, LineSeverity::Info);
    }
    let lower = trimmed.to_ascii_lowercase();

    // High-priority error/violation detection
    if lower.contains("deadline miss")
        || lower.contains("deadlock")
        || lower.contains("unbounded")
        || lower.contains("unschedulable")
        || lower.contains("[error]")
        || lower.contains("e-val-")
        || lower.contains("e-syn-")
        || lower.contains("violated")
        || lower.contains("overflow")
    {
        return (TriageCategory::AlertViolation, LineSeverity::Error);
    }

    // Warning / partial / unresolved / caveat detection
    let is_warn = lower.contains("partial")
        || lower.contains("unresolved")
        || lower.contains("[warning]")
        || lower.contains("caveat")
        || lower.contains("truncated")
        || lower.contains("assumed")
        || lower.contains("heuristic")
        || lower.contains("undecided");

    // Disassembly instruction lines: e.g. `0x08004000  4B  push {r4, lr}`
    if trimmed.starts_with("0x")
        && (trimmed.contains("  2B ") || trimmed.contains("  4B ") || trimmed.contains("  1B ") || trimmed.contains("  3B ") || trimmed.contains("  6B ") || trimmed.contains("  8B "))
    {
        return (
            TriageCategory::Instruction,
            if is_warn { LineSeverity::Warn } else { LineSeverity::Info },
        );
    }

    if trimmed.starts_with("function ") {
        return (TriageCategory::Function, LineSeverity::Info);
    }
    if trimmed.starts_with("block ") || trimmed.starts_with("S") && trimmed.contains("M=") {
        return (
            TriageCategory::Block,
            if is_warn { LineSeverity::Warn } else { LineSeverity::Info },
        );
    }
    if trimmed.starts_with("-> ") || trimmed.starts_with("@0x") || trimmed.starts_with("calls:") || trimmed.starts_with("edges:") {
        return (
            TriageCategory::CallEdge,
            if is_warn { LineSeverity::Warn } else { LineSeverity::Info },
        );
    }
    if lower.contains("mutex")
        || lower.contains("spinlock")
        || lower.contains("semaphore")
        || lower.contains("acquire")
        || lower.contains("release")
        || lower.contains("spawn")
        || lower.contains("isr")
        || lower.contains("irq")
    {
        return (
            TriageCategory::ConcurrencyLock,
            if is_warn { LineSeverity::Warn } else { LineSeverity::Info },
        );
    }
    if lower.starts_with("wcet")
        || lower.contains("wcrt")
        || lower.contains("bcrt")
        || lower.contains("cycles")
        || lower.contains("slack")
        || lower.contains("time_us")
        || lower.contains("time_ns")
    {
        let sev = if is_warn {
            LineSeverity::Warn
        } else if lower.contains("bounded") || lower.contains("meets") || lower.contains("schedulable") {
            LineSeverity::Ok
        } else {
            LineSeverity::Info
        };
        return (TriageCategory::WcetTiming, sev);
    }
    if is_warn {
        return (TriageCategory::Diagnostic, LineSeverity::Warn);
    }
    if lower.contains("schedulable") || lower.contains("status=bounded") {
        return (section_cat, LineSeverity::Ok);
    }
    (section_cat, LineSeverity::Info)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn indexes_and_filters_50k_lines_fast() {
        // ~1000 functions * ~50 lines = ~50,000+ lines
        let text = TriageDocument::generate_stress_fixture(1000);
        let t0 = Instant::now();
        let doc = TriageDocument::from_text("stress.txt", None, text);
        let index_ms = t0.elapsed().as_millis();
        assert!(doc.line_count() > 45_000, "got {} lines", doc.line_count());
        assert!(doc.sections.len() >= 1000);
        assert!(doc.severity_counts[LineSeverity::Error as usize] > 0);
        assert!(doc.severity_counts[LineSeverity::Warn as usize] > 0);

        let mut filter = TriageFilter::default();
        filter.hide_instructions = true;
        filter.min_severity = LineSeverity::Warn;
        let t1 = Instant::now();
        let hits = doc.filter(&filter).expect("filter");
        let filter_ms = t1.elapsed().as_millis();
        assert!(!hits.is_empty());
        assert!(hits.len() < doc.line_count() / 5);
        // Sanity check performance budget even in debug mode
        assert!(index_ms < 5000, "index took {index_ms}ms");
        assert!(filter_ms < 1000, "filter took {filter_ms}ms");
    }

    #[test]
    fn supports_marks_and_markdown_export() {
        let mut doc = TriageDocument::from_text(
            "demo.txt",
            None,
            "WCET\n====\n  root main  status=partial  cycles=120.0\n  root isr  status=unbounded\n"
                .to_string(),
        );
        doc.toggle_mark(3, ReviewMark::Flagged);
        doc.notes.insert(3, "Check recursive handler".to_string());
        let (rev, flg, bmk) = doc.mark_counts();
        assert_eq!((rev, flg, bmk), (0, 1, 0));

        let mut filter = TriageFilter::default();
        filter.review_filter = ReviewFilter::Flagged;
        assert_eq!(doc.filter(&filter).unwrap(), vec![3]);

        let md = doc.export_triage_markdown();
        assert!(md.contains("[ISSUE]"));
        assert!(md.contains("Check recursive handler"));

        // Verify triage session save/restore & alert progress
        let (total_alerts, done_before) = doc.alert_triage_progress();
        assert_eq!(total_alerts, 2); // partial (Warn) + unbounded (Error)
        assert_eq!(done_before, 1);

        let session_json = doc.to_session_json().expect("serialize session");
        let mut reloaded = TriageDocument::from_text(
            "demo.txt",
            None,
            "WCET\n====\n  root main  status=partial  cycles=120.0\n  root isr  status=unbounded\n"
                .to_string(),
        );
        let applied = reloaded.apply_session_json(&session_json).expect("apply session");
        assert_eq!(applied, 1);
        assert_eq!(reloaded.marks.get(&3), Some(&ReviewMark::Flagged));
        assert_eq!(
            reloaded.notes.get(&3).map(String::as_str),
            Some("Check recursive handler")
        );

        // Verify baseline diff report highlights added and removed lines
        let next = TriageDocument::from_text(
            "demo_v2.txt",
            None,
            "WCET\n====\n  root main  status=bounded  cycles=90.0\n  root isr  status=unbounded\n  [error] deadline miss on task_fast\n"
                .to_string(),
        );
        let diff = next.build_diff_report(&doc);
        assert!(diff.contains("# REPORT DIFF SUMMARY"));
        assert!(diff.contains("demo.txt"));
        assert!(diff.contains("demo_v2.txt"));
        assert!(diff.contains("ADDED / CHANGED IN CURRENT"));
        assert!(diff.contains("deadline miss"));
        assert!(diff.contains("REMOVED FROM BASELINE"));
        assert!(diff.contains("status=partial"));
    }

    #[test]
    fn triages_real_elf2tdg_text_report() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(std::path::Path::parent)
            .expect("repo root");
        let elf = root.join("examples/elf2tdg/rust-concurrency/artifacts/rust-concurrency-analysis.elf");
        let profile = root.join("examples/elf2tdg/profiles/cortex-m4-pipeline.toml");
        if crate::binary::resolve_elf2tdg().is_none() || !elf.is_file() {
            return;
        }
        let opts = crate::binary::BinaryOptions {
            board_profile: profile.is_file().then(|| profile.display().to_string()),
            ..Default::default()
        };
        let (_path, text) = crate::binary::export_text_report(&elf, &opts, false)
            .expect("export_text_report must succeed");
        let doc = TriageDocument::from_text("rust-concurrency.txt", None, text);
        assert!(doc.line_count() > 200, "expected detailed CFG report, got {}", doc.line_count());
        assert!(doc.sections.len() >= 5);
        assert!(doc.category_counts[TriageCategory::Instruction as usize] > 0);
        assert!(doc.category_counts[TriageCategory::WcetTiming as usize] > 0);
    }
}
