// ELF workflow: drives the external elf2tdg CLI and turns its output into
// readable artifacts plus a preview image for the workbench.
//
//   1. `elf2tdg <elf> --view elf`            -> readable ELF layout file
//   2. `elf2tdg <elf> --view cfg --format json --output ...`
//                                            -> readable CFG listing + graph
//   3. `elf2tdg <elf> --view cfg --format dot` -> Graphviz rendering (SVG)
//                                               used for the preview image
//
// Threads/net stages and any scheduling analysis are intentionally out of
// scope: the ELF/TDG backend is still under development.

use std::collections::{BTreeSet, HashMap};
use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::graph::Graph;

const FUNCTION_LIMIT: usize = 120;
const BLOCK_LIMIT: usize = 40;
const CALL_LIMIT: usize = 12;

/// Analysis options forwarded to the elf2tdg CLI.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct BinaryOptions {
    pub cpu: Option<String>,
    pub board_profile: Option<String>,
    pub freq: Option<String>,
    #[serde(default)]
    pub path_analysis: Option<String>,
    #[serde(default)]
    pub flowfacts: Vec<String>,
    #[serde(default)]
    pub require_safe: bool,
}

/// Static-analysis summaries produced by the active board profile.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BinaryAnalysis {
    #[serde(default)]
    pub model: Value,
    #[serde(default)]
    pub profile: Value,
    #[serde(default)]
    pub wcet: Option<Value>,
    #[serde(default)]
    pub cache: Option<Value>,
    #[serde(default)]
    pub data_cache: Option<Value>,
    #[serde(default)]
    pub data_memory: Option<Value>,
    #[serde(default)]
    pub branch_prediction: Option<Value>,
    #[serde(default)]
    pub multicore: Option<Value>,
    #[serde(default)]
    pub system_model: Option<Value>,
    #[serde(default)]
    pub caveats: Vec<String>,
}

/// Instruction-class coverage derived from the analyzed CFG.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BinaryCoverage {
    #[serde(default)]
    pub total_instructions: usize,
    #[serde(default)]
    pub classes: Vec<Value>,
    #[serde(default)]
    pub unknown_mnemonics: usize,
}

fn timing_class(mnemonic: &str) -> &'static str {
    let mnemonic = mnemonic.trim().to_ascii_lowercase();
    let mnemonic = mnemonic.strip_suffix(".w").or_else(|| mnemonic.strip_suffix(".n")).unwrap_or(&mnemonic);
    match mnemonic {
        "push" | "pop" => "push-pop",
        "ldm" | "ldmia" | "ldmdb" | "stm" | "stmia" | "stmdb" => "ldm-stm",
        "ldr" | "ldrb" | "ldrh" | "ldrsb" | "ldrsh" | "ldrd" | "ldrex" | "ldrexd"
        | "ldrt" | "ldrexb" | "ldrexh" => "load",
        "str" | "strb" | "strh" | "strd" | "strex" | "strexd" | "strt" | "strexb"
        | "strexh" => "store",
        "b" | "bx" | "bxj" | "cbz" | "cbnz" => "branch",
        "bl" | "blx" => "call",
        "nop" => "nop",
        "mul" | "mla" | "mls" | "umull" | "smull" | "umlal" | "smlal" | "smulbb"
        | "smulbt" | "smlabb" | "smlabt" | "smulwb" | "smulwt" => "multiply",
        "sdiv" | "udiv" => "divide",
        "dmb" | "dsb" | "isb" | "barrier" => "barrier",
        _ => "alu",
    }
}

fn coverage(cfg: &Value, timing: &Value) -> BinaryCoverage {
    let mut counts: std::collections::BTreeMap<&'static str, usize> =
        std::collections::BTreeMap::new();
    let mut total = 0usize;
    if let Some(functions) = cfg.get("functions").and_then(Value::as_array) {
        for function in functions {
            if let Some(blocks) = function.get("blocks").and_then(Value::as_array) {
                for block in blocks {
                    if let Some(instructions) =
                        block.get("instructions").and_then(Value::as_array)
                    {
                        for instruction in instructions {
                            total += 1;
                            let mnemonic = instruction
                                .get("mnemonic")
                                .and_then(Value::as_str)
                                .unwrap_or("other");
                            *counts.entry(timing_class(mnemonic)).or_default() += 1;
                        }
                    }
                }
            }
        }
    }
    let mut class_rows: Vec<(String, usize)> = counts
        .into_iter()
        .map(|(class, count)| (class.to_string(), count))
        .collect();
    class_rows.sort_by(|a, b| b.1.cmp(&a.1));
    let classes = class_rows
        .into_iter()
        .map(|(class, count)| serde_json::json!({ "class": class, "count": count }))
        .collect();
    let unknown = timing
        .get("models")
        .and_then(Value::as_array)
        .and_then(|models| models.first())
        .and_then(|model| model.get("params"))
        .and_then(|params| params.get("extras"))
        .and_then(|extras| extras.get("unknown_instruction_mnemonics"))
        .and_then(|value| value.as_u64().or_else(|| value.as_str()?.parse().ok()))
        .unwrap_or(0) as usize;
    BinaryCoverage {
        total_instructions: total,
        classes,
        unknown_mnemonics: unknown,
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ElfWorkflow {
    #[serde(default)]
    pub elf_path: PathBuf,
    #[serde(default)]
    pub file_size: u64,
    #[serde(default)]
    pub artifacts_dir: PathBuf,
    #[serde(default)]
    pub elf_view: String,
    #[serde(default)]
    pub elf_mermaid: String,
    #[serde(default)]
    pub cfg_text: String,
    #[serde(default)]
    pub cfg_svg: String,
    #[serde(default)]
    pub cfg_graph: Option<Graph>,
    #[serde(default)]
    pub functions: usize,
    #[serde(default)]
    pub blocks: usize,
    #[serde(default)]
    pub calls: usize,
    #[serde(default)]
    pub diagnostics: usize,
    #[serde(default)]
    pub artifacts: Vec<String>,
    #[serde(default)]
    pub warnings: Vec<String>,
    #[serde(default)]
    pub schema: String,
    #[serde(default)]
    pub image: Value,
    #[serde(default)]
    pub timing: Value,
    #[serde(default)]
    pub roots: Vec<Value>,
    #[serde(default)]
    pub concurrency: Vec<Value>,
    #[serde(default)]
    pub locks: Vec<Value>,
    #[serde(default)]
    pub function_rows: Vec<Value>,
    #[serde(default)]
    pub cfg_diagnostics: Vec<Value>,
    #[serde(default)]
    pub caveats: Vec<String>,
    #[serde(default)]
    pub analysis: BinaryAnalysis,
    #[serde(default)]
    pub coverage: BinaryCoverage,
}

fn rule() -> String {
    "─".repeat(96)
}

fn fit(text: &str, width: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= width {
        let mut value: String = chars.into_iter().collect();
        value.push_str(&" ".repeat(width - value.chars().count()));
        value
    } else if width <= 1 {
        chars.into_iter().take(width).collect()
    } else {
        let mut value: String = chars.into_iter().take(width - 1).collect();
        value.push('…');
        value
    }
}

fn augmented_path(program: &Path) -> OsString {
    let mut entries: Vec<PathBuf> = Vec::new();
    if let Some(parent) = program.parent() {
        entries.push(parent.to_path_buf());
    }
    if let Some(existing) = env::var_os("PATH") {
        entries.extend(env::split_paths(&existing));
    }
    env::join_paths(entries).unwrap_or_default()
}

#[allow(dead_code)]
fn which(name: &str) -> Option<PathBuf> {
    let paths = env::var_os("PATH")?;
    for directory in env::split_paths(&paths) {
        let candidate = directory.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

#[allow(dead_code)]
fn find_dot() -> Option<PathBuf> {
    if let Ok(value) = env::var("DOT") {
        let path = PathBuf::from(value);
        if path.is_file() {
            return Some(path);
        }
    }
    for candidate in [
        "C:/Program Files/Graphviz/bin/dot.exe",
        "C:/Program Files (x86)/Graphviz/bin/dot.exe",
        "/usr/bin/dot",
        "/usr/local/bin/dot",
    ] {
        let path = PathBuf::from(candidate);
        if path.is_file() {
            return Some(path);
        }
    }
    which("dot.exe").or_else(|| which("dot"))
}

/// Resolve the external `elf2tdg` CLI with the workbench engine policy
/// (bundled sidecar in release builds, development trees in debug builds).
pub fn resolve_elf2tdg() -> Option<PathBuf> {
    crate::engine::locate("elf2tdg", crate::engine::current_mode()).map(|binary| binary.path)
}

fn run_tool(program: &Path, args: &[String]) -> Result<(), String> {
    let mut command = crate::engine::hidden_command(program);
    command.args(args);
    command.env("PATH", augmented_path(program));
    let output = command
        .output()
        .map_err(|error| format!("failed to start {}: {error}", program.display()))?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let tail: Vec<&str> = stderr
        .lines()
        .filter(|line| !line.trim().is_empty())
        .rev()
        .take(6)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    Err(format!(
        "{} {} failed (exit {:?})\n{}",
        program.display(),
        args.join(" "),
        output.status.code(),
        tail.join("\n")
    ))
}

fn sanitized_stem(elf: &Path) -> String {
    elf.file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("firmware")
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect()
}

fn artifact_dir(elf: &Path) -> Result<PathBuf, String> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let base = crate::cli::artifact_directory()?;
    Ok(base.join(format!(
        "elf-{}-{}-{stamp}",
        sanitized_stem(elf),
        std::process::id()
    )))
}

fn elf_view_text(elf: &Path, mermaid_path: &Path, layout: &str) -> String {
    let mut lines = Vec::new();
    lines.push("ELF LAYOUT".to_string());
    lines.push(format!(
        "file        {}",
        elf.file_name().and_then(|name| name.to_str()).unwrap_or("firmware.elf")
    ));
    lines.push(format!("size        {} bytes", fs::metadata(elf).map(|m| m.len()).unwrap_or(0)));
    lines.push(format!("artifact    {}", mermaid_path.display()));
    lines.push(format!("generator   elf2tdg --view elf (Mermaid source)"));
    lines.push(rule());
    lines.push(layout.to_string());
    lines.join("\n")
}

fn cfg_graph(cfg: &Value) -> Option<Graph> {
    let functions = cfg.get("functions").and_then(Value::as_array)?;
    if functions.is_empty() {
        return None;
    }

    let mut records: Vec<(String, String, String, String)> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    for function in functions.iter().take(800) {
        let id = function
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let name = function
            .get("primary_name")
            .and_then(Value::as_str)
            .unwrap_or(&id)
            .to_string();
        let kind = function
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("function")
            .to_string();
        let address = function
            .get("address")
            .and_then(Value::as_str)
            .unwrap_or("—")
            .to_string();
        let mut extra = function
            .get("language")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if let Some(noreturn) = function.get("noreturn").and_then(Value::as_str) {
            if !extra.is_empty() {
                extra.push_str(" · ");
            }
            extra.push_str(&format!("noreturn:{noreturn}"));
        }
        index.insert(id, records.len());
        records.push((name, kind, address, extra));
    }

    let mut edges: Vec<(usize, usize, String)> = Vec::new();
    let mut seen: BTreeSet<(usize, usize)> = BTreeSet::new();
    'outer: for function in functions.iter() {
        let Some(from) = function
            .get("id")
            .and_then(Value::as_str)
            .and_then(|id| index.get(id))
            .copied()
        else {
            continue;
        };
        let Some(blocks) = function.get("blocks").and_then(Value::as_array) else {
            continue;
        };
        for block in blocks {
            let Some(calls) = block.get("calls").and_then(Value::as_array) else {
                continue;
            };
            for call in calls {
                let Some(target) = call
                    .get("target_function")
                    .and_then(Value::as_str)
                    .and_then(|id| index.get(id))
                    .copied()
                else {
                    continue;
                };
                if target == from || !seen.insert((from, target)) {
                    continue;
                }
                edges.push((from, target, "call".to_string()));
                if edges.len() >= 3000 {
                    break 'outer;
                }
            }
        }
    }

    Some(Graph::from_records("Control-flow graph", records, edges))
}

struct CfgStats {
    functions: usize,
    blocks: usize,
    calls: usize,
    diagnostics: usize,
}

fn readable_cfg(cfg: &Value, json_path: &Path) -> (String, CfgStats) {
    let functions = cfg
        .get("functions")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let diagnostics = cfg
        .get("diagnostics")
        .and_then(Value::as_array)
        .map(|items| items.len())
        .unwrap_or(0);

    let mut blocks_total = 0usize;
    let mut calls_total = 0usize;
    for function in &functions {
        for block in function.get("blocks").and_then(Value::as_array).into_iter().flatten() {
            blocks_total += 1;
            calls_total += block
                .get("calls")
                .and_then(Value::as_array)
                .map(|calls| calls.len())
                .unwrap_or(0);
        }
    }

    let mut lines = Vec::new();
    lines.push("CONTROL-FLOW GRAPH".to_string());
    lines.push(format!(
        "schema      {}",
        cfg.get("cfg_schema_version").and_then(Value::as_str).unwrap_or("—")
    ));
    if let Some(image) = cfg.get("image") {
        lines.push(format!(
            "image       arch={} entry={} type={}",
            image.get("arch").and_then(Value::as_str).unwrap_or("—"),
            image.get("entry").and_then(Value::as_str).unwrap_or("—"),
            image.get("elf_type").and_then(Value::as_str).unwrap_or("—"),
        ));
    }
    lines.push(format!(
        "functions   {}\nblocks      {}\ncalls       {}\ndiagnostics {}",
        functions.len(),
        blocks_total,
        calls_total,
        diagnostics
    ));
    lines.push(format!("artifact    {}", json_path.display()));
    if let Some(roots) = cfg.get("pointer_roots").and_then(Value::as_array) {
        if !roots.is_empty() {
            let shown: Vec<String> = roots
                .iter()
                .take(16)
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect();
            lines.push(format!("roots       {} ({})", roots.len(), shown.join(", ")));
        }
    }
    lines.push(rule());
    lines.push("FUNCTIONS".to_string());
    lines.push(format!(
        "  {}{}{}DETAIL",
        fit("NAME", 34),
        fit("ADDRESS", 14),
        fit("KIND", 12)
    ));
    for function in functions.iter().take(FUNCTION_LIMIT) {
        let name = function
            .get("primary_name")
            .and_then(Value::as_str)
            .unwrap_or("—");
        let address = function
            .get("address")
            .and_then(Value::as_str)
            .unwrap_or("—");
        let kind = function.get("kind").and_then(Value::as_str).unwrap_or("—");
        let mut detail = function
            .get("language")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if let Some(noreturn) = function.get("noreturn").and_then(Value::as_str) {
            if !detail.is_empty() {
                detail.push_str(" · ");
            }
            detail.push_str(&format!("noreturn:{noreturn}"));
        }
        lines.push(format!(
            "  {}{}{}{}",
            fit(name, 34),
            fit(address, 14),
            fit(kind, 12),
            detail
        ));

        let blocks = function.get("blocks").and_then(Value::as_array);
        for block in blocks.into_iter().flatten().take(BLOCK_LIMIT) {
            let block_id = block
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("—");
            let block_address = block
                .get("address")
                .and_then(Value::as_str)
                .unwrap_or("—");
            let block_size = block.get("size").and_then(Value::as_u64).unwrap_or(0);
            let terminator = block
                .get("terminator")
                .and_then(Value::as_str)
                .unwrap_or("");
            lines.push(format!(
                "    {}  size={}  {}",
                fit(&format!("{block_id} @{block_address}"), 44),
                block_size,
                terminator
            ));
            let calls = block.get("calls").and_then(Value::as_array);
            for call in calls.into_iter().flatten().take(CALL_LIMIT) {
                let site = call.get("site").and_then(Value::as_str).unwrap_or("—");
                let target = call
                    .get("target_function")
                    .and_then(Value::as_str)
                    .or_else(|| call.get("target").and_then(Value::as_str))
                    .unwrap_or("unresolved");
                let flags = {
                    let mut flags = Vec::new();
                    if call.get("unresolved").and_then(Value::as_bool).unwrap_or(false) {
                        flags.push("unresolved");
                    }
                    if call.get("noreturn").and_then(Value::as_bool).unwrap_or(false) {
                        flags.push("noreturn");
                    }
                    if call.get("conditional").and_then(Value::as_bool).unwrap_or(false) {
                        flags.push("conditional");
                    }
                    if flags.is_empty() {
                        String::new()
                    } else {
                        format!(" [{}]", flags.join(","))
                    }
                };
                lines.push(format!("      -> {} @{}{}", target, site, flags));
            }
        }
    }
    if functions.len() > FUNCTION_LIMIT {
        lines.push(format!(
            "  NOTE  listing truncated at {FUNCTION_LIMIT} of {} functions; full data in the JSON artifact.",
            functions.len()
        ));
    }

    (
        lines.join("\n"),
        CfgStats {
            functions: functions.len(),
            blocks: blocks_total,
            calls: calls_total,
            diagnostics,
        },
    )
}

fn analysis_args(options: &BinaryOptions) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(cpu) = options.cpu.as_deref().filter(|value| !value.is_empty()) {
        args.push("--cpu".to_string());
        args.push(cpu.to_string());
    }
    if let Some(profile) = options
        .board_profile
        .as_deref()
        .filter(|value| !value.is_empty())
    {
        args.push("--board-profile".to_string());
        args.push(profile.to_string());
    }
    if let Some(freq) = options.freq.as_deref().filter(|value| !value.is_empty()) {
        args.push("--freq".to_string());
        args.push(freq.to_string());
    }
    if let Some(backend) = options
        .path_analysis
        .as_deref()
        .filter(|value| !value.is_empty())
    {
        args.push("--path-analysis".to_string());
        args.push(backend.to_string());
    }
    for ff in &options.flowfacts {
        let trimmed = ff.trim();
        if !trimmed.is_empty() {
            args.push("--flowfacts".to_string());
            args.push(trimmed.to_string());
        }
    }
    if options.require_safe {
        args.push("--require-safe".to_string());
    }
    args
}

fn elf_view_args(input: &Path, output: &Path, _options: &BinaryOptions) -> Vec<String> {
    // The ELF loader view does not accept timing/board-profile flags; passing them
    // makes the first import fail with "--board-profile is only supported for CFG
    // analysis". CPU/profile options apply to the CFG exports only.
    vec![
        "--view".to_string(),
        "elf".to_string(),
        "--output".to_string(),
        output.display().to_string(),
        input.display().to_string(),
    ]
}

fn profile_cpu(profile: &str) -> Option<String> {
    let text = fs::read_to_string(profile).ok()?;
    for line in text.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("cpu") else {
            continue;
        };
        let Some(rest) = rest.trim_start().strip_prefix('=') else {
            continue;
        };
        let value = rest.trim().trim_matches('"');
        if !value.is_empty() {
            return Some(value.to_string());
        }
    }
    None
}

