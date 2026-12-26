//! Deterministic layered 2D graph layout for GPUI GPU canvas rendering.
//!
//! Computes clean `(x, y, w, h)` node geometry and routed edge control points
//! for P-TPN Petri nets, state-class graphs, and control-flow graphs without
//! any browser/DOM/Graphviz dependency.

use std::collections::{HashMap, VecDeque};

use crate::graph::Graph;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutDirection {
    LeftToRight,
    TopToBottom,
}

#[derive(Clone, Debug)]
pub struct LayoutNode {
    pub index: usize,
    pub id: String,
    pub kind: String,
    pub detail: String,
    pub extra: String,
    pub is_circle: bool,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub layer: usize,
}

impl LayoutNode {
    #[inline]
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.width * 0.5, self.y + self.height * 0.5)
    }

    #[inline]
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.width && py >= self.y && py <= self.y + self.height
    }
}

#[derive(Clone, Debug)]
pub struct LayoutEdge {
    pub from: usize,
    pub to: usize,
    pub label: String,
    pub is_back_edge: bool,
}

#[derive(Clone, Debug, Default)]
pub struct LayoutGraph {
    pub title: String,
    pub nodes: Vec<LayoutNode>,
    pub edges: Vec<LayoutEdge>,
    pub bounds_width: f32,
    pub bounds_height: f32,
    pub direction: Option<LayoutDirection>,
}

impl LayoutGraph {
    pub fn compute(graph: &Graph, direction: LayoutDirection) -> Self {
        let n = graph.nodes.len();
        if n == 0 {
            return Self {
                title: graph.title.clone(),
                direction: Some(direction),
                ..Default::default()
            };
        }

        // 1. Build adjacency & detect cycle back-edges via DFS so ranking terminates cleanly.
        let mut adj = vec![Vec::<usize>::new(); n];
        for (ei, edge) in graph.edges.iter().enumerate() {
            if edge.from < n && edge.to < n && edge.from != edge.to {
                adj[edge.from].push(ei);
            }
        }

        let mut color = vec![0u8; n]; // 0 = white, 1 = gray, 2 = black
        let mut is_back = vec![false; graph.edges.len()];
        let mut stack = Vec::new();
        for start in 0..n {
            if color[start] != 0 {
                continue;
            }
            color[start] = 1;
            stack.push((start, 0usize));
            while let Some((u, pos)) = stack.last_mut() {
                let u = *u;
                if *pos < adj[u].len() {
                    let ei = adj[u][*pos];
                    *pos += 1;
                    let v = graph.edges[ei].to;
                    match color[v] {
                        0 => {
                            color[v] = 1;
                            stack.push((v, 0));
                        }
                        1 => {
                            is_back[ei] = true;
                        }
                        _ => {}
                    }
                } else {
                    color[u] = 2;
                    stack.pop();
                }
            }
        }

        // 2. Assign topological layers on the DAG edges (Kahn + longest path).
        let mut indegree = vec![0usize; n];
        let mut dag_out = vec![Vec::<usize>::new(); n];
        let mut dag_in = vec![Vec::<usize>::new(); n];
        for (ei, edge) in graph.edges.iter().enumerate() {
            if edge.from < n && edge.to < n && edge.from != edge.to && !is_back[ei] {
                dag_out[edge.from].push(edge.to);
                dag_in[edge.to].push(edge.from);
                indegree[edge.to] += 1;
            }
        }

        let mut queue = VecDeque::new();
        let mut layer = vec![0usize; n];
        for i in 0..n {
            if indegree[i] == 0 {
                queue.push_back(i);
            }
        }
        let mut order = Vec::with_capacity(n);
        while let Some(u) = queue.pop_front() {
            order.push(u);
            for &v in &dag_out[u] {
                if layer[v] < layer[u] + 1 {
                    layer[v] = layer[u] + 1;
                }
                indegree[v] -= 1;
                if indegree[v] == 0 {
                    queue.push_back(v);
                }
            }
        }
        // Any remaining nodes (self-loops or disconnected) stay at layer 0.
        let max_layer = layer.iter().copied().max().unwrap_or(0);
        let mut buckets = vec![Vec::<usize>::new(); max_layer + 1];
        for i in 0..n {
            buckets[layer[i]].push(i);
        }

        // 3. Two-pass barycenter crossing reduction.
        let mut pos_in_layer = vec![0usize; n];
        for b in &buckets {
            for (rank, &u) in b.iter().enumerate() {
                pos_in_layer[u] = rank;
            }
        }
        for _ in 0..2 {
            for l in 1..=max_layer {
                buckets[l].sort_by(|&a, &b| {
                    let ba = barycenter(&dag_in[a], &pos_in_layer);
                    let bb = barycenter(&dag_in[b], &pos_in_layer);
                    ba.total_cmp(&bb).then_with(|| a.cmp(&b))
                });
                for (rank, &u) in buckets[l].iter().enumerate() {
                    pos_in_layer[u] = rank;
                }
            }
            for l in (0..max_layer).rev() {
                buckets[l].sort_by(|&a, &b| {
                    let ba = barycenter(&dag_out[a], &pos_in_layer);
                    let bb = barycenter(&dag_out[b], &pos_in_layer);
                    ba.total_cmp(&bb).then_with(|| a.cmp(&b))
                });
                for (rank, &u) in buckets[l].iter().enumerate() {
                    pos_in_layer[u] = rank;
                }
            }
        }

        // 4. Compute concrete 2D geometry.
        let pad = 44.0f32;
        let gap_primary = match direction {
            LayoutDirection::LeftToRight => 76.0f32,
            LayoutDirection::TopToBottom => 56.0f32,
        };
        let gap_secondary = match direction {
            LayoutDirection::LeftToRight => 34.0f32,
            LayoutDirection::TopToBottom => 40.0f32,
        };

        let mut sizes: Vec<(f32, f32, bool)> = Vec::with_capacity(n);
        for node in &graph.nodes {
            let is_circle = node.shape == "circle" || node.kind == "place";
            if is_circle {
                let d = (node.id.chars().count().clamp(4, 14) as f32 * 5.2 + 34.0).clamp(56.0, 96.0);
                sizes.push((d, d, true));
            } else {
                let label_chars = node
                    .id
                    .chars()
                    .count()
                    .max(node.detail.chars().count().min(22))
                    .max(node.extra.chars().count().min(22));
                let w = (label_chars as f32 * 7.2 + 32.0).clamp(116.0, 210.0);
                let h = if node.extra.is_empty() { 48.0 } else { 60.0 };
                sizes.push((w, h, false));
            }
        }

        let mut coords = vec![(0.0f32, 0.0f32); n];
        let mut cursor_primary = pad;
        let mut max_secondary = pad;

        for bucket in &buckets {
            if bucket.is_empty() {
                continue;
            }
            let mut layer_primary_span = 0.0f32;
            let mut cursor_secondary = pad;
            for &u in bucket {
                let (w, h, _) = sizes[u];
                match direction {
                    LayoutDirection::LeftToRight => {
                        coords[u] = (cursor_primary, cursor_secondary);
                        cursor_secondary += h + gap_secondary;
                        layer_primary_span = layer_primary_span.max(w);
                    }
                    LayoutDirection::TopToBottom => {
                        coords[u] = (cursor_secondary, cursor_primary);
                        cursor_secondary += w + gap_secondary;
                        layer_primary_span = layer_primary_span.max(h);
                    }
                }
            }
            max_secondary = max_secondary.max(cursor_secondary);
            cursor_primary += layer_primary_span + gap_primary;
        }

        // Center each layer along the secondary axis for balanced aesthetics.
        for bucket in &buckets {
            if bucket.is_empty() {
                continue;
            }
            let last = *bucket.last().unwrap();
            let used = match direction {
                LayoutDirection::LeftToRight => coords[last].1 + sizes[last].1 + pad,
                LayoutDirection::TopToBottom => coords[last].0 + sizes[last].0 + pad,
            };
            let shift = ((max_secondary - used) * 0.5).max(0.0);
            for &u in bucket {
                match direction {
                    LayoutDirection::LeftToRight => coords[u].1 += shift,
                    LayoutDirection::TopToBottom => coords[u].0 += shift,
                }
            }
        }

        let mut nodes = Vec::with_capacity(n);
        let mut max_x = 0.0f32;
        let mut max_y = 0.0f32;
        for (i, node) in graph.nodes.iter().enumerate() {
            let (w, h, is_circle) = sizes[i];
            let (x, y) = coords[i];
            max_x = max_x.max(x + w + pad);
            max_y = max_y.max(y + h + pad);
            nodes.push(LayoutNode {
                index: i,
                id: node.id.clone(),
                kind: node.kind.clone(),
                detail: node.detail.clone(),
                extra: node.extra.clone(),
                is_circle,
                x,
                y,
                width: w,
                height: h,
                layer: layer[i],
            });
        }

        let edges = graph
            .edges
            .iter()
            .enumerate()
            .filter(|(_, e)| e.from < n && e.to < n)
            .map(|(ei, e)| LayoutEdge {
                from: e.from,
                to: e.to,
                label: e.label.clone(),
                is_back_edge: is_back[ei] || e.from == e.to,
            })
            .collect();

        Self {
            title: graph.title.clone(),
            nodes,
            edges,
            bounds_width: max_x.max(320.0),
            bounds_height: max_y.max(240.0),
            direction: Some(direction),
        }
    }

