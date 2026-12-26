use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use crate::dot;
use crate::model::AnalysisResult;

/// Resource budget and solver options for one analyzer run.
#[derive(Clone, Debug, Default)]
pub struct RunOptions {
    pub max_states: u64,
    pub timeout_secs: u64,
    pub max_memory_mb: u64,
    /// Empty means "keep the model's policy".
    pub policy: String,
    /// `fifo` or `arbitrary`; empty keeps the engine default.
    pub tie: String,
    /// `none`, `upper-bound`, `cone`, `symmetry`, or `screen`.
    pub reduction: String,
    /// `equality`, `max-lower`, or `intersection`.
    pub canonicalization: String,
    pub extrapolation: bool,
    pub horizon: Option<u64>,
    pub stop_on_miss: bool,
    pub certify_periodic: bool,
    pub check_max_suspension: bool,
    pub max_suspension_threshold: Option<f64>,
    pub max_suspension_task: String,
    pub recovery_cost: Option<u64>,
    pub priority_wcrt_task: String,
    pub response_dominance_task: String,
}

fn extension_lower(path: &Path) -> String {
    path.extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

fn writable_directory(path: PathBuf) -> Option<PathBuf> {
    std::fs::create_dir_all(&path).ok()?;
    let probe = path.join(format!(
        ".write-probe-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0)
    ));
    if std::fs::write(&probe, b"ok").is_err() {
        return None;
    }
    let _ = std::fs::remove_file(&probe);
    Some(path)
}

pub fn artifact_directory() -> Result<PathBuf, String> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(path) = std::env::var("PTPN_ARTIFACT_DIR") {
        candidates.push(PathBuf::from(path));
    }
    let cwd = std::env::current_dir().ok();
    if cfg!(debug_assertions) {
        if let Some(cwd) = &cwd {
            candidates.push(cwd.join(".rt-pn-artifacts"));
        }
    }
    #[cfg(windows)]
    if let Some(base) = std::env::var_os("LOCALAPPDATA") {
        candidates.push(PathBuf::from(base).join("RT-PN").join("artifacts"));
    }
    #[cfg(not(windows))]
    if let Some(base) = std::env::var_os("XDG_CACHE_HOME") {
        candidates.push(PathBuf::from(base).join("rt-pn").join("artifacts"));
    }
    // A restricted development/runner environment may not have write access
    // to the user profile. The current directory is usually the workspace.
    if let Some(cwd) = &cwd {
        candidates.push(cwd.join(".rt-pn-artifacts"));
    }
    candidates.push(std::env::temp_dir().join("rt-pn-artifacts"));

    let mut tried = Vec::new();
    for candidate in candidates {
        if tried.iter().any(|item: &PathBuf| item == &candidate) {
            continue;
        }
        if let Some(directory) = writable_directory(candidate.clone()) {
            return Ok(directory);
        }
        tried.push(candidate);
    }
    Err(format!(
        "no writable artifact directory (tried {}). Set PTPN_ARTIFACT_DIR to a writable directory.",
        tried
            .iter()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    ))
}