fn effective_options(options: &BinaryOptions) -> BinaryOptions {
    let mut next = options.clone();
    let cpu_missing = next.cpu.as_deref().map(str::is_empty).unwrap_or(true);
    if cpu_missing {
        if let Some(profile) = next
            .board_profile
            .as_deref()
            .filter(|value| !value.is_empty())
        {
            next.cpu = profile_cpu(profile);
        }
    }
    next
}

fn cfg_json_args(input: &Path, output: &Path, options: &BinaryOptions) -> Vec<String> {
    let mut args = vec![
        "--view".to_string(),
        "cfg".to_string(),
        "--format".to_string(),
        "json".to_string(),
        "--output".to_string(),
        output.display().to_string(),
    ];
    args.extend(analysis_args(options));
    args.push(input.display().to_string());
    args
}

#[allow(dead_code)]
fn cfg_dot_args(input: &Path, output: &Path, options: &BinaryOptions) -> Vec<String> {
    let mut args = vec![
        "--view".to_string(),
        "cfg".to_string(),
        "--format".to_string(),
        "dot".to_string(),
        "--output".to_string(),
        output.display().to_string(),
    ];
    args.extend(analysis_args(options));
    args.push(input.display().to_string());
    args
}

/// Single-function CFG slice for the interactive CFG explorer.
#[derive(Clone, Debug, Default, Serialize)]
pub struct BinaryFunctionCfg {
    pub selector: String,
    pub name: String,
    pub demangled_name: String,
    pub address: String,
    pub size: u64,
    pub kind: String,
    pub language: String,
    pub source: Value,
    pub inline_frames: Vec<Value>,
    pub entry: Option<String>,
    pub blocks: Vec<Value>,
    pub edges: Vec<Value>,
    pub calls: Vec<Value>,
    pub diagnostics: Vec<Value>,
    pub caveats: Vec<String>,
    pub cfg_mermaid: String,
    pub json_path: String,
    pub warnings: Vec<String>,
}

fn timing_caveats(timing: &Value) -> Vec<String> {
    let mut caveats: Vec<String> = Vec::new();
    let mut push = |caveat: &str| {
        if !caveats.iter().any(|item| item == caveat) {
            caveats.push(caveat.to_string());
        }
    };
    if let Some(global) = timing.get("caveats").and_then(Value::as_array) {
        for caveat in global.iter().filter_map(Value::as_str) {
            push(caveat);
        }
    }
    if let Some(models) = timing.get("models").and_then(Value::as_array) {
        for model in models {
            if let Some(items) = model.get("caveats").and_then(Value::as_array) {
                for caveat in items.iter().filter_map(Value::as_str) {
                    push(caveat);
                }
            }
        }
    }
    caveats
}

fn sanitized_selector(selector: &str) -> String {
    selector
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '_' || character == '-' {
                character
            } else {
                '_'
            }
        })
        .take(64)
        .collect()
}

/// Export one function's CFG (with instructions) for the interactive CFG stage.
pub fn function_cfg(
    elf: &Path,
    selector: &str,
    options: &BinaryOptions,
) -> Result<BinaryFunctionCfg, String> {
    let options = effective_options(options);
    let program = resolve_elf2tdg().ok_or_else(|| {
        "elf2tdg CLI not found. Set ELF2TDG_BIN, or build it with `just engines`.".to_string()
    })?;
    let directory = artifact_dir(elf)?;
    fs::create_dir_all(&directory).map_err(|error| {
        format!(
            "cannot create artifact directory {}: {error}",
            directory.display()
        )
    })?;
    let stem = sanitized_stem(elf);
    let slug = sanitized_selector(selector);
    let json_path = directory.join(format!("{stem}.fn-{slug}.json"));

    let mut args = vec![
        "--view".to_string(),
        "cfg".to_string(),
        "--format".to_string(),
        "json".to_string(),
        "--function".to_string(),
        selector.to_string(),
        "--output".to_string(),
        json_path.display().to_string(),
    ];
    args.extend(analysis_args(&options));
    args.push(elf.display().to_string());
    let mut warnings = Vec::new();
    run_tool(&program, &args)?;
    let source = fs::read_to_string(&json_path)
        .map_err(|error| format!("cannot read {}: {error}", json_path.display()))?;
    let cfg: Value = serde_json::from_str(&source)
        .map_err(|error| format!("invalid CFG JSON from elf2tdg: {error}"))?;
    let function = cfg
        .get("functions")
        .and_then(Value::as_array)
        .and_then(|functions| functions.first())
        .cloned()
        .ok_or_else(|| format!("elf2tdg matched no function for selector `{selector}`"))?;
    // Mermaid source for the same function slice (rendered by the workbench).
    let mermaid_path = directory.join(format!("{stem}.fn-{slug}.mmd"));
    let mut mermaid_args = vec![
        "--view".to_string(),
        "cfg".to_string(),
        "--format".to_string(),
        "mermaid".to_string(),
        "--function".to_string(),
        selector.to_string(),
        "--output".to_string(),
        mermaid_path.display().to_string(),
    ];
    mermaid_args.extend(analysis_args(&options));
    mermaid_args.push(elf.display().to_string());
    let cfg_mermaid = match run_tool(&program, &mermaid_args)
        .and_then(|()| fs::read_to_string(&mermaid_path).map_err(|error| error.to_string()))
    {
        Ok(source) => source,
        Err(error) => {
            warnings.push(format!("mermaid CFG export failed: {error}"));
            String::new()
        }
    };

    Ok(function_cfg_payload(&cfg, &function, selector, &json_path, cfg_mermaid, warnings))
}

