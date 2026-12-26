use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::cli;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelOrigin {
    pub kind: String,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LockSpec {
    pub id: String,
    pub kind: String, // "mutex" | "spin" | "semaphore"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capacity: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_tokens: Option<u32>,
    #[serde(default)]
    pub disable_irq: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreSpec {
    pub id: i64,
    #[serde(default)]
    pub core_type: String,
    #[serde(default = "default_speed")]
    pub speed: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capacity: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preemption_cost: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy: Option<String>,
}

fn default_speed() -> f64 {
    1.0
}

impl Default for CoreSpec {
    fn default() -> Self {
        Self {
            id: 0,
            core_type: String::new(),
            speed: 1.0,
            capacity: None,
            preemption_cost: None,
            policy: None,
        }
    }
}

/// Explicit ordered execution/suspension/lock step (`segments` in prioritized-tpn >= bfc3ba7).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExplicitSegment {
    pub kind: String, // "compute" | "suspend" | "acquire" | "release"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lock: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preemptible: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<i64>,
    #[serde(default)]
    pub disable_irq: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IrqSpec {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vector: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub irq_number: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskActivation {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub period: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mit: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jitter: Option<f64>,
    #[serde(default)]
    pub start: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_tokens: Option<u32>,
    #[serde(default)]
    pub end: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum AllowedCores {
    Any(String), // "any"
    Set(Vec<i64>),
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskPlacement {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub core: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed: Option<AllowedCores>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimingSegment {
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preemptible: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<i64>,
    #[serde(default)]
    pub disable_irq: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TimingSource {
    #[serde(rename_all = "camelCase")]
    Manual {
        provenance: String, // "model" | "estimated" | "certified" | "measured"
        #[serde(skip_serializing_if = "Option::is_none")]
        method: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        artifact: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    Pending {
        #[serde(skip_serializing_if = "Option::is_none")]
        runs: Option<u32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        timeout: Option<u32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        artifact: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    Elf2tdg {
        run_id: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        elf_path: Option<String>,
        root: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        function_id: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        bcet_cycles: Option<f64>,
        wcet_cycles: f64,
        #[serde(skip_serializing_if = "Option::is_none")]
        frequency_hz: Option<f64>,
        status: String, // "bounded" | "partial" | "unbounded" | "unknown"
        split: String,  // "whole" | "by-lock-events" | "manual"
        #[serde(skip_serializing_if = "Option::is_none")]
        artifact_sha256: Option<String>,
    },
}

impl Default for TimingSource {
    fn default() -> Self {
        Self::Manual {
            provenance: "estimated".to_string(),
            method: None,
            artifact: None,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskIrqMeta {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vector: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub irq_number: Option<i32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodePosition {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskSpec {
    pub id: String,
    pub kind: String, // "normal" | "periodic" | "aperiodic" | "sporadic" | "interrupt"
    #[serde(default)]
    pub activation: TaskActivation,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deadline: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<i64>,
    #[serde(default)]
    pub placement: TaskPlacement,
    #[serde(default)]
    pub locks: Vec<String>,
    #[serde(default)]
    pub segments: Vec<TimingSegment>,
    #[serde(default)]
    pub explicit_segments: Vec<ExplicitSegment>,
    #[serde(default)]
    pub timing: TimingSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preemptible: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub join_policy: Option<String>,
    #[serde(default)]
    pub is_isr: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub irq_priority: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maskable: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nested: Option<bool>,
    #[serde(default)]
    pub allowed_core_types: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preemption_cost: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_response_jitter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_suspension: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overrun_policy: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue_depth: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub irq: Option<TaskIrqMeta>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<NodePosition>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChainSpec {
    pub id: String,
    pub tasks: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadline: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub semantics: Option<String>, // "precedence" | "data_age" | "reaction_time"
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DependencySpec {
    pub id: String,
    pub kind: String, // "seq" | "fork" | "join" | "alt" | "dataflow" | "channel"
    pub sources: Vec<String>,
    pub targets: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sync_node_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sync_core: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sync_priority: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sync_time: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delay: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub buffer_size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_tokens: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overrun_policy: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload_bytes: Option<u32>,
}

fn default_one() -> u32 {
    1
}

fn default_time_unit() -> String {
    "ms".to_string()
}

fn default_policy() -> String {
    "fixed".to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemModel {
    pub name: String,
    #[serde(default = "default_one")]
    pub cores: u32,
    #[serde(default = "default_one")]
    pub cores_per_cpu: u32,
    #[serde(default)]
    pub core_specs: Vec<CoreSpec>,
    #[serde(default = "default_time_unit")]
    pub time_unit: String,
    #[serde(default = "default_policy")]
    pub policy: String,
    #[serde(default = "default_one")]
    pub task_place_capacity: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overrun_policy: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue_depth: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preemption_cost: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tie_mode: Option<String>,
    #[serde(default)]
    pub tasks: Vec<TaskSpec>,
    #[serde(default)]
    pub locks: Vec<LockSpec>,
    #[serde(default)]
    pub edges: Vec<DependencySpec>,
    #[serde(default)]
    pub interrupts: Vec<IrqSpec>,
    #[serde(default)]
    pub core_policies: BTreeMap<String, String>,
    #[serde(default)]
    pub chains: Vec<ChainSpec>,
    #[serde(default)]
    pub origin: ModelOrigin,
}

impl Default for SystemModel {
    fn default() -> Self {
        Self {
            name: "system_model".to_string(),
            cores: 2,
            cores_per_cpu: 1,
            core_specs: Vec::new(),
            time_unit: "ms".to_string(),
            policy: "fixed".to_string(),
            task_place_capacity: 1,
            overrun_policy: None,
            queue_depth: None,
            preemption_cost: None,
            tie_mode: None,
            tasks: Vec::new(),
            locks: Vec::new(),
            edges: Vec::new(),
            interrupts: Vec::new(),
            core_policies: BTreeMap::new(),
            chains: Vec::new(),
            origin: ModelOrigin {
                kind: "rtsl".to_string(),
                path: String::new(),
                sha256: None,
            },
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelDiagnostic {
    pub code: String,
    pub severity: String, // "error" | "warning" | "hint"
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fix: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelDescription {
    pub description: String,
    pub computed_priorities: HashMap<String, i64>,
}

pub fn segment_labels_for_locks(locks: &[String]) -> Vec<String> {
    if locks.is_empty() {
        return vec!["exec".to_string()];
    }
    let count = 2 * locks.len() + 1;
    let mut labels = Vec::with_capacity(count);
    let n = locks.len();
    for idx in 0..count {
        let label = if idx == 0 {
            format!("pre:{}", locks[0])
        } else if idx < n {
            format!("hold:{} -> pre:{}", locks[idx - 1], locks[idx])
        } else if idx == n {
            format!("cs:{}", locks[n - 1])
        } else if idx < 2 * n {
            let released = &locks[2 * n - idx];
            let held = &locks[2 * n - idx - 1];
            format!("post:{released} (hold:{held})")
        } else {
            "tail".to_string()
        };
        labels.push(label);
    }
    labels
}

pub fn normalize_task_segments(task: &mut TaskSpec) {
    // Explicit `segments` models (compute/suspend/acquire/release) bypass legacy 2L+1 lock expansion.
    if !task.explicit_segments.is_empty() {
        return;
    }
    let labels = segment_labels_for_locks(&task.locks);
    let is_pending = matches!(task.timing, TimingSource::Pending { .. })
        && task.segments.iter().all(|seg| seg.min.is_none() && seg.max.is_none());

    let mut next = Vec::with_capacity(labels.len());
    for (idx, label) in labels.into_iter().enumerate() {
        if let Some(existing) = task.segments.get(idx) {
            next.push(TimingSegment {
                min: existing.min,
                max: existing.max,
                label,
                preemptible: existing.preemptible,
                priority: existing.priority,
                disable_irq: existing.disable_irq,
            });
        } else if is_pending {
            next.push(TimingSegment {
                min: None,
                max: None,
                label,
                preemptible: None,
                priority: None,
                disable_irq: false,
            });
        } else if let TimingSource::Elf2tdg {
            bcet_cycles,
            wcet_cycles,
            ref split,
            ..
        } = task.timing
        {
            if split == "whole" {
                if idx == 0 {
                    next.push(TimingSegment {
                        min: Some(bcet_cycles.unwrap_or(wcet_cycles).floor().max(0.0)),
                        max: Some(wcet_cycles.ceil().max(0.0)),
                        label,
                        preemptible: None,
                        priority: None,
                        disable_irq: false,
                    });
                } else {
                    next.push(TimingSegment {
                        min: Some(0.0),
                        max: Some(0.0),
                        label,
                        preemptible: None,
                        priority: None,
                        disable_irq: false,
                    });
                }
            } else {
                next.push(TimingSegment {
                    min: Some(0.0),
                    max: Some(0.0),
                    label,
                    preemptible: None,
                    priority: None,
                    disable_irq: false,
                });
            }
        } else {
            next.push(TimingSegment {
                min: Some(1.0),
                max: Some(1.0),
                label,
                preemptible: None,
                priority: None,
                disable_irq: false,
            });
        }
    }
    task.segments = next;
}

pub fn normalize_model(model: &mut SystemModel) {
    model.cores = model.cores.max(1);
    model.cores_per_cpu = model.cores_per_cpu.max(1);
    model.task_place_capacity = model.task_place_capacity.max(1);
    if model.name.trim().is_empty() {
        model.name = "system_model".to_string();
    }
    if model.policy.trim().is_empty() {
        model.policy = "fixed".to_string();
    }
    if model.time_unit.trim().is_empty() {
        model.time_unit = "ms".to_string();
    }

    let mut seen_locks: BTreeSet<String> =
        model.locks.iter().map(|lock| lock.id.clone()).collect();
    for task in &mut model.tasks {
        // Deduplicate locks per task preserving order (matches RTSL lowering)
        let mut dedup = Vec::new();
        for lock in &task.locks {
            let trimmed = lock.trim();
            if !trimmed.is_empty() && !dedup.iter().any(|item: &String| item == trimmed) {
                dedup.push(trimmed.to_string());
                if seen_locks.insert(trimmed.to_string()) {
                    let kind = if trimmed.starts_with("spin") {
                        "spin"
                    } else {
                        "mutex"
                    };
                    model.locks.push(LockSpec {
                        id: trimmed.to_string(),
                        kind: kind.to_string(),
                        note: None,
                        ..Default::default()
                    });
                }
            }
        }
        for seg in &task.explicit_segments {
            if let Some(lock_id) = seg.lock.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                if seen_locks.insert(lock_id.to_string()) {
                    let kind = if lock_id.starts_with("spin") {
                        "spin"
                    } else if lock_id.starts_with("sem") {
                        "semaphore"
                    } else {
                        "mutex"
                    };
                    model.locks.push(LockSpec {
                        id: lock_id.to_string(),
                        kind: kind.to_string(),
                        ..Default::default()
                    });
                }
            }
        }
        task.locks = dedup;
        normalize_task_segments(task);
    }
}

// ---------------------------------------------------------------------------
// Import: TDG JSON / .rtpn / RTSL / DOT
// ---------------------------------------------------------------------------

pub fn import_file(path: &Path) -> Result<SystemModel, String> {
    let source = std::fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let ext = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("system_model");
    import_text(&source, &ext, Some(&path.display().to_string()), stem)
}

pub fn import_text(
    source: &str,
    format_hint: &str,
    origin_path: Option<&str>,
    fallback_name: &str,
) -> Result<SystemModel, String> {
    let hint = format_hint.trim().to_ascii_lowercase();
    let trimmed = source.trim_start();
    let mut model = if hint == "rtpn" {
        let parsed: Value = serde_json::from_str(source)
            .map_err(|error| format!("invalid .rtpn project JSON: {error}"))?;
        if let Some(embedded) = parsed.get("model") {
            serde_json::from_value::<SystemModel>(embedded.clone())
                .map_err(|error| format!("invalid SystemModel in .rtpn: {error}"))?
        } else if let Some(model_path) = parsed.get("modelPath").and_then(Value::as_str) {
            import_file(Path::new(model_path))?
        } else {
            return Err("project file contains neither `model` nor `modelPath`".to_string());
        }
    } else if hint == "json" || hint == "tdg" || (hint.is_empty() && trimmed.starts_with('{')) {
        let value: Value =
            serde_json::from_str(source).map_err(|error| format!("invalid TDG JSON: {error}"))?;
        if let Some(embedded) = value.get("model") {
            serde_json::from_value::<SystemModel>(embedded.clone())
                .map_err(|error| format!("invalid SystemModel JSON: {error}"))?
        } else {
            from_tdg_json(&value, fallback_name)?
        }
    } else if hint == "dot"
        || hint == "gv"
        || trimmed.starts_with("digraph")
        || trimmed.starts_with("strict digraph")
        || trimmed.starts_with("graph")
    {
        from_dot(source, fallback_name)?
    } else {
        from_rtsl(source, fallback_name)?
    };

    if let Some(path) = origin_path {
        if model.origin.path.is_empty() {
            model.origin.path = path.to_string();
        }
    }
    normalize_model(&mut model);
    Ok(model)
}

pub fn from_tdg_json(root: &Value, fallback_name: &str) -> Result<SystemModel, String> {
    let config = root
        .get("configuration")
        .ok_or_else(|| "TDG JSON is missing `configuration`".to_string())?;
    let name = root
        .get("graph")
        .and_then(|g| g.get("name"))
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(fallback_name)
        .to_string();

    let cores = config
        .get("num_cpus")
        .and_then(Value::as_u64)
        .unwrap_or(1)
        .max(1) as u32;
    let cores_per_cpu = config
        .get("cores_per_cpu")
        .and_then(Value::as_u64)
        .unwrap_or(1)
        .max(1) as u32;
    let policy = config
        .get("policy")
        .and_then(Value::as_str)
        .unwrap_or("fixed")
        .to_string();
    let task_place_capacity = config
        .get("task_place_capacity")
        .and_then(Value::as_u64)
        .unwrap_or(1)
        .max(1) as u32;

    let mut core_specs = Vec::new();
    if let Some(arr) = config.get("cores").and_then(Value::as_array) {
        for (idx, item) in arr.iter().enumerate() {
            let id = item.get("id").and_then(Value::as_i64).unwrap_or(idx as i64);
            let core_type = item
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let speed = item
                .get("speed")
                .or_else(|| item.get("speed_factor"))
                .and_then(Value::as_f64)
                .unwrap_or(1.0);
            let capacity = item
                .get("capacity")
                .or_else(|| item.get("cores_per_cpu"))
                .and_then(Value::as_u64)
                .map(|v| v as u32);
            let preemption_cost = item
                .get("preemption_cost")
                .or_else(|| item.get("recovery_cost"))
                .and_then(Value::as_i64);
            let pol = item.get("policy").and_then(Value::as_str).map(str::to_string);
            core_specs.push(CoreSpec {
                id,
                core_type,
                speed,
                capacity,
                preemption_cost,
                policy: pol,
            });
        }
    }
    let time_unit = config
        .get("time_unit")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("ms")
        .to_string();
    let overrun_policy = config
        .get("overrun_policy")
        .and_then(Value::as_str)
        .map(str::to_string);
    let queue_depth = config
        .get("queue_depth")
        .and_then(Value::as_u64)
        .map(|v| v as u32);
    let preemption_cost = config
        .get("preemption_cost")
        .or_else(|| config.get("recovery_cost"))
        .and_then(Value::as_i64);
    let tie_mode = config
        .get("tie_mode")
        .and_then(Value::as_str)
        .map(str::to_string);

    let mut locks = Vec::new();
    let mut seen_locks = BTreeSet::new();
    let mut push_lock = |id: &str,
                         explicit_kind: Option<&str>,
                         capacity: Option<u32>,
                         initial_tokens: Option<u32>,
                         disable_irq: bool| {
        let trimmed = id.trim();
        if trimmed.is_empty() {
            return;
        }
        let kind = match explicit_kind {
            Some("spin") | Some("spinlock") => "spin",
            Some("semaphore") | Some("counting_semaphore") | Some("sem") => "semaphore",
            Some("mutex") => "mutex",
            _ => {
                if trimmed.starts_with("spin") {
                    "spin"
                } else if trimmed.starts_with("sem") || capacity.is_some_and(|c| c > 1) {
                    "semaphore"
                } else {
                    "mutex"
                }
            }
        };
        if seen_locks.insert(trimmed.to_string()) {
            locks.push(LockSpec {
                id: trimmed.to_string(),
                kind: kind.to_string(),
                note: None,
                capacity,
                initial_tokens,
                disable_irq,
            });
        } else {
            if let Some(existing) = locks.iter_mut().find(|l| l.id == trimmed) {
                if explicit_kind.is_some() {
                    existing.kind = kind.to_string();
                }
                if capacity.is_some() {
                    existing.capacity = capacity;
                }
                if initial_tokens.is_some() {
                    existing.initial_tokens = initial_tokens;
                }
                if disable_irq {
                    existing.disable_irq = true;
                }
            }
        }
    };
    if let Some(shared) = config.get("shared_locks").and_then(Value::as_array) {
        for item in shared {
            if let Some(id) = item.as_str() {
                push_lock(id, None, None, None, false);
            } else if let Some(id) = item.get("id").and_then(Value::as_str) {
                push_lock(
                    id,
                    item.get("kind").and_then(Value::as_str),
                    item.get("capacity").and_then(Value::as_u64).map(|v| v as u32),
                    item.get("initial_tokens").and_then(Value::as_u64).map(|v| v as u32),
                    item.get("disable_irq").and_then(Value::as_bool).unwrap_or(false),
                );
            }
        }
    }
    if let Some(resources) = config.get("resources").and_then(Value::as_array) {
        for item in resources {
            if let Some(id) = item.get("id").and_then(Value::as_str) {
                push_lock(
                    id,
                    item.get("kind").and_then(Value::as_str),
                    item.get("capacity").and_then(Value::as_u64).map(|v| v as u32),
                    item.get("initial_tokens").and_then(Value::as_u64).map(|v| v as u32),
                    item.get("disable_irq").and_then(Value::as_bool).unwrap_or(false),
                );
            }
        }
    }

    let mut core_policies: BTreeMap<String, String> = BTreeMap::new();
    if let Some(cp_obj) = config.get("core_policies").and_then(Value::as_object) {
        for (core_key, pol_val) in cp_obj {
            if let Some(pol) = pol_val.as_str() {
                core_policies.insert(core_key.clone(), pol.to_string());
            }
        }
    } else if let Some(cp_arr) = config.get("core_policies").and_then(Value::as_array) {
        for item in cp_arr {
            if let (Some(core_id), Some(pol)) = (
                item.get("core").and_then(Value::as_i64),
                item.get("policy").and_then(Value::as_str),
            ) {
                core_policies.insert(core_id.to_string(), pol.to_string());
            }
        }
    }

    let mut starts: HashMap<String, u32> = HashMap::new();
    if let Some(start_arr) = config.get("start").and_then(Value::as_array) {
        for item in start_arr {
            if let Some(task_name) = item.as_str() {
                starts.insert(task_name.to_string(), 1);
            } else if let Some(task_name) = item.get("task").and_then(Value::as_str) {
                let tokens = item.get("tokens").and_then(Value::as_u64).unwrap_or(1) as u32;
                starts.insert(task_name.to_string(), tokens);
            }
        }
    }

    let mut ends: BTreeSet<String> = BTreeSet::new();
    if let Some(end_arr) = config.get("end").and_then(Value::as_array) {
        for item in end_arr.iter().filter_map(Value::as_str) {
            ends.insert(item.to_string());
        }
    }

    #[derive(Clone, Copy)]
    struct ReleaseEntry {
        period: f64,
        offset: Option<f64>,
        jitter: Option<f64>,
        sporadic: bool,
    }
    let mut release_map: HashMap<String, ReleaseEntry> = HashMap::new();
    if let Some(per_arr) = config.get("periodic").and_then(Value::as_array) {
        for item in per_arr {
            if let (Some(task_name), Some(period)) = (
                item.get("task").and_then(Value::as_str),
                item.get("period").and_then(Value::as_f64),
            ) {
                release_map.insert(
                    task_name.to_string(),
                    ReleaseEntry {
                        period,
                        offset: item.get("offset").and_then(Value::as_f64).filter(|&v| v > 0.0),
                        jitter: item.get("jitter").and_then(Value::as_f64).filter(|&v| v > 0.0),
                        sporadic: item.get("sporadic").and_then(Value::as_bool).unwrap_or(false),
                    },
                );
            }
        }
    }
    if let Some(sp_arr) = config.get("sporadic").and_then(Value::as_array) {
        for item in sp_arr {
            if let Some(task_name) = item.get("task").and_then(Value::as_str) {
                if let Some(mit) = item
                    .get("min_inter_arrival")
                    .or_else(|| item.get("period"))
                    .and_then(Value::as_f64)
                {
                    release_map.insert(
                        task_name.to_string(),
                        ReleaseEntry {
                            period: mit,
                            offset: item.get("offset").and_then(Value::as_f64).filter(|&v| v > 0.0),
                            jitter: item.get("jitter").and_then(Value::as_f64).filter(|&v| v > 0.0),
                            sporadic: true,
                        },
                    );
                }
            }
        }
    }

    let nodes = root
        .get("nodes")
        .and_then(Value::as_array)
        .ok_or_else(|| "TDG JSON is missing `nodes` array".to_string())?;
    let raw_edges = root
        .get("edges")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    // Also inspect dashed edges for periodic bindings
    for edge in &raw_edges {
        if edge.get("style").and_then(Value::as_str) == Some("dashed") {
            if let (Some(src), Some(dst)) = (
                edge.get("source").and_then(Value::as_str),
                edge.get("target").and_then(Value::as_str),
            ) {
                if src == dst {
                    if let Some(lbl) = edge.get("label").and_then(Value::as_str) {
                        if let Ok(period) = lbl.trim().parse::<f64>() {
                            release_map.entry(src.to_string()).or_insert(ReleaseEntry {
                                period,
                                offset: None,
                                jitter: None,
                                sporadic: false,
                            });
                        }
                    }
                }
            }
        }
    }

    let mut sync_nodes: HashMap<String, &Value> = HashMap::new();
    let mut tasks = Vec::new();

    for node in nodes {
        let id = node
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        if id.is_empty() {
            continue;
        }
        let node_type = node
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("task")
            .to_ascii_lowercase();
        if node_type == "fork" || node_type == "join" {
            sync_nodes.insert(id, node);
            continue;
        }
        if node_type == "empty" {
            continue;
        }

        let release = release_map.get(&id).copied();
        let kind = match release {
            Some(r) if r.sporadic => "sporadic".to_string(),
            Some(_) => "periodic".to_string(),
            None => "normal".to_string(),
        };
        let start_tokens = starts.get(&id).copied();
        let activation = TaskActivation {
            period: release.filter(|r| !r.sporadic).map(|r| r.period),
            mit: release.filter(|r| r.sporadic).map(|r| r.period),
            offset: release.and_then(|r| r.offset),
            jitter: release.and_then(|r| r.jitter),
            start: start_tokens.is_some(),
            start_tokens: start_tokens.filter(|&t| t != 1),
            end: ends.contains(&id),
        };
        let deadline = node
            .get("deadline")
            .and_then(Value::as_f64)
            .filter(|&d| d > 0.0);
        let priority = node.get("priority").and_then(Value::as_i64);
        let core = node.get("core").and_then(Value::as_i64);
        let allowed = node
            .get("allowed_cores")
            .and_then(Value::as_array)
            .map(|arr| {
                let set: Vec<i64> = arr.iter().filter_map(Value::as_i64).collect();
                if set.len() == cores as usize
                    && (0..cores as i64).all(|candidate| set.contains(&candidate))
                {
                    AllowedCores::Any("any".to_string())
                } else {
                    AllowedCores::Set(set)
                }
            });

        let task_locks: Vec<String> = node
            .get("locks")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();

        let labels = segment_labels_for_locks(&task_locks);
        let mut segments = Vec::new();
        if let Some(times) = node.get("time").and_then(Value::as_array) {
            for (idx, item) in times.iter().enumerate() {
                let label = labels
                    .get(idx)
                    .cloned()
                    .unwrap_or_else(|| format!("seg_{}", idx + 1));
                if let Some(pair) = item.as_array() {
                    if pair.len() >= 2 {
                        segments.push(TimingSegment {
                            min: pair[0].as_f64(),
                            max: pair[1].as_f64(),
                            label,
                            preemptible: pair.get(2).and_then(Value::as_bool),
                            priority: None,
                            disable_irq: false,
                        });
                    }
                } else if let Some(obj) = item.as_object() {
                    segments.push(TimingSegment {
                        min: obj.get("min").and_then(Value::as_f64),
                        max: obj.get("max").and_then(Value::as_f64),
                        label,
                        preemptible: obj.get("preemptible").and_then(Value::as_bool),
                        priority: obj.get("priority").and_then(Value::as_i64),
                        disable_irq: obj
                            .get("disable_irq")
                            .and_then(Value::as_bool)
                            .unwrap_or(false),
                    });
                }
            }
        }

        let mut explicit_segments = Vec::new();
        if let Some(raw_segs) = node.get("segments").and_then(Value::as_array) {
            for item in raw_segs {
                let Some(obj) = item.as_object() else {
                    continue;
                };
                let kind = obj
                    .get("kind")
                    .or_else(|| obj.get("type"))
                    .and_then(Value::as_str)
                    .unwrap_or("compute")
                    .to_string();
                let (min, max) = if let Some(tarr) = obj.get("time").and_then(Value::as_array) {
                    (
                        tarr.first().and_then(Value::as_f64),
                        tarr.get(1).and_then(Value::as_f64),
                    )
                } else {
                    (
                        obj.get("min").and_then(Value::as_f64),
                        obj.get("max").and_then(Value::as_f64),
                    )
                };
                explicit_segments.push(ExplicitSegment {
                    kind,
                    min,
                    max,
                    lock: obj
                        .get("lock")
                        .or_else(|| obj.get("resource"))
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    preemptible: obj.get("preemptible").and_then(Value::as_bool),
                    priority: obj.get("priority").and_then(Value::as_i64),
                    disable_irq: obj
                        .get("disable_irq")
                        .and_then(Value::as_bool)
                        .unwrap_or(false),
                });
            }
        }

        let is_isr = node_type == "isr" || node_type == "interrupt";
        let kind = if is_isr { "interrupt".to_string() } else { kind };
        let irq_priority = node
            .get("irq_priority")
            .or_else(|| node.get("irq_level"))
            .and_then(Value::as_i64);
        let maskable = node.get("maskable").and_then(Value::as_bool);
        let nested = node.get("nested").and_then(Value::as_bool);
        let allowed_core_types: Vec<String> = node
            .get("allowed_core_types")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let task_preemption_cost = node
            .get("preemption_cost")
            .or_else(|| node.get("recovery_cost"))
            .and_then(Value::as_i64);
        let max_response_jitter = node
            .get("max_response_jitter")
            .or_else(|| node.get("max_jitter"))
            .and_then(Value::as_i64);
        let max_suspension = node
            .get("max_suspension")
            .or_else(|| node.get("max_suspension_threshold"))
            .and_then(Value::as_f64);
        let task_overrun_policy = node
            .get("overrun_policy")
            .and_then(Value::as_str)
            .map(str::to_string);
        let task_queue_depth = node
            .get("queue_depth")
            .and_then(Value::as_u64)
            .map(|v| v as u32);

        let wcet_kind = node
            .get("wcet_kind")
            .and_then(Value::as_str)
            .unwrap_or("model")
            .to_string();
        let wcet_method = node
            .get("wcet_method")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let wcet_artifact = node
            .get("wcet_artifact")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let preemptible = node.get("preemptible").and_then(Value::as_bool);
        let join_policy = node
            .get("join_policy")
            .or_else(|| node.get("join"))
            .and_then(Value::as_str)
            .map(|s| match s.to_ascii_lowercase().as_str() {
                "and" | "all" => "and".to_string(),
                _ => "or".to_string(),
            });

        let timing = if wcet_kind == "pending" && segments.is_empty() {
            TimingSource::Pending {
                runs: None,
                timeout: None,
                artifact: wcet_artifact,
            }
        } else {
            TimingSource::Manual {
                provenance: wcet_kind,
                method: wcet_method,
                artifact: wcet_artifact,
            }
        };

        let mut task = TaskSpec {
            id,
            kind,
            activation,
            deadline,
            priority,
            placement: TaskPlacement { core, allowed },
            locks: task_locks,
            segments,
            explicit_segments,
            timing,
            preemptible,
            join_policy,
            is_isr,
            irq_priority,
            maskable,
            nested,
            allowed_core_types,
            preemption_cost: task_preemption_cost,
            max_response_jitter,
            max_suspension,
            overrun_policy: task_overrun_policy,
            queue_depth: task_queue_depth,
            irq: None,
            position: None,
        };
        normalize_task_segments(&mut task);
        tasks.push(task);
    }

    // Reconstruct high-level DependencySpecs from edges + sync_nodes
    let mut incoming_to_sync: HashMap<String, Vec<String>> = HashMap::new();
    let mut outgoing_from_sync: HashMap<String, Vec<String>> = HashMap::new();
    let mut direct_edges: Vec<&Value> = Vec::new();

    for edge in &raw_edges {
        if edge.get("style").and_then(Value::as_str) == Some("dashed") {
            continue;
        }
        let Some(src) = edge.get("source").and_then(Value::as_str) else {
            continue;
        };
        let Some(dst) = edge.get("target").and_then(Value::as_str) else {
            continue;
        };
        if src == dst {
            continue;
        }
        if sync_nodes.contains_key(dst) {
            incoming_to_sync
                .entry(dst.to_string())
                .or_default()
                .push(src.to_string());
        } else if sync_nodes.contains_key(src) {
            outgoing_from_sync
                .entry(src.to_string())
                .or_default()
                .push(dst.to_string());
        } else {
            direct_edges.push(edge);
        }
    }

    let mut edges = Vec::new();
    let mut edge_counter = 1usize;

    let mut sorted_sync_ids: Vec<String> = sync_nodes.keys().cloned().collect();
    sorted_sync_ids.sort();
    for sync_id in sorted_sync_ids {
        let node = sync_nodes[&sync_id];
        let node_type = node
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("fork")
            .to_ascii_lowercase();
        let sources = incoming_to_sync.remove(&sync_id).unwrap_or_default();
        let targets = outgoing_from_sync.remove(&sync_id).unwrap_or_default();
        if sources.is_empty() || targets.is_empty() {
            continue;
        }
        let sync_core = node.get("core").and_then(Value::as_i64);
        let sync_priority = node.get("priority").and_then(Value::as_i64);
        let sync_time = node
            .get("time")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(Value::as_array)
            .and_then(|pair| {
                if pair.len() >= 2 {
                    Some([pair[0].as_f64()?, pair[1].as_f64()?])
                } else {
                    None
                }
            });
        edges.push(DependencySpec {
            id: format!("dep_{edge_counter}"),
            kind: if node_type == "join" {
                "join".to_string()
            } else {
                "fork".to_string()
            },
            sources,
            targets,
            label: None,
            sync_node_id: Some(sync_id),
            sync_core,
            sync_priority,
            sync_time,
            ..Default::default()
        });
        edge_counter += 1;
    }

    for edge in direct_edges {
        let src = edge.get("source").and_then(Value::as_str).unwrap_or_default().to_string();
        let dst = edge.get("target").and_then(Value::as_str).unwrap_or_default().to_string();
        let label = edge
            .get("label")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string);
        let raw_kind = edge
            .get("kind")
            .and_then(Value::as_str)
            .map(str::to_ascii_lowercase);
        let dep_kind = match raw_kind.as_deref() {
            Some("branch") | Some("xor") | Some("choice") => "alt",
            Some("dataflow") | Some("register") => "dataflow",
            Some("channel") | Some("fifo") => "channel",
            _ => "seq",
        };
        let delay = edge.get("delay").and_then(|dj| {
            if let Some(arr) = dj.as_array() {
                if arr.len() == 2 {
                    Some([arr[0].as_f64()?, arr[1].as_f64()?])
                } else {
                    None
                }
            } else {
                dj.as_f64().map(|v| [v, v])
            }
        });
        let buffer_size = edge
            .get("buffer_size")
            .or_else(|| edge.get("capacity"))
            .and_then(Value::as_u64)
            .map(|v| v as u32);
        let initial_tokens = edge
            .get("initial_tokens")
            .and_then(Value::as_u64)
            .map(|v| v as u32);
        let edge_overrun = edge
            .get("overrun_policy")
            .and_then(Value::as_str)
            .map(str::to_string);
        let payload_bytes = edge
            .get("payload_bytes")
            .and_then(Value::as_u64)
            .map(|v| v as u32);

        edges.push(DependencySpec {
            id: format!("dep_{edge_counter}"),
            kind: dep_kind.to_string(),
            sources: vec![src],
            targets: vec![dst],
            label,
            sync_node_id: None,
            sync_core: None,
            sync_priority: None,
            sync_time: None,
            delay,
            buffer_size,
            initial_tokens,
            overrun_policy: edge_overrun,
            payload_bytes,
        });
        edge_counter += 1;
    }

    let mut chains = Vec::new();
    for container in [root.get("chains"), config.get("chains")] {
        if let Some(arr) = container.and_then(Value::as_array) {
            for item in arr {
                if let Some(id) = item.get("id").and_then(Value::as_str) {
                    let chain_tasks = item
                        .get("tasks")
                        .and_then(Value::as_array)
                        .map(|t_arr| {
                            t_arr
                                .iter()
                                .filter_map(Value::as_str)
                                .map(str::to_string)
                                .collect()
                        })
                        .unwrap_or_default();
                    let deadline = item.get("deadline").and_then(Value::as_f64);
                    let semantics = item
                        .get("semantics")
                        .or_else(|| item.get("metric"))
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    chains.push(ChainSpec {
                        id: id.to_string(),
                        tasks: chain_tasks,
                        deadline,
                        semantics,
                    });
                }
            }
        }
    }

    Ok(SystemModel {
        name,
        cores,
        cores_per_cpu,
        core_specs,
        time_unit,
        policy,
        task_place_capacity,
        overrun_policy,
        queue_depth,
        preemption_cost,
        tie_mode,
        tasks,
        locks,
        edges,
        interrupts: Vec::new(),
        core_policies,
        chains,
        origin: ModelOrigin {
            kind: "json".to_string(),
            path: String::new(),
            sha256: None,
        },
    })
}

// ---------------------------------------------------------------------------
// RTSL v1 Lexer & Parser
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum RtslToken {
    Ident(String),
    Str(String),
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Comma,
    Colon,
    Semi,
    Arrow,
    Pipe,
}

fn tokenize_rtsl(input: &str) -> Result<Vec<RtslToken>, String> {
    let chars: Vec<char> = input.chars().collect();
    let mut idx = 0usize;
    let mut tokens = Vec::new();
    while idx < chars.len() {
        let ch = chars[idx];
        if ch.is_whitespace() {
            idx += 1;
            continue;
        }
        if ch == '/' && idx + 1 < chars.len() && chars[idx + 1] == '/' {
            idx += 2;
            while idx < chars.len() && chars[idx] != '\n' {
                idx += 1;
            }
            continue;
        }
        if ch == '/' && idx + 1 < chars.len() && chars[idx + 1] == '*' {
            idx += 2;
            let mut closed = false;
            while idx + 1 < chars.len() {
                if chars[idx] == '*' && chars[idx + 1] == '/' {
                    idx += 2;
                    closed = true;
                    break;
                }
                idx += 1;
            }
            if !closed {
                return Err("unterminated block comment in RTSL".to_string());
            }
            continue;
        }
        if ch == '-' && idx + 1 < chars.len() && chars[idx + 1] == '>' {
            tokens.push(RtslToken::Arrow);
            idx += 2;
            continue;
        }
        match ch {
            '{' => {
                tokens.push(RtslToken::LBrace);
                idx += 1;
                continue;
            }
            '}' => {
                tokens.push(RtslToken::RBrace);
                idx += 1;
                continue;
            }
            '[' => {
                tokens.push(RtslToken::LBracket);
                idx += 1;
                continue;
            }
            ']' => {
                tokens.push(RtslToken::RBracket);
                idx += 1;
                continue;
            }
            ',' => {
                tokens.push(RtslToken::Comma);
                idx += 1;
                continue;
            }
            ':' => {
                tokens.push(RtslToken::Colon);
                idx += 1;
                continue;
            }
            ';' => {
                tokens.push(RtslToken::Semi);
                idx += 1;
                continue;
            }
            '|' => {
                tokens.push(RtslToken::Pipe);
                idx += 1;
                continue;
            }
            '"' => {
                idx += 1;
                let mut value = String::new();
                let mut closed = false;
                while idx < chars.len() {
                    if chars[idx] == '\\' && idx + 1 < chars.len() {
                        value.push(chars[idx + 1]);
                        idx += 2;
                        continue;
                    }
                    if chars[idx] == '"' {
                        idx += 1;
                        closed = true;
                        break;
                    }
                    value.push(chars[idx]);
                    idx += 1;
                }
                if !closed {
                    return Err("unterminated string literal in RTSL".to_string());
                }
                tokens.push(RtslToken::Str(value));
                continue;
            }
            _ => {}
        }
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == '.' {
            let start = idx;
            while idx < chars.len()
                && (chars[idx].is_ascii_alphanumeric() || chars[idx] == '_' || chars[idx] == '.')
            {
                idx += 1;
            }
            if idx == start {
                // Lone '-' before digits
                idx += 1;
                while idx < chars.len()
                    && (chars[idx].is_ascii_alphanumeric()
                        || chars[idx] == '_'
                        || chars[idx] == '.')
                {
                    idx += 1;
                }
            }
            let word: String = chars[start..idx].iter().collect();
            tokens.push(RtslToken::Ident(word));
            continue;
        }
        return Err(format!("unexpected character `{ch}` in RTSL"));
    }
    Ok(tokens)
}

fn parse_rtsl_time(word: &str, system_unit: &str) -> Result<f64, String> {
    let trimmed = word.trim();
    if let Some(num) = trimmed.strip_suffix("ms") {
        let val: f64 = num
            .parse()
            .map_err(|_| format!("invalid time literal `{word}`"))?;
        return Ok(val);
    }
    if let Some(num) = trimmed.strip_suffix("us") {
        let val: f64 = num
            .parse()
            .map_err(|_| format!("invalid time literal `{word}`"))?;
        return Ok(val / 1000.0);
    }
    if let Some(num) = trimmed.strip_suffix('s') {
        let val: f64 = num
            .parse()
            .map_err(|_| format!("invalid time literal `{word}`"))?;
        return Ok(val * 1000.0);
    }
    let val: f64 = trimmed
        .parse()
        .map_err(|_| format!("invalid numeric value `{word}`"))?;
    if system_unit == "s" {
        Ok(val * 1000.0)
    } else {
        Ok(val)
    }
}

pub fn from_rtsl(source: &str, fallback_name: &str) -> Result<SystemModel, String> {
    let tokens = tokenize_rtsl(source)?;
    let mut pos = 0usize;
    let peek = |p: usize| tokens.get(p);
    let expect_ident = |p: &mut usize| -> Result<String, String> {
        match tokens.get(*p) {
            Some(RtslToken::Ident(s)) => {
                *p += 1;
                Ok(s.clone())
            }
            other => Err(format!("expected identifier, got {other:?}")),
        }
    };

    if peek(pos) != Some(&RtslToken::Ident("system".to_string())) {
        return Err("RTSL model must start with `system <name> { ... }`".to_string());
    }
    pos += 1;
    let name = expect_ident(&mut pos).unwrap_or_else(|_| fallback_name.to_string());
    if peek(pos) != Some(&RtslToken::LBrace) {
        return Err("expected `{` after system name".to_string());
    }
    pos += 1;

    // First scan system time_unit so bare numbers normalize consistently to ms
    let mut raw_time_unit = "ms".to_string();
    {
        let mut scan = pos;
        let mut depth = 1i32;
        while scan < tokens.len() && depth > 0 {
            match &tokens[scan] {
                RtslToken::LBrace => depth += 1,
                RtslToken::RBrace => depth -= 1,
                RtslToken::Ident(k) if depth == 1 && k == "time_unit" => {
                    if let Some(RtslToken::Ident(u)) = tokens.get(scan + 1) {
                        raw_time_unit = u.clone();
                    }
                }
                _ => {}
            }
            scan += 1;
        }
    }

    let mut cores = 1u32;
    let mut cores_per_cpu = 1u32;
    let mut policy = "fixed".to_string();
    let mut tasks: Vec<TaskSpec> = Vec::new();
    let mut starts: BTreeSet<String> = BTreeSet::new();
    let mut ends: BTreeSet<String> = BTreeSet::new();
    let mut edges: Vec<DependencySpec> = Vec::new();
    let mut edge_counter = 1usize;

    let parse_endpoint = |p: &mut usize| -> Result<(Vec<String>, bool), String> {
        if tokens.get(*p) == Some(&RtslToken::LBrace) {
            *p += 1;
            let mut items = Vec::new();
            while *p < tokens.len() && tokens[*p] != RtslToken::RBrace {
                if tokens[*p] == RtslToken::Comma {
                    *p += 1;
                    continue;
                }
                items.push(expect_ident(p)?);
            }
            if tokens.get(*p) == Some(&RtslToken::RBrace) {
                *p += 1;
            }
            Ok((items, false))
        } else {
            let first = expect_ident(p)?;
            let mut items = vec![first];
            let mut is_alt = false;
            while tokens.get(*p) == Some(&RtslToken::Pipe) {
                *p += 1;
                is_alt = true;
                items.push(expect_ident(p)?);
            }
            Ok((items, is_alt))
        }
    };

    while pos < tokens.len() {
        match &tokens[pos] {
            RtslToken::Semi => {
                pos += 1;
            }
            RtslToken::RBrace => {
                break;
            }
            RtslToken::LBrace => {
                let (sources, src_alt) = parse_endpoint(&mut pos)?;
                if tokens.get(pos) != Some(&RtslToken::Arrow) {
                    return Err("expected `->` after `{...}` endpoint".to_string());
                }
                pos += 1;
                let (targets, dst_alt) = parse_endpoint(&mut pos)?;
                let kind = if src_alt || dst_alt {
                    "alt"
                } else if sources.len() > 1 {
                    "join"
                } else if targets.len() > 1 {
                    "fork"
                } else {
                    "seq"
                };
                edges.push(DependencySpec {
                    id: format!("dep_{edge_counter}"),
                    kind: kind.to_string(),
                    sources,
                    targets,
                    ..Default::default()
                });
                edge_counter += 1;
            }
            RtslToken::Ident(keyword) => match keyword.as_str() {
                "cpus" => {
                    pos += 1;
                    let val = expect_ident(&mut pos)?;
                    cores = val.parse::<u32>().unwrap_or(1).max(1);
                }
                "cores_per_cpu" => {
                    pos += 1;
                    let val = expect_ident(&mut pos)?;
                    cores_per_cpu = val.parse::<u32>().unwrap_or(1).max(1);
                }
                "time_unit" => {
                    pos += 1;
                    let _ = expect_ident(&mut pos)?;
                }
                "policy" => {
                    pos += 1;
                    policy = expect_ident(&mut pos)?;
                }
                "start" => {
                    pos += 1;
                    starts.insert(expect_ident(&mut pos)?);
                }
                "end" => {
                    pos += 1;
                    ends.insert(expect_ident(&mut pos)?);
                }
                "task" => {
                    pos += 1;
                    let task_id = expect_ident(&mut pos)?;
                    let mut kind = "normal".to_string();
                    if tokens.get(pos) == Some(&RtslToken::Colon) {
                        pos += 1;
                        kind = expect_ident(&mut pos)?;
                    }
                    if tokens.get(pos) != Some(&RtslToken::LBrace) {
                        return Err(format!("expected `{{` in task `{task_id}`"));
                    }
                    pos += 1;
                    let mut period = None;
                    let mut deadline = None;
                    let mut mit = None;
                    let mut priority = None;
                    let mut core = None;
                    let mut allowed = None;
                    let mut locks = Vec::new();
                    let mut raw_intervals: Vec<(f64, f64)> = Vec::new();
                    let mut timing = TimingSource::default();

                    while pos < tokens.len() && tokens[pos] != RtslToken::RBrace {
                        if tokens[pos] == RtslToken::Semi {
                            pos += 1;
                            continue;
                        }
                        let attr = expect_ident(&mut pos)?;
                        match attr.as_str() {
                            "period" => {
                                let raw = expect_ident(&mut pos)?;
                                period = Some(parse_rtsl_time(&raw, &raw_time_unit)?);
                            }
                            "deadline" => {
                                let raw = expect_ident(&mut pos)?;
                                deadline = Some(parse_rtsl_time(&raw, &raw_time_unit)?);
                            }
                            "mit" => {
                                let raw = expect_ident(&mut pos)?;
                                mit = Some(parse_rtsl_time(&raw, &raw_time_unit)?);
                            }
                            "priority" => {
                                let raw = expect_ident(&mut pos)?;
                                priority = raw.parse::<i64>().ok();
                            }
                            "core" => {
                                if tokens.get(pos) == Some(&RtslToken::LBrace) {
                                    pos += 1;
                                    let mut set = Vec::new();
                                    while pos < tokens.len() && tokens[pos] != RtslToken::RBrace {
                                        if tokens[pos] == RtslToken::Comma {
                                            pos += 1;
                                            continue;
                                        }
                                        if let Ok(c) = expect_ident(&mut pos)?.parse::<i64>() {
                                            set.push(c);
                                        }
                                    }
                                    if tokens.get(pos) == Some(&RtslToken::RBrace) {
                                        pos += 1;
                                    }
                                    core = set.iter().copied().min();
                                    allowed = Some(AllowedCores::Set(set));
                                } else {
                                    let target = expect_ident(&mut pos)?;
                                    if target == "any" {
                                        core = Some(0);
                                        allowed = Some(AllowedCores::Any("any".to_string()));
                                    } else {
                                        core = target.parse::<i64>().ok();
                                    }
                                }
                            }
                            "locks" => {
                                locks.push(expect_ident(&mut pos)?);
                                while tokens.get(pos) == Some(&RtslToken::Comma) {
                                    pos += 1;
                                    locks.push(expect_ident(&mut pos)?);
                                }
                            }
                            "time" => {
                                if tokens.get(pos) == Some(&RtslToken::LBracket) {
                                    pos += 1;
                                    if tokens.get(pos) == Some(&RtslToken::LBracket) {
                                        // Nested intervals: [ [a, b], [c, d] ]
                                        while pos < tokens.len()
                                            && tokens[pos] != RtslToken::RBracket
                                        {
                                            if tokens[pos] == RtslToken::Comma {
                                                pos += 1;
                                                continue;
                                            }
                                            if tokens[pos] == RtslToken::LBracket {
                                                pos += 1;
                                                let lo = parse_rtsl_time(
                                                    &expect_ident(&mut pos)?,
                                                    &raw_time_unit,
                                                )?;
                                                if tokens.get(pos) == Some(&RtslToken::Comma) {
                                                    pos += 1;
                                                }
                                                let hi = parse_rtsl_time(
                                                    &expect_ident(&mut pos)?,
                                                    &raw_time_unit,
                                                )?;
                                                if tokens.get(pos) == Some(&RtslToken::RBracket) {
                                                    pos += 1;
                                                }
                                                raw_intervals.push((lo, hi));
                                            } else {
                                                break;
                                            }
                                        }
                                        if tokens.get(pos) == Some(&RtslToken::RBracket) {
                                            pos += 1;
                                        }
                                    } else {
                                        // Single interval: [a, b]
                                        let lo = parse_rtsl_time(
                                            &expect_ident(&mut pos)?,
                                            &raw_time_unit,
                                        )?;
                                        if tokens.get(pos) == Some(&RtslToken::Comma) {
                                            pos += 1;
                                        }
                                        let hi = parse_rtsl_time(
                                            &expect_ident(&mut pos)?,
                                            &raw_time_unit,
                                        )?;
                                        if tokens.get(pos) == Some(&RtslToken::RBracket) {
                                            pos += 1;
                                        }
                                        raw_intervals.push((lo, hi));
                                    }
                                }

                                // Parse provenance clause: estimated | certified | measured
                                if let Some(RtslToken::Ident(prov)) = tokens.get(pos).cloned() {
                                    if prov == "estimated" || prov == "certified" || prov == "measured"
                                    {
                                        pos += 1;
                                        let mut method: Option<String> = None;
                                        let mut artifact: Option<String> = None;
                                        let mut runs: Option<u32> = None;
                                        let mut timeout: Option<u32> = None;

                                        if tokens.get(pos) == Some(&RtslToken::Ident("by".to_string()))
                                        {
                                            pos += 1;
                                            match tokens.get(pos) {
                                                Some(RtslToken::Str(s)) => {
                                                    method = Some(s.clone());
                                                    pos += 1;
                                                }
                                                Some(RtslToken::Ident(s)) => {
                                                    method = Some(s.clone());
                                                    pos += 1;
                                                }
                                                _ => {}
                                            }
                                        }
                                        if tokens.get(pos) == Some(&RtslToken::LBrace) {
                                            pos += 1;
                                            while pos < tokens.len()
                                                && tokens[pos] != RtslToken::RBrace
                                            {
                                                if tokens[pos] == RtslToken::Comma {
                                                    pos += 1;
                                                    continue;
                                                }
                                                let meta_key = expect_ident(&mut pos)?;
                                                match meta_key.as_str() {
                                                    "runs" => {
                                                        runs = expect_ident(&mut pos)?
                                                            .parse::<u32>()
                                                            .ok();
                                                    }
                                                    "timeout" => {
                                                        timeout = expect_ident(&mut pos)?
                                                            .parse::<u32>()
                                                            .ok();
                                                    }
                                                    "artifact" => {
                                                        if let Some(RtslToken::Str(s)) =
                                                            tokens.get(pos)
                                                        {
                                                            artifact = Some(s.clone());
                                                            pos += 1;
                                                        }
                                                    }
                                                    _ => {}
                                                }
                                            }
                                            if tokens.get(pos) == Some(&RtslToken::RBrace) {
                                                pos += 1;
                                            }
                                        }

                                        if prov == "measured" && raw_intervals.is_empty() {
                                            timing = TimingSource::Pending {
                                                runs,
                                                timeout,
                                                artifact,
                                            };
                                        } else {
                                            timing = TimingSource::Manual {
                                                provenance: prov,
                                                method,
                                                artifact,
                                            };
                                        }
                                    }
                                }
                            }
                            other => {
                                return Err(format!(
                                    "unknown attribute `{other}` in task `{task_id}`"
                                ));
                            }
                        }
                    }
                    if tokens.get(pos) == Some(&RtslToken::RBrace) {
                        pos += 1;
                    }

                    let labels = segment_labels_for_locks(&locks);
                    let segments: Vec<TimingSegment> = if raw_intervals.is_empty() {
                        Vec::new()
                    } else {
                        raw_intervals
                            .into_iter()
                            .enumerate()
                            .map(|(idx, (lo, hi))| TimingSegment {
                                min: Some(lo),
                                max: Some(hi),
                                label: labels
                                    .get(idx)
                                    .cloned()
                                    .unwrap_or_else(|| format!("seg_{}", idx + 1)),
                                ..Default::default()
                            })
                            .collect()
                    };

                    let mut task = TaskSpec {
                        id: task_id,
                        kind,
                        activation: TaskActivation {
                            period,
                            mit,
                            offset: None,
                            jitter: None,
                            start: false,
                            start_tokens: None,
                            end: false,
                        },
                        deadline,
                        priority,
                        placement: TaskPlacement { core, allowed },
                        locks,
                        segments,
                        timing,
                        ..Default::default()
                    };
                    normalize_task_segments(&mut task);
                    tasks.push(task);
                }
                _ => {
                    // Edge statement starting with identifier
                    let (sources, src_alt) = parse_endpoint(&mut pos)?;
                    if tokens.get(pos) != Some(&RtslToken::Arrow) {
                        return Err(format!(
                            "unexpected statement starting with `{}` in system block",
                            sources.first().map(String::as_str).unwrap_or("?")
                        ));
                    }
                    pos += 1;
                    let (targets, dst_alt) = parse_endpoint(&mut pos)?;
                    let kind = if src_alt || dst_alt {
                        "alt"
                    } else if sources.len() > 1 {
                        "join"
                    } else if targets.len() > 1 {
                        "fork"
                    } else {
                        "seq"
                    };
                    edges.push(DependencySpec {
                        id: format!("dep_{edge_counter}"),
                        kind: kind.to_string(),
                        sources,
                        targets,
                        ..Default::default()
                    });
                    edge_counter += 1;
                }
            },
            other => {
                return Err(format!("unexpected token {other:?} in RTSL system block"));
            }
        }
    }

    for task in &mut tasks {
        if starts.contains(&task.id) {
            task.activation.start = true;
        }
        if ends.contains(&task.id) {
            task.activation.end = true;
        }
    }

    // RTSL normalizes all values to 1 ms ticks internally, so store time_unit = "ms"
    Ok(SystemModel {
        name,
        cores,
        cores_per_cpu,
        time_unit: "ms".to_string(),
        policy,
        task_place_capacity: 1,
        tasks,
        edges,
        origin: ModelOrigin {
            kind: "rtsl".to_string(),
            path: String::new(),
            sha256: None,
        },
        ..Default::default()
    })
}

// ---------------------------------------------------------------------------
// DOT Import (Documented Whitelist Convention)
// ---------------------------------------------------------------------------

fn parse_dot_attrs(block: &str) -> HashMap<String, String> {
    let re = Regex::new(
        r#"([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(?:"((?:[^"\\]|\\.)*)"|([^\s,\];]+))"#,
    )
    .expect("valid dot attr regex");
    let mut map = HashMap::new();
    for cap in re.captures_iter(block) {
        let key = cap
            .get(1)
            .map(|m| m.as_str().to_ascii_lowercase())
            .unwrap_or_default();
        let val = cap
            .get(2)
            .or_else(|| cap.get(3))
            .map(|m| m.as_str().to_string())
            .unwrap_or_default();
        map.insert(key, val);
    }
    map
}

fn parse_dot_intervals(raw: &str) -> Vec<(f64, f64)> {
    let pair_re = Regex::new(r#"(-?\d+(?:\.\d+)?)\s*[,:]\s*(-?\d+(?:\.\d+)?)"#)
        .expect("valid interval regex");
    let mut intervals = Vec::new();
    for cap in pair_re.captures_iter(raw) {
        if let (Some(lo), Some(hi)) = (
            cap.get(1).and_then(|m| m.as_str().parse::<f64>().ok()),
            cap.get(2).and_then(|m| m.as_str().parse::<f64>().ok()),
        ) {
            intervals.push((lo, hi));
        }
    }
    if intervals.is_empty() {
        let cleaned = raw.trim().trim_matches(|c| c == '[' || c == ']');
        if let Ok(exact) = cleaned.parse::<f64>() {
            intervals.push((exact, exact));
        }
    }
    intervals
}

pub fn from_dot(source: &str, fallback_name: &str) -> Result<SystemModel, String> {
    let header_re =
        Regex::new(r#"(?i)^\s*(?:strict\s+)?(?:di)?graph\s+("?[^"\s{]+"?)?"#).unwrap();
    let edge_re = Regex::new(
        r#"^\s*("?[^"\s;\[\]{}]+"?)\s*->\s*("?[^"\s;\[\]{}]+"?)(?:\s*\[([^\]]*)\])?\s*;?\s*$"#,
    )
    .unwrap();
    let node_re =
        Regex::new(r#"^\s*("?[^"\s;\[\]{}=]+"?)\s*(?:\[([^\]]*)\])?\s*;?\s*$"#).unwrap();
    let graph_attr_re =
        Regex::new(r#"^\s*([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(?:"([^"]*)"|([^\s;]+))\s*;?\s*$"#)
            .unwrap();

    let clean_id = |raw: &str| raw.trim().trim_matches('"').to_string();

    let mut name = fallback_name.to_string();
    let mut cores: Option<u32> = None;
    let mut cores_per_cpu = 1u32;
    let mut policy = "fixed".to_string();
    let mut time_unit = "ms".to_string();

    let mut node_order: Vec<String> = Vec::new();
    let mut node_attrs: HashMap<String, HashMap<String, String>> = HashMap::new();
    let mut raw_edges: Vec<(String, String, HashMap<String, String>)> = Vec::new();

    for raw_line in source.lines() {
        let line = raw_line
            .split("//")
            .next()
            .unwrap_or("")
            .trim();
        if line.is_empty() || line == "{" || line == "}" {
            continue;
        }
        if let Some(cap) = header_re.captures(line) {
            if let Some(gname) = cap.get(1) {
                let candidate = clean_id(gname.as_str());
                if !candidate.is_empty() {
                    name = candidate;
                }
            }
            continue;
        }
        if line.starts_with("node ")
            || line.starts_with("node[")
            || line.starts_with("edge ")
            || line.starts_with("edge[")
            || line.starts_with("rankdir")
        {
            continue;
        }
        if let Some(cap) = graph_attr_re.captures(line) {
            let key = cap
                .get(1)
                .map(|m| m.as_str().to_ascii_lowercase())
                .unwrap_or_default();
            let val = cap
                .get(2)
                .or_else(|| cap.get(3))
                .map(|m| m.as_str())
                .unwrap_or_default();
            match key.as_str() {
                "cpus" | "num_cpus" | "cores" => {
                    cores = val.parse::<u32>().ok();
                }
                "cores_per_cpu" => {
                    cores_per_cpu = val.parse::<u32>().unwrap_or(1).max(1);
                }
                "policy" => {
                    policy = val.to_string();
                }
                "time_unit" => {
                    time_unit = val.to_string();
                }
                _ => {}
            }
            continue;
        }
        if let Some(cap) = edge_re.captures(line) {
            let src = clean_id(cap.get(1).map(|m| m.as_str()).unwrap_or(""));
            let dst = clean_id(cap.get(2).map(|m| m.as_str()).unwrap_or(""));
            let attrs = parse_dot_attrs(cap.get(3).map(|m| m.as_str()).unwrap_or(""));
            for endpoint in [&src, &dst] {
                if !endpoint.is_empty() && !node_attrs.contains_key(endpoint) {
                    node_order.push(endpoint.clone());
                    node_attrs.insert(endpoint.clone(), HashMap::new());
                }
            }
            raw_edges.push((src, dst, attrs));
            continue;
        }
        if let Some(cap) = node_re.captures(line) {
            let id = clean_id(cap.get(1).map(|m| m.as_str()).unwrap_or(""));
            if id.is_empty() || id == "graph" || id == "digraph" || id == "subgraph" {
                continue;
            }
            let attrs = parse_dot_attrs(cap.get(2).map(|m| m.as_str()).unwrap_or(""));
            if !node_attrs.contains_key(&id) {
                node_order.push(id.clone());
            }
            node_attrs
                .entry(id)
                .or_default()
                .extend(attrs.into_iter());
        }
    }

    let mut sync_kinds: HashMap<String, String> = HashMap::new();
    for id in &node_order {
        let attrs = &node_attrs[id];
        let kind_attr = attrs
            .get("kind")
            .or_else(|| attrs.get("type"))
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        if kind_attr == "fork" || kind_attr == "join" {
            sync_kinds.insert(id.clone(), kind_attr);
        } else if id.starts_with("__fork") || id.eq_ignore_ascii_case("fork") {
            sync_kinds.insert(id.clone(), "fork".to_string());
        } else if id.starts_with("__join") || id.eq_ignore_ascii_case("join") {
            sync_kinds.insert(id.clone(), "join".to_string());
        }
    }

    let mut incoming_count: HashMap<String, usize> = HashMap::new();
    let mut outgoing_count: HashMap<String, usize> = HashMap::new();
    for (src, dst, _) in &raw_edges {
        if src != dst {
            *outgoing_count.entry(src.clone()).or_default() += 1;
            *incoming_count.entry(dst.clone()).or_default() += 1;
        }
    }

    let mut max_core = 0i64;
    let mut tasks = Vec::new();
    for id in &node_order {
        if sync_kinds.contains_key(id) {
            continue;
        }
        let attrs = &node_attrs[id];
        let period = attrs.get("period").and_then(|s| s.parse::<f64>().ok());
        let mit = attrs.get("mit").and_then(|s| s.parse::<f64>().ok());
        let deadline = attrs.get("deadline").and_then(|s| s.parse::<f64>().ok());
        let priority = attrs
            .get("priority")
            .or_else(|| attrs.get("prio"))
            .and_then(|s| s.parse::<i64>().ok());
        let mut core = attrs.get("core").and_then(|s| s.parse::<i64>().ok());
        let allowed = if attrs.get("core").map(String::as_str) == Some("any")
            || attrs.get("allowed_cores").map(String::as_str) == Some("any")
        {
            core = Some(0);
            Some(AllowedCores::Any("any".to_string()))
        } else {
            attrs.get("allowed_cores").map(|raw| {
                let set: Vec<i64> = raw
                    .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
                    .filter_map(|tok| tok.trim().parse::<i64>().ok())
                    .collect();
                if core.is_none() {
                    core = set.first().copied();
                }
                AllowedCores::Set(set)
            })
        };
        if let Some(c) = core {
            max_core = max_core.max(c);
        }

        let explicit_kind = attrs
            .get("kind")
            .or_else(|| attrs.get("type"))
            .map(|s| s.to_ascii_lowercase());
        let kind = match explicit_kind.as_deref() {
            Some("periodic" | "aperiodic" | "normal" | "sporadic" | "interrupt") => {
                explicit_kind.unwrap()
            }
            _ if period.is_some() => "periodic".to_string(),
            _ if mit.is_some() => "sporadic".to_string(),
            _ => "normal".to_string(),
        };

        let locks: Vec<String> = attrs
            .get("locks")
            .map(|raw| {
                raw.split(|c: char| c == ',' || c == ';' || c.is_whitespace())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();

        let time_raw = attrs
            .get("time")
            .or_else(|| attrs.get("wcet"))
            .cloned()
            .unwrap_or_default();
        let parsed_intervals = parse_dot_intervals(&time_raw);
        let labels = segment_labels_for_locks(&locks);
        let segments: Vec<TimingSegment> = parsed_intervals
            .into_iter()
            .enumerate()
            .map(|(idx, (lo, hi))| TimingSegment {
                min: Some(lo),
                max: Some(hi),
                label: labels
                    .get(idx)
                    .cloned()
                    .unwrap_or_else(|| format!("seg_{}", idx + 1)),
                ..Default::default()
            })
            .collect();

        let start = attrs
            .get("start")
            .map(|s| s == "true" || s == "1" || s == "yes")
            .unwrap_or_else(|| {
                period.is_none() && incoming_count.get(id).copied().unwrap_or(0) == 0
            });
        let end = attrs
            .get("end")
            .map(|s| s == "true" || s == "1" || s == "yes")
            .unwrap_or_else(|| outgoing_count.get(id).copied().unwrap_or(0) == 0);

        let mut task = TaskSpec {
            id: id.clone(),
            kind,
            activation: TaskActivation {
                period,
                mit,
                offset: None,
                jitter: None,
                start,
                start_tokens: None,
                end,
            },
            deadline,
            priority,
            placement: TaskPlacement { core, allowed },
            locks,
            segments,
            timing: TimingSource::Manual {
                provenance: attrs
                    .get("provenance")
                    .or_else(|| attrs.get("wcet_kind"))
                    .cloned()
                    .unwrap_or_else(|| "estimated".to_string()),
                method: Some("dot-import".to_string()),
                artifact: None,
            },
            ..Default::default()
        };
        normalize_task_segments(&mut task);
        tasks.push(task);
    }

    // Build DependencySpecs
    let mut incoming_sync: HashMap<String, Vec<String>> = HashMap::new();
    let mut outgoing_sync: HashMap<String, Vec<String>> = HashMap::new();
    let mut by_source: BTreeMap<String, Vec<(String, HashMap<String, String>)>> = BTreeMap::new();

    for (src, dst, attrs) in raw_edges {
        if src == dst {
            continue;
        }
        if sync_kinds.contains_key(&dst) {
            incoming_sync.entry(dst).or_default().push(src);
        } else if sync_kinds.contains_key(&src) {
            outgoing_sync.entry(src).or_default().push(dst);
        } else {
            by_source.entry(src).or_default().push((dst, attrs));
        }
    }

    let mut edges = Vec::new();
    let mut edge_counter = 1usize;
    for (sync_id, kind) in &sync_kinds {
        let sources = incoming_sync.remove(sync_id).unwrap_or_default();
        let targets = outgoing_sync.remove(sync_id).unwrap_or_default();
        if !sources.is_empty() && !targets.is_empty() {
            edges.push(DependencySpec {
                id: format!("dep_{edge_counter}"),
                kind: kind.clone(),
                sources,
                targets,
                sync_node_id: Some(sync_id.clone()),
                ..Default::default()
            });
            edge_counter += 1;
        }
    }

    // Group bare DOT fan-out edges `A -> B; A -> C;` into an AND `fork` by default
    // (unless edge carries delay label or `kind="alt"`), so quick-start DOT DAGs work naturally!
    for (src, targets_with_attrs) in by_source {
        if targets_with_attrs.len() > 1
            && targets_with_attrs.iter().all(|(_, a)| !a.contains_key("label"))
        {
            let is_alt = targets_with_attrs
                .iter()
                .any(|(_, a)| a.get("kind").map(String::as_str) == Some("alt"));
            edges.push(DependencySpec {
                id: format!("dep_{edge_counter}"),
                kind: if is_alt {
                    "alt".to_string()
                } else {
                    "fork".to_string()
                },
                sources: vec![src],
                targets: targets_with_attrs.into_iter().map(|(dst, _)| dst).collect(),
                ..Default::default()
            });
            edge_counter += 1;
        } else {
            for (dst, attrs) in targets_with_attrs {
                edges.push(DependencySpec {
                    id: format!("dep_{edge_counter}"),
                    kind: "seq".to_string(),
                    sources: vec![src.clone()],
                    targets: vec![dst],
                    label: attrs.get("label").cloned(),
                    ..Default::default()
                });
                edge_counter += 1;
            }
        }
    }

    let resolved_cores = cores.unwrap_or((max_core + 1).max(1) as u32);
    let mut model = SystemModel {
        name,
        cores: resolved_cores,
        cores_per_cpu,
        time_unit,
        policy,
        task_place_capacity: 1,
        tasks,
        edges,
        origin: ModelOrigin {
            kind: "dot".to_string(),
            path: String::new(),
            sha256: None,
        },
        ..Default::default()
    };
    normalize_model(&mut model);
    Ok(model)
}

// ---------------------------------------------------------------------------
// Export: SystemModel -> TDG JSON / RTSL / DOT
// ---------------------------------------------------------------------------

pub fn to_tdg_json(model: &SystemModel, expand_any_cores: bool) -> Result<Value, String> {
    to_tdg_json_with_options(model, expand_any_cores, false)
}

pub fn to_tdg_json_with_options(
    model: &SystemModel,
    expand_any_cores: bool,
    allow_pending: bool,
) -> Result<Value, String> {
    let mut normalized = model.clone();
    normalize_model(&mut normalized);

    let shared_locks: Vec<String> = normalized.locks.iter().map(|l| l.id.clone()).collect();
    let resources: Vec<Value> = normalized
        .locks
        .iter()
        .map(|l| {
            let mut obj = serde_json::Map::new();
            obj.insert("id".to_string(), json!(l.id));
            obj.insert("kind".to_string(), json!(l.kind));
            if let Some(cap) = l.capacity {
                obj.insert("capacity".to_string(), json!(cap));
            }
            if let Some(init) = l.initial_tokens {
                obj.insert("initial_tokens".to_string(), json!(init));
            }
            if l.disable_irq {
                obj.insert("disable_irq".to_string(), json!(true));
            }
            Value::Object(obj)
        })
        .collect();
    let mut starts = Vec::new();
    let mut ends = Vec::new();
    let mut periodic = Vec::new();
    let mut sporadic = Vec::new();
    let mut nodes = Vec::new();

    for task in &normalized.tasks {
        if task.activation.start {
            let tokens = task.activation.start_tokens.unwrap_or(1);
            starts.push(json!({ "task": task.id, "tokens": tokens }));
        }
        if task.activation.end {
            ends.push(json!(task.id));
        }
        if task.kind == "periodic" {
            if let Some(period) = task.activation.period {
                if period > 0.0 {
                    let mut entry = serde_json::Map::new();
                    entry.insert("task".to_string(), json!(task.id));
                    entry.insert("period".to_string(), json!(period.round() as i64));
                    if let Some(offset) = task.activation.offset.filter(|&v| v > 0.0) {
                        entry.insert("offset".to_string(), json!(offset.round() as i64));
                    }
                    if let Some(jitter) = task.activation.jitter.filter(|&v| v > 0.0) {
                        entry.insert("jitter".to_string(), json!(jitter.round() as i64));
                    }
                    periodic.push(Value::Object(entry));
                }
            }
        } else if task.kind == "sporadic" {
            if let Some(mit) = task.activation.mit {
                if mit > 0.0 {
                    let mut entry = serde_json::Map::new();
                    entry.insert("task".to_string(), json!(task.id));
                    entry.insert("min_inter_arrival".to_string(), json!(mit.round() as i64));
                    if let Some(offset) = task.activation.offset.filter(|&v| v > 0.0) {
                        entry.insert("offset".to_string(), json!(offset.round() as i64));
                    }
                    if let Some(jitter) = task.activation.jitter.filter(|&v| v > 0.0) {
                        entry.insert("jitter".to_string(), json!(jitter.round() as i64));
                    }
                    sporadic.push(Value::Object(entry));
                }
            }
        }

        let is_pending_task = allow_pending
            && matches!(task.timing, TimingSource::Pending { .. })
            && task.segments.iter().any(|s| s.min.is_none() || s.max.is_none());

        let mut time_segments = Vec::new();
        if !is_pending_task && task.explicit_segments.is_empty() {
            for seg in &task.segments {
                let lo = seg.min.ok_or_else(|| {
                    format!("task `{}` has pending timing segment `{}`", task.id, seg.label)
                })?;
                let hi = seg.max.ok_or_else(|| {
                    format!("task `{}` has pending timing segment `{}`", task.id, seg.label)
                })?;
                // Conservative integer rounding for TDG JSON engine ticks (cycles / ms / us)
                let lo_i = lo.floor() as i64;
                let hi_i = hi.ceil() as i64;
                if seg.preemptible.is_some() || seg.priority.is_some() || seg.disable_irq {
                    let mut obj = serde_json::Map::new();
                    obj.insert("min".to_string(), json!(lo_i));
                    obj.insert("max".to_string(), json!(hi_i));
                    if let Some(p) = seg.preemptible {
                        obj.insert("preemptible".to_string(), json!(p));
                    }
                    if let Some(prio) = seg.priority {
                        obj.insert("priority".to_string(), json!(prio));
                    }
                    if seg.disable_irq {
                        obj.insert("disable_irq".to_string(), json!(true));
                    }
                    time_segments.push(Value::Object(obj));
                } else {
                    time_segments.push(json!([lo_i, hi_i]));
                }
            }
        }

        let (wcet_kind, wcet_method, wcet_artifact) = match &task.timing {
            TimingSource::Manual {
                provenance,
                method,
                artifact,
            } => (
                provenance.clone(),
                method.clone().unwrap_or_default(),
                artifact.clone().unwrap_or_default(),
            ),
            TimingSource::Pending { artifact, .. } => (
                if is_pending_task {
                    "pending".to_string()
                } else {
                    "measured".to_string()
                },
                "llm-pending".to_string(),
                artifact.clone().unwrap_or_default(),
            ),
            TimingSource::Elf2tdg {
                status,
                root,
                elf_path,
                artifact_sha256,
                ..
            } => {
                // Never export partial/unbounded/unknown static estimates as certified
                let kind = "estimated".to_string();
                let method = format!("elf2tdg:{root} ({status})");
                let artifact = artifact_sha256
                    .clone()
                    .or_else(|| elf_path.clone())
                    .unwrap_or_default();
                (kind, method, artifact)
            }
        };

        let mut node = serde_json::Map::new();
        node.insert("id".to_string(), json!(task.id));
        let emit_isr = task.is_isr || task.kind == "interrupt";
        node.insert("type".to_string(), json!(if emit_isr { "isr" } else { "task" }));
        if let Some(prio) = task.priority {
            node.insert("priority".to_string(), json!(prio));
        }
        if emit_isr {
            if let Some(ip) = task.irq_priority.or(task.priority) {
                node.insert("irq_priority".to_string(), json!(ip));
            }
            if let Some(maskable) = task.maskable {
                node.insert("maskable".to_string(), json!(maskable));
            }
            if let Some(nested) = task.nested {
                node.insert("nested".to_string(), json!(nested));
            }
        }
        let resolved_core = task.placement.core.unwrap_or(0);
        node.insert("core".to_string(), json!(resolved_core));

        match &task.placement.allowed {
            Some(AllowedCores::Any(_)) if expand_any_cores => {
                let all: Vec<i64> = (0..normalized.cores as i64).collect();
                node.insert("allowed_cores".to_string(), json!(all));
            }
            Some(AllowedCores::Set(set)) if !set.is_empty() => {
                node.insert("allowed_cores".to_string(), json!(set));
            }
            _ => {}
        }
        if !task.allowed_core_types.is_empty() {
            node.insert("allowed_core_types".to_string(), json!(task.allowed_core_types));
        }

        if let Some(deadline) = task.deadline {
            if deadline > 0.0 {
                node.insert("deadline".to_string(), json!(deadline.round() as i64));
            }
        }
        if let Some(preemptible) = task.preemptible {
            node.insert("preemptible".to_string(), json!(preemptible));
        }
        if let Some(join_policy) = task
            .join_policy
            .as_deref()
            .filter(|j| *j == "and" || *j == "or")
        {
            node.insert("join_policy".to_string(), json!(join_policy));
        }
        if let Some(pc) = task.preemption_cost {
            node.insert("preemption_cost".to_string(), json!(pc));
        }
        if let Some(mj) = task.max_response_jitter {
            node.insert("max_response_jitter".to_string(), json!(mj));
        }
        if let Some(ms) = task.max_suspension {
            node.insert("max_suspension".to_string(), json!(ms));
        }
        if let Some(op) = task.overrun_policy.as_deref().filter(|s| !s.is_empty()) {
            node.insert("overrun_policy".to_string(), json!(op));
        }
        if let Some(qd) = task.queue_depth {
            node.insert("queue_depth".to_string(), json!(qd));
        }
        if !task.explicit_segments.is_empty() {
            let explicit_arr: Vec<Value> = task
                .explicit_segments
                .iter()
                .map(|seg| {
                    let mut obj = serde_json::Map::new();
                    obj.insert("kind".to_string(), json!(seg.kind));
                    if seg.kind == "compute" || seg.kind == "suspend" {
                        let lo = seg.min.unwrap_or(0.0).floor() as i64;
                        let hi = seg.max.unwrap_or(0.0).ceil() as i64;
                        obj.insert("min".to_string(), json!(lo));
                        obj.insert("max".to_string(), json!(hi));
                        if seg.disable_irq {
                            obj.insert("disable_irq".to_string(), json!(true));
                        }
                        if seg.kind == "compute" {
                            if let Some(p) = seg.preemptible {
                                obj.insert("preemptible".to_string(), json!(p));
                            }
                            if let Some(pr) = seg.priority {
                                obj.insert("priority".to_string(), json!(pr));
                            }
                        }
                    } else if let Some(lk) = &seg.lock {
                        obj.insert("lock".to_string(), json!(lk));
                        if seg.kind == "acquire" {
                            if let Some(pr) = seg.priority {
                                obj.insert("priority".to_string(), json!(pr));
                            }
                        }
                    }
                    Value::Object(obj)
                })
                .collect();
            node.insert("segments".to_string(), Value::Array(explicit_arr));
        } else {
            node.insert("time".to_string(), Value::Array(time_segments));
            node.insert("locks".to_string(), json!(task.locks));
        }
        node.insert("wcet_kind".to_string(), json!(wcet_kind));
        if !wcet_method.is_empty() {
            node.insert("wcet_method".to_string(), json!(wcet_method));
        }
        if !wcet_artifact.is_empty() {
            node.insert("wcet_artifact".to_string(), json!(wcet_artifact));
        }
        nodes.push(Value::Object(node));
    }

    let mut tdg_edges = Vec::new();
    let mut existing_ids: BTreeSet<String> =
        normalized.tasks.iter().map(|t| t.id.clone()).collect();

    for dep in &normalized.edges {
        if dep.sources.is_empty() || dep.targets.is_empty() {
            continue;
        }
        match dep.kind.as_str() {
            "fork" if dep.targets.len() > 1 => {
                let src = &dep.sources[0];
                let mut sorted_targets = dep.targets.clone();
                sorted_targets.sort();
                let sync_id = dep
                    .sync_node_id
                    .clone()
                    .unwrap_or_else(|| format!("__fork_{src}__{}", sorted_targets.join("__")));
                if existing_ids.insert(sync_id.clone()) {
                    let mut fork_node = serde_json::Map::new();
                    fork_node.insert("id".to_string(), json!(sync_id));
                    fork_node.insert("type".to_string(), json!("fork"));
                    if let Some(c) = dep.sync_core {
                        fork_node.insert("core".to_string(), json!(c));
                    }
                    if let Some(p) = dep.sync_priority {
                        fork_node.insert("priority".to_string(), json!(p));
                    }
                    if let Some([lo, hi]) = dep.sync_time {
                        fork_node.insert(
                            "time".to_string(),
                            json!([[lo.floor() as i64, hi.ceil() as i64]]),
                        );
                    }
                    nodes.push(Value::Object(fork_node));
                }
                tdg_edges.push(json!({ "source": src, "target": sync_id }));
                for dst in &dep.targets {
                    tdg_edges.push(json!({ "source": sync_id, "target": dst }));
                }
            }
            "join" if dep.sources.len() > 1 => {
                let dst = &dep.targets[0];
                let mut sorted_sources = dep.sources.clone();
                sorted_sources.sort();
                let sync_id = dep
                    .sync_node_id
                    .clone()
                    .unwrap_or_else(|| format!("__join_{}__{dst}", sorted_sources.join("__")));
                if existing_ids.insert(sync_id.clone()) {
                    let mut join_node = serde_json::Map::new();
                    join_node.insert("id".to_string(), json!(sync_id));
                    join_node.insert("type".to_string(), json!("join"));
                    if let Some(c) = dep.sync_core {
                        join_node.insert("core".to_string(), json!(c));
                    }
                    if let Some(p) = dep.sync_priority {
                        join_node.insert("priority".to_string(), json!(p));
                    }
                    if let Some([lo, hi]) = dep.sync_time {
                        join_node.insert(
                            "time".to_string(),
                            json!([[lo.floor() as i64, hi.ceil() as i64]]),
                        );
                    }
                    nodes.push(Value::Object(join_node));
                }
                for src in &dep.sources {
                    tdg_edges.push(json!({ "source": src, "target": sync_id }));
                }
                tdg_edges.push(json!({ "source": sync_id, "target": dst }));
            }
            _ => {
                // "seq", "alt" (branch), "dataflow", or "channel"
                for src in &dep.sources {
                    for dst in &dep.targets {
                        let mut edge = serde_json::Map::new();
                        edge.insert("source".to_string(), json!(src));
                        edge.insert("target".to_string(), json!(dst));
                        match dep.kind.as_str() {
                            "alt" => {
                                edge.insert("kind".to_string(), json!("branch"));
                            }
                            "dataflow" => {
                                edge.insert("kind".to_string(), json!("dataflow"));
                            }
                            "channel" => {
                                edge.insert("kind".to_string(), json!("channel"));
                            }
                            _ => {}
                        }
                        if let Some(lbl) = dep.label.as_deref().filter(|s| !s.trim().is_empty()) {
                            edge.insert("label".to_string(), json!(lbl));
                        }
                        if let Some([dmin, dmax]) = dep.delay {
                            edge.insert(
                                "delay".to_string(),
                                json!([dmin.floor() as i64, dmax.ceil() as i64]),
                            );
                        }
                        if let Some(bs) = dep.buffer_size {
                            edge.insert("buffer_size".to_string(), json!(bs));
                        }
                        if let Some(it) = dep.initial_tokens {
                            edge.insert("initial_tokens".to_string(), json!(it));
                        }
                        if let Some(op) = dep.overrun_policy.as_deref().filter(|s| !s.is_empty()) {
                            edge.insert("overrun_policy".to_string(), json!(op));
                        }
                        if let Some(pb) = dep.payload_bytes {
                            edge.insert("payload_bytes".to_string(), json!(pb));
                        }
                        tdg_edges.push(Value::Object(edge));
                    }
                }
            }
        }
    }

    let mut cfg = serde_json::Map::new();
    cfg.insert("num_cpus".to_string(), json!(normalized.cores));
    cfg.insert("cores_per_cpu".to_string(), json!(normalized.cores_per_cpu));
    if !normalized.core_specs.is_empty() {
        let cores_arr: Vec<Value> = normalized
            .core_specs
            .iter()
            .map(|c| {
                let mut obj = serde_json::Map::new();
                obj.insert("id".to_string(), json!(c.id));
                if !c.core_type.is_empty() {
                    obj.insert("type".to_string(), json!(c.core_type));
                }
                if (c.speed - 1.0).abs() > 1e-9 {
                    obj.insert("speed".to_string(), json!(c.speed));
                }
                if let Some(cap) = c.capacity {
                    obj.insert("capacity".to_string(), json!(cap));
                }
                if let Some(pc) = c.preemption_cost {
                    obj.insert("preemption_cost".to_string(), json!(pc));
                }
                if let Some(pol) = c.policy.as_deref().filter(|s| !s.is_empty()) {
                    obj.insert("policy".to_string(), json!(pol));
                }
                Value::Object(obj)
            })
            .collect();
        cfg.insert("cores".to_string(), Value::Array(cores_arr));
    }
    cfg.insert("shared_locks".to_string(), json!(shared_locks));
    if !resources.is_empty() {
        cfg.insert("resources".to_string(), json!(resources));
    }
    cfg.insert("policy".to_string(), json!(normalized.policy));
    if !normalized.core_policies.is_empty() {
        cfg.insert("core_policies".to_string(), json!(normalized.core_policies));
    }
    cfg.insert(
        "task_place_capacity".to_string(),
        json!(normalized.task_place_capacity),
    );
    if !normalized.time_unit.is_empty() {
        cfg.insert("time_unit".to_string(), json!(normalized.time_unit));
    }
    if let Some(op) = normalized.overrun_policy.as_deref().filter(|s| !s.is_empty()) {
        cfg.insert("overrun_policy".to_string(), json!(op));
    }
    if let Some(qd) = normalized.queue_depth {
        cfg.insert("queue_depth".to_string(), json!(qd));
    }
    if let Some(pc) = normalized.preemption_cost {
        cfg.insert("preemption_cost".to_string(), json!(pc));
    }
    if let Some(tm) = normalized.tie_mode.as_deref().filter(|s| !s.is_empty()) {
        cfg.insert("tie_mode".to_string(), json!(tm));
    }
    cfg.insert("start".to_string(), json!(starts));
    cfg.insert("end".to_string(), json!(ends));
    cfg.insert("periodic".to_string(), json!(periodic));
    if !sporadic.is_empty() {
        cfg.insert("sporadic".to_string(), json!(sporadic));
    }

    let mut root_obj = serde_json::Map::new();
    root_obj.insert("graph".to_string(), json!({ "name": normalized.name }));
    root_obj.insert("configuration".to_string(), Value::Object(cfg));
    root_obj.insert("nodes".to_string(), Value::Array(nodes));
    root_obj.insert("edges".to_string(), Value::Array(tdg_edges));
    if !normalized.chains.is_empty() {
        let chain_arr: Vec<Value> = normalized
            .chains
            .iter()
            .map(|c| {
                let mut item = serde_json::Map::new();
                item.insert("id".to_string(), json!(c.id));
                item.insert("tasks".to_string(), json!(c.tasks));
                if let Some(dl) = c.deadline.filter(|&v| v >= 0.0) {
                    item.insert("deadline".to_string(), json!(dl.round() as i64));
                }
                if let Some(sem) = c.semantics.as_deref().filter(|s| !s.is_empty()) {
                    item.insert("semantics".to_string(), json!(sem));
                }
                Value::Object(item)
            })
            .collect();
        root_obj.insert("chains".to_string(), Value::Array(chain_arr));
    }

    Ok(Value::Object(root_obj))
}

fn rtsl_ident(raw: &str) -> String {
    let mut cleaned: String = raw
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
        .collect();
    cleaned = cleaned.replace("__", "_");
    if cleaned.is_empty() || cleaned.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        cleaned.insert(0, 't');
    }
    cleaned
}

pub fn to_rtsl(model: &SystemModel) -> String {
    let mut normalized = model.clone();
    normalize_model(&mut normalized);
    let rtsl_unit = if normalized.time_unit == "s" { "s" } else { "ms" };
    let suffix = if normalized.time_unit == "ms" || normalized.time_unit == "s" {
        rtsl_unit
    } else {
        ""
    };

    let mut lines = Vec::new();
    if normalized.time_unit == "cycles" || normalized.time_unit == "us" {
        lines.push(format!(
            "// Note: exported from a `{}`-based SystemModel (1 RTSL tick = 1 {}).",
            normalized.time_unit, normalized.time_unit
        ));
    }
    lines.push(format!("system {} {{", rtsl_ident(&normalized.name)));
    lines.push(format!("  cpus {}", normalized.cores));
    lines.push(format!("  cores_per_cpu {}", normalized.cores_per_cpu));
    lines.push(format!("  time_unit {rtsl_unit}"));
    lines.push(format!("  policy {}", normalized.policy));
    lines.push(String::new());

    for task in &normalized.tasks {
        lines.push(format!("  task {}: {} {{", rtsl_ident(&task.id), task.kind));
        if task.kind == "periodic" {
            if let Some(p) = task.activation.period {
                lines.push(format!("    period {}{suffix}", p.round() as i64));
            }
        }
        if task.kind == "sporadic" {
            if let Some(m) = task.activation.mit {
                lines.push(format!("    mit {}{suffix}", m.round() as i64));
            }
        }
        if let Some(d) = task.deadline {
            if d > 0.0 {
                lines.push(format!("    deadline {}{suffix}", d.round() as i64));
            }
        }
        if let Some(prio) = task.priority {
            lines.push(format!("    priority {prio}"));
        }
        match &task.placement.allowed {
            Some(AllowedCores::Any(_)) => lines.push("    core any".to_string()),
            Some(AllowedCores::Set(set)) if set.len() > 1 => {
                let items: Vec<String> = set.iter().map(i64::to_string).collect();
                lines.push(format!("    core {{{}}}", items.join(", ")));
            }
            _ => {
                if let Some(c) = task.placement.core {
                    lines.push(format!("    core {c}"));
                }
            }
        }
        if !task.locks.is_empty() {
            lines.push(format!("    locks {}", task.locks.join(", ")));
        }

        let is_pending = matches!(task.timing, TimingSource::Pending { .. })
            && task.segments.iter().all(|s| s.min.is_none() || s.max.is_none());
        if is_pending {
            if let TimingSource::Pending {
                runs,
                timeout,
                artifact,
            } = &task.timing
            {
                let mut meta = Vec::new();
                meta.push(format!("runs {}", runs.unwrap_or(10)));
                meta.push(format!("timeout {}", timeout.unwrap_or(2)));
                if let Some(art) = artifact {
                    meta.push(format!("artifact \"{art}\""));
                }
                lines.push(format!("    time measured by llm {{ {} }}", meta.join(", ")));
            }
        } else {
            let formatted_segs: Vec<String> = task
                .segments
                .iter()
                .map(|seg| {
                    let lo = seg.min.unwrap_or(0.0).floor() as i64;
                    let hi = seg.max.unwrap_or(0.0).ceil() as i64;
                    format!("[{lo}, {hi}]")
                })
                .collect();
            let interval_str = if formatted_segs.len() == 1 {
                formatted_segs[0].clone()
            } else {
                format!("[ {} ]", formatted_segs.join(", "))
            };
            let prov_str = match &task.timing {
                TimingSource::Manual {
                    provenance,
                    method,
                    artifact,
                } => {
                    if provenance == "certified" {
                        let tool = method.as_deref().unwrap_or("tool");
                        if let Some(art) = artifact {
                            format!("certified by \"{tool}\" {{ artifact \"{art}\" }}")
                        } else {
                            format!("certified by \"{tool}\"")
                        }
                    } else if provenance == "measured" {
                        "measured by llm { runs 20, timeout 5 }".to_string()
                    } else if let Some(note) = method.as_deref().filter(|s| !s.is_empty()) {
                        format!("estimated by \"{note}\"")
                    } else {
                        "estimated".to_string()
                    }
                }
                TimingSource::Elf2tdg { root, status, .. } => {
                    format!("estimated by \"elf2tdg:{root}:{status}\"")
                }
                TimingSource::Pending { runs, timeout, .. } => {
                    format!(
                        "measured by llm {{ runs {}, timeout {} }}",
                        runs.unwrap_or(10),
                        timeout.unwrap_or(2)
                    )
                }
            };
            lines.push(format!("    time {interval_str} {prov_str}"));
        }
        lines.push("  }".to_string());
        lines.push(String::new());
    }

    for task in &normalized.tasks {
        if task.activation.start {
            lines.push(format!("  start {}", rtsl_ident(&task.id)));
        }
    }
    for task in &normalized.tasks {
        if task.activation.end {
            lines.push(format!("  end {}", rtsl_ident(&task.id)));
        }
    }
    if !normalized.edges.is_empty() {
        lines.push(String::new());
    }
    for dep in &normalized.edges {
        if dep.sources.is_empty() || dep.targets.is_empty() {
            continue;
        }
        let fmt_side = |items: &[String], kind: &str, multi_brace: bool| -> String {
            let ids: Vec<String> = items.iter().map(|s| rtsl_ident(s)).collect();
            if ids.len() == 1 {
                ids[0].clone()
            } else if kind == "alt" || !multi_brace {
                ids.join(" | ")
            } else {
                format!("{{{}}}", ids.join(", "))
            }
        };
        let lhs = fmt_side(&dep.sources, &dep.kind, dep.kind == "join");
        let rhs = fmt_side(&dep.targets, &dep.kind, dep.kind == "fork");
        lines.push(format!("  {lhs} -> {rhs}"));
    }

    lines.push("}".to_string());
    lines.join("\n")
}

pub fn to_dot(model: &SystemModel) -> String {
    let mut normalized = model.clone();
    normalize_model(&mut normalized);
    let mut lines = Vec::new();
    lines.push(format!("digraph \"{}\" {{", normalized.name));
    lines.push(format!("  cpus = {};", normalized.cores));
    lines.push(format!("  cores_per_cpu = {};", normalized.cores_per_cpu));
    lines.push(format!("  policy = \"{}\";", normalized.policy));
    lines.push(format!("  time_unit = \"{}\";", normalized.time_unit));
    lines.push(String::new());

    for task in &normalized.tasks {
        let mut attrs = Vec::new();
        attrs.push(format!("kind=\"{}\"", task.kind));
        if let Some(c) = task.placement.core {
            attrs.push(format!("core=\"{c}\""));
        }
        match &task.placement.allowed {
            Some(AllowedCores::Any(_)) => attrs.push("allowed_cores=\"any\"".to_string()),
            Some(AllowedCores::Set(set)) if !set.is_empty() => {
                let s: Vec<String> = set.iter().map(i64::to_string).collect();
                attrs.push(format!("allowed_cores=\"{}\"", s.join(",")));
            }
            _ => {}
        }
        if let Some(p) = task.priority {
            attrs.push(format!("prio=\"{p}\""));
        }
        if let Some(per) = task.activation.period {
            attrs.push(format!("period=\"{}\"", per.round() as i64));
        }
        if let Some(dl) = task.deadline {
            attrs.push(format!("deadline=\"{}\"", dl.round() as i64));
        }
        if !task.locks.is_empty() {
            attrs.push(format!("locks=\"{}\"", task.locks.join(",")));
        }
        let seg_text: Vec<String> = task
            .segments
            .iter()
            .filter_map(|s| Some(format!("{},{}", s.min? as i64, s.max? as i64)))
            .collect();
        if !seg_text.is_empty() {
            attrs.push(format!("time=\"{}\"", seg_text.join("; ")));
        }
        if task.activation.start {
            attrs.push("start=\"true\"".to_string());
        }
        if task.activation.end {
            attrs.push("end=\"true\"".to_string());
        }
        lines.push(format!("  \"{}\" [{}];", task.id, attrs.join(", ")));
    }

    if !normalized.edges.is_empty() {
        lines.push(String::new());
    }
    for dep in &normalized.edges {
        if dep.kind == "join" && dep.sources.len() > 1 && !dep.targets.is_empty() {
            let sync = dep
                .sync_node_id
                .clone()
                .unwrap_or_else(|| format!("__join_{}", dep.id));
            lines.push(format!("  \"{sync}\" [kind=\"join\", shape=\"diamond\"];"));
            for src in &dep.sources {
                lines.push(format!("  \"{src}\" -> \"{sync}\";"));
            }
            lines.push(format!("  \"{sync}\" -> \"{}\";", dep.targets[0]));
        } else {
            for src in &dep.sources {
                for dst in &dep.targets {
                    let mut edge_attrs = Vec::new();
                    if dep.kind == "alt" {
                        edge_attrs.push("kind=\"alt\"".to_string());
                    }
                    if let Some(lbl) = dep.label.as_deref().filter(|s| !s.is_empty()) {
                        edge_attrs.push(format!("label=\"{lbl}\""));
                    }
                    if edge_attrs.is_empty() {
                        lines.push(format!("  \"{src}\" -> \"{dst}\";"));
                    } else {
                        lines.push(format!(
                            "  \"{src}\" -> \"{dst}\" [{}];",
                            edge_attrs.join(", ")
                        ));
                    }
                }
            }
        }
    }
    lines.push("}".to_string());
    lines.join("\n")
}

// ---------------------------------------------------------------------------
// Validation & Describe & Materialization
// ---------------------------------------------------------------------------

fn map_diagnostic_subject(
    subject: Option<&str>,
    message: &str,
    known_tasks: &BTreeSet<String>,
) -> (Option<String>, Option<String>) {
    if let Some(sub) = subject {
        let parts: Vec<&str> = sub.split(':').collect();
        if parts.len() >= 2 && (parts[0] == "task" || parts[0] == "node") {
            let task_id = Some(parts[1].to_string());
            let field = parts.get(2).map(|f| f.to_string());
            return (task_id, field);
        }
    }
    for task_id in known_tasks {
        if message.contains(&format!("`{task_id}`"))
            || message.contains(&format!("'{task_id}'"))
            || message.contains(&format!("task {task_id}"))
        {
            return (Some(task_id.clone()), None);
        }
    }
    (None, None)
}

pub fn validate_model(
    model: &SystemModel,
    policy_override: Option<&str>,
) -> Result<Vec<ModelDiagnostic>, String> {
    let mut normalized = model.clone();
    normalize_model(&mut normalized);
    let effective_policy = policy_override
        .filter(|p| !p.is_empty())
        .unwrap_or(&normalized.policy);

    let mut diagnostics = Vec::new();
    let known_tasks: BTreeSet<String> = normalized.tasks.iter().map(|t| t.id.clone()).collect();
    let mut seen_ids = BTreeSet::new();

    for task in &normalized.tasks {
        if !seen_ids.insert(task.id.clone()) {
            diagnostics.push(ModelDiagnostic {
                code: "E-VAL-201".to_string(),
                severity: "error".to_string(),
                message: format!("Duplicate task identifier `{}`.", task.id),
                task_id: Some(task.id.clone()),
                field: Some("id".to_string()),
                fix: Some("Rename one of the duplicate tasks.".to_string()),
            });
        }
        if task.id.contains("__") {
            diagnostics.push(ModelDiagnostic {
                code: "E-VAL-202".to_string(),
                severity: "error".to_string(),
                message: format!("Task `{}` contains `__` (reserved for sync nodes).", task.id),
                task_id: Some(task.id.clone()),
                field: Some("id".to_string()),
                fix: Some("Replace double underscores with a single underscore.".to_string()),
            });
        }
        if task.kind == "interrupt" {
            diagnostics.push(ModelDiagnostic {
                code: "E-UNS-005".to_string(),
                severity: "hint".to_string(),
                message: format!(
                    "Task `{}` is marked `interrupt`: PTPN currently lowers it without hardware IRQ preemption semantics.",
                    task.id
                ),
                task_id: Some(task.id.clone()),
                field: Some("kind".to_string()),
                fix: None,
            });
        }
        if task.kind == "periodic" && task.activation.period.unwrap_or(0.0) <= 0.0 {
            diagnostics.push(ModelDiagnostic {
                code: "E-VAL-206".to_string(),
                severity: "error".to_string(),
                message: format!("Periodic task `{}` requires a positive period.", task.id),
                task_id: Some(task.id.clone()),
                field: Some("period".to_string()),
                fix: Some("Enter a positive period value.".to_string()),
            });
        }
        if task.kind == "sporadic" && task.activation.mit.unwrap_or(0.0) <= 0.0 {
            diagnostics.push(ModelDiagnostic {
                code: "E-VAL-207".to_string(),
                severity: "error".to_string(),
                message: format!(
                    "Sporadic task `{}` requires a positive minimum inter-arrival time (MIT).",
                    task.id
                ),
                task_id: Some(task.id.clone()),
                field: Some("mit".to_string()),
                fix: Some("Enter a positive minimum inter-arrival value.".to_string()),
            });
        }
        if let Some(offset) = task.activation.offset {
            if offset < 0.0 {
                diagnostics.push(ModelDiagnostic {
                    code: "E-VAL-027".to_string(),
                    severity: "error".to_string(),
                    message: format!("Task `{}` release offset must be >= 0.", task.id),
                    task_id: Some(task.id.clone()),
                    field: Some("offset".to_string()),
                    fix: Some("Set offset to 0 or a positive value.".to_string()),
                });
            }
        }
        if let Some(jitter) = task.activation.jitter {
            if jitter < 0.0 {
                diagnostics.push(ModelDiagnostic {
                    code: "E-VAL-027".to_string(),
                    severity: "error".to_string(),
                    message: format!("Task `{}` release jitter must be >= 0.", task.id),
                    task_id: Some(task.id.clone()),
                    field: Some("jitter".to_string()),
                    fix: Some("Set jitter to 0 or a positive value.".to_string()),
                });
            }
        }
        if let Some(AllowedCores::Any(_)) = &task.placement.allowed {
            diagnostics.push(ModelDiagnostic {
                code: "E-VAL-218".to_string(),
                severity: "warning".to_string(),
                message: format!(
                    "Task `{}` uses `core any`: run core-allocation search (`Explore Allocations`) to bind concrete cores before verification.",
                    task.id
                ),
                task_id: Some(task.id.clone()),
                field: Some("core".to_string()),
                fix: Some("Select a concrete core or run Explore Allocations.".to_string()),
            });
        }
        if let Some(c) = task.placement.core {
            if c < 0 || c >= normalized.cores as i64 {
                diagnostics.push(ModelDiagnostic {
                    code: "E-VAL-209".to_string(),
                    severity: "error".to_string(),
                    message: format!(
                        "Task `{}` core `{c}` is outside valid range `0..{}`.",
                        task.id,
                        normalized.cores.saturating_sub(1)
                    ),
                    task_id: Some(task.id.clone()),
                    field: Some("core".to_string()),
                    fix: Some("Assign a core index within `0..cores-1`.".to_string()),
                });
            }
        }
        for lock in &task.locks {
            let explicit_kind = normalized
                .locks
                .iter()
                .find(|l| &l.id == lock)
                .map(|l| l.kind.as_str());
            let valid_kind = matches!(explicit_kind, Some("mutex" | "spin"))
                || lock.starts_with("mutex")
                || lock.starts_with("spin");
            if !valid_kind {
                diagnostics.push(ModelDiagnostic {
                    code: "E-VAL-014".to_string(),
                    severity: "error".to_string(),
                    message: format!(
                        "Lock `{lock}` on task `{}` must start with `mutex` or `spin`, or be declared with kind `mutex`/`spin`.",
                        task.id
                    ),
                    task_id: Some(task.id.clone()),
                    field: Some("locks".to_string()),
                    fix: Some("Rename lock with `mutex_` / `spin_` prefix or declare its resource kind.".to_string()),
                });
            }
        }

        // Check segments & pending
        for seg in &task.segments {
            match (seg.min, seg.max) {
                (None, _) | (_, None) => {
                    diagnostics.push(ModelDiagnostic {
                        code: "E-VAL-213".to_string(),
                        severity: "error".to_string(),
                        message: format!(
                            "Task `{}` segment `{}` has pending timing intervals.",
                            task.id, seg.label
                        ),
                        task_id: Some(task.id.clone()),
                        field: Some("segments".to_string()),
                        fix: Some("Fill `[min, max]` bounds in the task inspector.".to_string()),
                    });
                }
                (Some(lo), Some(hi)) if lo < 0.0 || hi < lo => {
                    diagnostics.push(ModelDiagnostic {
                        code: "E-VAL-212".to_string(),
                        severity: "error".to_string(),
                        message: format!(
                            "Task `{}` segment `{}` must satisfy `0 <= min <= max` (got `[{lo}, {hi}]`).",
                            task.id, seg.label
                        ),
                        task_id: Some(task.id.clone()),
                        field: Some("segments".to_string()),
                        fix: Some("Ensure `min <= max` and both are non-negative.".to_string()),
                    });
                }
                (Some(lo), Some(hi)) if effective_policy == "llf" && (hi - lo).abs() > f64::EPSILON => {
                    diagnostics.push(ModelDiagnostic {
                        code: "E-UNS-001".to_string(),
                        severity: "error".to_string(),
                        message: format!(
                            "LLF policy requires deterministic execution segments (`min == max`) on task `{}`.",
                            task.id
                        ),
                        task_id: Some(task.id.clone()),
                        field: Some("segments".to_string()),
                        fix: Some("Set `min = max` or select another scheduling policy.".to_string()),
                    });
                }
                _ => {}
            }
        }

        // Binary-sourced warnings (Decision 4: allow unsplit locks with explicit warning)
        if let TimingSource::Elf2tdg {
            status,
            split,
            root,
            ..
        } = &task.timing
        {
            if !task.locks.is_empty() && split == "whole" {
                diagnostics.push(ModelDiagnostic {
                    code: "W-ELF-LOCK-SPLIT".to_string(),
                    severity: "warning".to_string(),
                    message: format!(
                        "Task `{}` (from ELF root `{root}`) holds lock(s) `{}` with unsplit timing (`split: whole`); critical-section duration defaults to 0 cycles and is optimistic for PIP/PCP/SRP blocking.",
                        task.id,
                        task.locks.join(", ")
                    ),
                    task_id: Some(task.id.clone()),
                    field: Some("segments".to_string()),
                    fix: Some("Manually refine pre/critical/post cycle bounds in the inspector if analyzing lock contention.".to_string()),
                });
            }
            if status != "bounded" {
                diagnostics.push(ModelDiagnostic {
                    code: "W-ELF-PARTIAL".to_string(),
                    severity: "warning".to_string(),
                    message: format!(
                        "Task `{}` uses `{status}` static timing from ELF root `{root}` (not a certified upper bound).",
                        task.id
                    ),
                    task_id: Some(task.id.clone()),
                    field: Some("timing".to_string()),
                    fix: Some("Supply loop bounds / board profile in Firmware Hardware Config for bounded WCET.".to_string()),
                });
            }
        }

        if matches!(effective_policy, "edf" | "fifo" | "llf") && !task.locks.is_empty() {
            diagnostics.push(ModelDiagnostic {
                code: "E-UNS-001".to_string(),
                severity: "error".to_string(),
                message: format!(
                    "Policy `{effective_policy}` does not allow locks on task `{}`.",
                    task.id
                ),
                task_id: Some(task.id.clone()),
                field: Some("locks".to_string()),
                fix: Some("Remove locks or use `fixed` / `pip` / `pcp` / `srp`.".to_string()),
            });
        }
        if matches!(effective_policy, "edf" | "llf") {
            let has_deadline = task.deadline.unwrap_or(0.0) > 0.0
                || (task.kind == "periodic" && task.activation.period.unwrap_or(0.0) > 0.0);
            if !has_deadline {
                diagnostics.push(ModelDiagnostic {
                    code: "E-UNS-001".to_string(),
                    severity: "error".to_string(),
                    message: format!(
                        "Policy `{effective_policy}` requires a positive deadline (or period) on task `{}`.",
                        task.id
                    ),
                    task_id: Some(task.id.clone()),
                    field: Some("deadline".to_string()),
                    fix: Some("Set a positive relative deadline.".to_string()),
                });
            }
        }
    }

    if matches!(effective_policy, "fifo" | "llf") && !normalized.edges.is_empty() {
        diagnostics.push(ModelDiagnostic {
            code: "E-UNS-001".to_string(),
            severity: "error".to_string(),
            message: format!(
                "Policy `{effective_policy}` supports independent tasks only (dependency edges are not supported)."
            ),
            task_id: None,
            field: Some("edges".to_string()),
            fix: Some("Remove dependency edges or switch to a fixed/priority/EDF policy.".to_string()),
        });
    }

    let mut seen_chain_ids = BTreeSet::new();
    for chain in &normalized.chains {
        if chain.id.trim().is_empty() || !seen_chain_ids.insert(chain.id.clone()) {
            diagnostics.push(ModelDiagnostic {
                code: "E-VAL-004".to_string(),
                severity: "error".to_string(),
                message: format!("Duplicate or empty end-to-end chain ID `{}`.", chain.id),
                task_id: None,
                field: Some("chains".to_string()),
                fix: Some("Assign a unique non-empty ID to each chain.".to_string()),
            });
        }
        if chain.tasks.is_empty() {
            diagnostics.push(ModelDiagnostic {
                code: "E-VAL-033".to_string(),
                severity: "error".to_string(),
                message: format!("End-to-end chain `{}` has no tasks.", chain.id),
                task_id: None,
                field: Some("chains".to_string()),
                fix: Some("Add at least one task to the chain.".to_string()),
            });
        }
        for tname in &chain.tasks {
            if !known_tasks.contains(tname) {
                diagnostics.push(ModelDiagnostic {
                    code: "E-VAL-020".to_string(),
                    severity: "error".to_string(),
                    message: format!("Chain `{}` references unknown task `{tname}`.", chain.id),
                    task_id: None,
                    field: Some("chains".to_string()),
                    fix: Some("Reference existing task IDs in the chain.".to_string()),
                });
            }
        }
        if let Some(dl) = chain.deadline {
            if dl < 0.0 {
                diagnostics.push(ModelDiagnostic {
                    code: "E-VAL-007".to_string(),
                    severity: "error".to_string(),
                    message: format!("Chain `{}` deadline must be >= 0.", chain.id),
                    task_id: None,
                    field: Some("chains".to_string()),
                    fix: Some("Set a non-negative chain deadline.".to_string()),
                });
            }
        }
    }

    // Run engine validation via TDG JSON (`ptpn check` when pending timings exist, else `ptpn analyze --no-analysis`).
    let has_pending = normalized
        .tasks
        .iter()
        .any(|t| t.segments.iter().any(|s| s.min.is_none() || s.max.is_none()));
    let has_any_core = normalized
        .tasks
        .iter()
        .any(|t| matches!(t.placement.allowed, Some(AllowedCores::Any(_))));

    if !has_any_core {
        if let (Some(cli_path), Ok(tdg_value), Ok(dir)) = (
            cli::resolve_cli(),
            to_tdg_json_with_options(&normalized, false, has_pending),
            cli::artifact_directory(),
        ) {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let temp_path = dir.join(format!("validate-{}-{stamp}.tdg.json", std::process::id()));
            if std::fs::write(&temp_path, serde_json::to_string_pretty(&tdg_value).unwrap_or_default()).is_ok() {
                let mut cmd = crate::engine::hidden_command(&cli_path);
                if has_pending {
                    cmd.arg("check")
                        .arg("-f")
                        .arg(&temp_path)
                        .arg("--diagnostics")
                        .arg("json");
                } else {
                    cmd.arg("analyze")
                        .arg("-f")
                        .arg(&temp_path)
                        .arg("--no-analysis")
                        .arg("--diagnostics")
                        .arg("json");
                    if !effective_policy.is_empty() {
                        cmd.arg("--policy").arg(effective_policy);
                    }
                }
                cmd.env("PATH", cli::augmented_path(&cli_path));
                if let Ok(output) = cmd.output() {
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    if let Some(start) = stdout.find('{') {
                        if let Ok(env_json) = serde_json::from_str::<Value>(&stdout[start..]) {
                            if let Some(items) = env_json.get("diagnostics").and_then(Value::as_array) {
                                for item in items {
                                    let code = item
                                        .get("code")
                                        .and_then(Value::as_str)
                                        .unwrap_or("E-ENG")
                                        .to_string();
                                    let message = item
                                        .get("message")
                                        .and_then(Value::as_str)
                                        .unwrap_or("")
                                        .to_string();
                                    let severity = item
                                        .get("severity")
                                        .and_then(Value::as_str)
                                        .unwrap_or("error")
                                        .to_ascii_lowercase();
                                    let subject = item.get("subject").and_then(Value::as_str);
                                    let (task_id, field) =
                                        map_diagnostic_subject(subject, &message, &known_tasks);
                                    let already = diagnostics.iter().any(|d| {
                                        d.code == code && d.task_id == task_id && !d.message.is_empty()
                                    });
                                    if !already && !message.is_empty() {
                                        diagnostics.push(ModelDiagnostic {
                                            code,
                                            severity,
                                            message,
                                            task_id,
                                            field,
                                            fix: item
                                                .get("fix")
                                                .and_then(Value::as_str)
                                                .map(str::to_string),
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
                let _ = std::fs::remove_file(&temp_path);
            }
        }
    }

    Ok(diagnostics)
}

pub fn write_model_tdg_artifact(
    model: &SystemModel,
    expand_any_cores: bool,
    tag: &str,
) -> Result<PathBuf, String> {
    if !expand_any_cores {
        for task in &model.tasks {
            if matches!(task.placement.allowed, Some(AllowedCores::Any(_))) {
                return Err(format!(
                    "Task `{}` uses `core any`. Choose a concrete core or run Explore Allocations first.",
                    task.id
                ));
            }
        }
    }
    let tdg = to_tdg_json(model, expand_any_cores)?;
    let dir = cli::artifact_directory()?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let safe_name: String = model
        .name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    let path = dir.join(format!(
        "{}-{tag}-{}-{stamp}.tdg.json",
        if safe_name.is_empty() { "model" } else { &safe_name },
        std::process::id()
    ));
    let encoded = serde_json::to_string_pretty(&tdg)
        .map_err(|e| format!("cannot serialize TDG JSON: {e}"))?;
    std::fs::write(&path, encoded)
        .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok(path)
}

pub fn compute_rm_dm_priorities(model: &SystemModel, policy: &str) -> HashMap<String, i64> {
    let mut map = HashMap::new();
    if policy != "rm" && policy != "dm" {
        return map;
    }
    let mut keyed: Vec<(String, f64)> = model
        .tasks
        .iter()
        .map(|t| {
            let key = if policy == "dm" {
                t.deadline
                    .filter(|&d| d > 0.0)
                    .or(t.activation.period)
                    .unwrap_or(f64::INFINITY)
            } else {
                t.activation.period.unwrap_or(f64::INFINITY)
            };
            (t.id.clone(), key)
        })
        .collect();
    // Shorter period/deadline gets higher numeric priority
    keyed.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    let total = keyed.len() as i64;
    for (rank, (id, _)) in keyed.into_iter().enumerate() {
        map.insert(id, 100 + (total - rank as i64));
    }
    map
}

pub fn describe_system_model(
    model: &SystemModel,
    policy: Option<&str>,
    tie: Option<&str>,
) -> Result<ModelDescription, String> {
    let effective_policy = policy
        .filter(|p| !p.is_empty())
        .unwrap_or(&model.policy);
    let mut computed_priorities = compute_rm_dm_priorities(model, effective_policy);

    let cli_path = cli::resolve_cli()
        .ok_or_else(|| "ptpn CLI not found; build it with `just engines`.".to_string())?;
    let dir = cli::artifact_directory()?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temp_tdg = dir.join(format!("inspect-{}-{stamp}.tdg.json", std::process::id()));
    let tdg_value = to_tdg_json_with_options(model, true, true)?;
    let tdg_text = serde_json::to_string_pretty(&tdg_value)
        .map_err(|e| format!("cannot serialize TDG JSON: {e}"))?;
    std::fs::write(&temp_tdg, tdg_text)
        .map_err(|e| format!("cannot write temporary TDG JSON: {e}"))?;

    let mut cmd = crate::engine::hidden_command(&cli_path);
    cmd.arg("inspect")
        .arg("-f")
        .arg(&temp_tdg)
        .arg("--diagnostics")
        .arg("json")
        .env("PATH", cli::augmented_path(&cli_path));
    if !effective_policy.is_empty() {
        cmd.arg("--policy").arg(effective_policy);
    }
    if let Some(t) = tie.filter(|s| !s.is_empty()) {
        cmd.arg("--tie").arg(t);
    }
    let output = cmd
        .output()
        .map_err(|e| format!("failed to run ptpn inspect: {e}"))?;
    let _ = std::fs::remove_file(&temp_tdg);

    let stdout = String::from_utf8_lossy(&output.stdout);
    let description = if let Some(start) = stdout.find('{') {
        if let Ok(env_json) = serde_json::from_str::<Value>(&stdout[start..]) {
            env_json
                .pointer("/result/description")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string()
        } else {
            String::new()
        }
    } else {
        String::new()
    };

    // Parse exact priorities reported by `ptpn inspect` if present (`priority <N>` or `priority=<N>`)
    let prio_re = Regex::new(r"(?m)^\s*(?:task\s+)?([A-Za-z_][A-Za-z0-9_]*)\b.*?priority[=:\s]+(-?\d+)").unwrap();
    for cap in prio_re.captures_iter(&description) {
        if let (Some(id), Some(p)) = (
            cap.get(1).map(|m| m.as_str()),
            cap.get(2).and_then(|m| m.as_str().parse::<i64>().ok()),
        ) {
            if model.tasks.iter().any(|t| t.id == id) {
                computed_priorities.insert(id.to_string(), p);
            }
        }
    }

    Ok(ModelDescription {
        description,
        computed_priorities,
    })
}

/// Fill pending timing segments (`[min, max]` pairs per task) in a model file and
/// write a complete TDG JSON artifact in `artifact_directory()`.
pub fn fill_timings_in_file(path: &Path, values: &Value) -> Result<(PathBuf, usize, usize), String> {
    let mut model = import_file(path)?;
    let map = values
        .as_object()
        .ok_or_else(|| "timing values payload must be a JSON object".to_string())?;

    let mut filled = 0usize;
    for task in &mut model.tasks {
        let Some(entries) = map.get(&task.id).and_then(Value::as_array) else {
            continue;
        };
        if entries.len() != task.segments.len() {
            return Err(format!(
                "task `{}` expects {} timing interval(s), got {}",
                task.id,
                task.segments.len(),
                entries.len()
            ));
        }
        for (idx, seg) in task.segments.iter_mut().enumerate() {
            let pair = entries[idx].as_array().ok_or_else(|| {
                format!("task `{}` segment {idx} must be a [min, max] pair", task.id)
            })?;
            if pair.len() < 2 {
                return Err(format!(
                    "task `{}` segment {idx} must have [min, max]",
                    task.id
                ));
            }
            let min = pair[0].as_f64().ok_or_else(|| {
                format!("task `{}` segment {idx} min must be a number", task.id)
            })?;
            let max = pair[1].as_f64().ok_or_else(|| {
                format!("task `{}` segment {idx} max must be a number", task.id)
            })?;
            seg.min = Some(min);
            seg.max = Some(max);
        }
        task.timing = TimingSource::Manual {
            provenance: "measured".to_string(),
            method: Some("filled".to_string()),
            artifact: None,
        };
        filled += 1;
    }

    let remaining_pending = model
        .tasks
        .iter()
        .filter(|t| t.segments.iter().any(|s| s.min.is_none() || s.max.is_none()))
        .count();

    let dir = cli::artifact_directory()?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let stem = path
        .file_stem()
        .and_then(|v| v.to_str())
        .unwrap_or("model");
    let filled_path = dir.join(format!("{stem}.filled-{stamp}.tdg.json"));
    let tdg_val = to_tdg_json_with_options(&model, false, remaining_pending > 0)?;
    let encoded = serde_json::to_string_pretty(&tdg_val)
        .map_err(|e| format!("cannot serialize filled TDG JSON: {e}"))?;
    std::fs::write(&filled_path, encoded)
        .map_err(|e| format!("cannot write {}: {e}", filled_path.display()))?;

    Ok((filled_path, filled, remaining_pending))
}

// ---------------------------------------------------------------------------
// Interactive Model Editing, Local Validation, Model Diff & ELF Timing Refresh
// ---------------------------------------------------------------------------

/// Create a starter 2-core real-time system model matching the desktop "New Blank Model" action.
pub fn create_blank_model(name: &str) -> SystemModel {
    let mut model = SystemModel {
        name: if name.trim().is_empty() {
            "realtime_app".to_string()
        } else {
            name.trim().to_string()
        },
        cores: 2,
        cores_per_cpu: 1,
        time_unit: "ms".to_string(),
        policy: "fixed_prior_with_resume".to_string(),
        task_place_capacity: 1,
        tasks: vec![
            TaskSpec {
                id: "sensor".to_string(),
                kind: "periodic".to_string(),
                activation: TaskActivation {
                    period: Some(100.0),
                    start: true,
                    ..Default::default()
                },
                deadline: Some(100.0),
                placement: TaskPlacement {
                    core: Some(0),
                    allowed: None,
                },
                priority: Some(110),
                segments: vec![TimingSegment {
                    min: Some(2.0),
                    max: Some(3.0),
                    label: "exec".to_string(),
                    ..Default::default()
                }],
                timing: TimingSource::Manual {
                    provenance: "estimated".to_string(),
                    method: Some("starter".to_string()),
                    artifact: None,
                },
                ..Default::default()
            },
            TaskSpec {
                id: "control".to_string(),
                kind: "aperiodic".to_string(),
                activation: TaskActivation {
                    end: true,
                    ..Default::default()
                },
                deadline: Some(100.0),
                placement: TaskPlacement {
                    core: Some(1),
                    allowed: None,
                },
                priority: Some(100),
                segments: vec![TimingSegment {
                    min: Some(3.0),
                    max: Some(5.0),
                    label: "exec".to_string(),
                    ..Default::default()
                }],
                timing: TimingSource::Manual {
                    provenance: "estimated".to_string(),
                    method: Some("starter".to_string()),
                    artifact: None,
                },
                ..Default::default()
            },
        ],
        edges: vec![DependencySpec {
            id: "dep_1".to_string(),
            kind: "seq".to_string(),
            sources: vec!["sensor".to_string()],
            targets: vec!["control".to_string()],
            ..Default::default()
        }],
        origin: ModelOrigin {
            kind: "new".to_string(),
            path: String::new(),
            sha256: None,
        },
        ..Default::default()
    };
    normalize_model(&mut model);
    model
}

/// Rename a task and cascade the rename through all dependencies, chains, and IRQs.
pub fn rename_task_cascade(model: &mut SystemModel, old_id: &str, new_id: &str) -> bool {
    let trimmed = new_id.trim();
    if trimmed.is_empty() || trimmed == old_id {
        return false;
    }
    if model.tasks.iter().any(|t| t.id == trimmed) {
        return false;
    }
    let Some(task) = model.tasks.iter_mut().find(|t| t.id == old_id) else {
        return false;
    };
    task.id = trimmed.to_string();
    for edge in &mut model.edges {
        for s in &mut edge.sources {
            if s == old_id {
                *s = trimmed.to_string();
            }
        }
        for t in &mut edge.targets {
            if t == old_id {
                *t = trimmed.to_string();
            }
        }
    }
    for chain in &mut model.chains {
        for t in &mut chain.tasks {
            if t == old_id {
                *t = trimmed.to_string();
            }
        }
    }
    for irq in &mut model.interrupts {
        if irq.task_id.as_deref() == Some(old_id) {
            irq.task_id = Some(trimmed.to_string());
        }
    }
    true
}

/// Delete one or more tasks and prune dangling dependency endpoints and chain references.
pub fn delete_tasks_cascade(model: &mut SystemModel, ids: &[String]) {
    let drop_set: BTreeSet<&str> = ids.iter().map(String::as_str).collect();
    model.tasks.retain(|t| !drop_set.contains(t.id.as_str()));
    for edge in &mut model.edges {
        edge.sources.retain(|s| !drop_set.contains(s.as_str()));
        edge.targets.retain(|t| !drop_set.contains(t.as_str()));
    }
    model
        .edges
        .retain(|e| !e.sources.is_empty() && !e.targets.is_empty());
    for chain in &mut model.chains {
        chain.tasks.retain(|t| !drop_set.contains(t.as_str()));
    }
    model.chains.retain(|c| c.tasks.len() >= 2);
}

/// Delete a shared lock and re-normalize every task that referenced it (`2*L + 1` segments).
pub fn delete_lock_cascade(model: &mut SystemModel, lock_id: &str) {
    model.locks.retain(|l| l.id != lock_id);
    for task in &mut model.tasks {
        let before = task.locks.len();
        task.locks.retain(|l| l != lock_id);
        if task.locks.len() != before {
            normalize_task_segments(task);
        }
    }
}

/// Apply a core assignment map (`task_id -> core_idx`) produced by `ptpn allocate`.
pub fn apply_core_allocation(model: &mut SystemModel, assignment: &HashMap<String, i64>) -> usize {
    let mut updated = 0usize;
    let max_core = (model.cores.max(1) - 1) as i64;
    for task in &mut model.tasks {
        if let Some(&core) = assignment.get(&task.id) {
            task.placement.core = Some(core.clamp(0, max_core));
            task.placement.allowed = None;
            updated += 1;
        }
    }
    updated
}

/// Refresh ELF-sourced cycle bounds in an existing `SystemModel` without overwriting
/// user-edited periods, deadlines, cores, or priorities.
pub fn refresh_elf_timings_in_model(
    model: &mut SystemModel,
    candidates: &crate::binary::ElfSystemCandidates,
) -> usize {
    let mut updated = 0usize;
    for task in &mut model.tasks {
        let matched_root = match &task.timing {
            TimingSource::Elf2tdg {
                root, function_id, ..
            } => candidates.tasks.iter().find(|r| {
                r.name == *root
                    || function_id.as_deref() == Some(r.function_id.as_str())
                    || r.id == task.id
            }),
            _ => None,
        };
        if let Some(r) = matched_root {
            let wcet = r.wcet_cycles.max(1.0);
            let bcet = r.bcet_cycles.unwrap_or(wcet).clamp(1.0, wcet);
            let mut is_whole = false;
            if let TimingSource::Elf2tdg {
                bcet_cycles,
                wcet_cycles,
                frequency_hz,
                status,
                split,
                artifact_sha256,
                ..
            } = &mut task.timing
            {
                *bcet_cycles = Some(bcet);
                *wcet_cycles = wcet;
                *frequency_hz = candidates.frequency_hz;
                *status = r.status.clone();
                *artifact_sha256 = candidates.profile_sha256.clone();
                is_whole = split == "whole";
            }
            if is_whole && !task.segments.is_empty() {
                task.segments[0].min = Some(bcet);
                task.segments[0].max = Some(wcet);
            }
            updated += 1;
        }
    }
    updated
}

/// Fast synchronous client-side validation rules mirroring `src/model/validate.ts`.
pub fn validate_model_local(model: &SystemModel, effective_policy: &str) -> Vec<ModelDiagnostic> {
    let policy = if effective_policy.trim().is_empty() {
        model.policy.as_str()
    } else {
        effective_policy
    };
    let mut out = Vec::new();
    let mut seen_ids: BTreeSet<&str> = BTreeSet::new();
    let id_re = Regex::new(r"^[A-Za-z_][A-Za-z0-9_]*$").expect("id regex");
    let forbids_locks = matches!(policy, "edf" | "fifo" | "llf");
    let forbids_deps = matches!(policy, "fifo" | "llf");
    let requires_deadline = matches!(policy, "dm" | "edf" | "llf");

    for task in &model.tasks {
        let tid = Some(task.id.clone());
        if task.id.trim().is_empty() {
            out.push(ModelDiagnostic {
                code: "E-VAL-200".into(),
                severity: "error".into(),
                message: "Task ID cannot be empty.".into(),
                task_id: tid.clone(),
                field: Some("id".into()),
                fix: Some("Assign a non-empty identifier.".into()),
            });
        } else {
            if !seen_ids.insert(task.id.as_str()) {
                out.push(ModelDiagnostic {
                    code: "E-VAL-201".into(),
                    severity: "error".into(),
                    message: format!("Duplicate task ID `{}`.", task.id),
                    task_id: tid.clone(),
                    field: Some("id".into()),
                    fix: Some("Rename one of the duplicate tasks.".into()),
                });
            }
            if task.id.contains("__") {
                out.push(ModelDiagnostic {
                    code: "E-VAL-202".into(),
                    severity: "error".into(),
                    message: format!("Task ID `{}` contains reserved `__` sequence.", task.id),
                    task_id: tid.clone(),
                    field: Some("id".into()),
                    fix: Some("Replace `__` with a single underscore.".into()),
                });
            }
            if !id_re.is_match(&task.id) {
                out.push(ModelDiagnostic {
                    code: "E-SYN-101".into(),
                    severity: "error".into(),
                    message: format!("Task ID `{}` must be a valid identifier.", task.id),
                    task_id: tid.clone(),
                    field: Some("id".into()),
                    fix: Some("Use letters, digits, and underscores only.".into()),
                });
            }
        }

        if task.kind == "periodic" && task.activation.period.unwrap_or(0.0) <= 0.0 {
            out.push(ModelDiagnostic {
                code: "E-VAL-206".into(),
                severity: "error".into(),
                message: format!("Periodic task `{}` requires a positive period.", task.id),
                task_id: tid.clone(),
                field: Some("period".into()),
                fix: Some("Set period > 0.".into()),
            });
        }
        if task.kind == "sporadic" && task.activation.mit.unwrap_or(0.0) <= 0.0 {
            out.push(ModelDiagnostic {
                code: "E-VAL-207".into(),
                severity: "error".into(),
                message: format!("Sporadic task `{}` requires a positive minimum inter-arrival time (MIT).", task.id),
                task_id: tid.clone(),
                field: Some("mit".into()),
                fix: Some("Set MIT > 0.".into()),
            });
        }
        if let Some(d) = task.deadline {
            if d < 0.0 {
                out.push(ModelDiagnostic {
                    code: "E-VAL-208".into(),
                    severity: "error".into(),
                    message: format!("Task `{}` has a negative deadline ({d}).", task.id),
                    task_id: tid.clone(),
                    field: Some("deadline".into()),
                    fix: Some("Set deadline >= 0.".into()),
                });
            }
        } else if requires_deadline {
            out.push(ModelDiagnostic {
                code: "E-UNS-001".into(),
                severity: "error".into(),
                message: format!("Policy `{policy}` requires a relative deadline on task `{}`.", task.id),
                task_id: tid.clone(),
                field: Some("deadline".into()),
                fix: Some("Set a positive relative deadline.".into()),
            });
        }

        if matches!(&task.placement.allowed, Some(AllowedCores::Any(_))) {
            out.push(ModelDiagnostic {
                code: "E-VAL-218".into(),
                severity: "warning".into(),
                message: format!(
                    "Task `{}` uses `core any`; run Core Allocation before verification.",
                    task.id
                ),
                task_id: tid.clone(),
                field: Some("placement".into()),
                fix: Some("Assign a fixed core or run Explore Allocations.".into()),
            });
        } else if let Some(c) = task.placement.core {
            if c < 0 || c >= model.cores.max(1) as i64 {
                out.push(ModelDiagnostic {
                    code: "E-VAL-209".into(),
                    severity: "error".into(),
                    message: format!(
                        "Task `{}` is assigned to core {c}, out of range 0..{}.",
                        task.id,
                        model.cores.saturating_sub(1)
                    ),
                    task_id: tid.clone(),
                    field: Some("placement".into()),
                    fix: Some("Assign a valid core index or increase CPU cores.".into()),
                });
            }
        }

        if forbids_locks && !task.locks.is_empty() {
            out.push(ModelDiagnostic {
                code: "E-UNS-001".into(),
                severity: "error".into(),
                message: format!(
                    "Policy `{policy}` does not support shared locks on task `{}`.",
                    task.id
                ),
                task_id: tid.clone(),
                field: Some("locks".into()),
                fix: Some("Remove locks or switch to PIP / PCP / SRP / Fixed Priority.".into()),
            });
        }

        for (si, seg) in task.segments.iter().enumerate() {
            match (seg.min, seg.max) {
                (None, _) | (_, None) => {
                    out.push(ModelDiagnostic {
                        code: "E-VAL-213".into(),
                        severity: "error".into(),
                        message: format!(
                            "Task `{}` segment #{} ({}) has pending timing bounds.",
                            task.id,
                            si + 1,
                            seg.label
                        ),
                        task_id: tid.clone(),
                        field: Some("segments".into()),
                        fix: Some("Fill min and max execution bounds in Task Inspector.".into()),
                    });
                }
                (Some(lo), Some(hi)) => {
                    if lo < 0.0 || hi < lo {
                        out.push(ModelDiagnostic {
                            code: "E-VAL-212".into(),
                            severity: "error".into(),
                            message: format!(
                                "Task `{}` segment #{} has invalid interval [{lo}, {hi}].",
                                task.id,
                                si + 1
                            ),
                            task_id: tid.clone(),
                            field: Some("segments".into()),
                            fix: Some("Ensure 0 <= min <= max.".into()),
                        });
                    }
                    if policy == "llf" && (hi - lo).abs() > 1e-9 {
                        out.push(ModelDiagnostic {
                            code: "E-UNS-001".into(),
                            severity: "error".into(),
                            message: format!(
                                "Event-driven LLF requires deterministic segments (min == max) on `{}`.",
                                task.id
                            ),
                            task_id: tid.clone(),
                            field: Some("segments".into()),
                            fix: Some("Set min == max for all segments under LLF.".into()),
                        });
                    }
                }
            }
        }

        if let TimingSource::Elf2tdg { status, split, .. } = &task.timing {
            if !task.locks.is_empty() && split == "whole" {
                out.push(ModelDiagnostic {
                    code: "W-ELF-LOCK-SPLIT".into(),
                    severity: "warning".into(),
                    message: format!(
                        "Task `{}` uses whole-task ELF timing across {} lock(s); refine segments manually.",
                        task.id,
                        task.locks.len()
                    ),
                    task_id: tid.clone(),
                    field: Some("segments".into()),
                    fix: Some("Adjust pre/critical-section/post segment bounds in Task Inspector.".into()),
                });
            }
            if status != "bounded" {
                out.push(ModelDiagnostic {
                    code: "W-ELF-PARTIAL".into(),
                    severity: "warning".into(),
                    message: format!(
                        "ELF timing bound for `{}` is `{status}` (not fully bounded).",
                        task.id
                    ),
                    task_id: tid.clone(),
                    field: Some("timing".into()),
                    fix: Some("Add loop bounds in Binary Step 1 / Step 2 and re-sync ELF cycles.".into()),
                });
            }
        }
    }

    if forbids_deps && !model.edges.is_empty() {
        out.push(ModelDiagnostic {
            code: "E-UNS-001".into(),
            severity: "error".into(),
            message: format!("Policy `{policy}` does not support DAG dependencies."),
            task_id: None,
            field: Some("edges".into()),
            fix: Some("Remove dependencies or select another scheduling policy.".into()),
        });
    }

    for edge in &model.edges {
        for ep in edge.sources.iter().chain(edge.targets.iter()) {
            if !model.tasks.iter().any(|t| t.id == *ep) {
                out.push(ModelDiagnostic {
                    code: "E-VAL-204".into(),
                    severity: "error".into(),
                    message: format!("Dependency `{}` references unknown task `{ep}`.", edge.id),
                    task_id: None,
                    field: Some("edges".into()),
                    fix: Some("Remove or update the broken dependency.".into()),
                });
            }
        }
    }

    for chain in &model.chains {
        if chain.tasks.len() < 2 {
            out.push(ModelDiagnostic {
                code: "E-VAL-033".into(),
                severity: "error".into(),
                message: format!("Chain `{}` must contain at least 2 tasks.", chain.id),
                task_id: None,
                field: Some("chains".into()),
                fix: Some("Add at least two valid task IDs to the chain.".into()),
            });
        }
        for tid in &chain.tasks {
            if !model.tasks.iter().any(|t| t.id == *tid) {
                out.push(ModelDiagnostic {
                    code: "E-VAL-004".into(),
                    severity: "error".into(),
                    message: format!("Chain `{}` references unknown task `{tid}`.", chain.id),
                    task_id: None,
                    field: Some("chains".into()),
                    fix: Some("Update chain task list.".into()),
                });
            }
        }
    }

    out
}

pub fn merge_diagnostics(
    local: Vec<ModelDiagnostic>,
    remote: Vec<ModelDiagnostic>,
) -> Vec<ModelDiagnostic> {
    let mut out = local;
    for d in remote {
        let dup = out.iter().any(|e| {
            e.code == d.code && e.task_id == d.task_id && e.message == d.message
        });
        if !dup {
            out.push(d);
        }
    }
    out
}

/// Human-readable summary of model changes between two snapshots (used in Run Comparison).
pub fn diff_system_models(prev: &SystemModel, curr: &SystemModel) -> Vec<String> {
    let mut diffs = Vec::new();
    if prev.cores != curr.cores {
        diffs.push(format!("CPU cores: {} -> {}", prev.cores, curr.cores));
    }
    if prev.policy != curr.policy {
        diffs.push(format!("Model policy: {} -> {}", prev.policy, curr.policy));
    }
    if prev.time_unit != curr.time_unit {
        diffs.push(format!("Time unit: {} -> {}", prev.time_unit, curr.time_unit));
    }
    if prev.edges.len() != curr.edges.len() {
        diffs.push(format!("Dependencies: {} -> {}", prev.edges.len(), curr.edges.len()));
    }
    let prev_map: HashMap<&str, &TaskSpec> = prev.tasks.iter().map(|t| (t.id.as_str(), t)).collect();
    let curr_map: HashMap<&str, &TaskSpec> = curr.tasks.iter().map(|t| (t.id.as_str(), t)).collect();
    for t in &curr.tasks {
        if !prev_map.contains_key(t.id.as_str()) {
            diffs.push(format!("+ Added task `{}`", t.id));
        }
    }
    for t in &prev.tasks {
        if !curr_map.contains_key(t.id.as_str()) {
            diffs.push(format!("- Removed task `{}`", t.id));
        }
    }
    for t in &curr.tasks {
        if let Some(old) = prev_map.get(t.id.as_str()) {
            let mut changes = Vec::new();
            if old.kind != t.kind {
                changes.push(format!("kind {}->{}", old.kind, t.kind));
            }
            if old.placement.core != t.placement.core {
                changes.push(format!("core {:?}->{:?}", old.placement.core, t.placement.core));
            }
            if old.priority != t.priority {
                changes.push(format!("prio {:?}->{:?}", old.priority, t.priority));
            }
            if old.activation.period != t.activation.period {
                changes.push(format!(
                    "period {:?}->{:?}",
                    old.activation.period, t.activation.period
                ));
            }
            if old.deadline != t.deadline {
                changes.push(format!("deadline {:?}->{:?}", old.deadline, t.deadline));
            }
            if old.locks != t.locks {
                changes.push(format!("locks {:?}->{:?}", old.locks, t.locks));
            }
            let old_exec: f64 = old.segments.iter().filter_map(|s| s.max).sum();
            let new_exec: f64 = t.segments.iter().filter_map(|s| s.max).sum();
            if (old_exec - new_exec).abs() > 1e-6 {
                changes.push(format!("WCET {old_exec:.1}->{new_exec:.1}"));
            }
            if !changes.is_empty() {
                diffs.push(format!("~ Task `{}`: {}", t.id, changes.join(", ")));
            }
        }
    }
    diffs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maintains_2l_plus_1_segments_when_locks_change() {
        let mut task = TaskSpec {
            id: "worker".to_string(),
            kind: "aperiodic".to_string(),
            locks: vec!["mutex1".to_string(), "spin1".to_string()],
            ..Default::default()
        };
        normalize_task_segments(&mut task);
        assert_eq!(task.segments.len(), 5);
        assert!(task.segments[2].label.contains("cs:spin1"));
    }

    #[test]
    fn parses_rtsl_with_pending_and_fork_join() {
        let source = r#"
        system demo {
          cpus 3
          cores_per_cpu 1
          time_unit ms
          policy fixed
          task sensor: periodic {
            period 100ms
            deadline 100ms
            core 0
            time [2, 3] estimated by "datasheet"
          }
          task fusion: aperiodic {
            core 1
            locks mutex1
            time measured by llm { runs 10, timeout 2 }
          }
          task logger: aperiodic {
            core 2
            time [1, 2] estimated
          }
          task display: normal {
            core 2
            time [1, 1] estimated
          }
          start sensor
          end display
          sensor -> {fusion, logger}
          {fusion, logger} -> display
        }
        "#;
        let model = from_rtsl(source, "demo").expect("parse demo.rtsl");
        assert_eq!(model.name, "demo");
        assert_eq!(model.cores, 3);
        assert_eq!(model.tasks.len(), 4);
        let fusion = model.tasks.iter().find(|t| t.id == "fusion").unwrap();
        assert_eq!(fusion.segments.len(), 3);
        assert!(fusion.segments.iter().all(|s| s.min.is_none()));
        assert!(matches!(fusion.timing, TimingSource::Pending { runs: Some(10), .. }));
        assert_eq!(model.edges.len(), 2);
        assert_eq!(model.edges[0].kind, "fork");
        assert_eq!(model.edges[1].kind, "join");
    }

    #[test]
    fn imports_quick_start_dot_and_roundtrips_tdg_json() {
        let dot = r#"
        digraph FlightCtrl {
          cpus = 2;
          policy = "pip";
          imu [kind="periodic", period=20, deadline=20, core=0, prio=120, wcet="2,4"];
          ctrl [core=1, prio=110, locks="mutex_bus", time="1,1; 2,3; 1,1"];
          act [core=1, prio=100, wcet="1,2"];
          imu -> ctrl;
          ctrl -> act;
        }
        "#;
        let model = from_dot(dot, "FlightCtrl").expect("dot import");
        assert_eq!(model.cores, 2);
        assert_eq!(model.policy, "pip");
        assert_eq!(model.tasks.len(), 3);
        assert_eq!(model.locks.len(), 1);
        assert_eq!(model.locks[0].id, "mutex_bus");

        let tdg = to_tdg_json(&model, false).expect("tdg export");
        let reimported = from_tdg_json(&tdg, "FlightCtrl").expect("tdg reimport");
        assert_eq!(reimported.tasks.len(), 3);
        let ctrl = reimported.tasks.iter().find(|t| t.id == "ctrl").unwrap();
        assert_eq!(ctrl.segments.len(), 3);
    }

    #[test]
    fn emits_warning_for_unsplit_elf_locked_task_without_blocking_export() {
        let mut model = SystemModel {
            name: "elf_sys".to_string(),
            cores: 1,
            cores_per_cpu: 1,
            time_unit: "cycles".to_string(),
            policy: "pip".to_string(),
            task_place_capacity: 1,
            tasks: vec![TaskSpec {
                id: "sensor_task".to_string(),
                kind: "periodic".to_string(),
                activation: TaskActivation {
                    period: Some(10_000.0),
                    start: true,
                    end: true,
                    ..Default::default()
                },
                deadline: Some(10_000.0),
                priority: Some(110),
                placement: TaskPlacement {
                    core: Some(0),
                    allowed: None,
                },
                locks: vec!["mutex_spi".to_string()],
                segments: Vec::new(),
                timing: TimingSource::Elf2tdg {
                    run_id: "run-1".to_string(),
                    elf_path: Some("fw.elf".to_string()),
                    root: "sensor_task".to_string(),
                    function_id: Some("fn:0x800085c".to_string()),
                    bcet_cycles: Some(42.4),
                    wcet_cycles: 87.2,
                    frequency_hz: Some(168_000_000.0),
                    status: "bounded".to_string(),
                    split: "whole".to_string(),
                    artifact_sha256: None,
                },
                irq: None,
                position: None,
                ..Default::default()
            }],
            locks: Vec::new(),
            edges: Vec::new(),
            interrupts: Vec::new(),
            core_policies: BTreeMap::new(),
            chains: Vec::new(),
            origin: ModelOrigin {
                kind: "elf".to_string(),
                path: "fw.elf".to_string(),
                sha256: None,
            },
            ..Default::default()
        };
        normalize_model(&mut model);
        assert_eq!(model.tasks[0].segments.len(), 3);
        assert_eq!(model.tasks[0].segments[0].min, Some(42.0));
        assert_eq!(model.tasks[0].segments[0].max, Some(88.0));
        assert_eq!(model.tasks[0].segments[1].max, Some(0.0));

        let diags = validate_model(&model, None).expect("validate");
        assert!(diags.iter().any(|d| d.code == "W-ELF-LOCK-SPLIT" && d.severity == "warning"));
        let tdg = to_tdg_json(&model, false).expect("export allowed with warning");
        assert_eq!(tdg["nodes"][0]["wcet_kind"], "estimated");
    }

    #[test]
    fn imports_checked_in_rtsl_json_and_dot_examples() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("repo root");
        let demo = import_file(&root.join("examples/ptpn/introduction/demo.rtsl"))
            .expect("import demo.rtsl");
        assert_eq!(demo.tasks.len(), 4);
        assert!(demo
            .tasks
            .iter()
            .any(|t| t.id == "fusion" && matches!(t.timing, TimingSource::Pending { .. })));

        let core_any = import_file(&root.join("examples/ptpn/introduction/core-any.rtsl"))
            .expect("import core-any.rtsl");
        assert!(core_any
            .tasks
            .iter()
            .any(|t| matches!(t.placement.allowed, Some(AllowedCores::Any(_)))));
        let expanded = to_tdg_json(&core_any, true).expect("expand core any for allocate");
        assert!(expanded["nodes"][0].get("allowed_cores").is_some());

        let lbench = import_file(&root.join("examples/ptpn/l-bench/pipeline-10t-2c.json"))
            .expect("import l-bench json");
        assert_eq!(lbench.tasks.len(), 10);
        assert!(!lbench.edges.is_empty());

        let dot_sample = import_file(&root.join("examples/ptpn/introduction/quickstart.dot"))
            .expect("import quickstart.dot");
        assert_eq!(dot_sample.tasks.len(), 4);
        assert_eq!(dot_sample.locks.len(), 1);
    }

    #[test]
    fn bridges_elf2tdg_candidates_into_analyzable_ptpn_model() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("repo root");
        let cfg_artifact = root
            .join("examples/elf2tdg/rust-concurrency/artifacts/cfg-analysis-main.json");
        if !cfg_artifact.is_file() {
            return;
        }
        let candidates = crate::binary::extract_system_candidates_from_artifact(
            &cfg_artifact,
            Some("rust-concurrency.elf"),
        )
        .expect("extract ELF candidates");
        assert!(!candidates.tasks.is_empty());

        let tasks: Vec<TaskSpec> = candidates
            .tasks
            .iter()
            .take(3)
            .enumerate()
            .map(|(i, c)| TaskSpec {
                id: c.id.clone(),
                kind: "periodic".to_string(),
                activation: TaskActivation {
                    period: Some(50_000.0),
                    start: true,
                    end: true,
                    ..Default::default()
                },
                deadline: Some(50_000.0),
                priority: Some(100 + i as i64),
                placement: TaskPlacement {
                    core: Some(0),
                    allowed: None,
                },
                locks: Vec::new(),
                segments: Vec::new(),
                timing: TimingSource::Elf2tdg {
                    run_id: "test-run".to_string(),
                    elf_path: Some(candidates.elf_path.clone()),
                    root: c.name.clone(),
                    function_id: Some(c.function_id.clone()),
                    bcet_cycles: c.bcet_cycles,
                    wcet_cycles: c.wcet_cycles,
                    frequency_hz: candidates.frequency_hz,
                    status: c.status.clone(),
                    split: "whole".to_string(),
                    artifact_sha256: candidates.profile_sha256.clone(),
                },
                irq: None,
                position: None,
                ..Default::default()
            })
            .collect();

        let mut model = SystemModel {
            name: "bridged_firmware".to_string(),
            cores: 1,
            cores_per_cpu: 1,
            time_unit: "cycles".to_string(),
            policy: "fixed_prior_with_resume".to_string(),
            task_place_capacity: 1,
            tasks,
            locks: Vec::new(),
            edges: Vec::new(),
            interrupts: Vec::new(),
            core_policies: BTreeMap::new(),
            chains: Vec::new(),
            origin: ModelOrigin {
                kind: "elf".to_string(),
                path: "rust-concurrency.elf".to_string(),
                sha256: None,
            },
            ..Default::default()
        };
        normalize_model(&mut model);
        let tdg = to_tdg_json(&model, false).expect("serialize bridged TDG JSON");
        assert_eq!(tdg["configuration"]["num_cpus"], 1);
        assert_eq!(tdg["nodes"].as_array().unwrap().len(), model.tasks.len());
    }

    #[test]
    fn roundtrips_v2_tdg_json_features() {
        let mut core_policies = BTreeMap::new();
        core_policies.insert("0".to_string(), "edf".to_string());
        core_policies.insert("1".to_string(), "fixed_prior_with_resume".to_string());

        let mut model = SystemModel {
            name: "v2_features".to_string(),
            cores: 2,
            cores_per_cpu: 1,
            time_unit: "ms".to_string(),
            policy: "fixed".to_string(),
            task_place_capacity: 1,
            tasks: vec![
                TaskSpec {
                    id: "sp_src".to_string(),
                    kind: "sporadic".to_string(),
                    activation: TaskActivation {
                        mit: Some(50.0),
                        offset: Some(5.0),
                        jitter: Some(2.0),
                        start: true,
                        ..Default::default()
                    },
                    deadline: Some(40.0),
                    priority: Some(10),
                    placement: TaskPlacement {
                        core: Some(0),
                        allowed: None,
                    },
                    locks: vec!["bus_lock".to_string()],
                    segments: vec![
                        TimingSegment {
                            min: Some(1.0),
                            max: Some(2.0),
                            label: "pre:bus_lock".to_string(),
                            preemptible: Some(true),
                            priority: None,
                            disable_irq: false,
                        },
                        TimingSegment {
                            min: Some(2.0),
                            max: Some(3.0),
                            label: "cs:bus_lock".to_string(),
                            preemptible: Some(false),
                            priority: Some(30),
                            disable_irq: false,
                        },
                        TimingSegment {
                            min: Some(1.0),
                            max: Some(1.0),
                            label: "tail".to_string(),
                            preemptible: None,
                            priority: None,
                            disable_irq: false,
                        },
                    ],
                    preemptible: Some(true),
                    join_policy: None,
                    ..Default::default()
                },
                TaskSpec {
                    id: "sink".to_string(),
                    kind: "normal".to_string(),
                    activation: TaskActivation {
                        end: true,
                        ..Default::default()
                    },
                    placement: TaskPlacement {
                        core: Some(1),
                        allowed: None,
                    },
                    join_policy: Some("and".to_string()),
                    segments: vec![TimingSegment {
                        min: Some(2.0),
                        max: Some(4.0),
                        label: "exec".to_string(),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            locks: vec![LockSpec {
                id: "bus_lock".to_string(),
                kind: "spin".to_string(),
                note: None,
                ..Default::default()
            }],
            edges: vec![DependencySpec {
                id: "dep_1".to_string(),
                kind: "alt".to_string(),
                sources: vec!["sp_src".to_string()],
                targets: vec!["sink".to_string()],
                ..Default::default()
            }],
            interrupts: Vec::new(),
            core_policies,
            chains: vec![ChainSpec {
                id: "c1".to_string(),
                tasks: vec!["sp_src".to_string(), "sink".to_string()],
                deadline: Some(45.0),
                semantics: None,
            }],
            origin: ModelOrigin {
                kind: "json".to_string(),
                path: String::new(),
                sha256: None,
            },
            ..Default::default()
        };
        normalize_model(&mut model);
        let diags = validate_model(&model, None).expect("validate v2");
        assert!(
            !diags.iter().any(|d| d.severity == "error"),
            "unexpected v2 validation errors: {diags:?}"
        );

        let tdg = to_tdg_json(&model, false).expect("export v2 tdg");
        assert_eq!(tdg["configuration"]["sporadic"][0]["min_inter_arrival"], 50);
        assert_eq!(tdg["configuration"]["sporadic"][0]["offset"], 5);
        assert_eq!(tdg["configuration"]["sporadic"][0]["jitter"], 2);
        assert_eq!(tdg["configuration"]["resources"][0]["kind"], "spin");
        assert_eq!(tdg["configuration"]["core_policies"]["0"], "edf");
        assert_eq!(tdg["chains"][0]["id"], "c1");
        assert_eq!(tdg["edges"][0]["kind"], "branch");

        let reimported = from_tdg_json(&tdg, "v2_features").expect("reimport v2 tdg");
        assert_eq!(reimported.core_policies.get("0").map(String::as_str), Some("edf"));
        assert_eq!(reimported.chains.len(), 1);
        assert_eq!(reimported.locks[0].kind, "spin");
        let sp = reimported.tasks.iter().find(|t| t.id == "sp_src").unwrap();
        assert_eq!(sp.kind, "sporadic");
        assert_eq!(sp.activation.mit, Some(50.0));
        assert_eq!(sp.activation.offset, Some(5.0));
        assert_eq!(sp.activation.jitter, Some(2.0));
        assert_eq!(sp.segments[1].preemptible, Some(false));
        assert_eq!(sp.segments[1].priority, Some(30));
        let sink = reimported.tasks.iter().find(|t| t.id == "sink").unwrap();
        assert_eq!(sink.join_policy.as_deref(), Some("and"));
        assert_eq!(reimported.edges[0].kind, "alt");
    }

    #[test]
    fn roundtrips_bfc3ba7_extended_tdg_features() {
        let mut model = SystemModel {
            name: "extended_rtos".to_string(),
            cores: 2,
            cores_per_cpu: 1,
            core_specs: vec![
                CoreSpec {
                    id: 0,
                    core_type: "big".to_string(),
                    speed: 2.0,
                    preemption_cost: Some(1),
                    ..Default::default()
                },
                CoreSpec {
                    id: 1,
                    core_type: "little".to_string(),
                    speed: 1.0,
                    ..Default::default()
                },
            ],
            time_unit: "us".to_string(),
            policy: "fixed_prior_with_resume".to_string(),
            overrun_policy: Some("queue".to_string()),
            queue_depth: Some(2),
            preemption_cost: Some(1),
            tie_mode: Some("fifo".to_string()),
            tasks: vec![
                TaskSpec {
                    id: "uart_isr".to_string(),
                    kind: "interrupt".to_string(),
                    is_isr: true,
                    irq_priority: Some(200),
                    maskable: Some(true),
                    nested: Some(false),
                    activation: TaskActivation {
                        period: Some(40.0),
                        start: true,
                        ..Default::default()
                    },
                    priority: Some(200),
                    placement: TaskPlacement {
                        core: Some(0),
                        allowed: None,
                    },
                    segments: vec![TimingSegment {
                        min: Some(1.0),
                        max: Some(2.0),
                        label: "exec".to_string(),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                TaskSpec {
                    id: "worker".to_string(),
                    kind: "periodic".to_string(),
                    activation: TaskActivation {
                        period: Some(50.0),
                        start: true,
                        ..Default::default()
                    },
                    deadline: Some(45.0),
                    priority: Some(100),
                    placement: TaskPlacement {
                        core: Some(1),
                        allowed: None,
                    },
                    explicit_segments: vec![
                        ExplicitSegment {
                            kind: "acquire".to_string(),
                            lock: Some("sem_buf".to_string()),
                            ..Default::default()
                        },
                        ExplicitSegment {
                            kind: "compute".to_string(),
                            min: Some(2.0),
                            max: Some(3.0),
                            preemptible: Some(true),
                            ..Default::default()
                        },
                        ExplicitSegment {
                            kind: "suspend".to_string(),
                            min: Some(1.0),
                            max: Some(2.0),
                            ..Default::default()
                        },
                        ExplicitSegment {
                            kind: "release".to_string(),
                            lock: Some("sem_buf".to_string()),
                            ..Default::default()
                        },
                    ],
                    max_response_jitter: Some(20),
                    ..Default::default()
                },
                TaskSpec {
                    id: "consumer".to_string(),
                    kind: "periodic".to_string(),
                    activation: TaskActivation {
                        period: Some(50.0),
                        start: true,
                        end: true,
                        ..Default::default()
                    },
                    priority: Some(80),
                    placement: TaskPlacement {
                        core: Some(1),
                        allowed: None,
                    },
                    segments: vec![TimingSegment {
                        min: Some(1.0),
                        max: Some(2.0),
                        label: "exec".to_string(),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            locks: vec![LockSpec {
                id: "sem_buf".to_string(),
                kind: "semaphore".to_string(),
                capacity: Some(2),
                initial_tokens: Some(2),
                ..Default::default()
            }],
            edges: vec![
                DependencySpec {
                    id: "df_1".to_string(),
                    kind: "dataflow".to_string(),
                    sources: vec!["worker".to_string()],
                    targets: vec!["consumer".to_string()],
                    ..Default::default()
                },
                DependencySpec {
                    id: "ch_1".to_string(),
                    kind: "channel".to_string(),
                    sources: vec!["uart_isr".to_string()],
                    targets: vec!["worker".to_string()],
                    buffer_size: Some(4),
                    initial_tokens: Some(0),
                    payload_bytes: Some(64),
                    ..Default::default()
                },
            ],
            chains: vec![ChainSpec {
                id: "sensor_age".to_string(),
                tasks: vec!["worker".to_string(), "consumer".to_string()],
                deadline: Some(80.0),
                semantics: Some("data_age".to_string()),
            }],
            ..Default::default()
        };

        normalize_model(&mut model);
        let tdg = to_tdg_json(&model, false).expect("export extended tdg");
        assert_eq!(tdg["configuration"]["cores"].as_array().unwrap().len(), 2);
        assert_eq!(tdg["configuration"]["resources"][0]["kind"], "semaphore");
        assert_eq!(tdg["configuration"]["resources"][0]["capacity"], 2);
        assert_eq!(tdg["nodes"][0]["type"], "isr");
        assert_eq!(tdg["nodes"][1]["segments"].as_array().unwrap().len(), 4);
        assert_eq!(tdg["edges"][0]["kind"], "dataflow");
        assert_eq!(tdg["edges"][1]["kind"], "channel");
        assert_eq!(tdg["edges"][1]["buffer_size"], 4);
        assert_eq!(tdg["chains"][0]["semantics"], "data_age");

        let back = from_tdg_json(&tdg, "extended_rtos").expect("reimport extended tdg");
        assert_eq!(back.core_specs.len(), 2);
        assert_eq!(back.locks[0].kind, "semaphore");
        assert_eq!(back.locks[0].capacity, Some(2));
        assert!(back.tasks[0].is_isr);
        assert_eq!(back.tasks[1].explicit_segments.len(), 4);
        assert_eq!(back.edges[0].kind, "dataflow");
        assert_eq!(back.edges[1].kind, "channel");
        assert_eq!(back.chains[0].semantics.as_deref(), Some("data_age"));
    }
}
