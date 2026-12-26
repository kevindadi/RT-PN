pub mod binary;
pub mod cli;
pub mod dot;
pub mod engine;
pub mod graph;
pub mod layout;
pub mod model;
pub mod project;
pub mod simulator;
pub mod system_model;
pub mod triage;
pub mod workbench;
pub mod workspace;

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::graph::Graph;
use crate::model::AnalysisResult;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TraceStep {
    pub state: String,
    pub transition: String,
    pub marking: String,
    pub active: String,
    pub elapsed: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct EngineHealth {
    pub name: String,
    pub path: String,
    pub source: String,
    pub external_override: bool,
    pub version: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct BinaryProfile {
    pub name: String,
    pub path: String,
    pub cpu: Option<String>,
    pub arch: Option<String>,
}

/// Shortest path from the initial state class to a reachable deadlock, plus a
/// graph payload that the UI can open as a counterexample preview.
pub fn deadlock_trace(result: &AnalysisResult) -> Option<(Vec<TraceStep>, Graph)> {
    let deadlocks: Vec<usize> = result
        .metrics
        .get("deadlock_states")?
        .as_array()?
        .iter()
        .filter_map(|value| value.as_u64().map(|number| number as usize))
        .collect();
    if deadlocks.is_empty() || result.scg.nodes.is_empty() {
        return None;
    }

    let mut position_by_index: HashMap<i64, usize> = HashMap::new();
    for (position, node) in result.scg.nodes.iter().enumerate() {
        position_by_index.insert(node.index, position);
    }
    let start = position_by_index.get(&0).copied().unwrap_or(0);
    let targets: HashSet<usize> = deadlocks
        .iter()
        .filter_map(|index| position_by_index.get(&(*index as i64)).copied())
        .collect();
    if targets.is_empty() {
        return None;
    }

    let mut adjacency: Vec<Vec<(usize, String)>> = vec![Vec::new(); result.scg.nodes.len()];
    for edge in &result.scg.edges {
        if edge.from < adjacency.len() && edge.to < adjacency.len() {
            adjacency[edge.from].push((edge.to, edge.label.clone()));
        }
    }

    let mut parent: Vec<Option<(usize, String)>> = vec![None; result.scg.nodes.len()];
    let mut visited = vec![false; result.scg.nodes.len()];
    let mut queue = VecDeque::new();
    visited[start] = true;
    queue.push_back(start);
    let mut goal = None;
    while let Some(position) = queue.pop_front() {
        if targets.contains(&position) {
            goal = Some(position);
            break;
        }
        for (next, label) in &adjacency[position] {
            if !visited[*next] {
                visited[*next] = true;
                parent[*next] = Some((position, label.clone()));
                queue.push_back(*next);
            }
        }
    }

    let mut path = Vec::new();
    let mut cursor = goal?;
    loop {
        path.push(cursor);
        match &parent[cursor] {
            Some((previous, _)) => cursor = *previous,
            None => break,
        }
    }
    path.reverse();

    let clamp = |value: &str| -> String {
        let single = value.replace('\n', " ");
        if single.chars().count() > 160 {
            single.chars().take(159).collect::<String>() + "…"
        } else {
            single
        }
    };
    let mut steps = Vec::new();
    for (offset, position) in path.iter().enumerate() {
        let node = &result.scg.nodes[*position];
        let transition = if offset == 0 {
            String::new()
        } else {
            parent[*position]
                .as_ref()
                .map(|(_, label)| clamp(label))
                .unwrap_or_default()
        };
        steps.push(TraceStep {
            state: if node.id.is_empty() {
                format!("s{}", node.index)
            } else {
                node.id.clone()
            },
            transition,
            marking: clamp(&node.marking),
            active: clamp(&node.active),
            elapsed: node.elapsed.clone(),
        });
    }
    let records: Vec<(String, String, String, String)> = steps
        .iter()
        .enumerate()
        .map(|(offset, step)| {
            (
                step.state.clone(),
                if offset + 1 == steps.len() {
                    "deadlock".to_string()
                } else {
                    "state class".to_string()
                },
                step.marking.clone(),
                format!("t={}", step.elapsed),
            )
        })
        .collect();
    let edges: Vec<(usize, usize, String)> = steps
        .windows(2)
        .enumerate()
        .map(|(offset, window)| (offset, offset + 1, window[1].transition.clone()))
        .collect();
    Some((
        steps,
        Graph::from_records("Deadlock counterexample", records, edges),
    ))
}

/// Shortest path in the SCG from `s0` to a specific vertex index.
pub fn shortest_path_to_state(result: &AnalysisResult, target_pos: usize) -> Vec<TraceStep> {
    let n = result.scg.nodes.len();
    if n == 0 || target_pos >= n {
        return Vec::new();
    }
    let start = result
        .scg
        .nodes
        .iter()
        .position(|node| node.index == 0)
        .unwrap_or(0);
    let mut adj: Vec<Vec<(usize, String)>> = vec![Vec::new(); n];
    for edge in &result.scg.edges {
        if edge.from < n && edge.to < n {
            adj[edge.from].push((edge.to, edge.label.clone()));
        }
    }
    let mut parent: Vec<Option<(usize, String)>> = vec![None; n];
    let mut visited = vec![false; n];
    let mut q = VecDeque::new();
    visited[start] = true;
    q.push_back(start);
    while let Some(pos) = q.pop_front() {
        if pos == target_pos {
            break;
        }
        for (next, label) in &adj[pos] {
            if !visited[*next] {
                visited[*next] = true;
                parent[*next] = Some((pos, label.clone()));
                q.push_back(*next);
            }
        }
    }
    if !visited[target_pos] {
        return Vec::new();
    }
    let mut path = Vec::new();
    let mut cur = target_pos;
    loop {
        path.push(cur);
        match &parent[cur] {
            Some((prev, _)) => cur = *prev,
            None => break,
        }
    }
    path.reverse();
    path.iter()
        .enumerate()
        .map(|(offset, &pos)| {
            let node = &result.scg.nodes[pos];
            TraceStep {
                state: if node.id.is_empty() {
                    format!("s{}", node.index)
                } else {
                    node.id.clone()
                },
                transition: if offset == 0 {
                    String::new()
                } else {
                    parent[pos]
                        .as_ref()
                        .map(|(_, l)| l.replace('\n', " "))
                        .unwrap_or_default()
                },
                marking: node.marking.replace('\n', " "),
                active: node.active.replace('\n', " "),
                elapsed: node.elapsed.clone(),
            }
        })
        .collect()
}

/// Representative shortest path from `s0` to the deepest reachable state class (capped at 40 steps).
pub fn shortest_path_to_deepest_state(result: &AnalysisResult) -> Vec<TraceStep> {
    let n = result.scg.nodes.len();
    if n == 0 {
        return Vec::new();
    }
    let start = result
        .scg
        .nodes
        .iter()
        .position(|node| node.index == 0)
        .unwrap_or(0);
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for edge in &result.scg.edges {
        if edge.from < n && edge.to < n {
            adj[edge.from].push(edge.to);
        }
    }
    let mut dist = vec![usize::MAX; n];
    let mut q = VecDeque::new();
    dist[start] = 0;
    q.push_back(start);
    let mut best = start;
    let mut best_d = 0usize;
    while let Some(pos) = q.pop_front() {
        let d = dist[pos];
        if d > best_d && d <= 40 {
            best_d = d;
            best = pos;
        }
        if d >= 40 {
            continue;
        }
        for &next in &adj[pos] {
            if dist[next] == usize::MAX {
                dist[next] = d + 1;
                q.push_back(next);
            }
        }
    }
    shortest_path_to_state(result, best)
}

fn probe_version(path: &Path) -> Option<String> {
    let is_ptpn = path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase().starts_with("ptpn"))
        .unwrap_or(false);
    if is_ptpn {
        let help = engine::hidden_command(path).arg("--help").output().ok()?;
        if help.status.success() {
            return Some("2.0.0".to_string());
        }
        return None;
    }

    let output = engine::hidden_command(path).arg("--version").output().ok()?;
    if output.status.success() {
        let text = if output.stdout.is_empty() {
            String::from_utf8_lossy(&output.stderr).to_string()
        } else {
            String::from_utf8_lossy(&output.stdout).to_string()
        };
        if let Some(line) = text.lines().map(str::trim).find(|line| !line.is_empty()) {
            return Some(line.to_string());
        }
    }
    let help = engine::hidden_command(path).arg("--help").output().ok()?;
    if help.status.success() {
        return String::from_utf8_lossy(&help.stdout)
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .map(str::to_string);
    }
    None
}

pub fn probe_single_engine(name: &str) -> EngineHealth {
    match engine::locate(name, engine::current_mode()) {
        Some(found) => EngineHealth {
            name: name.to_string(),
            path: found.path.display().to_string(),
            source: found.source.as_str().to_string(),
            external_override: found.external_override,
            version: probe_version(&found.path),
        },
        None => EngineHealth {
            name: name.to_string(),
            path: String::new(),
            source: "missing".to_string(),
            external_override: false,
            version: None,
        },
    }
}

pub fn probe_all_engines() -> Vec<EngineHealth> {
    std::thread::scope(|scope| {
        let ptpn = scope.spawn(|| probe_single_engine("ptpn"));
        let elf2tdg = scope.spawn(|| probe_single_engine("elf2tdg"));
        vec![
            ptpn.join().unwrap_or_else(|_| probe_single_engine("ptpn")),
            elf2tdg
                .join()
                .unwrap_or_else(|_| probe_single_engine("elf2tdg")),
        ]
    })
}

fn is_examples_dir(path: &Path) -> bool {
    path.join("ptpn").is_dir() && path.join("elf2tdg").is_dir()
}

pub fn examples_directory() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(value) = std::env::var("PTPN_EXAMPLES_DIR") {
        candidates.push(PathBuf::from(value));
    }
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("examples"),
    );
    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors().take(5) {
            candidates.push(ancestor.join("examples"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("examples"));
    }
    candidates
        .into_iter()
        .find(|candidate| is_examples_dir(candidate))
}

fn profile_field(text: &str, key: &str) -> Option<String> {
    for line in text.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix(key) else {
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

pub fn list_binary_profiles() -> Result<Vec<BinaryProfile>, String> {
    let base = examples_directory()
        .ok_or_else(|| "examples directory not found; cannot list board profiles".to_string())?;
    let directory = base.join("elf2tdg").join("profiles");
    let mut profiles = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&directory) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|value| value.to_str()) != Some("toml") {
                continue;
            }
            let name = path
                .file_stem()
                .and_then(|value| value.to_str())
                .unwrap_or("profile")
                .to_string();
            let text = std::fs::read_to_string(&path).ok();
            profiles.push(BinaryProfile {
                name,
                path: path.display().to_string(),
                cpu: text.as_deref().and_then(|t| profile_field(t, "cpu")),
                arch: text.as_deref().and_then(|t| profile_field(t, "arch")),
            });
        }
    }
    profiles.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(profiles)
}
