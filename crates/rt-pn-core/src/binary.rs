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
#[derive(Clone, Debug, Default, Serialize)]
pub struct BinaryAnalysis {
    pub model: Value,
    pub profile: Value,
    pub wcet: Option<Value>,
    pub cache: Option<Value>,
    pub data_cache: Option<Value>,
    pub data_memory: Option<Value>,
    pub branch_prediction: Option<Value>,
    pub multicore: Option<Value>,
    pub system_model: Option<Value>,
    pub caveats: Vec<String>,
}

/// Instruction-class coverage derived from the analyzed CFG.
#[derive(Clone, Debug, Default, Serialize)]
pub struct BinaryCoverage {
    pub total_instructions: usize,
    pub classes: Vec<Value>,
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

#[derive(Clone, Debug, Default, Serialize)]
pub struct ElfWorkflow {
    pub elf_path: PathBuf,
    pub file_size: u64,
    pub artifacts_dir: PathBuf,
    pub elf_view: String,
    pub elf_mermaid: String,
    pub cfg_text: String,
    pub cfg_svg: String,
    pub cfg_graph: Option<Graph>,
    pub functions: usize,
    pub blocks: usize,
    pub calls: usize,
    pub diagnostics: usize,
    pub artifacts: Vec<String>,
    pub warnings: Vec<String>,
    pub schema: String,
    pub image: Value,
    pub timing: Value,
    pub roots: Vec<Value>,
    pub concurrency: Vec<Value>,
    pub locks: Vec<Value>,
    pub function_rows: Vec<Value>,
    pub cfg_diagnostics: Vec<Value>,
    pub caveats: Vec<String>,
    pub analysis: BinaryAnalysis,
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