pub fn run_analysis(
    cli: &Path,
    path: &Path,
    options: &RunOptions,
    cancel: &AtomicBool,
    mut on_line: impl FnMut(&str),
) -> AnalysisResult {
    let started = Instant::now();
    // Windows verbatim paths (`\\?\C:\...`) reject forward slashes and confuse
    // the CLI's file loading; normalize them before invoking the analyzer.
    let path_text = path.display().to_string();
    let normalized = path_text.strip_prefix(r"\\?\").unwrap_or(&path_text).to_string();
    let path = Path::new(&normalized);
    let mut result = AnalysisResult {
        path: normalized.clone(),
        ..Default::default()
    };
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let artifact_dir = match artifact_directory() {
        Ok(directory) => directory,
        Err(error) => {
            result.error = error;
            return result;
        }
    };
    let run_dir = artifact_dir.join(format!("run-{}-{stamp}", std::process::id()));
    if let Err(error) = std::fs::create_dir_all(&run_dir) {
        result.error = format!(
            "cannot create artifact directory {}: {error}",
            run_dir.display()
        );
        return result;
    }
    let base = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("model")
        .replace(
            |c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-',
            "_",
        );
    let ptpn_path = run_dir.join(format!("{base}.ptpn.dot"));
    let scg_path = run_dir.join(format!("{base}.scg.dot"));
    let metrics_path = run_dir.join(format!("{base}.metrics.json"));
    let report_path = run_dir.join(format!("{base}.report.json"));
    let wcet_path = run_dir.join(format!("{base}.wcet.json"));
    let mermaid_path = run_dir.join(format!("{base}.tdg.mmd"));

    let ext = extension_lower(path);
    if ext == "ptpn" {
        result.error = "PrioritizedTPN v2.0 removed raw `.ptpn` CLI input; import or convert to TDG JSON / RTSL / DOT instead.".to_string();
        return result;
    }

    let (effective_input, converted_tdg_json) = if matches!(ext.as_str(), "rtsl" | "dot" | "gv") {
        let model = match crate::system_model::import_file(path) {
            Ok(model) => model,
            Err(error) => {
                result.error = error;
                return result;
            }
        };
        let tdg_val = match crate::system_model::to_tdg_json(&model, false) {
            Ok(val) => val,
            Err(error) => {
                result.error = error;
                return result;
            }
        };
        let converted_path = run_dir.join(format!("{base}.converted.tdg.json"));
        let encoded = serde_json::to_string_pretty(&tdg_val).unwrap_or_default();
        if let Err(error) = std::fs::write(&converted_path, encoded) {
            result.error = format!("cannot write {}: {error}", converted_path.display());
            return result;
        }
        (converted_path, Some(tdg_val))
    } else {
        (path.to_path_buf(), None)
    };

    let mut command = crate::engine::hidden_command(cli);
    command
        .arg("analyze")
        .arg("-f")
        .arg(&effective_input)
        .arg("--export-tdg")
        .arg(&mermaid_path)
        .arg("--export-ptpn")
        .arg(&ptpn_path)
        .arg("--export-scg")
        .arg(&scg_path)
        .arg("--export-metrics")
        .arg(&metrics_path)
        .arg("--export-report")
        .arg(&report_path)
        .arg("--export-wcet")
        .arg(&wcet_path)
        .arg("--max-states")
        .arg(options.max_states.to_string());
    if options.timeout_secs > 0 {
        command.arg("--timeout").arg(options.timeout_secs.to_string());
    }
    if options.max_memory_mb > 0 {
        command.arg("--max-memory").arg(options.max_memory_mb.to_string());
    }
    if !options.policy.is_empty() {
        command.arg("--policy").arg(&options.policy);
    }
    if !options.tie.is_empty() {
        command.arg("--tie").arg(&options.tie);
    }
    if !options.reduction.is_empty() {
        command.arg("--reduction").arg(&options.reduction);
    }
    if !options.canonicalization.is_empty() {
        command.arg("--canonicalization").arg(&options.canonicalization);
    }
    if options.extrapolation {
        command.arg("--extrapolation");
    }
    if let Some(horizon) = options.horizon {
        command.arg("--horizon").arg(horizon.to_string());
    }
    if options.stop_on_miss {
        command.arg("--stop-on-miss");
    }
    if options.certify_periodic {
        command.arg("--certify-periodic");
    }
    if options.check_max_suspension {
        command.arg("--check-max-suspension");
    }
    if let Some(threshold) = options.max_suspension_threshold {
        command
            .arg("--max-suspension-threshold")
            .arg(threshold.to_string());
    }
    if !options.max_suspension_task.is_empty() {
        command
            .arg("--max-suspension-task")
            .arg(&options.max_suspension_task);
    }
    if let Some(cost) = options.recovery_cost {
        command.arg("--recovery-cost").arg(cost.to_string());
    }
    if !options.priority_wcrt_task.is_empty() {
        command
            .arg("--priority-wcrt")
            .arg(&options.priority_wcrt_task);
    } else if !options.response_dominance_task.is_empty() {
        command
            .arg("--response-dominance")
            .arg(&options.response_dominance_task);
    }
    if let Some(parent) = path.parent() {
        command.current_dir(parent);
    }
    command
        .env("PATH", augmented_path(cli))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            result.error = format!("failed to start ptpn: {error}");
            return result;
        }
    };

    // Stream stdout/stderr line by line so the UI can show progress and the
    // cancel command can interrupt long state-space explorations.
    let (sender, receiver) = std::sync::mpsc::channel::<String>();
    let mut readers = Vec::new();
    if let Some(stdout) = child.stdout.take() {
        let sender = sender.clone();
        readers.push(std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(|line| line.ok()) {
                let _ = sender.send(line);
            }
        }));
    }
    if let Some(stderr) = child.stderr.take() {
        let sender = sender.clone();
        readers.push(std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(|line| line.ok()) {
                let _ = sender.send(line);
            }
        }));
    }
    drop(sender);

    // The engine enforces --timeout itself and then exits with partial results
    // (E-PERF-003, exit 5). This watchdog covers a wedged engine: after a grace
    // period the process is terminated and the run is reported as timed out.
    let watchdog = (options.timeout_secs > 0)
        .then(|| started + std::time::Duration::from_secs(options.timeout_secs + 20));
    let mut canceled = false;
    let mut watchdog_fired = false;
    let status = loop {
        while let Ok(line) = receiver.try_recv() {
            let line = line.trim_end().to_string();
            if line.is_empty() {
                continue;
            }
            on_line(&line);
            result.logs.push(line);
        }
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {}
            Err(error) => {
                result.error = format!("lost the ptpn process: {error}");
                break None;
            }
        }
        if cancel.load(Ordering::Relaxed) {
            canceled = true;
            let _ = child.kill();
            break child.wait().ok();
        }
        if let Some(deadline) = watchdog {
            if Instant::now() >= deadline {
                watchdog_fired = true;
                let _ = child.kill();
                break child.wait().ok();
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    };

    for reader in readers {
        let _ = reader.join();
    }
    while let Ok(line) = receiver.try_recv() {
        if !line.trim().is_empty() {
            result.logs.push(line);
        }
    }
    result.elapsed_ms = started.elapsed().as_millis();
    result.exit_code = status.and_then(|status| status.code());
    result.canceled = canceled;
    result.timed_out = watchdog_fired;
    result.partial = result.exit_code == Some(5);

    let ptpn_text = std::fs::read_to_string(&ptpn_path).unwrap_or_default();
    let scg_text = std::fs::read_to_string(&scg_path).unwrap_or_default();
    result.net = dot::parse_petri(&ptpn_text);
    result.scg = dot::parse_state_graph(&scg_text);
    if let Ok(text) = std::fs::read_to_string(&metrics_path) {
        if let Ok(value) = serde_json::from_str(&text) {
            result.metrics = value;
        }
    }
    if let Ok(text) = std::fs::read_to_string(&report_path) {
        if let Ok(value) = serde_json::from_str(&text) {
            result.static_report = value;
        }
    }

    result.tdg_mermaid = std::fs::read_to_string(&mermaid_path).unwrap_or_default();
    if let Some(tdg_val) = converted_tdg_json {
        result.tdg = tdg_val;
    } else if let Ok(tdg_text) = std::fs::read_to_string(&effective_input) {
        if let Ok(value) = serde_json::from_str(&tdg_text) {
            result.tdg = value;
        }
    }

    result.workflow_label = match ext.as_str() {
        "rtsl" => "SPEC-FIRST · RTSL".to_string(),
        "dot" | "gv" => "SPEC-FIRST · DOT".to_string(),
        _ => "SPEC-FIRST · TDG".to_string(),
    };

    if canceled || watchdog_fired {
        result.ok = false;
        result.error = if canceled {
            format!("canceled after {} ms", result.elapsed_ms)
        } else {
            format!(
                "the analyzer exceeded the {} s watchdog and was terminated without partial results",
                options.timeout_secs
            )
        };
        return result;
    }

    if !result.net.valid {
        let tail = result
            .logs
            .iter()
            .rev()
            .take(3)
            .rev()
            .cloned()
            .collect::<Vec<_>>()
            .join("\n");
        result.error = if tail.is_empty() {
            "the analyzer produced no PTPN structure".to_string()
        } else {
            format!("the analyzer produced no PTPN structure\n\n{tail}")
        };
        result.ok = false;
        return result;
    }

    if result.exit_code != Some(0) && !result.partial {
        result.ok = false;
        let tail: Vec<String> = result
            .logs
            .iter()
            .rev()
            .take(5)
            .cloned()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        result.error = if tail.is_empty() {
            format!("ptpn exited with code {:?}", result.exit_code)
        } else {
            tail.join("\n")
        };
        return result;
    }

    if result.partial {
        result.error = format!(
            "resource budget reached (exit 5): the state-class graph is an incomplete prefix and metrics stay bounds. Budget: max-states {}, timeout {} s, max-memory {} MB",
            options.max_states, options.timeout_secs, options.max_memory_mb
        );
    }

    result.ok = true;
    result
}

