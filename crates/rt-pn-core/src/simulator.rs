//! Dual-mode interactive P-TPN simulation engine.
//!
//! 1. **Exact SCG Mode (`ScgSimulator`)**: steps interactively along the
//!    engine's exact DBM State-Class Graph (`StateGraph`) and replays
//!    certified witnesses (deadlock counterexample, WCRT trace, chain trace,
//!    periodic non-completion certificate). Zero semantic drift from `ptpn`.
//! 2. **Direct Token-Game Mode (`TokenGameSimulator`)**: executes a concrete
//!    Priority Time Petri Net with stopwatch preemption directly on `PetriNet`
//!    without waiting for full state-space exploration. Supports advancing
//!    time (`dt`), jumping to next earliest firing event, clicking any enabled
//!    transition to fire, undo/step-back, and auto-step (Earliest / Worst-Case).

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::model::{AnalysisResult, PetriNet, StateGraph};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SimMode {
    ScgExact,
    TokenGame,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AutoStepStrategy {
    Earliest,
    WorstCase,
    RoundRobin,
}

#[derive(Clone, Debug, Serialize)]
pub struct FireableOption {
    /// Transition index (in TokenGame mode) or SCG edge index (in ScgExact mode).
    pub action_id: usize,
    pub transition_name: String,
    pub window_label: String,
    pub target_label: String,
    pub can_fire_now: bool,
    pub leads_to_deadlock: bool,
    pub core: i64,
    pub priority: i64,
    pub wait_needed: f64,
    pub slack_to_max: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct GanttSlice {
    pub step: usize,
    pub transition: String,
    pub core: i64,
    pub priority: i64,
    pub start_time: f64,
    pub end_time: f64,
    pub is_control: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct SimLogEntry {
    pub step: usize,
    pub time: f64,
    pub transition: String,
    pub state_label: String,
    pub detail: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct WitnessSpec {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub transitions: Vec<(String, f64)>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SimViewSnapshot {
    pub mode: SimMode,
    pub step_index: usize,
    pub history_len: usize,
    pub sim_time: f64,
    pub max_legal_dt: Option<f64>,
    pub next_event_dt: Option<f64>,
    pub current_state_label: String,
    pub is_deadlock: bool,
    pub place_tokens: HashMap<String, i64>,
    pub active_transitions: Vec<String>,
    pub suspended_transitions: Vec<String>,
    pub fireable_options: Vec<FireableOption>,
    pub gantt_slices: Vec<GanttSlice>,
    pub trace_log: Vec<SimLogEntry>,
    pub last_fired_transition: Option<String>,
}

// ---------------------------------------------------------------------------
// Mode 1: Exact SCG Interactive Stepper & Witness Replay
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct ScgHistoryEntry {
    vertex: usize,
    via_transition: Option<String>,
    #[allow(dead_code)]
    via_label: String,
    sim_time: f64,
}

#[derive(Clone, Debug)]
pub struct ScgSimulator {
    scg: StateGraph,
    net: PetriNet,
    deadlock_vertices: HashSet<usize>,
    out_edges: Vec<Vec<usize>>,
    history: Vec<ScgHistoryEntry>,
    cursor: usize,
    pub witnesses: Vec<WitnessSpec>,
    active_witness: Option<(usize, usize)>, // (witness_idx, next_step_in_witness)
}

impl ScgSimulator {
    pub fn from_analysis(result: &AnalysisResult) -> Self {
        let scg = result.scg.clone();
        let net = result.net.clone();
        let mut out_edges = vec![Vec::new(); scg.nodes.len()];
        for (idx, edge) in scg.edges.iter().enumerate() {
            if edge.from < out_edges.len() {
                out_edges[edge.from].push(idx);
            }
        }
        let mut pos_by_index = HashMap::new();
        for (pos, node) in scg.nodes.iter().enumerate() {
            pos_by_index.insert(node.index, pos);
        }
        let start_vertex = pos_by_index.get(&0).copied().unwrap_or(0);
        let mut deadlock_vertices = HashSet::new();
        if let Some(arr) = result.metrics.get("deadlock_states").and_then(|v| v.as_array()) {
            for item in arr {
                if let Some(idx) = item.as_u64() {
                    if let Some(&pos) = pos_by_index.get(&(idx as i64)) {
                        deadlock_vertices.insert(pos);
                    }
                }
            }
        }
        // Also mark structural sink vertices as deadlocks when no outgoing edge exists.
        for (pos, edges) in out_edges.iter().enumerate() {
            if edges.is_empty() && !scg.nodes.is_empty() {
                deadlock_vertices.insert(pos);
            }
        }

        let witnesses = extract_witnesses(result);
        let initial_time = scg
            .nodes
            .get(start_vertex)
            .map(|n| parse_elapsed_lower(&n.elapsed))
            .unwrap_or(0.0);
        let history = if scg.nodes.is_empty() {
            Vec::new()
        } else {
            vec![ScgHistoryEntry {
                vertex: start_vertex,
                via_transition: None,
                via_label: "initial".to_string(),
                sim_time: initial_time,
            }]
        };

        Self {
            scg,
            net,
            deadlock_vertices,
            out_edges,
            history,
            cursor: 0,
            witnesses,
            active_witness: None,
        }
    }

    pub fn is_available(&self) -> bool {
        !self.scg.nodes.is_empty()
    }

    pub fn reset(&mut self) {
        if let Some(first) = self.history.first().cloned() {
            self.history.clear();
            self.history.push(first);
        }
        self.cursor = 0;
        self.active_witness = None;
    }

    pub fn step_back(&mut self) -> bool {
        if self.cursor > 0 {
            self.cursor -= 1;
            true
        } else {
            false
        }
    }

    pub fn step_forward_history(&mut self) -> bool {
        if self.cursor + 1 < self.history.len() {
            self.cursor += 1;
            true
        } else {
            false
        }
    }

    pub fn jump_to(&mut self, index: usize) {
        if !self.history.is_empty() {
            self.cursor = index.min(self.history.len() - 1);
        }
    }

    pub fn fire_edge(&mut self, edge_idx: usize) -> bool {
        let Some(edge) = self.scg.edges.get(edge_idx) else {
            return false;
        };
        let Some(curr) = self.history.get(self.cursor) else {
            return false;
        };
        if edge.from != curr.vertex || edge.to >= self.scg.nodes.len() {
            return false;
        }
        let target = &self.scg.nodes[edge.to];
        let trans_name = edge_transition_name(&edge.label);
        let next_time = parse_elapsed_lower(&target.elapsed).max(curr.sim_time);

        self.history.truncate(self.cursor + 1);
        self.history.push(ScgHistoryEntry {
            vertex: edge.to,
            via_transition: Some(trans_name),
            via_label: edge.label.clone(),
            sim_time: next_time,
        });
        self.cursor = self.history.len() - 1;
        true
    }

    pub fn auto_step(&mut self) -> bool {
        // If following an active witness, try matching its next transition first.
        if let Some((w_idx, step_pos)) = self.active_witness {
            if let Some(w) = self.witnesses.get(w_idx) {
                if let Some((wanted, _)) = w.transitions.get(step_pos) {
                    let wanted = wanted.clone();
                    if let Some(curr) = self.history.get(self.cursor) {
                        if let Some(&edge_idx) = self.out_edges[curr.vertex].iter().find(|&&ei| {
                            edge_transition_name(&self.scg.edges[ei].label) == wanted
                        }) {
                            self.active_witness = Some((w_idx, step_pos + 1));
                            return self.fire_edge(edge_idx);
                        }
                    }
                }
            }
        }
        let Some(curr) = self.history.get(self.cursor) else {
            return false;
        };
        let edges = &self.out_edges[curr.vertex];
        if edges.is_empty() {
            return false;
        }
        // Prefer an unvisited successor to explore forward instead of looping immediately.
        let visited: HashSet<usize> = self.history[..=self.cursor].iter().map(|h| h.vertex).collect();
        let chosen = edges
            .iter()
            .copied()
            .find(|&ei| !visited.contains(&self.scg.edges[ei].to))
            .unwrap_or(edges[0]);
        self.fire_edge(chosen)
    }

    pub fn load_witness(&mut self, witness_idx: usize) {
        self.reset();
        if witness_idx < self.witnesses.len() {
            self.active_witness = Some((witness_idx, 0));
        }
    }

    pub fn current_vertex(&self) -> Option<usize> {
        self.history.get(self.cursor).map(|h| h.vertex)
    }

    pub fn visited_vertices(&self) -> HashSet<usize> {
        self.history[..=self.cursor.min(self.history.len().saturating_sub(1))]
            .iter()
            .map(|h| h.vertex)
            .collect()
    }

    pub fn deadlock_vertices(&self) -> &HashSet<usize> {
        &self.deadlock_vertices
    }

    /// Fire an outgoing edge leading directly to `target_vertex` from the current vertex.
    pub fn fire_to_vertex(&mut self, target_vertex: usize) -> bool {
        let Some(curr) = self.history.get(self.cursor) else {
            return false;
        };
        if let Some(&edge_idx) = self.out_edges[curr.vertex]
            .iter()
            .find(|&&ei| self.scg.edges[ei].to == target_vertex)
        {
            return self.fire_edge(edge_idx);
        }
        false
    }

    pub fn snapshot(&self) -> SimViewSnapshot {
        let Some(curr) = self.history.get(self.cursor) else {
            return empty_snapshot(SimMode::ScgExact);
        };
        let node = &self.scg.nodes[curr.vertex];
        let place_tokens = parse_marking_map(&node.marking, &self.net);
        let active_transitions = split_csv_list(&node.active);
        let suspended_transitions = split_csv_list(&node.suspended);

        let trans_meta: HashMap<&str, (i64, i64)> = self
            .net
            .transitions
            .iter()
            .map(|t| (t.id.as_str(), (t.core, t.priority)))
            .collect();

        let fireable_options = self.out_edges[curr.vertex]
            .iter()
            .map(|&edge_idx| {
                let edge = &self.scg.edges[edge_idx];
                let tname = edge_transition_name(&edge.label);
                let (core, priority) = trans_meta.get(tname.as_str()).copied().unwrap_or((-1, 0));
                let target_node = &self.scg.nodes[edge.to];
                let target_id = if target_node.id.is_empty() {
                    format!("S{}", target_node.index)
                } else {
                    target_node.id.clone()
                };
                FireableOption {
                    action_id: edge_idx,
                    transition_name: tname,
                    window_label: edge.label.clone(),
                    target_label: format!("-> {target_id}"),
                    can_fire_now: true,
                    leads_to_deadlock: self.deadlock_vertices.contains(&edge.to),
                    core,
                    priority,
                    wait_needed: 0.0,
                    slack_to_max: 0.0,
                }
            })
            .collect();

        let mut gantt_slices = Vec::new();
        let mut trace_log = Vec::new();
        for (i, entry) in self.history[..=self.cursor].iter().enumerate() {
            let n = &self.scg.nodes[entry.vertex];
            let label = if n.id.is_empty() {
                format!("S{}", n.index)
            } else {
                n.id.clone()
            };
            trace_log.push(SimLogEntry {
                step: i,
                time: entry.sim_time,
                transition: entry
                    .via_transition
                    .clone()
                    .unwrap_or_else(|| "INIT".to_string()),
                state_label: label,
                detail: n.marking.clone(),
            });
            if i > 0 {
                let prev_time = self.history[i - 1].sim_time;
                let tname = entry.via_transition.clone().unwrap_or_default();
                let (core, priority) = trans_meta.get(tname.as_str()).copied().unwrap_or((-1, 0));
                let end = if entry.sim_time > prev_time {
                    entry.sim_time
                } else {
                    prev_time + 0.5
                };
                gantt_slices.push(GanttSlice {
                    step: i,
                    transition: tname,
                    core,
                    priority,
                    start_time: prev_time,
                    end_time: end,
                    is_control: core < 0,
                });
            }
        }

        let state_id = if node.id.is_empty() {
            format!("S{}", node.index)
        } else {
            node.id.clone()
        };

        SimViewSnapshot {
            mode: SimMode::ScgExact,
            step_index: self.cursor,
            history_len: self.history.len(),
            sim_time: curr.sim_time,
            max_legal_dt: None,
            next_event_dt: None,
            current_state_label: format!("{state_id}  t={}", node.elapsed),
            is_deadlock: self.deadlock_vertices.contains(&curr.vertex),
            place_tokens,
            active_transitions,
            suspended_transitions,
            fireable_options,
            gantt_slices,
            trace_log,
            last_fired_transition: curr.via_transition.clone(),
        }
    }
    /// Step directly along the shortest SCG BFS path from `s0` to `target_vertex`.
    pub fn load_shortest_path_to(&mut self, target_vertex: usize) -> usize {
        if target_vertex >= self.scg.nodes.len() {
            return 0;
        }
        let n = self.scg.nodes.len();
        let start = self.history.first().map(|h| h.vertex).unwrap_or(0);
        let mut parent: Vec<Option<(usize, usize)>> = vec![None; n];
        let mut visited = vec![false; n];
        let mut q = std::collections::VecDeque::new();
        visited[start] = true;
        q.push_back(start);
        while let Some(v) = q.pop_front() {
            if v == target_vertex {
                break;
            }
            for &edge_idx in &self.out_edges[v] {
                let next = self.scg.edges[edge_idx].to;
                if next < n && !visited[next] {
                    visited[next] = true;
                    parent[next] = Some((v, edge_idx));
                    q.push_back(next);
                }
            }
        }
        if !visited[target_vertex] {
            return 0;
        }
        let mut edge_path = Vec::new();
        let mut cur = target_vertex;
        while let Some((prev, eidx)) = parent[cur] {
            edge_path.push(eidx);
            cur = prev;
        }
        edge_path.reverse();
        self.reset();
        let mut fired = 0;
        for eidx in edge_path {
            if self.fire_edge(eidx) {
                fired += 1;
            }
        }
        self.cursor = 0;
        fired
    }

    pub fn scg_node_labels(&self) -> Vec<(usize, String)> {
        self.scg
            .nodes
            .iter()
            .enumerate()
            .map(|(idx, n)| {
                let id = if n.id.is_empty() {
                    format!("S{}", n.index)
                } else {
                    n.id.clone()
                };
                (idx, format!("{id} (t={})", n.elapsed))
            })
            .collect()
    }

    /// Export the current trace history as `TraceStep` records for HTML/JSON export.
    pub fn export_trace_steps(&self) -> Vec<crate::TraceStep> {
        self.history
            .iter()
            .enumerate()
            .map(|(i, entry)| {
                let n = &self.scg.nodes[entry.vertex];
                crate::TraceStep {
                    state: if n.id.is_empty() {
                        format!("S{}", n.index)
                    } else {
                        n.id.clone()
                    },
                    transition: if i == 0 {
                        String::new()
                    } else {
                        entry.via_transition.clone().unwrap_or_default()
                    },
                    marking: n.marking.clone(),
                    active: n.active.clone(),
                    elapsed: n.elapsed.clone(),
                }
            })
            .collect()
    }
}

/// Human-readable semantic event classification matching the legacy replay banner.
pub fn semantic_event_description(transition: &str, is_initial: bool, is_deadlock: bool) -> String {
    if is_deadlock {
        return format!("Deadlock reached after `{transition}` — no further enabled transitions.");
    }
    if is_initial || transition.is_empty() || transition == "INIT" {
        return "Initial state class — initial job markings active.".to_string();
    }
    let lower = transition.to_ascii_lowercase();
    if lower.contains("acq") || lower.contains("lock") && !lower.contains("rel") && !lower.contains("unlock") {
        format!("Lock acquisition event: `{transition}`")
    } else if lower.contains("rel") || lower.contains("unlock") {
        format!("Lock release event: `{transition}`")
    } else if lower.contains("end") || lower.contains("done") || lower.contains("finish") || lower.contains("complete") {
        format!("Job completion event: `{transition}`")
    } else if lower.contains("start") || lower.contains("release") || lower.contains("dispatch") || lower.contains("arr") {
        format!("Task release / dispatch event: `{transition}`")
    } else {
        format!("Transition fired: `{transition}`")
    }
}

// ---------------------------------------------------------------------------
// Mode 2: Direct Concrete P-TPN Stopwatch Token-Game Simulator
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct TokenGameState {
    time: f64,
    marking: Vec<i64>,
    ages: Vec<f64>,
    enabled_prev: Vec<bool>,
    last_fired: Option<usize>,
    last_dt: f64,
}

#[derive(Clone, Debug)]
pub struct TokenGameSimulator {
    net: PetriNet,
    inputs: Vec<Vec<usize>>,
    outputs: Vec<Vec<usize>>,
    history: Vec<TokenGameState>,
    gantt: Vec<GanttSlice>,
    cursor: usize,
    rr_counter: usize,
}

impl TokenGameSimulator {
    pub fn from_petri(net: &PetriNet) -> Self {
        let t_count = net.transitions.len();
        let mut inputs = vec![Vec::new(); t_count];
        let mut outputs = vec![Vec::new(); t_count];
        for arc in &net.arcs {
            if arc.from_place {
                if arc.to < t_count && arc.from < net.places.len() {
                    inputs[arc.to].push(arc.from);
                }
            } else if arc.from < t_count && arc.to < net.places.len() {
                outputs[arc.from].push(arc.to);
            }
        }
        let initial_marking = if net.initial_marking.len() == net.places.len() {
            net.initial_marking.clone()
        } else {
            net.places.iter().map(|p| p.tokens).collect()
        };
        let initial = TokenGameState {
            time: 0.0,
            marking: initial_marking,
            ages: vec![0.0; t_count],
            enabled_prev: vec![false; t_count],
            last_fired: None,
            last_dt: 0.0,
        };
        let mut sim = Self {
            net: net.clone(),
            inputs,
            outputs,
            history: vec![initial],
            gantt: Vec::new(),
            cursor: 0,
            rr_counter: 0,
        };
        sim.sync_initial_enabling();
        sim
    }

    fn sync_initial_enabling(&mut self) {
        if let Some(first) = self.history.first().cloned() {
            let struct_en = self.structural_enabled(&first.marking);
            if let Some(s) = self.history.first_mut() {
                s.enabled_prev = struct_en;
            }
        }
    }

    pub fn is_available(&self) -> bool {
        self.net.valid && !self.net.transitions.is_empty()
    }

    pub fn reset(&mut self) {
        self.history.truncate(1);
        self.gantt.clear();
        self.cursor = 0;
        self.rr_counter = 0;
    }

    pub fn step_back(&mut self) -> bool {
        if self.cursor > 0 {
            self.cursor -= 1;
            true
        } else {
            false
        }
    }

    pub fn step_forward_history(&mut self) -> bool {
        if self.cursor + 1 < self.history.len() {
            self.cursor += 1;
            true
        } else {
            false
        }
    }

    pub fn jump_to(&mut self, index: usize) {
        if !self.history.is_empty() {
            self.cursor = index.min(self.history.len() - 1);
        }
    }

    fn structural_enabled(&self, marking: &[i64]) -> Vec<bool> {
        let mut en = vec![false; self.net.transitions.len()];
        for (t_idx, in_places) in self.inputs.iter().enumerate() {
            // Require every input place to hold >= required token multiplicity.
            let mut req: HashMap<usize, i64> = HashMap::new();
            for &p in in_places {
                *req.entry(p).or_insert(0) += 1;
            }
            let ok_in = req
                .iter()
                .all(|(&p, &need)| marking.get(p).copied().unwrap_or(0) >= need);
            if !ok_in {
                continue;
            }
            // Respect explicit place capacity (>0) on output places if net is bounded.
            let mut prod: HashMap<usize, i64> = HashMap::new();
            for &p in &self.outputs[t_idx] {
                *prod.entry(p).or_insert(0) += 1;
            }
            let ok_cap = prod.iter().all(|(&p, &add)| {
                let cap = self.net.places[p].capacity;
                if cap <= 0 {
                    true
                } else {
                    let consumed = req.get(&p).copied().unwrap_or(0);
                    marking[p] - consumed + add <= cap
                }
            });
            en[t_idx] = ok_cap;
        }
        en
    }

    /// Partition structurally enabled transitions into `(active E_pri, suspended)`.
    fn partition_priority(&self, struct_en: &[bool]) -> (Vec<bool>, Vec<bool>) {
        let n = self.net.transitions.len();
        let mut active = vec![false; n];
        let mut suspended = vec![false; n];

        let mut max_prio_by_core: HashMap<i64, i64> = HashMap::new();
        for (i, &en) in struct_en.iter().enumerate() {
            if !en {
                continue;
            }
            let t = &self.net.transitions[i];
            if t.core >= 0 {
                max_prio_by_core
                    .entry(t.core)
                    .and_modify(|p| *p = (*p).max(t.priority))
                    .or_insert(t.priority);
            }
        }

        for (i, &en) in struct_en.iter().enumerate() {
            if !en {
                continue;
            }
            let t = &self.net.transitions[i];
            if t.core < 0 {
                active[i] = true;
            } else if max_prio_by_core.get(&t.core).copied() == Some(t.priority) {
                active[i] = true;
            } else {
                suspended[i] = true;
            }
        }
        (active, suspended)
    }

    fn bounds_of(&self, t_idx: usize) -> (f64, f64) {
        let t = &self.net.transitions[t_idx];
        if t.has_interval {
            (t.interval_min.max(0.0), t.interval_max.max(t.interval_min.max(0.0)))
        } else {
            (0.0, 0.0)
        }
    }

    fn compute_max_dt(&self, state: &TokenGameState, active: &[bool]) -> f64 {
        let mut limit = f64::INFINITY;
        for (i, &is_act) in active.iter().enumerate() {
            if !is_act {
                continue;
            }
            let (_, hi) = self.bounds_of(i);
            let rem = (hi - state.ages[i]).max(0.0);
            limit = limit.min(rem);
        }
        if limit.is_finite() { limit } else { 0.0 }
    }

    fn compute_next_event_dt(&self, state: &TokenGameState, active: &[bool]) -> f64 {
        let max_dt = self.compute_max_dt(state, active);
        let mut min_wait = f64::INFINITY;
        for (i, &is_act) in active.iter().enumerate() {
            if !is_act {
                continue;
            }
            let (lo, _) = self.bounds_of(i);
            let wait = (lo - state.ages[i]).max(0.0);
            min_wait = min_wait.min(wait);
        }
        if min_wait.is_finite() {
            min_wait.min(max_dt)
        } else {
            0.0
        }
    }

    /// Advance global time by `dt` (clamped to `max_legal_dt`), incrementing clocks
    /// only for active transitions while freezing clocks of suspended transitions.
    pub fn advance_time(&mut self, requested_dt: f64) -> f64 {
        let Some(curr) = self.history.get(self.cursor).cloned() else {
            return 0.0;
        };
        let struct_en = self.structural_enabled(&curr.marking);
        let (active, _suspended) = self.partition_priority(&struct_en);
        let max_dt = self.compute_max_dt(&curr, &active);
        let dt = requested_dt.max(0.0).min(max_dt);
        if dt <= 1e-9 {
            return 0.0;
        }
        let mut next = curr.clone();
        next.time += dt;
        next.last_fired = None;
        next.last_dt = dt;
        for (i, &is_act) in active.iter().enumerate() {
            if is_act {
                next.ages[i] += dt;
            }
        }
        // Record execution slices for every active core transition during `[curr.time, next.time]`.
        let step_num = self.cursor + 1;
        self.truncate_future();
        for (i, &is_act) in active.iter().enumerate() {
            if is_act {
                let t = &self.net.transitions[i];
                if t.core >= 0 {
                    self.gantt.push(GanttSlice {
                        step: step_num,
                        transition: t.id.clone(),
                        core: t.core,
                        priority: t.priority,
                        start_time: curr.time,
                        end_time: next.time,
                        is_control: false,
                    });
                }
            }
        }
        self.history.push(next);
        self.cursor = self.history.len() - 1;
        dt
    }

    pub fn advance_to_next_event(&mut self) -> f64 {
        let Some(curr) = self.history.get(self.cursor) else {
            return 0.0;
        };
        let struct_en = self.structural_enabled(&curr.marking);
        let (active, _) = self.partition_priority(&struct_en);
        let dt = self.compute_next_event_dt(curr, &active);
        if dt > 1e-9 {
            self.advance_time(dt)
        } else {
            0.0
        }
    }

    /// Fire transition `t_idx`. If `t_idx` is active and only needs a legal time
    /// advance to reach `interval_min`, automatically advances time first so
    /// clicking any active transition feels instantaneous and fluid.
    pub fn fire_transition(&mut self, t_idx: usize) -> bool {
        let Some(curr) = self.history.get(self.cursor).cloned() else {
            return false;
        };
        if t_idx >= self.net.transitions.len() {
            return false;
        }
        let struct_en = self.structural_enabled(&curr.marking);
        let (active, _) = self.partition_priority(&struct_en);
        if !active[t_idx] {
            return false;
        }

        let (lo, _) = self.bounds_of(t_idx);
        let max_dt = self.compute_max_dt(&curr, &active);
        let wait_needed = (lo - curr.ages[t_idx]).max(0.0);
        if wait_needed > max_dt + 1e-9 {
            return false;
        }

        let mut next = curr.clone();
        if wait_needed > 1e-9 {
            next.time += wait_needed;
            for (i, &is_act) in active.iter().enumerate() {
                if is_act {
                    next.ages[i] += wait_needed;
                }
            }
        }

        // Consume input tokens & produce output tokens.
        for &p in &self.inputs[t_idx] {
            next.marking[p] = (next.marking[p] - 1).max(0);
        }
        for &p in &self.outputs[t_idx] {
            next.marking[p] += 1;
        }

        // Update clocks: fired transition resets; newly enabled resets; disabled resets;
        // persistently enabled keeps its accumulated stopwatch age.
        let next_struct_en = self.structural_enabled(&next.marking);
        for i in 0..self.net.transitions.len() {
            if i == t_idx || !next_struct_en[i] || !struct_en[i] {
                next.ages[i] = 0.0;
            }
        }
        next.enabled_prev = next_struct_en;
        next.last_fired = Some(t_idx);
        next.last_dt = wait_needed;

        self.truncate_future();
        let step_num = self.cursor + 1;
        let fired_t = &self.net.transitions[t_idx];
        if wait_needed > 1e-9 {
            for (i, &is_act) in active.iter().enumerate() {
                if is_act && self.net.transitions[i].core >= 0 {
                    let t = &self.net.transitions[i];
                    self.gantt.push(GanttSlice {
                        step: step_num,
                        transition: t.id.clone(),
                        core: t.core,
                        priority: t.priority,
                        start_time: curr.time,
                        end_time: next.time,
                        is_control: false,
                    });
                }
            }
        } else {
            // Zero-duration marker slice so instantaneous firings still appear in trace/Gantt.
            self.gantt.push(GanttSlice {
                step: step_num,
                transition: fired_t.id.clone(),
                core: fired_t.core,
                priority: fired_t.priority,
                start_time: curr.time,
                end_time: curr.time + 0.15,
                is_control: fired_t.core < 0,
            });
        }

        self.history.push(next);
        self.cursor = self.history.len() - 1;
        true
    }

    pub fn auto_step(&mut self, strategy: AutoStepStrategy) -> bool {
        let Some(curr) = self.history.get(self.cursor).cloned() else {
            return false;
        };
        let struct_en = self.structural_enabled(&curr.marking);
        let (active, _) = self.partition_priority(&struct_en);
        let max_dt = self.compute_max_dt(&curr, &active);

        if strategy == AutoStepStrategy::WorstCase && max_dt > 1e-9 {
            self.advance_time(max_dt);
            // Then fall through to fire an urgent transition at max bound.
            let Some(after) = self.history.get(self.cursor).cloned() else {
                return true;
            };
            let sen = self.structural_enabled(&after.marking);
            let (act, _) = self.partition_priority(&sen);
            let candidates: Vec<usize> = (0..self.net.transitions.len())
                .filter(|&i| act[i] && after.ages[i] + 1e-9 >= self.bounds_of(i).0)
                .collect();
            if let Some(&chosen) = candidates.first() {
                return self.fire_transition(chosen);
            }
            return true;
        }

        let mut fireable: Vec<(usize, f64)> = Vec::new();
        for (i, &is_act) in active.iter().enumerate() {
            if !is_act {
                continue;
            }
            let (lo, _) = self.bounds_of(i);
            let wait = (lo - curr.ages[i]).max(0.0);
            if wait <= max_dt + 1e-9 {
                fireable.push((i, wait));
            }
        }
        if fireable.is_empty() {
            return false;
        }
        let chosen = match strategy {
            AutoStepStrategy::Earliest => {
                fireable.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
                fireable[0].0
            }
            AutoStepStrategy::WorstCase => {
                fireable.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
                fireable[0].0
            }
            AutoStepStrategy::RoundRobin => {
                let idx = self.rr_counter % fireable.len();
                self.rr_counter += 1;
                fireable[idx].0
            }
        };
        self.fire_transition(chosen)
    }

    fn truncate_future(&mut self) {
        self.history.truncate(self.cursor + 1);
        let max_step = self.cursor;
        self.gantt.retain(|slice| slice.step <= max_step);
    }

    pub fn snapshot(&self) -> SimViewSnapshot {
        let Some(curr) = self.history.get(self.cursor) else {
            return empty_snapshot(SimMode::TokenGame);
        };
        let struct_en = self.structural_enabled(&curr.marking);
        let (active, suspended) = self.partition_priority(&struct_en);
        let max_dt = self.compute_max_dt(curr, &active);
        let next_dt = self.compute_next_event_dt(curr, &active);

        let mut place_tokens = HashMap::new();
        for (i, place) in self.net.places.iter().enumerate() {
            let tok = curr.marking.get(i).copied().unwrap_or(0);
            if tok > 0 {
                place_tokens.insert(place.id.clone(), tok);
            }
        }

        let active_transitions: Vec<String> = active
            .iter()
            .enumerate()
            .filter_map(|(i, &a)| a.then(|| self.net.transitions[i].id.clone()))
            .collect();
        let suspended_transitions: Vec<String> = suspended
            .iter()
            .enumerate()
            .filter_map(|(i, &s)| s.then(|| self.net.transitions[i].id.clone()))
            .collect();

        let mut fireable_options = Vec::new();
        for (i, &is_act) in active.iter().enumerate() {
            if !is_act {
                continue;
            }
            let t = &self.net.transitions[i];
            let (lo, hi) = self.bounds_of(i);
            let age = curr.ages[i];
            let wait_needed = (lo - age).max(0.0);
            let slack_to_max = (hi - age).max(0.0);
            let can_fire_now = wait_needed <= max_dt + 1e-9;
            fireable_options.push(FireableOption {
                action_id: i,
                transition_name: t.id.clone(),
                window_label: format!("age {:.1} / [{:.1}, {:.1}]", age, lo, hi),
                target_label: if t.core >= 0 {
                    format!("core {} · prio {}", t.core, t.priority)
                } else {
                    "control".to_string()
                },
                can_fire_now,
                leads_to_deadlock: false,
                core: t.core,
                priority: t.priority,
                wait_needed,
                slack_to_max,
            });
        }

        let trace_log: Vec<SimLogEntry> = self.history[..=self.cursor]
            .iter()
            .enumerate()
            .map(|(step, st)| {
                let transition = match st.last_fired {
                    Some(ti) => self.net.transitions[ti].id.clone(),
                    None if step == 0 => "INIT".to_string(),
                    None => format!("ELAPSE +{:.1}", st.last_dt),
                };
                let marking_str = self
                    .net
                    .places
                    .iter()
                    .enumerate()
                    .filter_map(|(pi, p)| {
                        let c = st.marking.get(pi).copied().unwrap_or(0);
                        (c > 0).then(|| {
                            if c == 1 {
                                p.id.clone()
                            } else {
                                format!("{}({})", p.id, c)
                            }
                        })
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                SimLogEntry {
                    step,
                    time: st.time,
                    transition,
                    state_label: format!("t={:.1}", st.time),
                    detail: marking_str,
                }
            })
            .collect();

        let gantt_slices: Vec<GanttSlice> = self
            .gantt
            .iter()
            .filter(|s| s.step <= self.cursor)
            .cloned()
            .collect();

        SimViewSnapshot {
            mode: SimMode::TokenGame,
            step_index: self.cursor,
            history_len: self.history.len(),
            sim_time: curr.time,
            max_legal_dt: Some(max_dt),
            next_event_dt: Some(next_dt),
            current_state_label: format!("Step {} · t={:.1}", self.cursor, curr.time),
            is_deadlock: active_transitions.is_empty(),
            place_tokens,
            active_transitions,
            suspended_transitions,
            fireable_options,
            gantt_slices,
            trace_log,
            last_fired_transition: curr.last_fired.map(|i| self.net.transitions[i].id.clone()),
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn empty_snapshot(mode: SimMode) -> SimViewSnapshot {
    SimViewSnapshot {
        mode,
        step_index: 0,
        history_len: 0,
        sim_time: 0.0,
        max_legal_dt: None,
        next_event_dt: None,
        current_state_label: "—".to_string(),
        is_deadlock: false,
        place_tokens: HashMap::new(),
        active_transitions: Vec::new(),
        suspended_transitions: Vec::new(),
        fireable_options: Vec::new(),
        gantt_slices: Vec::new(),
        trace_log: Vec::new(),
        last_fired_transition: None,
    }
}

fn edge_transition_name(label: &str) -> String {
    let trimmed = label.trim();
    if let Some((head, _)) = trimmed.split_once('@') {
        head.trim().to_string()
    } else if let Some((head, _)) = trimmed.split_once('[') {
        head.trim().to_string()
    } else {
        trimmed.split_whitespace().next().unwrap_or(trimmed).to_string()
    }
}

fn parse_elapsed_lower(text: &str) -> f64 {
    let cleaned = text.trim().trim_matches(|c| c == '[' || c == ']');
    let first = cleaned.split(',').next().unwrap_or(cleaned).trim();
    first.parse::<f64>().unwrap_or(0.0)
}

fn split_csv_list(text: &str) -> Vec<String> {
    text.trim()
        .trim_matches(|c| c == '{' || c == '}' || c == '[' || c == ']')
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s != "none" && s != "∅" && s != "-")
        .collect()
}

/// Parse marking strings emitted in SCG DOT tooltips (supports `p1:1, p2:2`,
/// `p1=1`, `p1(2)`, or bare place names `p1, p2`).
pub fn parse_marking_map(text: &str, net: &PetriNet) -> HashMap<String, i64> {
    let mut map = HashMap::new();
    let trimmed = text
        .trim()
        .trim_matches(|c| c == '{' || c == '}' || c == '[' || c == ']');
    if trimmed.is_empty() || trimmed == "none" || trimmed == "∅" {
        return map;
    }
    let known: HashSet<&str> = net.places.iter().map(|p| p.id.as_str()).collect();
    for raw_part in trimmed.split(',') {
        let part = raw_part.trim();
        if part.is_empty() {
            continue;
        }
        let (name, count) = if let Some((k, v)) = part.split_once('=') {
            (k.trim(), v.trim().parse::<i64>().unwrap_or(1))
        } else if let Some((k, v)) = part.split_once(':') {
            (k.trim(), v.trim().parse::<i64>().unwrap_or(1))
        } else if let Some(idx) = part.find('(') {
            let k = part[..idx].trim();
            let v = part[idx + 1..].trim_end_matches(')').trim().parse::<i64>().unwrap_or(1);
            (k, v)
        } else {
            (part, 1)
        };
        if !name.is_empty() && (known.is_empty() || known.contains(name) || !name.contains(' ')) {
            map.insert(name.to_string(), count.max(0));
        }
    }
    map
}

fn extract_witnesses(result: &AnalysisResult) -> Vec<WitnessSpec> {
    let mut out = Vec::new();
    if let Some((steps, _)) = crate::deadlock_trace(result) {
        let transitions: Vec<(String, f64)> = steps
            .iter()
            .skip(1)
            .map(|s| (edge_transition_name(&s.transition), 0.0))
            .collect();
        if !transitions.is_empty() {
            out.push(WitnessSpec {
                id: "deadlock".to_string(),
                label: format!("Deadlock counterexample ({} steps)", transitions.len()),
                kind: "deadlock".to_string(),
                transitions,
            });
        }
    }
    if let Some(tasks) = result.metrics.get("tasks").and_then(|v| v.as_array()) {
        for task in tasks {
            let Some(name) = task.get("name").and_then(|v| v.as_str()) else {
                continue;
            };
            if let Some(trace) = task.get("worst_case_trace").and_then(|v| v.as_array()) {
                let transitions: Vec<(String, f64)> = trace
                    .iter()
                    .filter_map(|step| {
                        let t = step.get("transition")?.as_str()?.to_string();
                        let d = step.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0);
                        Some((t, d))
                    })
                    .collect();
                if !transitions.is_empty() {
                    out.push(WitnessSpec {
                        id: format!("wcrt:{name}"),
                        label: format!("WCRT witness: {name} ({} steps)", transitions.len()),
                        kind: "wcrt".to_string(),
                        transitions,
                    });
                }
            }
            // Periodic non-completion lasso witness (prefix + cycle)
            if let Some(cert) = task.get("periodic_non_completion") {
                let mut transitions = Vec::new();
                for key in ["prefix", "cycle"] {
                    if let Some(arr) = cert.get(key).and_then(|v| v.as_array()) {
                        for step in arr {
                            if let Some(t) = step.get("transition").and_then(|v| v.as_str()) {
                                let d = step.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                transitions.push((t.to_string(), d));
                            }
                        }
                    }
                }
                if !transitions.is_empty() {
                    out.push(WitnessSpec {
                        id: format!("noncomp:{name}"),
                        label: format!("Periodic non-completion: {name} ({} steps)", transitions.len()),
                        kind: "noncomp".to_string(),
                        transitions,
                    });
                }
            }
        }
    }
    // End-to-end chain WCRT witnesses
    if let Some(chains) = result.metrics.get("chains").and_then(|v| v.as_array()) {
        for chain in chains {
            let Some(cid) = chain
                .get("id")
                .or_else(|| chain.get("name"))
                .and_then(|v| v.as_str())
            else {
                continue;
            };
            if let Some(trace) = chain
                .get("worst_case_trace")
                .or_else(|| chain.get("trace"))
                .and_then(|v| v.as_array())
            {
                let transitions: Vec<(String, f64)> = trace
                    .iter()
                    .filter_map(|step| {
                        let t = step.get("transition")?.as_str()?.to_string();
                        let d = step.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0);
                        Some((t, d))
                    })
                    .collect();
                if !transitions.is_empty() {
                    out.push(WitnessSpec {
                        id: format!("chain:{cid}"),
                        label: format!("Chain WCRT: {cid} ({} steps)", transitions.len()),
                        kind: "chain".to_string(),
                        transitions,
                    });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Arc, Place, Transition};

    fn sample_preemption_net() -> PetriNet {
        // Two tasks on core 0: low-prio T_low [4, 4] and high-prio T_high [2, 2]
        PetriNet {
            valid: true,
            places: vec![
                Place { id: "P_low_in".into(), label: "".into(), tokens: 1, capacity: 1 },
                Place { id: "P_low_done".into(), label: "".into(), tokens: 0, capacity: 1 },
                Place { id: "P_high_in".into(), label: "".into(), tokens: 1, capacity: 1 },
                Place { id: "P_high_done".into(), label: "".into(), tokens: 0, capacity: 1 },
            ],
            transitions: vec![
                Transition {
                    id: "T_low".into(),
                    label: "".into(),
                    core: 0,
                    priority: 50,
                    suspendable: true,
                    has_interval: true,
                    interval_min: 4.0,
                    interval_max: 4.0,
                },
                Transition {
                    id: "T_high".into(),
                    label: "".into(),
                    core: 0,
                    priority: 100,
                    suspendable: true,
                    has_interval: true,
                    interval_min: 2.0,
                    interval_max: 2.0,
                },
            ],
            arcs: vec![
                Arc { from: 0, to: 0, from_place: true },
                Arc { from: 0, to: 1, from_place: false },
                Arc { from: 2, to: 1, from_place: true },
                Arc { from: 1, to: 3, from_place: false },
            ],
            initial_marking: vec![1, 0, 1, 0],
        }
    }

    #[test]
    fn token_game_enforces_priority_and_stopwatch_suspension() {
        let net = sample_preemption_net();
        let mut sim = TokenGameSimulator::from_petri(&net);

        let snap0 = sim.snapshot();
        assert_eq!(snap0.active_transitions, vec!["T_high"]);
        assert_eq!(snap0.suspended_transitions, vec!["T_low"]);
        // Attempting to fire lower-priority suspended transition must fail.
        assert!(!sim.fire_transition(0));

        // Firing T_high advances time by 2.0 and completes T_high, unblocking T_low.
        assert!(sim.fire_transition(1));
        let snap1 = sim.snapshot();
        assert!((snap1.sim_time - 2.0).abs() < 1e-6);
        assert_eq!(snap1.active_transitions, vec!["T_low"]);
        assert!(snap1.suspended_transitions.is_empty());

        // Firing T_low takes its full 4.0 time (it was suspended at age 0.0) -> t = 6.0.
        assert!(sim.fire_transition(0));
        let snap2 = sim.snapshot();
        assert!((snap2.sim_time - 6.0).abs() < 1e-6);
        assert!(snap2.is_deadlock);
        assert_eq!(snap2.gantt_slices.len(), 2);

        // Undo restores t = 2.0 immediately.
        assert!(sim.step_back());
        assert!((sim.snapshot().sim_time - 2.0).abs() < 1e-6);
    }

    #[test]
    fn simulates_real_ptpn_hw_and_deadlock_outputs() {
        let Some(cli_path) = crate::cli::resolve_cli() else {
            return;
        };
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(std::path::Path::parent)
            .expect("repo root");
        let hw = root.join("examples/ptpn/motivating-examples/hw.json");
        if !hw.is_file() {
            return;
        }
        let opts = crate::cli::RunOptions {
            max_states: 5_000,
            timeout_secs: 20,
            max_memory_mb: 1024,
            ..Default::default()
        };
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let res = crate::cli::run_analysis(&cli_path, &hw, &opts, &cancel, |_| {});
        assert!(res.ok, "ptpn failed: {}", res.error);
        assert!(res.net.valid);
        assert!(res.scg.valid);

        let mut scg_sim = ScgSimulator::from_analysis(&res);
        assert!(scg_sim.is_available());
        let start_v = scg_sim.current_vertex().expect("start vertex");
        assert!(scg_sim.visited_vertices().contains(&start_v));
        assert!(scg_sim.auto_step());
        assert_eq!(scg_sim.snapshot().step_index, 1);
        let next_v = scg_sim.current_vertex().expect("next vertex");
        assert!(scg_sim.step_back());
        assert_eq!(scg_sim.current_vertex(), Some(start_v));
        // Direct click-on-SCG-node step
        assert!(scg_sim.fire_to_vertex(next_v));
        assert_eq!(scg_sim.current_vertex(), Some(next_v));

        let mut tok_sim = TokenGameSimulator::from_petri(&res.net);
        assert!(tok_sim.is_available());
        assert!(tok_sim.auto_step(AutoStepStrategy::Earliest));
        assert!(!tok_sim.snapshot().trace_log.is_empty());
    }
}