/// Read evidence from the exact CFG exported by the selected run.
pub fn function_cfg_from_run(artifact: &Path, selector: &str) -> Result<BinaryFunctionCfg, String> {
    let source = fs::read_to_string(artifact).map_err(|error| {
        format!(
            "Cannot open the saved CFG at {}: {error}. Run timing analysis to rebuild the evidence.",
            artifact.display()
        )
    })?;
    let cfg: Value = serde_json::from_str(&source)
        .map_err(|error| format!("Invalid saved CFG: {error}"))?;
    let function_id = cfg
        .get("roots")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|root| root.get("name").and_then(Value::as_str) == Some(selector))
        .and_then(|root| root.get("function").and_then(Value::as_str));
    let function = cfg
        .get("functions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|function| {
            ["id", "address", "primary_name", "demangled_name"]
                .iter()
                .any(|key| function.get(*key).and_then(Value::as_str) == Some(selector))
                || function_id.is_some_and(|id| function.get("id").and_then(Value::as_str) == Some(id))
        })
        .ok_or_else(|| format!("Function {selector} is unavailable in the saved CFG."))?;
    Ok(function_cfg_payload(&cfg, function, selector, artifact, String::new(), Vec::new()))
}

fn function_cfg_payload(
    cfg: &Value,
    function: &Value,
    selector: &str,
    json_path: &Path,
    cfg_mermaid: String,
    mut warnings: Vec<String>,
) -> BinaryFunctionCfg {
    if cfg
        .get("diagnostics_omitted")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        warnings.push("elf2tdg omitted some diagnostics (raise --max-diagnostics)".to_string());
    }
    let text = |value: &Value, key: &str| {
        value
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let blocks = function
        .get("blocks")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .take(200)
                .map(|block| {
                    let mut block = block.clone();
                    if let Some(object) = block.as_object_mut() {
                        if let Some(instructions) =
                            object.get("instructions").and_then(Value::as_array).cloned()
                        {
                            let trimmed: Vec<Value> =
                                instructions.into_iter().take(300).collect();
                            object.insert("instructions".to_string(), Value::Array(trimmed));
                        }
                    }
                    block
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let edges = function
        .get("edges")
        .and_then(Value::as_array)
        .map(|items| items.iter().take(600).cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    let calls = function
        .get("recovered_calls")
        .and_then(Value::as_array)
        .map(|items| items.iter().take(200).cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    let diagnostics = cfg
        .get("diagnostics")
        .and_then(Value::as_array)
        .map(|items| items.iter().take(50).cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    let timing = cfg.get("timing").cloned().unwrap_or(Value::Null);
    let caveats = timing_caveats(&timing);
    let inline_frames = function
        .get("inline_frames")
        .and_then(Value::as_array)
        .map(|items| items.iter().take(64).cloned().collect::<Vec<_>>())
        .unwrap_or_default();

    BinaryFunctionCfg {
        selector: selector.to_string(),
        name: text(function, "primary_name"),
        demangled_name: text(function, "demangled_name"),
        address: text(function, "address"),
        size: function.get("size").and_then(Value::as_u64).unwrap_or(0),
        kind: text(function, "kind"),
        language: text(function, "language"),
        source: function.get("source").cloned().unwrap_or(Value::Null),
        inline_frames,
        entry: function
            .get("entry")
            .and_then(Value::as_str)
            .map(str::to_string),
        blocks,
        edges,
        calls,
        diagnostics,
        caveats,
        cfg_mermaid,
        json_path: json_path.display().to_string(),
        warnings,
    }
}

/// Run `elf2tdg --view cfg --format text` to emit the full deterministic
/// human-readable CFG/WCET report (often tens of thousands of lines on real
/// firmware) for high-speed categorized text triage.
pub fn export_text_report(
    elf: &Path,
    options: &BinaryOptions,
    all_functions: bool,
) -> Result<(PathBuf, String), String> {
    let options = effective_options(options);
    let program = resolve_elf2tdg().ok_or_else(|| {
        "elf2tdg CLI not found. Set ELF2TDG_BIN, or build it with `just engines`.".to_string()
    })?;
    let directory = artifact_dir(elf)?;
    fs::create_dir_all(&directory).map_err(|error| {
        format!(
            "cannot create artifact directory {}: {error}",
            directory.display()
        )
    })?;
    let stem = sanitized_stem(elf);
    let report_path = directory.join(format!("{stem}.cfg-report.txt"));
    let mut args = vec![
        "--view".to_string(),
        "cfg".to_string(),
        "--format".to_string(),
        "text".to_string(),
        "--output".to_string(),
        report_path.display().to_string(),
    ];
    if all_functions {
        args.push("--all-functions".to_string());
    }
    args.extend(analysis_args(&options));
    args.push(elf.display().to_string());
    run_tool(&program, &args)?;
    let text = fs::read_to_string(&report_path)
        .map_err(|error| format!("cannot read {}: {error}", report_path.display()))?;
    Ok((report_path, text))
}

/// Run the full ELF -> readable ELF -> CFG (+ preview image) workflow.
pub fn analyze(elf: &Path, options: &BinaryOptions) -> Result<ElfWorkflow, String> {
    let options = effective_options(options);
    let program = resolve_elf2tdg().ok_or_else(|| {
        "elf2tdg CLI not found. Set ELF2TDG_BIN, or build it with `just engines`.".to_string()
    })?;
    let directory = artifact_dir(elf)?;
    fs::create_dir_all(&directory)
        .map_err(|error| format!("cannot create artifact directory {}: {error}", directory.display()))?;
    let stem = sanitized_stem(elf);
    let elf_mmd = directory.join(format!("{stem}.elf.mmd"));
    let cfg_json = directory.join(format!("{stem}.cfg.json"));

    let warnings = Vec::new();

    // 1. Loader view: readable ELF layout (Mermaid source file).
    run_tool(&program, &elf_view_args(elf, &elf_mmd, &options))?;

    // Save instruction details with the CFG so evidence can be reopened
    // without re-reading the ELF or applying a later board configuration.
    run_tool(&program, &cfg_json_args(elf, &cfg_json, &options))?;

    let layout = fs::read_to_string(&elf_mmd)
        .map_err(|error| format!("cannot read {}: {error}", elf_mmd.display()))?;
    let cfg_source = fs::read_to_string(&cfg_json)
        .map_err(|error| format!("cannot read {}: {error}", cfg_json.display()))?;
    let cfg: Value = serde_json::from_str(&cfg_source)
        .map_err(|error| format!("invalid CFG JSON from elf2tdg: {error}"))?;

    let (cfg_text, stats) = readable_cfg(&cfg, &cfg_json);
    let graph = cfg_graph(&cfg);
    let elf_view = elf_view_text(elf, &elf_mmd, &layout);

    let schema = cfg
        .get("cfg_schema_version")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let image = cfg.get("image").cloned().unwrap_or(Value::Null);
    let timing = cfg.get("timing").cloned().unwrap_or(Value::Null);
    let roots = cfg
        .get("roots")
        .and_then(Value::as_array)
        .map(|items| items.iter().take(64).cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    let concurrency = cfg
        .get("concurrency")
        .and_then(Value::as_array)
        .map(|items| items.iter().take(128).cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    let locks = cfg
        .get("locks")
        .and_then(Value::as_array)
        .map(|items| items.iter().take(128).cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    let cfg_diagnostics = cfg
        .get("diagnostics")
        .and_then(Value::as_array)
        .map(|items| items.iter().take(200).cloned().collect::<Vec<_>>())
        .unwrap_or_default();

    let caveats = timing_caveats(&timing);

    let function_rows = cfg
        .get("functions")
        .and_then(Value::as_array)
        .map(|functions| {
            functions
                .iter()
                .take(600)
                .map(|function| {
                    let blocks = function
                        .get("blocks")
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    let calls = blocks
                        .iter()
                        .map(|block| {
                            block
                                .get("calls")
                                .and_then(Value::as_array)
                                .map(|items| items.len())
                                .unwrap_or(0)
                        })
                        .sum::<usize>();
                    let mut cycles_min = f64::INFINITY;
                    let mut cycles_max = f64::NEG_INFINITY;
                    for block in &blocks {
                        if let Some(cycles) = block.get("cycles") {
                            if let Some(min) = cycles.get("min").and_then(Value::as_f64) {
                                cycles_min = cycles_min.min(min);
                            }
                            if let Some(max) = cycles.get("max").and_then(Value::as_f64) {
                                cycles_max = cycles_max.max(max);
                            }
                        }
                    }
                    serde_json::json!({
                        "id": function.get("id").cloned().unwrap_or(Value::Null),
                        "name": function.get("primary_name").cloned().unwrap_or(Value::Null),
                        "demangled_name": function.get("demangled_name").cloned().unwrap_or(Value::Null),
                        "address": function.get("address").cloned().unwrap_or(Value::Null),
                        "size": function.get("size").cloned().unwrap_or(Value::Null),
                        "kind": function.get("kind").cloned().unwrap_or(Value::Null),
                        "language": function.get("language").cloned().unwrap_or(Value::Null),
                        "blocks": blocks.len(),
                        "calls": calls,
                        "cycles_min": if cycles_min.is_finite() { Value::from(cycles_min) } else { Value::Null },
                        "cycles_max": if cycles_max.is_finite() { Value::from(cycles_max) } else { Value::Null },
                        "inline_frames": function
                            .get("inline_frames")
                            .and_then(Value::as_array)
                            .map(|items| items.len())
                            .unwrap_or(0),
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let artifacts = vec![elf_mmd.display().to_string(), cfg_json.display().to_string()];

    let model = timing
        .get("models")
        .and_then(Value::as_array)
        .and_then(|models| models.first())
        .cloned()
        .unwrap_or(Value::Null);
    let profile = model
        .get("params")
        .and_then(|params| params.get("extras"))
        .cloned()
        .unwrap_or(Value::Null);
    let wcet = cfg.get("wcet").cloned();
    let cache = cfg.get("cache").cloned();
    let data_cache = cfg.get("data_cache").cloned();
    let data_memory = cfg.get("data_memory").cloned();
    let branch_prediction = cfg.get("branch_prediction").cloned();
    let multicore = cfg.get("multicore").cloned();
    let system_model = cfg.get("system_model").cloned();
    let mut analysis_caveats = caveats.clone();
    for value in [
        &wcet,
        &cache,
        &data_cache,
        &data_memory,
        &branch_prediction,
        &multicore,
        &system_model,
    ]
    .into_iter()
    .flatten()
    {
        if let Some(items) = value.get("caveats").and_then(Value::as_array) {
            for caveat in items.iter().filter_map(Value::as_str) {
                if !analysis_caveats.iter().any(|item| item == caveat) {
                    analysis_caveats.push(caveat.to_string());
                }
            }
        }
    }
    let analysis = BinaryAnalysis {
        model,
        profile,
        wcet,
        cache,
        data_cache,
        data_memory,
        branch_prediction,
        multicore,
        system_model,
        caveats: analysis_caveats,
    };
    let coverage = coverage(&cfg, &timing);

    Ok(ElfWorkflow {
        elf_path: elf.to_path_buf(),
        file_size: fs::metadata(elf).map(|metadata| metadata.len()).unwrap_or(0),
        artifacts_dir: directory,
        elf_view,
        elf_mermaid: layout,
        cfg_text,
        cfg_svg: String::new(),
        cfg_graph: graph,
        functions: stats.functions,
        blocks: stats.blocks,
        calls: stats.calls,
        diagnostics: stats.diagnostics,
        artifacts,
        warnings,
        schema,
        image,
        timing,
        roots,
        concurrency,
        locks,
        function_rows,
        cfg_diagnostics,
        caveats,
        analysis,
        coverage,
    })
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ElfLockEventCandidate {
    pub site: String,
    pub operation: String,
    pub api: String,
    pub function_id: String,
    pub suggested_lock: String,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ElfTaskCandidate {
    pub id: String,
    pub name: String,
    pub function_id: String,
    pub address: String,
    pub root_kind: String, // "task" | "isr" | "callback" | "startup" | "main"
    pub suggested_kind: String,
    pub included_by_default: bool,
    pub core_id: i64,
    pub irq_number: Option<i32>,
    pub vector_number: Option<u32>,
    pub bcet_cycles: Option<f64>,
    pub wcet_cycles: f64,
    pub time_ns: Option<f64>,
    pub status: String, // "bounded" | "partial" | "unbounded" | "unknown"
    pub confidence: String,
    pub lock_events: Vec<ElfLockEventCandidate>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ElfDependencyCandidate {
    pub kind: String,
    pub from_function: String,
    pub to_function: String,
    pub from_task: Option<String>,
    pub to_task: Option<String>,
    pub api: String,
    pub confidence: String,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ElfSystemCandidates {
    pub artifact_path: String,
    pub elf_path: String,
    pub profile_sha256: Option<String>,
    pub cores: u32,
    pub core_id: i64,
    pub frequency_hz: Option<f64>,
    pub tasks: Vec<ElfTaskCandidate>,
    pub dependencies: Vec<ElfDependencyCandidate>,
    pub caveats: Vec<String>,
}

pub fn list_passes(board_profile: Option<&str>) -> Result<String, String> {
    let program = resolve_elf2tdg().ok_or_else(|| {
        "elf2tdg CLI not found. Set ELF2TDG_BIN, or build it with `just engines`.".to_string()
    })?;
    let mut command = crate::engine::hidden_command(&program);
    command.arg("--list-passes");
    if let Some(profile) = board_profile.filter(|s| !s.trim().is_empty()) {
        command.arg("--board-profile").arg(profile);
    }
    command.env("PATH", augmented_path(&program));
    let output = command
        .output()
        .map_err(|e| format!("failed to invoke elf2tdg --list-passes: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

pub fn extract_system_candidates_from_artifact(
    artifact_path: &Path,
    elf_path: Option<&str>,
) -> Result<ElfSystemCandidates, String> {
    let source = fs::read_to_string(artifact_path)
        .map_err(|e| format!("cannot read CFG artifact {}: {e}", artifact_path.display()))?;
    let cfg: Value =
        serde_json::from_str(&source).map_err(|e| format!("invalid CFG JSON: {e}"))?;
    Ok(extract_system_candidates(&cfg, artifact_path, elf_path))
}

pub fn extract_system_candidates(
    cfg: &Value,
    artifact_path: &Path,
    elf_path: Option<&str>,
) -> ElfSystemCandidates {
    let sys = cfg.get("system_model");
    let wcet = cfg.get("wcet");
    let mc = cfg.get("multicore");

    let cores = sys
        .and_then(|s| s.get("cores"))
        .and_then(Value::as_u64)
        .or_else(|| mc.and_then(|m| m.get("cores")).and_then(Value::as_u64))
        .unwrap_or(1)
        .max(1) as u32;
    let core_id = sys
        .and_then(|s| s.get("core_id"))
        .and_then(Value::as_i64)
        .or_else(|| mc.and_then(|m| m.get("core_id")).and_then(Value::as_i64))
        .unwrap_or(0);

    let frequency_hz = wcet
        .and_then(|w| w.get("frequency_hz"))
        .and_then(Value::as_f64)
        .or_else(|| {
            cfg.pointer("/timing/frequency_domains")
                .and_then(Value::as_array)
                .and_then(|arr| arr.first())
                .and_then(|d| d.get("hz"))
                .and_then(Value::as_f64)
        });

    let profile_sha256 = cfg
        .pointer("/timing/models/0/params/extras/board_profile_sha256")
        .and_then(Value::as_str)
        .map(str::to_string);

    // Index functions for entry block BCET / fallback static sum & call reachability
    let mut fn_by_id: HashMap<String, &Value> = HashMap::new();
    let mut callees_by_fn: HashMap<String, Vec<String>> = HashMap::new();
    if let Some(functions) = cfg.get("functions").and_then(Value::as_array) {
        for func in functions {
            if let Some(id) = func.get("id").and_then(Value::as_str) {
                fn_by_id.insert(id.to_string(), func);
                let mut callees = Vec::new();
                if let Some(blocks) = func.get("blocks").and_then(Value::as_array) {
                    for block in blocks {
                        if let Some(calls) = block.get("calls").and_then(Value::as_array) {
                            for call in calls {
                                if let Some(target) = call
                                    .get("target_function")
                                    .or_else(|| call.get("target"))
                                    .and_then(Value::as_str)
                                {
                                    callees.push(target.to_string());
                                }
                            }
                        }
                    }
                }
                callees_by_fn.insert(id.to_string(), callees);
            }
        }
    }

    let reachable_fns = |entry_fn: &str| -> BTreeSet<String> {
        let mut visited = BTreeSet::new();
        let mut stack = vec![entry_fn.to_string()];
        while let Some(curr) = stack.pop() {
            if !visited.insert(curr.clone()) {
                continue;
            }
            if let Some(nexts) = callees_by_fn.get(&curr) {
                for nxt in nexts {
                    if !visited.contains(nxt) {
                        stack.push(nxt.clone());
                    }
                }
            }
        }
        visited
    };

    // Index WCET roots by function ID and name
    let mut wcet_by_fn: HashMap<String, &Value> = HashMap::new();
    if let Some(w_roots) = wcet.and_then(|w| w.get("roots")).and_then(Value::as_array) {
        for item in w_roots {
            if let Some(fid) = item.get("function").and_then(Value::as_str) {
                wcet_by_fn.insert(fid.to_string(), item);
            }
        }
    }

    // Index lock events by containing function
    let mut locks_by_fn: HashMap<String, Vec<ElfLockEventCandidate>> = HashMap::new();
    let mut lock_counter = 1usize;
    if let Some(raw_locks) = cfg.get("locks").and_then(Value::as_array) {
        for ev in raw_locks {
            let fn_id = ev
                .get("function")
                .or_else(|| ev.get("containing_function"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            if fn_id.is_empty() {
                continue;
            }
            let op = ev
                .get("operation")
                .or_else(|| ev.get("kind"))
                .and_then(Value::as_str)
                .unwrap_or("acquire")
                .to_string();
            let api = ev
                .get("api")
                .and_then(Value::as_str)
                .unwrap_or("rtos_lock")
                .to_string();
            let site = ev
                .get("site")
                .or_else(|| ev.get("address"))
                .and_then(Value::as_str)
                .unwrap_or("-")
                .to_string();
            let prefix = if api.to_ascii_lowercase().contains("spin") {
                "spin"
            } else {
                "mutex"
            };
            locks_by_fn
                .entry(fn_id.clone())
                .or_default()
                .push(ElfLockEventCandidate {
                    site,
                    operation: op,
                    api,
                    function_id: fn_id,
                    suggested_lock: format!("{prefix}_{lock_counter}"),
                });
            lock_counter += 1;
        }
    }

    let sanitize_task_id = |raw: &str, idx: usize| -> String {
        let mut out: String = raw
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
            .collect();
        while out.contains("__") {
            out = out.replace("__", "_");
        }
        let trimmed = out.trim_matches('_').to_string();
        if trimmed.is_empty() {
            format!("task_{idx}")
        } else if trimmed.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            format!("t_{trimmed}")
        } else {
            trimmed
        }
    };

    // Estimate conservative entry-block lower bound & static sum fallback from function CFG
    let estimate_fn_cycles = |fn_id: &str| -> (Option<f64>, f64) {
        let Some(func) = fn_by_id.get(fn_id) else {
            return (None, 1.0);
        };
        let Some(blocks) = func.get("blocks").and_then(Value::as_array) else {
            return (None, 1.0);
        };
        let entry_id = func.get("entry").and_then(Value::as_str);
        let mut entry_min: Option<f64> = None;
        let mut sum_max = 0.0f64;
        for blk in blocks {
            let bid = blk.get("id").and_then(Value::as_str);
            if let Some(cyc) = blk.get("cycles") {
                if let Some(lo) = cyc.get("min").and_then(Value::as_f64) {
                    if entry_id.is_some() && bid == entry_id {
                        entry_min = Some(lo);
                    } else if entry_min.is_none() {
                        entry_min = Some(lo);
                    }
                }
                if let Some(hi) = cyc.get("max").and_then(Value::as_f64) {
                    sum_max += hi;
                }
            }
        }
        (entry_min, sum_max.max(1.0))
    };

    let mut tasks = Vec::new();
    let mut fn_to_task_id: HashMap<String, String> = HashMap::new();
    let mut used_ids = BTreeSet::new();

    if let Some(raw_roots) = cfg.get("roots").and_then(Value::as_array) {
        for (idx, root) in raw_roots.iter().enumerate() {
            let fn_id = root
                .get("function")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            if fn_id.is_empty() {
                continue;
            }
            let root_kind = root
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or("task")
                .to_ascii_lowercase();
            // Skip discovery-only symbol roots if kind is not an execution root
            if !matches!(
                root_kind.as_str(),
                "task" | "isr" | "callback" | "startup" | "main"
            ) {
                continue;
            }
            let raw_name = root
                .get("name")
                .and_then(Value::as_str)
                .or_else(|| {
                    fn_by_id
                        .get(&fn_id)
                        .and_then(|f| f.get("primary_name"))
                        .and_then(Value::as_str)
                })
                .unwrap_or(&fn_id);
            let mut task_id = sanitize_task_id(raw_name, idx);
            if !used_ids.insert(task_id.clone()) {
                task_id = format!("{task_id}_{idx}");
                used_ids.insert(task_id.clone());
            }

            let (est_min, est_sum_max) = estimate_fn_cycles(&fn_id);
            let wcet_entry = wcet_by_fn.get(&fn_id);
            let wcet_cycles = wcet_entry
                .and_then(|w| w.get("cycles"))
                .and_then(Value::as_f64)
                .unwrap_or(est_sum_max);
            let time_ns = wcet_entry
                .and_then(|w| w.get("time_ns"))
                .and_then(Value::as_f64);
            let status = wcet_entry
                .and_then(|w| w.get("status"))
                .and_then(Value::as_str)
                .unwrap_or(if wcet.is_some() { "unknown" } else { "partial" })
                .to_string();
            let bcet_cycles = est_min.map(|lo| lo.min(wcet_cycles));

            let suggested_kind = match root_kind.as_str() {
                "isr" => "interrupt".to_string(),
                "task" => "periodic".to_string(),
                "callback" => "aperiodic".to_string(),
                _ => "normal".to_string(),
            };
            let included_by_default = matches!(root_kind.as_str(), "task" | "isr" | "callback");

            let reach = reachable_fns(&fn_id);
            let mut lock_events = Vec::new();
            for rfn in reach {
                if let Some(evs) = locks_by_fn.get(&rfn) {
                    for ev in evs {
                        if ev.operation.contains("acquire") || ev.operation == "lock" {
                            lock_events.push(ev.clone());
                        }
                    }
                }
            }

            let address = fn_by_id
                .get(&fn_id)
                .and_then(|f| f.get("address"))
                .and_then(Value::as_str)
                .unwrap_or("-")
                .to_string();
            let confidence = root
                .get("confidence")
                .and_then(Value::as_str)
                .unwrap_or("medium")
                .to_string();
            let irq_number = root
                .get("irq")
                .and_then(Value::as_i64)
                .map(|n| n as i32);
            let vector_number = root
                .get("vector")
                .and_then(Value::as_u64)
                .map(|n| n as u32);

            fn_to_task_id.insert(fn_id.clone(), task_id.clone());
            tasks.push(ElfTaskCandidate {
                id: task_id,
                name: raw_name.to_string(),
                function_id: fn_id,
                address,
                root_kind,
                suggested_kind,
                included_by_default,
                core_id,
                irq_number,
                vector_number,
                bcet_cycles,
                wcet_cycles,
                time_ns,
                status,
                confidence,
                lock_events,
            });
        }
    }

    // If none of the roots were concurrent, enable startup/main by default (matching system_model fallback)
    if !tasks.is_empty() && !tasks.iter().any(|t| t.included_by_default) {
        for t in &mut tasks {
            t.included_by_default = true;
        }
    }

    // Extract concurrency dependencies
    let mut dependencies = Vec::new();
    let raw_deps = sys
        .and_then(|s| s.get("dependencies"))
        .and_then(Value::as_array)
        .or_else(|| cfg.get("concurrency").and_then(Value::as_array));
    if let Some(items) = raw_deps {
        for dep in items {
            let kind = dep
                .get("kind")
                .or_else(|| dep.pointer("/operation/kind"))
                .and_then(Value::as_str)
                .unwrap_or("spawn")
                .to_string();
            let from_fn = dep
                .get("from")
                .or_else(|| dep.get("caller"))
                .or_else(|| dep.get("function"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let to_fn = dep
                .get("to")
                .or_else(|| dep.pointer("/operation/entry"))
                .or_else(|| dep.get("target"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            if from_fn.is_empty() || to_fn.is_empty() {
                continue;
            }
            // Map caller function to containing root task if caller isn't directly a root
            let from_task = fn_to_task_id.get(&from_fn).cloned().or_else(|| {
                tasks
                    .iter()
                    .find(|cand| reachable_fns(&cand.function_id).contains(&from_fn))
                    .map(|cand| cand.id.clone())
            });
            let to_task = fn_to_task_id.get(&to_fn).cloned();
            let api = dep
                .get("api")
                .or_else(|| dep.pointer("/operation/api"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let confidence = dep
                .get("confidence")
                .and_then(Value::as_str)
                .unwrap_or("medium")
                .to_string();
            dependencies.push(ElfDependencyCandidate {
                kind,
                from_function: from_fn,
                to_function: to_fn,
                from_task,
                to_task,
                api,
                confidence,
            });
        }
    }

    let mut caveats = Vec::new();
    if let Some(sys_caveats) = sys.and_then(|s| s.get("caveats")).and_then(Value::as_array) {
        for c in sys_caveats.iter().filter_map(Value::as_str) {
            caveats.push(c.to_string());
        }
    }
    let resolved_elf = elf_path
        .map(str::to_string)
        .or_else(|| {
            cfg.pointer("/image/path")
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .unwrap_or_default();

    ElfSystemCandidates {
        artifact_path: artifact_path.display().to_string(),
        elf_path: resolved_elf,
        profile_sha256,
        cores,
        core_id,
        frequency_hz,
        tasks,
        dependencies,
        caveats,
    }
}

/// Promote extracted ELF execution roots and concurrency dependencies into a
/// runnable `SystemModel` (with first-class ISR metadata for vector-table ISRs
/// and cycle-accurate BCET/WCET intervals) ready for `ptpn analyze`.
pub fn promote_candidates_to_model(
    candidates: &ElfSystemCandidates,
    default_period_cycles: f64,
) -> crate::system_model::SystemModel {
    use crate::system_model::*;
    let stem = Path::new(&candidates.elf_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("firmware")
        .to_string();

    let mut tasks = Vec::new();
    let mut fn_to_task: HashMap<String, String> = HashMap::new();
    let mut locks_seen: BTreeSet<String> = BTreeSet::new();
    let mut locks: Vec<LockSpec> = Vec::new();

    for (idx, cand) in candidates.tasks.iter().enumerate() {
        if !cand.included_by_default {
            continue;
        }
        fn_to_task.insert(cand.function_id.clone(), cand.id.clone());
        let is_isr = cand.root_kind == "isr";
        let lo = cand.bcet_cycles.unwrap_or(cand.wcet_cycles).floor().max(1.0);
        let hi = cand.wcet_cycles.ceil().max(lo);
        let period = (default_period_cycles.max(hi * 4.0)).round();

        let mut task_locks = Vec::new();
        for ev in &cand.lock_events {
            if !task_locks.contains(&ev.suggested_lock) {
                task_locks.push(ev.suggested_lock.clone());
                if locks_seen.insert(ev.suggested_lock.clone()) {
                    locks.push(LockSpec {
                        id: ev.suggested_lock.clone(),
                        kind: if ev.suggested_lock.starts_with("spin") {
                            "spin".to_string()
                        } else {
                            "mutex".to_string()
                        },
                        ..Default::default()
                    });
                }
            }
        }

        tasks.push(TaskSpec {
            id: cand.id.clone(),
            kind: if is_isr {
                "interrupt".to_string()
            } else {
                "periodic".to_string()
            },
            activation: TaskActivation {
                period: Some(period),
                start: !is_isr,
                end: true,
                ..Default::default()
            },
            deadline: Some(period),
            priority: Some(if is_isr { 200 } else { 100 + (idx as i64) * 5 }),
            placement: TaskPlacement {
                core: Some(cand.core_id.clamp(0, candidates.cores.saturating_sub(1) as i64)),
                allowed: None,
            },
            locks: task_locks,
            segments: vec![TimingSegment {
                min: Some(lo),
                max: Some(hi),
                label: "exec".to_string(),
                ..Default::default()
            }],
            timing: TimingSource::Elf2tdg {
                run_id: format!("elf-bridge-{idx}"),
                elf_path: Some(candidates.elf_path.clone()),
                root: cand.name.clone(),
                function_id: Some(cand.function_id.clone()),
                bcet_cycles: cand.bcet_cycles,
                wcet_cycles: cand.wcet_cycles,
                frequency_hz: candidates.frequency_hz,
                status: cand.status.clone(),
                split: "whole".to_string(),
                artifact_sha256: candidates.profile_sha256.clone(),
            },
            is_isr,
            irq_priority: is_isr.then_some(200),
            maskable: is_isr.then_some(true),
            irq: (cand.irq_number.is_some() || cand.vector_number.is_some()).then_some(
                TaskIrqMeta {
                    vector: cand.vector_number,
                    irq_number: cand.irq_number,
                },
            ),
            ..Default::default()
        });
    }

    let mut edges = Vec::new();
    let mut seq = 1usize;
    for dep in &candidates.dependencies {
        let Some(src) = fn_to_task
            .get(&dep.from_function)
            .cloned()
            .or_else(|| dep.from_task.clone())
        else {
            continue;
        };
        let Some(dst) = fn_to_task
            .get(&dep.to_function)
            .cloned()
            .or_else(|| dep.to_task.clone())
        else {
            continue;
        };
        if src == dst
            || !tasks.iter().any(|t| t.id == src)
            || !tasks.iter().any(|t| t.id == dst)
        {
            continue;
        }
        edges.push(DependencySpec {
            id: format!("dep_{seq}"),
            kind: "seq".to_string(),
            sources: vec![src],
            targets: vec![dst],
            ..Default::default()
        });
        seq += 1;
    }

    let mut model = SystemModel {
        name: format!("{stem}_system"),
        cores: candidates.cores.max(1),
        cores_per_cpu: 1,
        time_unit: "cycles".to_string(),
        policy: if locks.is_empty() {
            "fixed_prior_with_resume".to_string()
        } else {
            "pip".to_string()
        },
        task_place_capacity: 1,
        tasks,
        locks,
        edges,
        origin: ModelOrigin {
            kind: "elf".to_string(),
            path: candidates.elf_path.clone(),
            sha256: candidates.profile_sha256.clone(),
        },
        ..Default::default()
    };
    normalize_model(&mut model);
    model
}

// ---------------------------------------------------------------------------
// Managed Hardware Profile Configurator, Staging, A/B Profile Compare & Mapping
// ---------------------------------------------------------------------------

pub const CPU_MODELS: [&str; 13] = [
    "cortex-m0",
    "cortex-m0plus",
    "cortex-m3",
    "cortex-m4",
    "cortex-m7",
    "cortex-m33",
    "riscv32",
    "riscv32-bounded",
    "riscv64",
    "riscv64-bounded",
    "aarch64",
    "aarch64-bounded",
    "x86-64",
];

pub const INSTRUCTION_CLASSES: [&str; 13] = [
    "alu",
    "load",
    "store",
    "push-pop",
    "ldm-stm",
    "branch",
    "call",
    "return",
    "multiply",
    "divide",
    "barrier",
    "nop",
    "other",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoopBoundRow {
    pub header: String,
    pub bound: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryRegionRow {
    pub name: String,
    pub kind: String, // "flash" | "ram" | "peripheral"
    pub start: String,
    pub size: String,
    pub executable: bool,
    pub fetch_wait: u32,
    pub read_wait: u32,
    pub write_wait: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstructionCostOverride {
    pub kind: String, // "class" | "mnemonic"
    pub selector: String,
    pub min: u32,
    pub max: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HardwareConfigMode {
    Managed,
    External,
}

impl Default for HardwareConfigMode {
    fn default() -> Self {
        Self::Managed
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickPresetId {
    M4Quick,
    M7Cache,
    RiscvQuick,
    Aarch64Quick,
    X86Quick,
}

impl QuickPresetId {
    pub fn label(self) -> &'static str {
        match self {
            Self::M4Quick => "ARM Cortex-M4 Standard MCU (168 MHz)",
            Self::M7Cache => "ARM Cortex-M7 High-Performance MCU (216 MHz + I/D-Cache)",
            Self::RiscvQuick => "RISC-V 32 Embedded Core (100 MHz)",
            Self::Aarch64Quick => "ARM AArch64 64-bit Core (1.0 GHz)",
            Self::X86Quick => "x86-64 General-Purpose Core (3.0 GHz)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::M4Quick => "Cortex-M4 · 168 MHz",
            Self::M7Cache => "Cortex-M7 · 216 MHz + Cache",
            Self::RiscvQuick => "RISC-V 32 · 100 MHz",
            Self::Aarch64Quick => "AArch64 · 1.0 GHz",
            Self::X86Quick => "x86-64 · 3.0 GHz",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HardwareSetupState {
    pub mode: HardwareConfigMode,
    pub profile_name: String,
    pub cpu: String,
    pub core_mhz: f64,
    pub external_profile_path: String,
    pub path_analysis: String, // "" | "longest-path" | "ipet"
    pub require_safe: bool,
    pub flowfacts: Vec<String>,
    pub enable_wcet: bool,
    pub default_loop_bound: u32,
    pub bound_nonterminating: bool,
    pub loop_bounds: Vec<LoopBoundRow>,
    pub enable_pipeline: bool,
    pub enable_icache: bool,
    pub icache_size: u32,
    pub icache_penalty: u32,
    pub enable_dcache: bool,
    pub dcache_size: u32,
    pub dcache_penalty: u32,
    pub branch_model: String, // "none" | "btfn" | "bimodal" | "static-not-taken" | "static-taken"
    pub branch_penalty: u32,
    pub enable_multicore: bool,
    pub mc_cores: u32,
    pub mc_core_id: u32,
    pub mc_fetch_cycles: u32,
    pub mc_read_cycles: u32,
    pub mc_write_cycles: u32,
    pub regions: Vec<MemoryRegionRow>,
    pub instruction_overrides: Vec<InstructionCostOverride>,
}

pub fn default_cortex_m_regions() -> Vec<MemoryRegionRow> {
    vec![
        MemoryRegionRow {
            name: "flash".to_string(),
            kind: "flash".to_string(),
            start: "0x08000000".to_string(),
            size: "0x00200000".to_string(),
            executable: true,
            fetch_wait: 2,
            read_wait: 2,
            write_wait: 0,
        },
        MemoryRegionRow {
            name: "sram".to_string(),
            kind: "ram".to_string(),
            start: "0x20000000".to_string(),
            size: "0x00080000".to_string(),
            executable: false,
            fetch_wait: 0,
            read_wait: 0,
            write_wait: 0,
        },
    ]
}

pub fn default_generic_regions() -> Vec<MemoryRegionRow> {
    vec![MemoryRegionRow {
        name: "code_ram".to_string(),
        kind: "ram".to_string(),
        start: "0x00000000".to_string(),
        size: "0x80000000".to_string(),
        executable: true,
        fetch_wait: 0,
        read_wait: 0,
        write_wait: 0,
    }]
}

impl Default for HardwareSetupState {
    fn default() -> Self {
        Self {
            mode: HardwareConfigMode::Managed,
            profile_name: "target-board".to_string(),
            cpu: String::new(),
            core_mhz: 168.0,
            external_profile_path: String::new(),
            path_analysis: "longest-path".to_string(),
            require_safe: false,
            flowfacts: Vec::new(),
            enable_wcet: true,
            default_loop_bound: 8,
            bound_nonterminating: true,
            loop_bounds: Vec::new(),
            enable_pipeline: false,
            enable_icache: false,
            icache_size: 16384,
            icache_penalty: 20,
            enable_dcache: false,
            dcache_size: 16384,
            dcache_penalty: 20,
            branch_model: "none".to_string(),
            branch_penalty: 3,
            enable_multicore: false,
            mc_cores: 2,
            mc_core_id: 0,
            mc_fetch_cycles: 2,
            mc_read_cycles: 4,
            mc_write_cycles: 4,
            regions: default_cortex_m_regions(),
            instruction_overrides: Vec::new(),
        }
    }
}

pub fn recommended_presets_for_arch(arch_raw: &str) -> Vec<QuickPresetId> {
    let arch = arch_raw.to_ascii_lowercase();
    if arch.contains("thumb") || (arch.contains("arm") && !arch.contains("aarch64")) {
        vec![QuickPresetId::M4Quick, QuickPresetId::M7Cache]
    } else if arch.contains("riscv") {
        vec![QuickPresetId::RiscvQuick]
    } else if arch.contains("aarch64") {
        vec![QuickPresetId::Aarch64Quick]
    } else if arch.contains("x86") {
        vec![QuickPresetId::X86Quick]
    } else {
        vec![
            QuickPresetId::M4Quick,
            QuickPresetId::M7Cache,
            QuickPresetId::RiscvQuick,
            QuickPresetId::Aarch64Quick,
        ]
    }
}

pub fn apply_quick_preset(base: &HardwareSetupState, preset: QuickPresetId) -> HardwareSetupState {
    let mut next = base.clone();
    next.mode = HardwareConfigMode::Managed;
    next.enable_wcet = true;
    next.default_loop_bound = 8;
    next.bound_nonterminating = true;
    match preset {
        QuickPresetId::M4Quick => {
            next.profile_name = "cortex-m4-168mhz".to_string();
            next.cpu = "cortex-m4".to_string();
            next.core_mhz = 168.0;
            next.enable_pipeline = true;
            next.enable_icache = false;
            next.enable_dcache = false;
            next.branch_model = "btfn".to_string();
            next.branch_penalty = 3;
            next.regions = default_cortex_m_regions();
        }
        QuickPresetId::M7Cache => {
            next.profile_name = "cortex-m7-216mhz-cache".to_string();
            next.cpu = "cortex-m7".to_string();
            next.core_mhz = 216.0;
            next.enable_pipeline = false;
            next.enable_icache = true;
            next.icache_size = 16384;
            next.icache_penalty = 20;
            next.enable_dcache = true;
            next.dcache_size = 16384;
            next.dcache_penalty = 20;
            next.branch_model = "bimodal".to_string();
            next.branch_penalty = 4;
            next.regions = vec![
                MemoryRegionRow {
                    name: "flash".to_string(),
                    kind: "flash".to_string(),
                    start: "0x08000000".to_string(),
                    size: "0x00200000".to_string(),
                    executable: true,
                    fetch_wait: 0,
                    read_wait: 0,
                    write_wait: 0,
                },
                MemoryRegionRow {
                    name: "sram".to_string(),
                    kind: "ram".to_string(),
                    start: "0x20000000".to_string(),
                    size: "0x00080000".to_string(),
                    executable: false,
                    fetch_wait: 0,
                    read_wait: 0,
                    write_wait: 0,
                },
            ];
        }
        QuickPresetId::RiscvQuick => {
            next.profile_name = "riscv32-100mhz".to_string();
            next.cpu = "riscv32-bounded".to_string();
            next.core_mhz = 100.0;
            next.enable_pipeline = false;
            next.enable_icache = false;
            next.enable_dcache = false;
            next.branch_model = "btfn".to_string();
            next.branch_penalty = 2;
            next.regions = default_generic_regions();
        }
        QuickPresetId::Aarch64Quick => {
            next.profile_name = "aarch64-1ghz".to_string();
            next.cpu = "aarch64-bounded".to_string();
            next.core_mhz = 1000.0;
            next.enable_pipeline = false;
            next.enable_icache = true;
            next.icache_size = 32768;
            next.icache_penalty = 24;
            next.enable_dcache = true;
            next.dcache_size = 32768;
            next.dcache_penalty = 24;
            next.branch_model = "bimodal".to_string();
            next.branch_penalty = 6;
            next.regions = default_generic_regions();
        }
        QuickPresetId::X86Quick => {
            next.profile_name = "x86-64-3ghz".to_string();
            next.cpu = "x86-64".to_string();
            next.core_mhz = 3000.0;
            next.enable_pipeline = false;
            next.enable_icache = false;
            next.enable_dcache = false;
            next.branch_model = "none".to_string();
            next.regions = Vec::new();
        }
    }
    next
}

pub fn normalize_hex_address(addr: &str) -> String {
    let clean = addr.trim().replace('_', "");
    if clean.is_empty() {
        return "0x0".to_string();
    }
    if clean.starts_with("0x") || clean.starts_with("0X") {
        clean
    } else {
        format!("0x{clean}")
    }
}

pub fn parse_freq_to_mhz(freq: &str) -> Option<f64> {
    let clean = freq.trim().to_ascii_lowercase();
    if clean.is_empty() {
        return None;
    }
    if let Some(v) = clean.strip_suffix("ghz") {
        let n: f64 = v.trim().parse().ok()?;
        return (n.is_finite() && n > 0.0).then_some(n * 1000.0);
    }
    if let Some(v) = clean.strip_suffix("mhz") {
        let n: f64 = v.trim().parse().ok()?;
        return (n.is_finite() && n > 0.0).then_some(n);
    }
    if let Some(v) = clean.strip_suffix("khz") {
        let n: f64 = v.trim().parse().ok()?;
        return (n.is_finite() && n > 0.0).then_some(n / 1000.0);
    }
    let raw: f64 = clean.parse().ok()?;
    if raw.is_finite() && raw > 0.0 {
        Some(if raw >= 1_000_000.0 { raw / 1_000_000.0 } else { raw })
    } else {
        None
    }
}

pub fn build_hardware_profile_toml(setup: &HardwareSetupState) -> String {
    let cpu = setup.cpu.trim();
    if cpu.is_empty() {
        return String::new();
    }
    let raw_name = if setup.profile_name.trim().is_empty() {
        "target-board"
    } else {
        setup.profile_name.trim()
    };
    let safe_id: String = raw_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '-' })
        .collect();
    let hz = ((setup.core_mhz.max(0.001)) * 1_000_000.0).round().max(1_000.0) as u64;

    let mut lines: Vec<String> = vec![
        "schema_version = 2".to_string(),
        format!("id = \"board:{safe_id}\""),
        format!("name = \"{}\"", raw_name.replace('"', "'")),
        format!("cpu = \"{cpu}\""),
        String::new(),
        "[clocks.core]".to_string(),
        format!("hz = {hz}"),
        String::new(),
    ];

    for r in &setup.regions {
        let name = r.name.trim().replace('"', "");
        if name.is_empty() {
            continue;
        }
        lines.push("[[memory]]".to_string());
        lines.push(format!("name = \"{name}\""));
        lines.push(format!("kind = \"{}\"", r.kind));
        lines.push(format!("start = {}", normalize_hex_address(&r.start)));
        lines.push(format!("size = {}", normalize_hex_address(&r.size)));
        lines.push(format!("executable = {}", r.executable));
        lines.push(format!("fetch_wait_states = {}", r.fetch_wait));
        lines.push(format!("data_read_wait_states = {}", r.read_wait));
        lines.push(format!("data_write_wait_states = {}", r.write_wait));
        lines.push(String::new());
    }

    for ov in &setup.instruction_overrides {
        let sel = ov.selector.trim().to_ascii_lowercase();
        if sel.is_empty() {
            continue;
        }
        let lo = ov.min;
        let hi = ov.max.max(lo);
        lines.push("[[instruction_costs]]".to_string());
        if ov.kind == "mnemonic" {
            lines.push(format!("mnemonic = \"{sel}\""));
        } else {
            lines.push(format!("class = \"{sel}\""));
        }
        lines.push(format!("cycles = {{ min = {lo}, max = {hi} }}"));
        lines.push(String::new());
    }

    if setup.enable_pipeline && cpu == "cortex-m4" {
        lines.push("[pipeline]".to_string());
        lines.push("issue_width = 1".to_string());
        lines.push("branch_penalty = { min = 1, max = 3 }".to_string());
        lines.push(String::new());
    }

    if setup.enable_icache {
        lines.push("[instruction_cache]".to_string());
        lines.push(format!("size = {}", setup.icache_size.max(256)));
        lines.push("line_bytes = 32".to_string());
        lines.push("ways = 4".to_string());
        lines.push(format!("miss_penalty = {}", setup.icache_penalty.max(1)));
        lines.push(String::new());
    }

    if setup.enable_dcache {
        lines.push("[data_cache]".to_string());
        lines.push(format!("size = {}", setup.dcache_size.max(256)));
        lines.push("line_bytes = 32".to_string());
        lines.push("ways = 4".to_string());
        lines.push(format!("miss_penalty = {}", setup.dcache_penalty.max(1)));
        lines.push(String::new());
    }

    if setup.branch_model != "none" && !setup.branch_model.is_empty() {
        lines.push("[branch_prediction]".to_string());
        lines.push(format!("model = \"{}\"", setup.branch_model));
        lines.push(format!("mispredict_penalty = {}", setup.branch_penalty.max(1)));
        lines.push(String::new());
    }

    if setup.enable_multicore {
        let total = setup.mc_cores.max(2);
        let cid = setup.mc_core_id.min(total - 1);
        lines.push("[multicore]".to_string());
        lines.push("model = \"access-budget\"".to_string());
        lines.push(format!("cores = {total}"));
        lines.push(format!("core_id = {cid}"));
        lines.push(format!(
            "instruction_fetch_interference_cycles = {}",
            setup.mc_fetch_cycles
        ));
        lines.push(format!(
            "data_read_interference_cycles = {}",
            setup.mc_read_cycles
        ));
        lines.push(format!(
            "data_write_interference_cycles = {}",
            setup.mc_write_cycles
        ));
        lines.push(String::new());
    }

    if setup.enable_wcet || !setup.loop_bounds.is_empty() {
        lines.push("[wcet]".to_string());
        lines.push("auto_loop_bounds = true".to_string());
        lines.push(format!(
            "default_loop_bound = {}",
            setup.default_loop_bound.max(1)
        ));
        lines.push(format!(
            "bound_nonterminating_loops = {}",
            setup.bound_nonterminating
        ));
        lines.push("max_states = 20000".to_string());
        lines.push(String::new());
        for lb in &setup.loop_bounds {
            if lb.header.trim().is_empty() {
                continue;
            }
            lines.push("[[wcet.loop_bounds]]".to_string());
            lines.push(format!("header = {}", normalize_hex_address(&lb.header)));
            lines.push(format!("bound = {}", lb.bound.max(1)));
            lines.push(String::new());
        }
    }

    lines.join("\n")
}

pub fn stage_board_profile(name: &str, contents: &str) -> Result<String, String> {
    use std::hash::{Hash, Hasher};
    let base = crate::cli::artifact_directory()?;
    let dir = base.join("managed-profiles");
    fs::create_dir_all(&dir)
        .map_err(|e| format!("cannot create managed-profiles directory: {e}"))?;
    let safe_name: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '-' })
        .collect();
    let stem = safe_name.trim_matches('-');
    let stem = if stem.is_empty() { "managed-board" } else { stem };
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    contents.hash(&mut hasher);
    let digest = hasher.finish();
    let target = dir.join(format!("{stem}-{digest:016x}.toml"));
    fs::write(&target, contents)
        .map_err(|e| format!("cannot write managed board profile {}: {e}", target.display()))?;
    Ok(target.display().to_string())
}

pub fn hardware_setup_from_options(
    options: &BinaryOptions,
    profiles: &[crate::BinaryProfile],
) -> HardwareSetupState {
    let mut setup = HardwareSetupState::default();
    let freq_mhz = options
        .freq
        .as_deref()
        .and_then(parse_freq_to_mhz)
        .unwrap_or(setup.core_mhz);
    setup.core_mhz = freq_mhz;
    setup.path_analysis = match options.path_analysis.as_deref() {
        Some("ipet") => "ipet".to_string(),
        _ => "longest-path".to_string(),
    };
    setup.require_safe = options.require_safe;
    setup.flowfacts = options.flowfacts.clone();

    if let Some(bp) = options.board_profile.as_deref().filter(|s| !s.trim().is_empty()) {
        let matched = profiles.iter().find(|p| p.path == bp);
        setup.mode = HardwareConfigMode::External;
        setup.external_profile_path = bp.to_string();
        setup.cpu = options
            .cpu
            .clone()
            .or_else(|| matched.and_then(|p| p.cpu.clone()))
            .unwrap_or_default();
    } else {
        setup.mode = HardwareConfigMode::Managed;
        setup.cpu = options.cpu.clone().unwrap_or_default();
    }
    setup
}

/// Compile `HardwareSetupState` into concrete `BinaryOptions`, staging a managed
/// `.toml` profile (or merging inline loop bounds onto an external `.toml`) when needed.
pub fn resolve_binary_options_from_setup(
    setup: &HardwareSetupState,
    profiles: &[crate::BinaryProfile],
) -> Result<BinaryOptions, String> {
    let effective_solver = if setup.require_safe {
        Some("ipet".to_string())
    } else if !setup.path_analysis.trim().is_empty() {
        Some(setup.path_analysis.trim().to_string())
    } else {
        None
    };

    if setup.mode == HardwareConfigMode::External {
        let ext_path = setup.external_profile_path.trim();
        let matched = profiles.iter().find(|p| p.path == ext_path);
        let resolved_cpu = matched
            .and_then(|p| p.cpu.clone())
            .or_else(|| (!setup.cpu.trim().is_empty()).then(|| setup.cpu.trim().to_string()));

        if !ext_path.is_empty() && !setup.loop_bounds.is_empty() {
            if let Ok(raw) = fs::read_to_string(ext_path) {
                let has_wcet_header = raw.lines().any(|l| l.trim() == "[wcet]");
                let mut extra = vec![String::new()];
                if !has_wcet_header {
                    extra.push("[wcet]".to_string());
                    extra.push(format!(
                        "default_loop_bound = {}",
                        setup.default_loop_bound.max(1)
                    ));
                    extra.push(format!(
                        "bound_nonterminating_loops = {}",
                        setup.bound_nonterminating
                    ));
                    extra.push(String::new());
                }
                for lb in &setup.loop_bounds {
                    if lb.header.trim().is_empty() {
                        continue;
                    }
                    extra.push("[[wcet.loop_bounds]]".to_string());
                    extra.push(format!("header = {}", normalize_hex_address(&lb.header)));
                    extra.push(format!("bound = {}", lb.bound.max(1)));
                    extra.push(String::new());
                }
                let merged = format!("{raw}\n{}", extra.join("\n"));
                let staged = stage_board_profile("external-with-loops", &merged)?;
                return Ok(BinaryOptions {
                    cpu: resolved_cpu,
                    board_profile: Some(staged),
                    freq: (setup.core_mhz > 0.0).then(|| format!("{}MHz", setup.core_mhz)),
                    path_analysis: effective_solver,
                    flowfacts: setup.flowfacts.clone(),
                    require_safe: setup.require_safe,
                });
            }
        }

        return Ok(BinaryOptions {
            cpu: resolved_cpu,
            board_profile: (!ext_path.is_empty()).then(|| ext_path.to_string()),
            freq: (ext_path.is_empty() && setup.core_mhz > 0.0)
                .then(|| format!("{}MHz", setup.core_mhz)),
            path_analysis: effective_solver,
            flowfacts: setup.flowfacts.clone(),
            require_safe: setup.require_safe,
        });
    }

    let cpu = setup.cpu.trim();
    if cpu.is_empty() {
        return Ok(BinaryOptions {
            flowfacts: setup.flowfacts.clone(),
            ..Default::default()
        });
    }

    let toml = build_hardware_profile_toml(setup);
    let board_profile = if !toml.is_empty() {
        let name = if setup.profile_name.trim().is_empty() {
            cpu
        } else {
            setup.profile_name.trim()
        };
        Some(stage_board_profile(name, &toml)?)
    } else {
        None
    };

    Ok(BinaryOptions {
        cpu: Some(cpu.to_string()),
        board_profile,
        freq: (setup.core_mhz > 0.0).then(|| format!("{}MHz", setup.core_mhz)),
        path_analysis: effective_solver,
        flowfacts: setup.flowfacts.clone(),
        require_safe: setup.require_safe,
    })
}

/// Run two `BinaryOptions` configurations against the same ELF in parallel for A/B comparison.
pub fn compare_profiles(
    elf: &Path,
    opt_a: &BinaryOptions,
    opt_b: &BinaryOptions,
) -> Result<(ElfWorkflow, ElfWorkflow), String> {
    std::thread::scope(|scope| {
        let a = scope.spawn(|| analyze(elf, opt_a));
        let b = scope.spawn(|| analyze(elf, opt_b));
        let res_a = a
            .join()
            .map_err(|_| "profile A worker panicked".to_string())??;
        let res_b = b
            .join()
            .map_err(|_| "profile B worker panicked".to_string())??;
        Ok((res_a, res_b))
    })
}

/// Editable candidate row used in Step 4 Task Mapping Wizard before promotion.
#[derive(Clone, Debug)]
pub struct TaskMappingRootDraft {
    pub include: bool,
    pub task_id: String,
    pub entry_name: String,
    pub function_id: Option<String>,
    pub address: Option<String>,
    pub root_kind: String,
    pub irq_number: Option<i32>,
    pub vector: Option<u32>,
    pub bcet_cycles: Option<f64>,
    pub wcet_cycles: f64,
    pub status: String,
    pub activation_kind: String, // "periodic" | "aperiodic" | "normal" | "interrupt"
    pub core: i64,
    pub priority: i64,
    pub period_display: f64,
    pub deadline_display: f64,
    pub locks_csv: String,
}

#[derive(Clone, Debug)]
pub struct TaskMappingEdgeDraft {
    pub include: bool,
    pub kind: String,
    pub from_function: String,
    pub to_function: String,
    pub runtime_api: String,
    pub confidence: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MappingTimeUnit {
    Ms,
    Us,
    Cycles,
}

impl MappingTimeUnit {
    pub fn to_cycles(self, value: f64, freq_hz: Option<f64>) -> f64 {
        let hz = freq_hz.unwrap_or(0.0);
        match self {
            Self::Cycles => value.max(1.0).round(),
            Self::Us if hz > 0.0 => (value * (hz / 1_000_000.0)).max(1.0).round(),
            Self::Ms if hz > 0.0 => (value * (hz / 1_000.0)).max(1.0).round(),
            _ => value.max(1.0).round(),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Ms => "ms",
            Self::Us => "us",
            Self::Cycles => "cycles",
        }
    }
}

fn sanitize_task_id(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    while out.contains("__") {
        out = out.replace("__", "_");
    }
    let trimmed = out.trim_matches('_').to_string();
    if trimmed.is_empty() {
        "task".to_string()
    } else if trimmed.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        format!("t_{trimmed}")
    } else {
        trimmed
    }
}

pub fn build_mapping_drafts(
    candidates: &ElfSystemCandidates,
    unit: MappingTimeUnit,
) -> (Vec<TaskMappingRootDraft>, Vec<TaskMappingEdgeDraft>) {
    let default_pd = match unit {
        MappingTimeUnit::Ms => 10.0,
        MappingTimeUnit::Us => 10_000.0,
        MappingTimeUnit::Cycles => 100_000.0,
    };
    let cores = candidates.cores.max(1) as i64;
    let roots = candidates
        .tasks
        .iter()
        .enumerate()
        .map(|(idx, r)| {
            let is_isr = r.root_kind.eq_ignore_ascii_case("isr") || r.irq_number.is_some();
            let mut lock_names: Vec<String> = Vec::new();
            for ev in &r.lock_events {
                if !lock_names.contains(&ev.suggested_lock) {
                    lock_names.push(ev.suggested_lock.clone());
                }
            }
            TaskMappingRootDraft {
                include: r.included_by_default,
                task_id: sanitize_task_id(&r.id),
                entry_name: r.name.clone(),
                function_id: Some(r.function_id.clone()),
                address: (!r.address.is_empty()).then(|| r.address.clone()),
                root_kind: r.root_kind.clone(),
                irq_number: r.irq_number,
                vector: r.vector_number,
                bcet_cycles: r.bcet_cycles,
                wcet_cycles: r.wcet_cycles.max(1.0),
                status: r.status.clone(),
                activation_kind: if is_isr {
                    "interrupt".to_string()
                } else {
                    "periodic".to_string()
                },
                core: (r.core_id.max(0)) % cores,
                priority: if is_isr {
                    140 + (idx as i64) * 5
                } else {
                    100i64.saturating_sub((idx as i64) * 5).max(10)
                },
                period_display: default_pd,
                deadline_display: default_pd,
                locks_csv: lock_names.join(", "),
            }
        })
        .collect();

    let edges = candidates
        .dependencies
        .iter()
        .map(|d| TaskMappingEdgeDraft {
            include: true,
            kind: d.kind.clone(),
            from_function: d.from_function.clone(),
            to_function: d.to_function.clone(),
            runtime_api: d.api.clone(),
            confidence: d.confidence.clone(),
        })
        .collect();

    (roots, edges)
}

pub fn promote_mapping_drafts_to_model(
    candidates: &ElfSystemCandidates,
    roots: &[TaskMappingRootDraft],
    edge_drafts: &[TaskMappingEdgeDraft],
    unit: MappingTimeUnit,
    cores: u32,
) -> crate::system_model::SystemModel {
    use crate::system_model::*;

    let stem = Path::new(&candidates.elf_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .map(sanitize_task_id)
        .unwrap_or_else(|| "firmware_system".to_string());

    let mut tasks = Vec::new();
    let mut locks_seen: BTreeSet<String> = BTreeSet::new();
    let mut fn_to_task: HashMap<String, String> = HashMap::new();
    let mut used_ids: BTreeSet<String> = BTreeSet::new();

    for draft in roots.iter().filter(|r| r.include) {
        let base_id = sanitize_task_id(&draft.task_id);
        let mut id = base_id.clone();
        let mut suffix = 2usize;
        while used_ids.contains(&id) {
            id = format!("{base_id}_{suffix}");
            suffix += 1;
        }
        used_ids.insert(id.clone());
        fn_to_task.insert(draft.entry_name.clone(), id.clone());
        if let Some(fid) = &draft.function_id {
            fn_to_task.insert(fid.clone(), id.clone());
        }

        let parsed_locks: Vec<String> = draft
            .locks_csv
            .split(',')
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(|s| {
                let clean = sanitize_task_id(s);
                if clean.starts_with("mutex") || clean.starts_with("spin") || clean.starts_with("sem") {
                    clean
                } else {
                    format!("mutex_{clean}")
                }
            })
            .collect();
        for l in &parsed_locks {
            locks_seen.insert(l.clone());
        }

        let wcet = draft.wcet_cycles.max(1.0);
        let bcet = draft.bcet_cycles.unwrap_or(wcet).clamp(1.0, wcet);
        let is_isr = draft.activation_kind == "interrupt";
        let is_periodic = draft.activation_kind == "periodic" || is_isr;
        let period_cy = unit.to_cycles(draft.period_display, candidates.frequency_hz).max(wcet * 2.0);
        let deadline_cy = unit.to_cycles(draft.deadline_display, candidates.frequency_hz).max(wcet);

        let mut segments = Vec::with_capacity(2 * parsed_locks.len() + 1);
        if parsed_locks.is_empty() {
            segments.push(TimingSegment {
                min: Some(bcet),
                max: Some(wcet),
                label: "exec".to_string(),
                ..Default::default()
            });
        } else {
            let n_segs = 2 * parsed_locks.len() + 1;
            let lo_part = (bcet / n_segs as f64).max(1.0).round();
            let hi_part = (wcet / n_segs as f64).max(lo_part).round();
            for s_idx in 0..n_segs {
                let label = if s_idx == 0 {
                    format!("pre:{}", parsed_locks[0])
                } else if s_idx == n_segs - 1 {
                    "tail".to_string()
                } else if s_idx == parsed_locks.len() {
                    format!("cs:{}", parsed_locks[parsed_locks.len() - 1])
                } else {
                    format!("seg_{s_idx}")
                };
                segments.push(TimingSegment {
                    min: Some(lo_part),
                    max: Some(hi_part),
                    label,
                    ..Default::default()
                });
            }
        }

        tasks.push(TaskSpec {
            id: id.clone(),
            kind: draft.activation_kind.clone(),
            activation: TaskActivation {
                period: is_periodic.then_some(period_cy),
                start: is_periodic,
                ..Default::default()
            },
            deadline: Some(deadline_cy),
            placement: TaskPlacement {
                core: Some(draft.core.clamp(0, (cores.max(1) - 1) as i64)),
                allowed: None,
            },
            priority: Some(draft.priority),
            locks: parsed_locks.clone(),
            segments,
            timing: TimingSource::Elf2tdg {
                run_id: candidates.artifact_path.clone(),
                elf_path: Some(candidates.elf_path.clone()),
                root: draft.entry_name.clone(),
                function_id: draft.function_id.clone(),
                bcet_cycles: Some(bcet),
                wcet_cycles: wcet,
                frequency_hz: candidates.frequency_hz,
                status: draft.status.clone(),
                split: if parsed_locks.is_empty() {
                    "whole".to_string()
                } else {
                    "by-lock-events".to_string()
                },
                artifact_sha256: candidates.profile_sha256.clone(),
            },
            is_isr,
            irq_priority: is_isr.then_some(draft.priority),
            maskable: Some(true),
            nested: Some(true),
            irq: is_isr.then(|| TaskIrqMeta {
                vector: draft.vector,
                irq_number: draft.irq_number,
            }),
            ..Default::default()
        });
    }

    // Group included spawn/concurrency edges by source into seq or fork
    let mut grouped: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();
    for edge in edge_drafts.iter().filter(|e| e.include) {
        let Some(src) = fn_to_task.get(&edge.from_function) else {
            continue;
        };
        let Some(dst) = fn_to_task.get(&edge.to_function) else {
            continue;
        };
        if src == dst {
            continue;
        }
        let targets = grouped.entry(src.clone()).or_default();
        if !targets.contains(dst) {
            targets.push(dst.clone());
        }
    }
    let mut edges = Vec::new();
    for (idx, (src, targets)) in grouped.into_iter().enumerate() {
        let kind = if targets.len() > 1 { "fork" } else { "seq" };
        edges.push(DependencySpec {
            id: format!("dep_{}", idx + 1),
            kind: kind.to_string(),
            sources: vec![src],
            targets,
            ..Default::default()
        });
    }

    let locks: Vec<LockSpec> = locks_seen
        .into_iter()
        .map(|id| LockSpec {
            kind: if id.starts_with("spin") {
                "spin".to_string()
            } else if id.starts_with("sem") {
                "semaphore".to_string()
            } else {
                "mutex".to_string()
            },
            id,
            ..Default::default()
        })
        .collect();

    let mut model = SystemModel {
        name: format!("{stem}_system"),
        cores: cores.max(1),
        cores_per_cpu: 1,
        time_unit: "cycles".to_string(),
        policy: if locks.is_empty() {
            "fixed_prior_with_resume".to_string()
        } else {
            "pip".to_string()
        },
        task_place_capacity: 1,
        tasks,
        locks,
        edges,
        origin: ModelOrigin {
            kind: "elf".to_string(),
            path: candidates.elf_path.clone(),
            sha256: candidates.profile_sha256.clone(),
        },
        ..Default::default()
    };
    normalize_model(&mut model);
    model
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_temp_artifacts<T>(run: impl FnOnce() -> T) -> T {
        // Keep the scratch artifacts inside the workspace build directory: the
        // system temp directory and the pre-existing target tree are not
        // writable by every restricted agent/CI child process. Cargo runs these
        // tests in parallel, so serialize them: PTPN_ARTIFACT_DIR is process
        // global and one test's cleanup would otherwise delete another test's
        // artifact tree mid-run.
        static TEST_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        static NEXT_TEST_DIR: std::sync::atomic::AtomicUsize =
            std::sync::atomic::AtomicUsize::new(0);
        let _guard = TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let unique = NEXT_TEST_DIR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("build")
            .join(format!(
                "elf-workflow-test-{}-{unique}",
                std::process::id()
            ));
        let previous = std::env::var_os("PTPN_ARTIFACT_DIR");
        std::env::set_var("PTPN_ARTIFACT_DIR", &directory);
        let value = run();
        match previous {
            Some(value) => std::env::set_var("PTPN_ARTIFACT_DIR", value),
            None => std::env::remove_var("PTPN_ARTIFACT_DIR"),
        }
        let _ = std::fs::remove_dir_all(directory);
        value
    }

    #[test]
    fn commands_pass_the_elf_input() {
        let input = Path::new("fw.elf");
        let options = BinaryOptions::default();
        let cases = [
            elf_view_args(input, Path::new("art/fw.elf.mmd"), &options),
            cfg_json_args(input, Path::new("art/fw.cfg.json"), &options),
            cfg_dot_args(input, Path::new("art/fw.cfg.dot"), &options),
        ];
        for args in cases {
            assert_eq!(args.last().map(String::as_str), Some("fw.elf"));
            assert!(args.iter().any(|arg| arg == "--view"));
            assert!(args.iter().any(|arg| arg == "--output"));
        }
    }

    #[test]
    fn commands_forward_the_analysis_profile() {
        let input = Path::new("fw.elf");
        let options = BinaryOptions {
            cpu: Some("cortex-m4".to_string()),
            board_profile: Some("board.toml".to_string()),
            freq: Some("168MHz".to_string()),
            path_analysis: Some("ipet".to_string()),
            flowfacts: vec!["loops.ff".to_string()],
            require_safe: true,
        };
        let args = cfg_json_args(input, Path::new("art/fw.cfg.json"), &options);
        assert!(args
            .windows(2)
            .any(|pair| pair[0] == "--cpu" && pair[1] == "cortex-m4"));
        assert!(args.windows(2).any(|pair| pair[0] == "--board-profile"
            && pair[1] == "board.toml"));
        assert!(args
            .windows(2)
            .any(|pair| pair[0] == "--freq" && pair[1] == "168MHz"));
        assert!(args
            .windows(2)
            .any(|pair| pair[0] == "--path-analysis" && pair[1] == "ipet"));
        assert!(args
            .windows(2)
            .any(|pair| pair[0] == "--flowfacts" && pair[1] == "loops.ff"));
        assert!(args.iter().any(|arg| arg == "--require-safe"));
        // The ELF loader view must not receive timing/board flags.
        let loader = elf_view_args(input, Path::new("art/fw.elf.mmd"), &options);
        for flag in [
            "--cpu",
            "--board-profile",
            "--freq",
            "--path-analysis",
            "--flowfacts",
            "--require-safe",
        ] {
            assert!(!loader.iter().any(|arg| arg == flag), "loader got {flag}");
        }
    }

    #[test]
    fn analyzes_the_checked_in_example_elf() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("repository root");
        let program = root.join("build/cargo/release").join(bin("elf2tdg"));
        let fixture = root.join(
            "engines/elf2tdg/examples/rust-concurrency/artifacts/rust-concurrency-analysis.elf",
        );
        if !program.is_file() || !fixture.is_file() {
            eprintln!(
                "skipping ELF workflow test: run `just engine-elf2tdg` and check out the elf2tdg engine first"
            );
            return;
        }
        std::env::set_var("ELF2TDG_BIN", &program);
        let profile = root.join("examples/elf2tdg/profiles/cortex-m4-pipeline.toml");
        let workflow = with_temp_artifacts(|| {
            let options = BinaryOptions {
                board_profile: Some(profile.display().to_string()),
                ..Default::default()
            };
            let workflow = analyze(&fixture, &options).expect("ELF workflow with profile must succeed");
            // The scratch directory is removed after the closure returns, so
            // check the on-disk artifacts here.
            assert!(workflow.artifacts_dir.is_dir());
            for artifact in &workflow.artifacts {
                assert!(
                    Path::new(artifact).is_file(),
                    "missing artifact {artifact}"
                );
            }
            workflow
        });
        assert!(workflow.elf_view.contains("flowchart"));
        assert!(workflow.elf_mermaid.contains("flowchart"));
        assert!(!workflow.schema.is_empty(), "CFG schema must be reported");
        assert!(workflow.functions > 0, "CFG must contain functions");
        assert!(!workflow.function_rows.is_empty());
        assert!(!workflow.cfg_text.is_empty());
        assert!(
            workflow.coverage.total_instructions > 0,
            "saved CFGs must carry instruction details"
        );
        assert!(
            workflow
                .analysis
                .profile
                .get("board_profile_id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .contains("cortex-m4-pipeline"),
            "profile metadata must reach the analysis payload"
        );
    }

    #[test]
    fn opens_function_evidence_from_a_saved_run() {
        let artifact = Path::new(env!("CARGO_MANIFEST_DIR")).join(
            "../../examples/elf2tdg/cortex-m0-isr/artifacts/cfg-main.json",
        );
        let cfg = function_cfg_from_run(&artifact, "main").expect("saved entry point");
        assert_eq!(cfg.name, "main");
        assert!(cfg.blocks.iter().any(|block| {
            block
                .get("instructions")
                .and_then(Value::as_array)
                .is_some_and(|instructions| !instructions.is_empty())
        }));
        assert!(function_cfg_from_run(&artifact, "missing-function").is_err());
    }

    #[test]
    fn exports_a_single_function_with_instructions() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("repository root");
        let program = root.join("build/cargo/release").join(bin("elf2tdg"));
        let fixture = root.join(
            "engines/elf2tdg/examples/rust-concurrency/artifacts/rust-concurrency-analysis.elf",
        );
        if !program.is_file() || !fixture.is_file() {
            eprintln!(
                "skipping function CFG test: run `just engine-elf2tdg` and check out the elf2tdg engine first"
            );
            return;
        }
        std::env::set_var("ELF2TDG_BIN", &program);
        let options = BinaryOptions {
            cpu: Some("cortex-m4".to_string()),
            ..Default::default()
        };
        let cfg = with_temp_artifacts(|| {
            function_cfg(&fixture, "start_tasks", &options).expect("function slice must succeed")
        });
        assert!(!cfg.name.is_empty());
        assert!(!cfg.blocks.is_empty());
        assert!(
            cfg.blocks.iter().any(|block| block
                .get("instructions")
                .and_then(Value::as_array)
                .map(|items| !items.is_empty())
                .unwrap_or(false)),
            "function slice must carry instructions"
        );
        assert!(Path::new(&cfg.json_path).is_file() || !cfg.json_path.is_empty());
    }

    fn bin(name: &str) -> String {
        if cfg!(windows) {
            format!("{name}.exe")
        } else {
            name.to_string()
        }
    }
}
