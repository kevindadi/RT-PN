//! Project persistence (`.rtpn` v2), CLI startup arguments, unified scheduling
//! analysis orchestration, and Markdown / JSON / self-contained HTML exporters.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::binary::{BinaryOptions, ElfWorkflow};
use crate::cli::{self, PolicyCompareLane, PolicySweepRow, RunOptions};
use crate::graph::Graph;
use crate::model::AnalysisResult;
use crate::system_model::{self, SystemModel};
use crate::workbench::{self, WorkbenchDocs};
use crate::TraceStep;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectBudgets {
    pub max_states: u64,
    pub timeout_secs: u64,
    pub max_memory_mb: u64,
}

impl Default for ProjectBudgets {
    fn default() -> Self {
        Self {
            max_states: 20_000,
            timeout_secs: 120,
            max_memory_mb: 2_048,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ProjectSolverOptions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reduction: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub canonicalization: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extrapolation: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub horizon: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_on_miss: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub certify_periodic: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_max_suspension: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_suspension_threshold: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_suspension_task: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery_cost: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority_wcrt_task: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_dominance_task: Option<String>,
}

impl ProjectSolverOptions {
    pub fn from_run_options(opts: &RunOptions) -> Self {
        Self {
            reduction: (!opts.reduction.is_empty()).then(|| opts.reduction.clone()),
            canonicalization: (!opts.canonicalization.is_empty())
                .then(|| opts.canonicalization.clone()),
            extrapolation: Some(opts.extrapolation),
            horizon: opts.horizon,
            stop_on_miss: Some(opts.stop_on_miss),
            certify_periodic: Some(opts.certify_periodic),
            check_max_suspension: Some(opts.check_max_suspension),
            max_suspension_threshold: opts.max_suspension_threshold,
            max_suspension_task: (!opts.max_suspension_task.is_empty())
                .then(|| opts.max_suspension_task.clone()),
            recovery_cost: opts.recovery_cost,
            priority_wcrt_task: (!opts.priority_wcrt_task.is_empty())
                .then(|| opts.priority_wcrt_task.clone()),
            response_dominance_task: (!opts.response_dominance_task.is_empty())
                .then(|| opts.response_dominance_task.clone()),
        }
    }

    pub fn apply_to(&self, opts: &mut RunOptions) {
        if let Some(v) = &self.reduction {
            opts.reduction = v.clone();
        }
        if let Some(v) = &self.canonicalization {
            opts.canonicalization = v.clone();
        }
        if let Some(v) = self.extrapolation {
            opts.extrapolation = v;
        }
        if self.horizon.is_some() {
            opts.horizon = self.horizon;
        }
        if let Some(v) = self.stop_on_miss {
            opts.stop_on_miss = v;
        }
        if let Some(v) = self.certify_periodic {
            opts.certify_periodic = v;
        }
        if let Some(v) = self.check_max_suspension {
            opts.check_max_suspension = v;
        }
        if self.max_suspension_threshold.is_some() {
            opts.max_suspension_threshold = self.max_suspension_threshold;
        }
        if let Some(v) = &self.max_suspension_task {
            opts.max_suspension_task = v.clone();
        }
        if self.recovery_cost.is_some() {
            opts.recovery_cost = self.recovery_cost;
        }
        if let Some(v) = &self.priority_wcrt_task {
            opts.priority_wcrt_task = v.clone();
        }
        if let Some(v) = &self.response_dominance_task {
            opts.response_dominance_task = v.clone();
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectFile {
    pub version: u32,
    pub workflow: String, // "spec" | "binary"
    #[serde(default)]
    pub model_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<SystemModel>,
    #[serde(default)]
    pub stage: String,
    #[serde(default)]
    pub budgets: ProjectBudgets,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tie: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solver_options: Option<ProjectSolverOptions>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binary_options: Option<BinaryOptions>,
    #[serde(default)]
    pub saved_at: String,
}

pub fn save_project_file(path: &Path, project: &ProjectFile) -> Result<(), String> {
    let text = serde_json::to_string_pretty(project)
        .map_err(|e| format!("cannot serialize project file: {e}"))?;
    std::fs::write(path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

pub fn load_project_file(path: &Path) -> Result<ProjectFile, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    serde_json::from_str(&text)
        .map_err(|e| format!("invalid RT-PN project file {}: {e}", path.display()))
}

/// Filter CLI arguments for supported model, project, firmware, or text report paths.
pub fn startup_paths() -> Vec<PathBuf> {
    std::env::args()
        .skip(1)
        .filter(|arg| {
            let lower = arg.to_ascii_lowercase();
            lower.ends_with(".rtsl")
                || lower.ends_with(".json")
                || lower.ends_with(".dot")
                || lower.ends_with(".gv")
                || lower.ends_with(".rtpn")
                || lower.ends_with(".ptpn")
                || lower.ends_with(".elf")
                || lower.ends_with(".out")
                || lower.ends_with(".axf")
                || lower.ends_with(".txt")
                || lower.ends_with(".log")
        })
        .map(PathBuf::from)
        .collect()
}

/// Full analysis result + rendered stage docs + graphs + deadlock counterexample.
#[derive(Clone, Debug, Serialize)]
pub struct AnalysisPayload {
    pub result: AnalysisResult,
    pub docs: WorkbenchDocs,
    pub ptpn_graph: Option<Graph>,
    pub state_graph: Option<Graph>,
    pub deadlock_trace: Option<Vec<TraceStep>>,
    pub deadlock_graph: Option<Graph>,
}

pub fn analyze_model_path_full(
    path: &Path,
    options: &RunOptions,
    cancel: &AtomicBool,
    on_line: impl FnMut(&str),
) -> Result<AnalysisPayload, String> {
    let budgets = options.validated()?;
    let cli_path = cli::resolve_cli()
        .ok_or_else(|| "ptpn CLI not found. Set PTPN_BIN or run `just engines`.".to_string())?;
    let mut result = cli::run_analysis(&cli_path, path, &budgets, cancel, on_line);
    if result.workflow_label.is_empty() {
        result.workflow_label = "SPEC-FIRST".to_string();
    }
    let docs = workbench::render(&result);
    let ptpn_graph = result.net.valid.then(|| Graph::from_petri(&result.net));
    let state_graph = result.scg.valid.then(|| Graph::from_state(&result.scg));
    let (deadlock_trace, deadlock_graph) = match crate::deadlock_trace(&result) {
        Some((steps, graph)) => (Some(steps), Some(graph)),
        None => (None, None),
    };
    Ok(AnalysisPayload {
        result,
        docs,
        ptpn_graph,
        state_graph,
        deadlock_trace,
        deadlock_graph,
    })
}

pub fn analyze_system_model_full(
    model: &SystemModel,
    options: &RunOptions,
    cancel: &AtomicBool,
    on_line: impl FnMut(&str),
) -> Result<AnalysisPayload, String> {
    let mut budgets = options.validated()?;
    if budgets.policy.is_empty() && !model.policy.is_empty() {
        budgets.policy = model.policy.clone();
    }
    let cli_path = cli::resolve_cli()
        .ok_or_else(|| "ptpn CLI not found. Set PTPN_BIN or run `just engines`.".to_string())?;
    let artifact_input = system_model::write_model_tdg_artifact(model, false, "run")?;
    let mut result = cli::run_analysis(&cli_path, &artifact_input, &budgets, cancel, on_line);
    result.workflow_label = if model.origin.kind == "elf" {
        "BINARY-BRIDGED · TDG".to_string()
    } else {
        format!("MODEL · {}", model.origin.kind.to_ascii_uppercase())
    };
    let docs = workbench::render(&result);
    let ptpn_graph = result.net.valid.then(|| Graph::from_petri(&result.net));
    let state_graph = result.scg.valid.then(|| Graph::from_state(&result.scg));
    let (deadlock_trace, deadlock_graph) = match crate::deadlock_trace(&result) {
        Some((steps, graph)) => (Some(steps), Some(graph)),
        None => (None, None),
    };
    Ok(AnalysisPayload {
        result,
        docs,
        ptpn_graph,
        state_graph,
        deadlock_trace,
        deadlock_graph,
    })
}

// ---------------------------------------------------------------------------
// Markdown / JSON / Offline HTML Exporters
// ---------------------------------------------------------------------------

pub fn build_scheduling_markdown_report(
    model_name: &str,
    payload: &AnalysisPayload,
    options: &RunOptions,
    sweep: &[PolicySweepRow],
) -> String {
    let r = &payload.result;
    let time_unit = r
        .metrics
        .get("time_unit")
        .and_then(Value::as_str)
        .unwrap_or("ms");
    let status = if !r.ok {
        if r.canceled {
            "CANCELED"
        } else {
            "FAILED"
        }
    } else if r.partial {
        "PARTIAL"
    } else if payload.deadlock_trace.is_some() {
        "DEADLOCK"
    } else if r.metrics.get("schedulable").and_then(Value::as_bool) == Some(false) {
        "UNSCHEDULABLE"
    } else {
        "VERIFIED"
    };

    let mut md = String::new();
    md.push_str(&format!("# RT-PN Verification Report — {model_name}\n\n"));
    md.push_str(&format!("- **Status**: {status}\n"));
    md.push_str(&format!("- **Workflow**: {}\n", r.workflow_label));
    md.push_str(&format!("- **Source**: `{}`\n", r.path));
    md.push_str(&format!(
        "- **Policy / Tie**: `{}` / `{}`\n",
        if options.policy.is_empty() {
            "model default"
        } else {
            options.policy.as_str()
        },
        if options.tie.is_empty() {
            "default"
        } else {
            options.tie.as_str()
        }
    ));
    md.push_str(&format!(
        "- **Budgets**: max-states={}, timeout={}s, max-memory={}MB\n",
        options.max_states, options.timeout_secs, options.max_memory_mb
    ));
    md.push_str(&format!(
        "- **Time Unit**: `{time_unit}` | **Elapsed**: {} ms | **Exit Code**: {:?}\n",
        r.elapsed_ms, r.exit_code
    ));
    md.push_str(&format!(
        "- **State Space**: {} state classes, {} transitions | **PTPN**: {} places, {} transitions\n\n",
        r.scg.nodes.len(),
        r.scg.edges.len(),
        r.net.places.len(),
        r.net.transitions.len()
    ));

    if !payload.docs.assumptions.trim().is_empty() {
        md.push_str("## Assumptions\n\n```text\n");
        md.push_str(payload.docs.assumptions.trim());
        md.push_str("\n```\n\n");
    }

    if !sweep.is_empty() {
        md.push_str("## Policy Benchmark\n\n");
        md.push_str("| Policy | Verdict | Max WCRT | States | Deadlocks | Time (ms) |\n");
        md.push_str("|---|---|---:|---:|---:|---:|\n");
        for row in sweep {
            let v = if !row.ok {
                "ERROR"
            } else if row.deadlocks > 0 {
                "DEADLOCK"
            } else if row.schedulable == Some(false) {
                "UNSCHEDULABLE"
            } else if row.partial {
                "PARTIAL"
            } else {
                "OK"
            };
            let wcrt = row
                .max_wcrt
                .map(|w| format!("{w:.2}"))
                .unwrap_or_else(|| "-".to_string());
            md.push_str(&format!(
                "| `{}` | {} | {} | {} | {} | {} |\n",
                row.policy, v, wcrt, row.states, row.deadlocks, row.elapsed_ms
            ));
        }
        md.push('\n');
    }

    if let Some(steps) = &payload.deadlock_trace {
        md.push_str("## Deadlock Counterexample\n\n");
        md.push_str("| Step | State | Transition | Elapsed | Marking |\n");
        md.push_str("|---:|---|---|---|---|");
        md.push('\n');
        for (i, s) in steps.iter().enumerate() {
            md.push_str(&format!(
                "| {} | `{}` | `{}` | {} | `{}` |\n",
                i,
                s.state,
                if s.transition.is_empty() { "INIT" } else { &s.transition },
                s.elapsed,
                s.marking
            ));
        }
        md.push('\n');
    }

    md.push_str("## Lowered DAG\n\n```text\n");
    md.push_str(payload.docs.dag.trim());
    md.push_str("\n```\n\n");

    md.push_str("## Analyzer Report\n\n```text\n");
    md.push_str(payload.docs.report.trim());
    md.push_str("\n```\n\n");

    if !r.error.trim().is_empty() {
        md.push_str("## Errors & Notices\n\n```text\n");
        md.push_str(r.error.trim());
        md.push_str("\n```\n\n");
    }

    md.push_str("## Metrics JSON\n\n```json\n");
    md.push_str(
        &serde_json::to_string_pretty(&r.metrics).unwrap_or_else(|_| "{}".to_string()),
    );
    md.push_str("\n```\n");
    md
}

pub fn build_scheduling_json_report(
    model_name: &str,
    payload: &AnalysisPayload,
    options: &RunOptions,
    sweep: &[PolicySweepRow],
) -> Result<String, String> {
    let doc = json!({
        "model": model_name,
        "budgets": {
            "maxStates": options.max_states,
            "timeoutSecs": options.timeout_secs,
            "maxMemoryMb": options.max_memory_mb,
        },
        "policy": options.policy,
        "tie": options.tie,
        "sweep": sweep,
        "result": payload.result,
        "docs": payload.docs,
        "deadlockTrace": payload.deadlock_trace,
    });
    serde_json::to_string_pretty(&doc).map_err(|e| format!("cannot format report JSON: {e}"))
}

pub fn build_binary_markdown_report(workflow: &ElfWorkflow, options: &BinaryOptions) -> String {
    let mut md = String::new();
    let name = workflow
        .elf_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("firmware.elf");
    md.push_str(&format!("# RT-PN Static Firmware Timing Report — {name}\n\n"));
    md.push_str(&format!("- **ELF**: `{}` ({} bytes)\n", workflow.elf_path.display(), workflow.file_size));
    md.push_str(&format!("- **CFG Schema**: `{}`\n", workflow.schema));
    md.push_str(&format!(
        "- **Structure**: {} functions, {} basic blocks, {} calls, {} diagnostics\n",
        workflow.functions, workflow.blocks, workflow.calls, workflow.diagnostics
    ));
    if let Some(cpu) = options.cpu.as_deref().filter(|s| !s.is_empty()) {
        md.push_str(&format!("- **Target CPU**: `{cpu}`\n"));
    }
    if let Some(bp) = options.board_profile.as_deref().filter(|s| !s.is_empty()) {
        md.push_str(&format!("- **Board Profile**: `{bp}`\n"));
    }
    if let Some(freq) = options.freq.as_deref().filter(|s| !s.is_empty()) {
        md.push_str(&format!("- **Clock**: `{freq}`\n"));
    }
    if let Some(solver) = options.path_analysis.as_deref().filter(|s| !s.is_empty()) {
        md.push_str(&format!("- **WCET Solver**: `{solver}`\n"));
    }

    // Reproduce command
    let mut cmd = format!("elf2tdg \"{}\" --view cfg --format json", workflow.elf_path.display());
    if let Some(cpu) = options.cpu.as_deref().filter(|s| !s.is_empty()) {
        cmd.push_str(&format!(" --cpu {cpu}"));
    }
    if let Some(bp) = options.board_profile.as_deref().filter(|s| !s.is_empty()) {
        cmd.push_str(&format!(" --board-profile \"{bp}\""));
    }
    if let Some(solver) = options.path_analysis.as_deref().filter(|s| !s.is_empty()) {
        cmd.push_str(&format!(" --path-analysis {solver}"));
    }
    if options.require_safe {
        cmd.push_str(" --require-safe");
    }
    md.push_str(&format!("\n## Reproduce Command\n\n```bash\n{cmd}\n```\n\n"));

    if let Some(wcet) = &workflow.analysis.wcet {
        if let Some(roots) = wcet.get("roots").and_then(Value::as_array) {
            md.push_str("## Entry-Point WCET Summary\n\n");
            md.push_str("| Entry Point | Kind | Status | Worst-Case Cycles | Time (us) |\n");
            md.push_str("|---|---|---|---:|---:|\n");
            for root in roots {
                let rname = root.get("name").and_then(Value::as_str).unwrap_or("-");
                let kind = root.get("kind").and_then(Value::as_str).unwrap_or("-");
                let status = root.get("status").and_then(Value::as_str).unwrap_or("-");
                let cycles = root
                    .get("cycles")
                    .and_then(Value::as_f64)
                    .map(|c| format!("{c:.1}"))
                    .unwrap_or_else(|| "-".to_string());
                let us = root
                    .get("time_us")
                    .and_then(Value::as_f64)
                    .map(|t| format!("{t:.2}"))
                    .unwrap_or_else(|| "-".to_string());
                md.push_str(&format!("| `{rname}` | {kind} | {status} | {cycles} | {us} |\n"));
            }
            md.push('\n');
        }
    }

    if !workflow.caveats.is_empty() || !workflow.analysis.caveats.is_empty() {
        md.push_str("## Timing Model Caveats\n\n");
        for c in workflow.caveats.iter().chain(workflow.analysis.caveats.iter()) {
            md.push_str(&format!("- {c}\n"));
        }
        md.push('\n');
    }
    md
}

pub fn build_binary_json_report(
    workflow: &ElfWorkflow,
    options: &BinaryOptions,
) -> Result<String, String> {
    let doc = json!({
        "options": options,
        "workflow": workflow,
    });
    serde_json::to_string_pretty(&doc).map_err(|e| format!("cannot format binary JSON: {e}"))
}

pub fn build_profile_compare_markdown(
    label_a: &str,
    res_a: &ElfWorkflow,
    label_b: &str,
    res_b: &ElfWorkflow,
) -> String {
    let mut md = String::new();
    md.push_str(&format!(
        "# A/B Board Profile Timing Comparison\n\n- **Baseline A**: {label_a}\n- **Candidate B**: {label_b}\n\n"
    ));
    md.push_str("| Entry Point | A Status | A Cycles | B Status | B Cycles | Delta (B - A) |\n");
    md.push_str("|---|---|---:|---|---:|---:|\n");

    let mut roots_a: std::collections::BTreeMap<String, (String, Option<f64>)> =
        std::collections::BTreeMap::new();
    let mut roots_b: std::collections::BTreeMap<String, (String, Option<f64>)> =
        std::collections::BTreeMap::new();
    let mut names: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();

    for (wf, map) in [(res_a, &mut roots_a), (res_b, &mut roots_b)] {
        if let Some(roots) = wf
            .analysis
            .wcet
            .as_ref()
            .and_then(|w| w.get("roots"))
            .and_then(Value::as_array)
        {
            for r in roots {
                let n = r.get("name").and_then(Value::as_str).unwrap_or("-").to_string();
                let st = r.get("status").and_then(Value::as_str).unwrap_or("-").to_string();
                let cy = r.get("cycles").and_then(Value::as_f64);
                names.insert(n.clone());
                map.insert(n, (st, cy));
            }
        }
    }

    for n in names {
        let (sa, ca) = roots_a.get(&n).cloned().unwrap_or(("-".into(), None));
        let (sb, cb) = roots_b.get(&n).cloned().unwrap_or(("-".into(), None));
        let delta = match (ca, cb) {
            (Some(a), Some(b)) => format!("{:+.1}", b - a),
            _ => "-".to_string(),
        };
        md.push_str(&format!(
            "| `{n}` | {sa} | {} | {sb} | {} | {delta} |\n",
            ca.map(|v| format!("{v:.1}")).unwrap_or_else(|| "-".into()),
            cb.map(|v| format!("{v:.1}")).unwrap_or_else(|| "-".into()),
        ));
    }
    md
}

pub fn build_profile_compare_json(
    label_a: &str,
    res_a: &ElfWorkflow,
    label_b: &str,
    res_b: &ElfWorkflow,
) -> Result<String, String> {
    let doc = json!({
        "baseline": { "label": label_a, "analysis": res_a.analysis, "functions": res_a.functions, "blocks": res_a.blocks },
        "candidate": { "label": label_b, "analysis": res_b.analysis, "functions": res_b.functions, "blocks": res_b.blocks },
    });
    serde_json::to_string_pretty(&doc).map_err(|e| format!("cannot format compare JSON: {e}"))
}

pub fn build_single_replay_json(
    model_name: &str,
    policy: &str,
    tie: &str,
    mode: &str,
    steps: &[TraceStep],
) -> Result<String, String> {
    let doc = json!({
        "model": model_name,
        "policy": policy,
        "tie": tie,
        "mode": mode,
        "steps": steps,
    });
    serde_json::to_string_pretty(&doc).map_err(|e| format!("cannot format replay JSON: {e}"))
}

/// Generate a self-contained offline interactive dark-theme HTML player for a single SCG trace.
pub fn build_single_replay_html(
    model_name: &str,
    policy: &str,
    tie: &str,
    mode: &str,
    steps: &[TraceStep],
) -> String {
    let data = build_single_replay_json(model_name, policy, tie, mode, steps)
        .unwrap_or_else(|_| "{}".to_string())
        .replace("</", "<\\/");
    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8"/>
<title>RT-PN Replay — {model_name}</title>
<style>
body{{margin:0;background:#0f1419;color:#e6edf3;font:13px/1.5 -apple-system,BlinkMacSystemFont,Segoe UI,sans-serif;padding:20px}}
.hdr{{display:flex;justify-content:space-between;align-items:center;border-bottom:1px solid #26303c;padding-bottom:12px;margin-bottom:16px}}
.controls{{display:flex;gap:8px;align-items:center;margin-bottom:16px}}
button{{background:#1c2530;color:#e6edf3;border:1px solid #303d4d;border-radius:6px;padding:6px 12px;cursor:pointer}}
button:hover{{background:#283545}}
.card{{background:#151c24;border:1px solid #26303c;border-radius:8px;padding:14px;margin-bottom:12px}}
.mono{{font-family:Consolas,monospace;color:#8cc8ff}}
.strip{{display:flex;flex-wrap:wrap;gap:6px}}
.step{{padding:4px 8px;border-radius:4px;background:#1c2530;border:1px solid #2a3644;cursor:pointer;font-size:12px}}
.step.cur{{background:#2563eb;border-color:#60a5fa;color:#fff}}
</style>
</head>
<body>
<div class="hdr">
  <div><strong style="font-size:16px">RT-PN Trace Replay</strong> — {model_name}</div>
  <div class="mono">policy={policy} | tie={tie} | {mode}</div>
</div>
<div class="controls">
  <button id="first">Reset</button>
  <button id="prev">Prev</button>
  <button id="play">Play</button>
  <button id="next">Next</button>
  <input id="scrub" type="range" min="0" value="0" style="flex:1"/>
  <span id="pos" class="mono"></span>
</div>
<div class="card">
  <div><strong>State:</strong> <span id="st" class="mono"></span> &nbsp; <strong>Transition:</strong> <span id="tr" class="mono"></span> &nbsp; <strong>Elapsed:</strong> <span id="el" class="mono"></span></div>
  <div style="margin-top:8px"><strong>Marking (M):</strong> <span id="mk" class="mono"></span></div>
  <div style="margin-top:6px"><strong>Active (E_pri):</strong> <span id="ac" class="mono"></span></div>
</div>
<div class="card"><div class="strip" id="strip"></div></div>
<script>
const D = {data};
let i = 0, timer = null;
const scrub = document.getElementById('scrub');
scrub.max = Math.max(0, D.steps.length - 1);
function render() {{
  const s = D.steps[i] || {{state:'-',transition:'',elapsed:'0',marking:'',active:''}};
  document.getElementById('st').textContent = s.state;
  document.getElementById('tr').textContent = s.transition || 'INIT';
  document.getElementById('el').textContent = s.elapsed;
  document.getElementById('mk').textContent = s.marking || '-';
  document.getElementById('ac').textContent = s.active || '-';
  document.getElementById('pos').textContent = (i+1) + ' / ' + D.steps.length;
  scrub.value = i;
  const strip = document.getElementById('strip');
  strip.innerHTML = '';
  D.steps.forEach((x, idx) => {{
    const b = document.createElement('span');
    b.className = 'step' + (idx === i ? ' cur' : '');
    b.textContent = idx + ': ' + x.state + (x.transition ? ' (' + x.transition + ')' : '');
    b.onclick = () => {{ i = idx; render(); }};
    strip.appendChild(b);
  }});
}}
document.getElementById('first').onclick = () => {{ i = 0; render(); }};
document.getElementById('prev').onclick = () => {{ i = Math.max(0, i - 1); render(); }};
document.getElementById('next').onclick = () => {{ i = Math.min(D.steps.length - 1, i + 1); render(); }};
scrub.oninput = () => {{ i = Number(scrub.value); render(); }};
document.getElementById('play').onclick = () => {{
  if (timer) {{ clearInterval(timer); timer = null; document.getElementById('play').textContent = 'Play'; }}
  else {{ document.getElementById('play').textContent = 'Pause'; timer = setInterval(() => {{ if (i + 1 < D.steps.length) {{ i++; render(); }} else {{ clearInterval(timer); timer = null; document.getElementById('play').textContent = 'Play'; }} }}, 800); }}
}};
render();
</script>
</body>
</html>"#
    )
}

pub fn build_policy_compare_json(
    model_name: &str,
    tie: &str,
    lanes: &[PolicyCompareLane],
) -> Result<String, String> {
    let doc = json!({
        "model": model_name,
        "tie": tie,
        "lanes": lanes,
    });
    serde_json::to_string_pretty(&doc)
        .map_err(|e| format!("cannot format policy compare JSON: {e}"))
}

pub fn build_policy_compare_html(
    model_name: &str,
    tie: &str,
    lanes: &[PolicyCompareLane],
) -> String {
    let data = build_policy_compare_json(model_name, tie, lanes)
        .unwrap_or_else(|_| "{}".to_string())
        .replace("</", "<\\/");
    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8"/>
<title>RT-PN Policy Comparison — {model_name}</title>
<style>
body{{margin:0;background:#0f1419;color:#e6edf3;font:13px/1.5 -apple-system,BlinkMacSystemFont,Segoe UI,sans-serif;padding:20px}}
.controls{{display:flex;gap:8px;align-items:center;margin:14px 0}}
button{{background:#1c2530;color:#e6edf3;border:1px solid #303d4d;border-radius:6px;padding:6px 12px;cursor:pointer}}
.grid{{display:grid;grid-template-columns:repeat(auto-fit,minmax(320px,1fr));gap:12px}}
.lane{{background:#151c24;border:1px solid #26303c;border-radius:8px;padding:12px}}
.mono{{font-family:Consolas,monospace;color:#8cc8ff}}
</style>
</head>
<body>
<h2>RT-PN Policy Comparison — {model_name} (tie={tie})</h2>
<div class="controls">
  <button id="first">First</button>
  <button id="prev">Prev</button>
  <button id="play">Play</button>
  <button id="next">Next</button>
  <input id="scrub" type="range" min="0" value="0" style="flex:1"/>
  <span id="pos" class="mono"></span>
</div>
<div class="grid" id="grid"></div>
<script>
const D = {data};
const maxLen = Math.max(1, ...D.lanes.map(l => l.steps.length));
let i = 0, timer = null;
const scrub = document.getElementById('scrub');
scrub.max = Math.max(0, maxLen - 1);
function render() {{
  document.getElementById('pos').textContent = (i+1) + ' / ' + maxLen;
  scrub.value = i;
  const g = document.getElementById('grid');
  g.innerHTML = '';
  D.lanes.forEach(l => {{
    const idx = Math.min(i, Math.max(0, l.steps.length - 1));
    const s = l.steps[idx];
    const div = document.createElement('div');
    div.className = 'lane';
    div.innerHTML = '<div><strong>' + l.label + '</strong> [' + l.status + ']</div>' +
      '<div class="mono" style="margin-top:6px">' + (s ? ('step ' + (idx+1) + '/' + l.steps.length + ' · ' + s.state + ' · ' + (s.transition || 'INIT') + ' · t=' + s.elapsed) : l.error) + '</div>' +
      (s ? ('<div style="margin-top:6px">M: <span class="mono">' + s.marking + '</span></div><div>E_pri: <span class="mono">' + s.active + '</span></div>') : '');
    g.appendChild(div);
  }});
}}
document.getElementById('first').onclick = () => {{ i = 0; render(); }};
document.getElementById('prev').onclick = () => {{ i = Math.max(0, i - 1); render(); }};
document.getElementById('next').onclick = () => {{ i = Math.min(maxLen - 1, i + 1); render(); }};
scrub.oninput = () => {{ i = Number(scrub.value); render(); }};
document.getElementById('play').onclick = () => {{
  if (timer) {{ clearInterval(timer); timer = null; document.getElementById('play').textContent = 'Play'; }}
  else {{ document.getElementById('play').textContent = 'Pause'; timer = setInterval(() => {{ if (i + 1 < maxLen) {{ i++; render(); }} else {{ clearInterval(timer); timer = null; document.getElementById('play').textContent = 'Play'; }} }}, 800); }}
}};
render();
</script>
</body>
</html>"#
    )
}