pub fn augmented_path(cli: &Path) -> std::ffi::OsString {
    let mut entries: Vec<PathBuf> = Vec::new();
    if let Some(parent) = cli.parent() {
        entries.push(parent.to_path_buf());
    }
    if let Ok(path) = std::env::var("PTPN_MINGW_BIN") {
        entries.push(PathBuf::from(path));
    }
    for candidate in [
        r"D:\mingw64\bin",
        r"C:\msys64\mingw64\bin",
        r"C:\mingw64\bin",
    ] {
        let path = PathBuf::from(candidate);
        if path.is_dir() {
            entries.push(path);
        }
    }
    if let Some(existing) = std::env::var_os("PATH") {
        entries.extend(std::env::split_paths(&existing));
    }
    std::env::join_paths(entries).unwrap_or_default()
}

pub fn resolve_cli() -> Option<PathBuf> {
    crate::engine::locate("ptpn", crate::engine::current_mode()).map(|binary| binary.path)
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct PolicySweepRow {
    pub policy: String,
    pub ok: bool,
    pub partial: bool,
    pub schedulable: Option<bool>,
    pub states: usize,
    pub deadlocks: usize,
    pub max_wcrt: Option<f64>,
    pub elapsed_ms: u128,
    pub error: String,
}

/// Evaluate a model across multiple scheduling policies in parallel using bounded
/// budgets so the UI can compare verdicts, max WCRT, deadlocks, and state counts.
pub fn run_policy_sweep(
    cli: &Path,
    path: &Path,
    policies: &[&str],
    tie: &str,
    max_states: u64,
    timeout_secs: u64,
) -> Vec<PolicySweepRow> {
    std::thread::scope(|scope| {
        let handles: Vec<_> = policies
            .iter()
            .map(|&policy| {
                let policy_str = policy.to_string();
                let tie_str = tie.to_string();
                scope.spawn(move || {
                    let opts = RunOptions {
                        max_states: max_states.min(8_000).max(200),
                        timeout_secs: timeout_secs.min(20),
                        max_memory_mb: 1024,
                        policy: policy_str.clone(),
                        tie: tie_str,
                        ..Default::default()
                    };
                    let cancel = AtomicBool::new(false);
                    let res = run_analysis(cli, path, &opts, &cancel, |_| {});
                    let schedulable = res.metrics.get("schedulable").and_then(|v| v.as_bool());
                    let deadlocks = res
                        .metrics
                        .get("deadlock_states")
                        .and_then(|v| v.as_array())
                        .map(|a| a.len())
                        .unwrap_or(0);
                    let max_wcrt = res
                        .metrics
                        .get("tasks")
                        .and_then(|v| v.as_array())
                        .and_then(|tasks| {
                            tasks
                                .iter()
                                .filter_map(|t| t.get("wcrt").and_then(|w| w.as_f64()))
                                .reduce(f64::max)
                        });
                    PolicySweepRow {
                        policy: policy_str,
                        ok: res.ok,
                        partial: res.partial,
                        schedulable,
                        states: res.scg.nodes.len(),
                        deadlocks,
                        max_wcrt,
                        elapsed_ms: res.elapsed_ms,
                        error: res.error,
                    }
                })
            })
            .collect();
        handles
            .into_iter()
            .filter_map(|h| h.join().ok())
            .collect()
    })
}

// ---------------------------------------------------------------------------
// Scheduling Policies, Formal Semantics, Core Allocation, Inspect & Compare
// ---------------------------------------------------------------------------

pub const SCHEDULING_POLICIES: [&str; 11] = [
    "fixed",
    "fixed_prior_with_resume",
    "fixed_prior_with_restart",
    "rm",
    "dm",
    "pip",
    "pcp",
    "srp",
    "edf",
    "fifo",
    "llf",
];

#[derive(Clone, Copy, Debug)]
pub struct PolicyMeta {
    pub id: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    pub firing_rule: &'static str,
    pub preemption_locks: &'static str,
    pub engine_constraints: &'static str,
    pub clocks: &'static str,
    pub epri_rule: &'static str,
}

pub fn policy_meta(id: &str) -> PolicyMeta {
    match id {
        "fixed" => PolicyMeta {
            id: "fixed",
            label: "Fixed Priority",
            group: "Fixed-Priority",
            firing_rule: "Selects the highest static-priority enabled transition per core; non-preemptive once started unless explicitly marked T_S.",
            preemption_locks: "Static priorities with explicit mutex/spin critical sections; no priority inheritance.",
            engine_constraints: "Statically partitioned multicore; priorities must be specified per task.",
            clocks: "Per-transition execution clocks",
            epri_rule: "argmax(static_prio) per core",
        },
        "fixed_prior_with_resume" => PolicyMeta {
            id: "fixed_prior_with_resume",
            label: "Fixed Priority (Resume Preemption)",
            group: "Fixed-Priority",
            firing_rule: "Higher-priority transitions preempt lower-priority work on the same core; preempted clocks freeze (stopwatch) and resume later.",
            preemption_locks: "Preemptive fixed priority with stopwatch resumption; supports mutex and spin locks.",
            engine_constraints: "Stopwatch semantics may increase DBM clock dimension on dense preemption chains.",
            clocks: "Execution stopwatch clocks (frozen while suspended)",
            epri_rule: "argmax(static_prio) on each core; suspend lower",
        },
        "fixed_prior_with_restart" => PolicyMeta {
            id: "fixed_prior_with_restart",
            label: "Fixed Priority (Restart Preemption)",
            group: "Fixed-Priority",
            firing_rule: "Higher-priority transitions preempt lower-priority transitions and reset their execution clock to 0 on re-dispatch.",
            preemption_locks: "Restart-on-preemption semantics; useful for modeling non-resumable hardware stages.",
            engine_constraints: "Clock resets on every preemption event.",
            clocks: "Resettable execution clocks",
            epri_rule: "argmax(static_prio); reset preempted clocks",
        },
        "rm" => PolicyMeta {
            id: "rm",
            label: "Rate Monotonic (RM)",
            group: "Rate / Deadline / Dynamic",
            firing_rule: "Automatically assigns static priorities inversely proportional to task period (shorter period -> higher priority), with resume preemption.",
            preemption_locks: "Derived static priorities with stopwatch resume; supports mutex and spin locks.",
            engine_constraints: "Requires periodic tasks with positive periods for automatic priority synthesis.",
            clocks: "Execution stopwatch clocks",
            epri_rule: "argmin(period) per core",
        },
        "dm" => PolicyMeta {
            id: "dm",
            label: "Deadline Monotonic (DM)",
            group: "Rate / Deadline / Dynamic",
            firing_rule: "Automatically assigns static priorities inversely proportional to relative deadline (shorter deadline -> higher priority), with resume preemption.",
            preemption_locks: "Derived static priorities with stopwatch resume; supports mutex and spin locks.",
            engine_constraints: "Requires positive relative deadlines on tasks.",
            clocks: "Execution stopwatch clocks",
            epri_rule: "argmin(deadline) per core",
        },
        "pip" => PolicyMeta {
            id: "pip",
            label: "Priority Inheritance (PIP)",
            group: "Real-Time Lock Protocols",
            firing_rule: "Lock holder dynamically inherits the highest priority of any task blocked waiting on that mutex.",
            preemption_locks: "Prevents unbounded priority inversion; does not prevent chained blocking or deadlocks from cyclic lock order.",
            engine_constraints: "Supports nested mutexes and spin locks across statically partitioned cores.",
            clocks: "Execution stopwatches + dynamic lock ownership",
            epri_rule: "argmax(effective_prio = max(base, waiters))",
        },
        "pcp" => PolicyMeta {
            id: "pcp",
            label: "Priority Ceiling (PCP)",
            group: "Real-Time Lock Protocols",
            firing_rule: "Tracks system priority ceiling of locked mutexes; prevents nested deadlocks and bounds blocking to at most one critical section.",
            preemption_locks: "Each mutex carries static ceiling = max base priority of contending tasks; blocks lower-or-equal entrants.",
            engine_constraints: "Requires static lock declarations and base priorities.",
            clocks: "Execution stopwatches + ceiling guard state",
            epri_rule: "prio > system_ceiling || holds_ceiling_lock",
        },
        "srp" => PolicyMeta {
            id: "srp",
            label: "Stack Resource Policy (SRP)",
            group: "Real-Time Lock Protocols",
            firing_rule: "Preemption-level ceiling prevents a job from starting execution until its preemption level exceeds the current system ceiling.",
            preemption_locks: "Single-stack deadlock-free resource sharing; prevents mid-execution blocking.",
            engine_constraints: "Requires static lock ceilings; compatible with fixed-priority and EDF preemption levels.",
            clocks: "Execution stopwatches + preemption-level ceiling",
            epri_rule: "preemption_level > system_ceiling",
        },
        "edf" => PolicyMeta {
            id: "edf",
            label: "Earliest Deadline First (EDF)",
            group: "Rate / Deadline / Dynamic",
            firing_rule: "Dynamically dispatches the ready job with the smallest remaining time to absolute deadline on each core.",
            preemption_locks: "Dynamic deadline-driven preemption with stopwatch resumption; locks disabled in current engine.",
            engine_constraints: "Statically partitioned multicore; no shared locks; tasks require finite relative deadlines.",
            clocks: "Execution stopwatches + release-age deadline clocks",
            epri_rule: "argmin(D_i - age_release_i) per core",
        },
        "fifo" => PolicyMeta {
            id: "fifo",
            label: "FIFO (Arrival Order)",
            group: "Rate / Deadline / Dynamic",
            firing_rule: "Dispatches ready jobs strictly in arrival order per core using release-age comparison.",
            preemption_locks: "First-come first-served per core; no shared locks or DAG dependencies.",
            engine_constraints: "Statically partitioned multicore; no shared locks; dependencies disabled.",
            clocks: "Execution clocks + arrival-age clocks",
            epri_rule: "argmax(arrival_age_i) per core",
        },
        "llf" => PolicyMeta {
            id: "llf",
            label: "Least Laxity First (Event-Driven LLF)",
            group: "Rate / Deadline / Dynamic",
            firing_rule: "Selects the ready job with the smallest laxity L_i = (D_i - age_release_i) - remaining_exec_i at scheduling events.",
            preemption_locks: "Event-driven dynamic laxity scheduler; no shared locks or DAG dependencies.",
            engine_constraints: "Statically partitioned multicore; no locks; requires deterministic segment bounds (min == max).",
            clocks: "Execution stopwatches + release-age + laxity clocks",
            epri_rule: "argmin(laxity_i) per core",
        },
        _ => PolicyMeta {
            id: "fixed_prior_with_resume",
            label: "Fixed Priority (Resume Preemption)",
            group: "Fixed-Priority",
            firing_rule: "Preemptive fixed priority with stopwatch resumption.",
            preemption_locks: "Supports mutex and spin locks.",
            engine_constraints: "Statically partitioned multicore.",
            clocks: "Execution stopwatches",
            epri_rule: "argmax(static_prio) per core",
        },
    }
}

impl RunOptions {
    /// Clamp exploration budgets and validate enum strings identically to the analyzer CLI.
    pub fn validated(&self) -> Result<Self, String> {
        let mut out = self.clone();
        out.max_states = if out.max_states == 0 {
            20_000
        } else {
            out.max_states.clamp(100, 1_000_000)
        };
        out.timeout_secs = match out.timeout_secs {
            0 => 0,
            v => v.clamp(5, 3_600),
        };
        out.max_memory_mb = match out.max_memory_mb {
            0 => 0,
            v => v.clamp(64, 65_536),
        };
        if !out.policy.is_empty() && !SCHEDULING_POLICIES.contains(&out.policy.as_str()) {
            return Err(format!("unknown scheduling policy `{}`", out.policy));
        }
        if !out.tie.is_empty() && out.tie != "fifo" && out.tie != "arbitrary" {
            return Err(format!("unknown tie mode `{}` (expected fifo or arbitrary)", out.tie));
        }
        if !out.reduction.is_empty()
            && !matches!(
                out.reduction.as_str(),
                "none" | "upper-bound" | "cone" | "symmetry" | "screen"
            )
        {
            return Err(format!("unknown reduction mode `{}`", out.reduction));
        }
        if !out.canonicalization.is_empty()
            && !matches!(
                out.canonicalization.as_str(),
                "equality" | "max-lower" | "intersection"
            )
        {
            return Err(format!(
                "unknown canonicalization mode `{}`",
                out.canonicalization
            ));
        }
        out.horizon = out.horizon.filter(|&h| h > 0);
        out.max_suspension_threshold = out.max_suspension_threshold.filter(|&v| v >= 0.0);
        Ok(out)
    }
}

fn run_tool_output(
    cli: &Path,
    args: &[&std::ffi::OsStr],
    working_directory: Option<&Path>,
) -> Result<std::process::Output, String> {
    let mut command = crate::engine::hidden_command(cli);
    command.args(args);
    if let Some(directory) = working_directory {
        command.current_dir(directory);
    }
    command.env("PATH", augmented_path(cli));
    command
        .output()
        .map_err(|error| format!("failed to start ptpn: {error}"))
}

fn json_from_stdout(output: &std::process::Output) -> Option<serde_json::Value> {
    let text = String::from_utf8_lossy(&output.stdout);
    let start = text.find('{')?;
    serde_json::from_str(&text[start..]).ok()
}

fn ensure_tdg_json_input(path: &Path, allow_pending: bool) -> Result<(PathBuf, Option<PathBuf>), String> {
    let ext = extension_lower(path);
    if matches!(ext.as_str(), "rtsl" | "dot" | "gv") {
        let model = crate::system_model::import_file(path)?;
        let tdg_val = crate::system_model::to_tdg_json_with_options(&model, false, allow_pending)?;
        let dir = artifact_directory()?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let stem = path.file_stem().and_then(|v| v.to_str()).unwrap_or("model");
        let temp = dir.join(format!("{stem}.tmp-{}-{stamp}.tdg.json", std::process::id()));
        let encoded = serde_json::to_string_pretty(&tdg_val)
            .map_err(|e| format!("cannot serialize TDG JSON: {e}"))?;
        std::fs::write(&temp, encoded)
            .map_err(|e| format!("cannot write {}: {e}", temp.display()))?;
        Ok((temp.clone(), Some(temp)))
    } else {
        Ok((path.to_path_buf(), None))
    }
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct AllocateOptions {
    pub max_candidates: Option<u64>,
    pub candidate_max_states: Option<u64>,
    pub objective: Option<String>,
    pub require_certified_wcet: Option<bool>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct AllocationReport {
    pub report: serde_json::Value,
    pub path: String,
}

pub fn allocate_cores(path: &Path, options: Option<AllocateOptions>) -> Result<AllocationReport, String> {
    let cli = resolve_cli()
        .ok_or_else(|| "ptpn CLI not found; build it with `just engines`.".to_string())?;
    let options = options.unwrap_or_default();
    let directory = artifact_directory()?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("model");
    let report_path = directory.join(format!("{stem}.allocation-{stamp}.json"));
    let (tdg_input, cleanup) = ensure_tdg_json_input(path, true)?;
    let working_directory = path.parent().map(Path::to_path_buf);

    let mut arguments: Vec<std::ffi::OsString> = vec![
        "allocate".into(),
        "-f".into(),
        tdg_input.as_os_str().to_os_string(),
        "-o".into(),
        report_path.clone().into_os_string(),
        "--diagnostics".into(),
        "json".into(),
    ];
    if let Some(max_candidates) = options.max_candidates {
        arguments.push("--max-candidates".into());
        arguments.push(max_candidates.clamp(1, 4_096).to_string().into());
    }
    if let Some(max_states) = options.candidate_max_states {
        arguments.push("--candidate-max-states".into());
        arguments.push(max_states.clamp(100, 200_000).to_string().into());
    }
    if let Some(objective) = options.objective {
        arguments.push("--objective".into());
        arguments.push(objective.into());
    }
    if options.require_certified_wcet.unwrap_or(false) {
        arguments.push("--require-certified-wcet".into());
    }
    let borrowed: Vec<&std::ffi::OsStr> = arguments.iter().map(std::ffi::OsString::as_os_str).collect();
    let output = run_tool_output(&cli, &borrowed, working_directory.as_deref());
    if let Some(temp) = cleanup {
        let _ = std::fs::remove_file(temp);
    }
    let output = output?;
    let envelope = json_from_stdout(&output)
        .ok_or_else(|| "ptpn allocate did not produce a JSON envelope".to_string())?;
    if envelope.get("ok").and_then(|value| value.as_bool()) != Some(true) {
        let diagnostics = envelope
            .get("diagnostics")
            .and_then(|value| value.as_array())
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.get("message").and_then(|value| value.as_str()))
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default();
        return Err(if diagnostics.is_empty() {
            "ptpn allocate failed".to_string()
        } else {
            diagnostics
        });
    }
    let text = std::fs::read_to_string(&report_path)
        .map_err(|error| format!("cannot read {}: {error}", report_path.display()))?;
    let report: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| format!("invalid allocation report: {error}"))?;
    Ok(AllocationReport {
        report,
        path: report_path.display().to_string(),
    })
}

pub fn allocate_system_model(
    model: &crate::system_model::SystemModel,
    options: Option<AllocateOptions>,
) -> Result<AllocationReport, String> {
    let artifact_input = crate::system_model::write_model_tdg_artifact(model, true, "alloc")?;
    allocate_cores(&artifact_input, options)
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct PendingMeasurement {
    pub task: String,
    pub runs: Option<u64>,
    pub timeout: Option<u64>,
    pub expected_segments: Option<u64>,
    pub line: Option<u64>,
    pub column: Option<u64>,
    pub locks: Option<Vec<String>>,
    pub wcet_method: Option<String>,
}

pub fn pending_timings(path: &Path) -> Result<Vec<PendingMeasurement>, String> {
    let cli = resolve_cli()
        .ok_or_else(|| "ptpn CLI not found; build it with `just engines`.".to_string())?;
    let (tdg_input, cleanup) = ensure_tdg_json_input(path, true)?;
    let working_directory = path.parent().map(Path::to_path_buf);
    let output = run_tool_output(
        &cli,
        &[
            std::ffi::OsStr::new("check"),
            std::ffi::OsStr::new("-f"),
            tdg_input.as_os_str(),
            std::ffi::OsStr::new("--diagnostics"),
            std::ffi::OsStr::new("json"),
        ],
        working_directory.as_deref(),
    );
    if let Some(temp) = cleanup {
        let _ = std::fs::remove_file(temp);
    }
    let output = output?;
    let envelope = json_from_stdout(&output)
        .ok_or_else(|| "ptpn check did not produce a JSON envelope".to_string())?;
    let measurements = envelope
        .get("result")
        .and_then(|result| result.get("pending_measurements"))
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default();
    Ok(measurements
        .iter()
        .map(|measurement| PendingMeasurement {
            task: measurement
                .get("task")
                .and_then(|value| value.as_str())
                .unwrap_or("?")
                .to_string(),
            runs: measurement.get("runs").and_then(|value| value.as_u64()),
            timeout: measurement.get("timeout").and_then(|value| value.as_u64()),
            expected_segments: measurement
                .get("expected_segments")
                .and_then(|value| value.as_u64()),
            line: measurement
                .get("inject")
                .and_then(|inject| inject.get("line"))
                .and_then(|value| value.as_u64()),
            column: measurement
                .get("inject")
                .and_then(|inject| inject.get("column"))
                .and_then(|value| value.as_u64()),
            locks: measurement
                .get("locks")
                .and_then(|value| value.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect()
                }),
            wcet_method: measurement
                .get("wcet_method")
                .and_then(|value| value.as_str())
                .filter(|s| !s.is_empty())
                .map(str::to_string),
        })
        .collect())
}

pub fn describe_model_file(
    path: &Path,
    policy: Option<&str>,
    tie: Option<&str>,
) -> Result<String, String> {
    let cli = resolve_cli()
        .ok_or_else(|| "ptpn CLI not found; build it with `just engines`.".to_string())?;
    let (tdg_input, cleanup) = ensure_tdg_json_input(path, true)?;
    let mut arguments: Vec<std::ffi::OsString> = vec![
        "inspect".into(),
        "-f".into(),
        tdg_input.as_os_str().to_os_string(),
        "--diagnostics".into(),
        "json".into(),
    ];
    if let Some(policy) = policy.filter(|value| !value.is_empty()) {
        arguments.push("--policy".into());
        arguments.push(policy.into());
    }
    if let Some(tie) = tie.filter(|value| !value.is_empty()) {
        arguments.push("--tie".into());
        arguments.push(tie.into());
    }
    let borrowed: Vec<&std::ffi::OsStr> = arguments.iter().map(std::ffi::OsString::as_os_str).collect();
    let working_directory = path.parent().map(Path::to_path_buf);
    let output = run_tool_output(&cli, &borrowed, working_directory.as_deref());
    if let Some(temp) = cleanup {
        let _ = std::fs::remove_file(temp);
    }
    let output = output?;
    let envelope = json_from_stdout(&output)
        .ok_or_else(|| "ptpn inspect did not produce a JSON envelope".to_string())?;
    if envelope.get("ok").and_then(|value| value.as_bool()) != Some(true) {
        let diagnostics = envelope
            .get("diagnostics")
            .and_then(|value| value.as_array())
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.get("message").and_then(|value| value.as_str()))
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default();
        return Err(if diagnostics.is_empty() {
            "ptpn inspect failed".to_string()
        } else {
            diagnostics
        });
    }
    Ok(envelope
        .pointer("/result/description")
        .and_then(|value| value.as_str())
        .unwrap_or_default()
        .to_string())
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct PolicyCompareLane {
    pub policy: String,
    pub label: String,
    pub status: String, // "PATH" | "DEADLOCK" | "PARTIAL" | "ERROR"
    pub mode: String,
    pub error: String,
    pub states: usize,
    pub deadlocks: usize,
    pub max_wcrt: Option<f64>,
    pub steps: Vec<crate::TraceStep>,
}

/// Run multiple policies in parallel and extract each policy's deadlock counterexample
/// or longest/representative SCG trace for synchronized side-by-side policy comparison.
pub fn run_policy_compare_lanes(
    cli: &Path,
    path: &Path,
    policies: &[String],
    tie: &str,
    max_states: u64,
    timeout_secs: u64,
) -> Vec<PolicyCompareLane> {
    std::thread::scope(|scope| {
        let handles: Vec<_> = policies
            .iter()
            .map(|policy| {
                let policy_str = policy.clone();
                let tie_str = tie.to_string();
                scope.spawn(move || {
                    let meta = policy_meta(&policy_str);
                    let opts = RunOptions {
                        max_states: max_states.min(5_000).max(200),
                        timeout_secs: timeout_secs.min(20),
                        max_memory_mb: 1024,
                        policy: policy_str.clone(),
                        tie: tie_str,
                        ..Default::default()
                    };
                    let cancel = AtomicBool::new(false);
                    let res = run_analysis(cli, path, &opts, &cancel, |_| {});
                    let deadlocks = res
                        .metrics
                        .get("deadlock_states")
                        .and_then(|v| v.as_array())
                        .map(|a| a.len())
                        .unwrap_or(0);
                    let max_wcrt = res
                        .metrics
                        .get("tasks")
                        .and_then(|v| v.as_array())
                        .and_then(|tasks| {
                            tasks
                                .iter()
                                .filter_map(|t| t.get("wcrt").and_then(|w| w.as_f64()))
                                .reduce(f64::max)
                        });
                    if !res.ok {
                        return PolicyCompareLane {
                            policy: policy_str,
                            label: meta.label.to_string(),
                            status: "ERROR".to_string(),
                            mode: "Error".to_string(),
                            error: res.error,
                            states: res.scg.nodes.len(),
                            deadlocks,
                            max_wcrt,
                            steps: Vec::new(),
                        };
                    }
                    if let Some((steps, _)) = crate::deadlock_trace(&res) {
                        return PolicyCompareLane {
                            policy: policy_str,
                            label: meta.label.to_string(),
                            status: "DEADLOCK".to_string(),
                            mode: "Deadlock counterexample".to_string(),
                            error: String::new(),
                            states: res.scg.nodes.len(),
                            deadlocks,
                            max_wcrt,
                            steps,
                        };
                    }
                    // Otherwise take shortest BFS path from s0 to the deepest explored state class
                    let steps = crate::shortest_path_to_deepest_state(&res);
                    let status = if res.partial { "PARTIAL" } else { "PATH" };
                    PolicyCompareLane {
                        policy: policy_str,
                        label: meta.label.to_string(),
                        status: status.to_string(),
                        mode: format!("SCG path ({} steps)", steps.len()),
                        error: res.error,
                        states: res.scg.nodes.len(),
                        deadlocks,
                        max_wcrt,
                        steps,
                    }
                })
            })
            .collect();
        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    })
}
