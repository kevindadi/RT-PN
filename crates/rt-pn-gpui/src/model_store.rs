//! Client-side SystemModel store with 50-step Undo/Redo history, dirty tracking,
//! version counter for stale-run detection, and RunSnapshot history for diffs.

use std::collections::HashMap;
use std::path::PathBuf;

use rt_pn_core::binary::ElfSystemCandidates;
use rt_pn_core::project::AnalysisPayload;
use rt_pn_core::system_model::{
    self, AllowedCores, ChainSpec, DependencySpec, LockSpec, SystemModel, TaskActivation,
    TaskPlacement, TaskSpec, TimingSegment, TimingSource,
};

const MAX_UNDO_STEPS: usize = 50;
const MAX_RUN_SNAPSHOTS: usize = 10;

#[derive(Clone, Debug)]
pub struct RunSnapshot {
    pub id: usize,
    pub timestamp: String,
    pub model_name: String,
    pub policy: String,
    pub tie: String,
    pub ok: bool,
    pub partial: bool,
    pub canceled: bool,
    pub schedulable: Option<bool>,
    pub exact: bool,
    pub truncated: bool,
    pub states: usize,
    pub deadlocks: usize,
    pub max_states_budget: u64,
    pub elapsed_ms: u128,
    pub task_wcrt: HashMap<String, f64>,
    pub model_snapshot: Option<SystemModel>,
}

impl RunSnapshot {
    pub fn from_payload(
        id: usize,
        model_name: String,
        policy: String,
        tie: String,
        max_states_budget: u64,
        payload: &AnalysisPayload,
        model_snapshot: Option<SystemModel>,
    ) -> Self {
        let r = &payload.result;
        let schedulable = r.metrics.get("schedulable").and_then(|v| v.as_bool());
        let exact = r
            .metrics
            .get("exact")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let truncated = r.partial
            || r.metrics
                .get("truncated")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
        let deadlocks = r
            .metrics
            .get("deadlock_states")
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0);
        let mut task_wcrt = HashMap::new();
        if let Some(tasks) = r.metrics.get("tasks").and_then(|v| v.as_array()) {
            for t in tasks {
                if let (Some(name), Some(w)) = (
                    t.get("name").and_then(|v| v.as_str()),
                    t.get("wcrt").and_then(|v| v.as_f64()),
                ) {
                    task_wcrt.insert(name.to_string(), w);
                }
            }
        }
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let hh = (secs / 3600) % 24;
        let mm = (secs / 60) % 60;
        let ss = secs % 60;

        Self {
            id,
            timestamp: format!("{hh:02}:{mm:02}:{ss:02} UTC"),
            model_name,
            policy,
            tie,
            ok: r.ok,
            partial: r.partial,
            canceled: r.canceled,
            schedulable,
            exact,
            truncated,
            states: r.scg.nodes.len(),
            deadlocks,
            max_states_budget,
            elapsed_ms: r.elapsed_ms,
            task_wcrt,
            model_snapshot,
        }
    }

    pub fn verdict_label(&self) -> &'static str {
        if self.canceled {
            "Canceled"
        } else if !self.ok {
            "Failed"
        } else if self.deadlocks > 0 {
            "Deadlock"
        } else if self.schedulable == Some(false) {
            "Unschedulable"
        } else if self.partial {
            "Partial"
        } else {
            "Verified"
        }
    }
}

pub struct ModelStore {
    pub model: Option<SystemModel>,
    pub source_path: Option<PathBuf>,
    pub raw_ptpn_text: Option<String>,
    pub dirty: bool,
    pub version: u64,
    pub last_verified_version: Option<u64>,
    undo_stack: Vec<SystemModel>,
    redo_stack: Vec<SystemModel>,
    pub run_history: Vec<RunSnapshot>,
    next_run_id: usize,
}

impl Default for ModelStore {
    fn default() -> Self {
        Self {
            model: None,
            source_path: None,
            raw_ptpn_text: None,
            dirty: false,
            version: 0,
            last_verified_version: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            run_history: Vec::new(),
            next_run_id: 1,
        }
    }
}