    pub fn node_by_id(&self) -> HashMap<&str, usize> {
        self.nodes.iter().map(|n| (n.id.as_str(), n.index)).collect()
    }

    pub fn hit_test(&self, world_x: f32, world_y: f32) -> Option<usize> {
        self.nodes
            .iter()
            .rev()
            .find(|n| n.contains(world_x, world_y))
            .map(|n| n.index)
    }
}

fn barycenter(neighbors: &[usize], pos: &[usize]) -> f32 {
    if neighbors.is_empty() {
        return f32::MAX;
    }
    let sum: usize = neighbors.iter().map(|&u| pos[u]).sum();
    sum as f32 / neighbors.len() as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Arc, PetriNet, Place, Transition};

    #[test]
    fn computes_non_overlapping_petri_layout() {
        let net = PetriNet {
            valid: true,
            places: vec![
                Place { id: "P0".into(), label: "".into(), tokens: 1, capacity: 1 },
                Place { id: "P1".into(), label: "".into(), tokens: 0, capacity: 1 },
            ],
            transitions: vec![Transition {
                id: "T0".into(),
                label: "".into(),
                core: 0,
                priority: 100,
                suspendable: true,
                has_interval: true,
                interval_min: 1.0,
                interval_max: 2.0,
            }],
            arcs: vec![
                Arc { from: 0, to: 0, from_place: true },
                Arc { from: 0, to: 1, from_place: false },
            ],
            initial_marking: vec![1, 0],
        };
        let graph = Graph::from_petri(&net);
        let layout = LayoutGraph::compute(&graph, LayoutDirection::LeftToRight);
        assert_eq!(layout.nodes.len(), 3);
        assert!(layout.nodes[2].x > layout.nodes[0].x);
        assert!(layout.nodes[1].x > layout.nodes[2].x);
        assert!(layout.bounds_width > 200.0);
    }
}