impl ModelStore {
    pub fn load(&mut self, mut model: SystemModel, path: Option<PathBuf>) {
        system_model::normalize_model(&mut model);
        self.model = Some(model);
        self.source_path = path;
        self.raw_ptpn_text = None;
        self.dirty = false;
        self.version += 1;
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    pub fn new_blank(&mut self) {
        let model = system_model::create_blank_model("realtime_app");
        self.load(model, None);
        self.dirty = true;
    }

    pub fn load_raw_ptpn(&mut self, path: PathBuf, text: String) {
        self.model = None;
        self.source_path = Some(path);
        self.raw_ptpn_text = Some(text);
        self.dirty = false;
        self.version += 1;
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    pub fn mark_saved(&mut self, path: Option<PathBuf>) {
        if let Some(p) = path {
            self.source_path = Some(p);
        }
        self.dirty = false;
    }

    pub fn mark_verified(&mut self) {
        self.last_verified_version = Some(self.version);
    }

    pub fn is_stale(&self) -> bool {
        self.last_verified_version
            .is_some_and(|v| v != self.version)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo_stack.pop() else {
            return false;
        };
        if let Some(curr) = self.model.replace(prev) {
            self.redo_stack.push(curr);
        }
        self.dirty = true;
        self.version += 1;
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        if let Some(curr) = self.model.replace(next) {
            self.undo_stack.push(curr);
        }
        self.dirty = true;
        self.version += 1;
        true
    }

    pub fn mutate(&mut self, f: impl FnOnce(&mut SystemModel)) -> bool {
        let Some(curr) = self.model.as_ref() else {
            return false;
        };
        self.undo_stack.push(curr.clone());
        if self.undo_stack.len() > MAX_UNDO_STEPS {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
        if let Some(m) = self.model.as_mut() {
            f(m);
            system_model::normalize_model(m);
        }
        self.dirty = true;
        self.version += 1;
        true
    }

    pub fn add_task(&mut self) -> Option<String> {
        let mut created = None;
        self.mutate(|m| {
            let mut idx = m.tasks.len() + 1;
            let mut id = format!("task_{idx}");
            while m.tasks.iter().any(|t| t.id == id) {
                idx += 1;
                id = format!("task_{idx}");
            }
            let core = (m.tasks.len() as i64) % (m.cores.max(1) as i64);
            m.tasks.push(TaskSpec {
                id: id.clone(),
                kind: "periodic".to_string(),
                activation: TaskActivation {
                    period: Some(100.0),
                    start: true,
                    ..Default::default()
                },
                deadline: Some(100.0),
                placement: TaskPlacement {
                    core: Some(core),
                    allowed: None,
                },
                priority: Some((100 - (m.tasks.len() as i64) * 5).max(10)),
                segments: vec![TimingSegment {
                    min: Some(2.0),
                    max: Some(4.0),
                    label: "exec".to_string(),
                    ..Default::default()
                }],
                timing: TimingSource::Manual {
                    provenance: "estimated".to_string(),
                    method: Some("manual".to_string()),
                    artifact: None,
                },
                ..Default::default()
            });
            created = Some(id);
        });
        created
    }

    pub fn rename_task(&mut self, old_id: &str, new_id: &str) -> bool {
        let mut ok = false;
        self.mutate(|m| {
            ok = system_model::rename_task_cascade(m, old_id, new_id);
        });
        ok
    }

    pub fn delete_tasks(&mut self, ids: &[String]) {
        if ids.is_empty() {
            return;
        }
        self.mutate(|m| {
            system_model::delete_tasks_cascade(m, ids);
        });
    }

    pub fn upsert_lock(&mut self, id: String, kind: String) {
        if id.trim().is_empty() {
            return;
        }
        self.mutate(|m| {
            if let Some(existing) = m.locks.iter_mut().find(|l| l.id == id) {
                existing.kind = kind;
            } else {
                m.locks.push(LockSpec {
                    id,
                    kind,
                    ..Default::default()
                });
            }
        });
    }

    pub fn delete_lock(&mut self, lock_id: &str) {
        self.mutate(|m| {
            system_model::delete_lock_cascade(m, lock_id);
        });
    }

    pub fn add_edge(&mut self, kind: String, sources: Vec<String>, targets: Vec<String>) {
        if sources.is_empty() || targets.is_empty() {
            return;
        }
        self.mutate(|m| {
            let id = format!("dep_{}", m.edges.len() + 1);
            m.edges.push(DependencySpec {
                id,
                kind,
                sources,
                targets,
                ..Default::default()
            });
        });
    }

    pub fn delete_edge(&mut self, edge_id: &str) {
        self.mutate(|m| {
            m.edges.retain(|e| e.id != edge_id);
        });
    }

    pub fn upsert_chain(&mut self, id: String, tasks: Vec<String>, deadline: Option<f64>) {
        if id.trim().is_empty() || tasks.len() < 2 {
            return;
        }
        self.mutate(|m| {
            if let Some(existing) = m.chains.iter_mut().find(|c| c.id == id) {
                existing.tasks = tasks;
                existing.deadline = deadline;
            } else {
                m.chains.push(ChainSpec {
                    id,
                    tasks,
                    deadline,
                    semantics: None,
                });
            }
        });
    }

    pub fn delete_chain(&mut self, chain_id: &str) {
        self.mutate(|m| {
            m.chains.retain(|c| c.id != chain_id);
        });
    }

    pub fn apply_allocation(&mut self, assignment: &HashMap<String, i64>) -> usize {
        let mut count = 0;
        self.mutate(|m| {
            count = system_model::apply_core_allocation(m, assignment);
        });
        count
    }

    pub fn refresh_elf_timings(&mut self, candidates: &ElfSystemCandidates) -> usize {
        let mut count = 0;
        self.mutate(|m| {
            count = system_model::refresh_elf_timings_in_model(m, candidates);
        });
        count
    }

    pub fn has_core_any(&self) -> bool {
        self.model.as_ref().is_some_and(|m| {
            m.tasks
                .iter()
                .any(|t| matches!(&t.placement.allowed, Some(AllowedCores::Any(_))))
        })
    }

    pub fn has_elf_tasks(&self) -> bool {
        self.model.as_ref().is_some_and(|m| {
            m.tasks
                .iter()
                .any(|t| matches!(&t.timing, TimingSource::Elf2tdg { .. }))
        })
    }

    pub fn display_name(&self) -> String {
        if let Some(m) = &self.model {
            if !m.name.trim().is_empty() {
                return m.name.clone();
            }
        }
        self.source_path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("Untitled Model")
            .to_string()
    }

    pub fn record_run(
        &mut self,
        policy: String,
        tie: String,
        max_states: u64,
        payload: &AnalysisPayload,
    ) {
        let snap = RunSnapshot::from_payload(
            self.next_run_id,
            self.display_name(),
            policy,
            tie,
            max_states,
            payload,
            self.model.clone(),
        );
        self.next_run_id += 1;
        self.run_history.insert(0, snap);
        if self.run_history.len() > MAX_RUN_SNAPSHOTS {
            self.run_history.truncate(MAX_RUN_SNAPSHOTS);
        }
        self.mark_verified();
    }
}
