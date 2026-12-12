import { useMemo, useState } from "react";
import "@xyflow/react/dist/style.css";
import {
  Background,
  BackgroundVariant,
  Controls,
  Handle,
  MarkerType,
  Position,
  ReactFlow,
  type Connection,
  type Edge,
  type Node,
  type NodeProps,
} from "@xyflow/react";
import { GitFork, Plus, Trash2 } from "lucide-react";
import {
  formatSegmentsSummary,
  type DependencyKind,
  type DependencySpec,
  type SystemModel,
  type TaskSpec,
} from "../model/systemModel";
import { policyCapabilities } from "../model/validate";

const CORE_PALETTE = [
  "#7be3ce",
  "#bcb4ff",
  "#f3ca85",
  "#7dd3fc",
  "#f9a8d4",
  "#a7f3d0",
  "#fca5a5",
  "#fde047",
];

type TaskNodeData = {
  taskId: string;
  kind: string;
  coreLabel: string;
  coreColor: string;
  timingText: string;
  locksText: string;
  selected: boolean;
  joinPolicy?: "or" | "and";
  isSync?: boolean;
};

type TaskFlowNode = Node<TaskNodeData, "taskCard">;

function TaskGraphCard({ data }: NodeProps<TaskFlowNode>) {
  if (data.isSync) {
    return (
      <div className={`tm-sync-node ${data.selected ? "tm-node-selected" : ""}`}>
        <Handle type="target" position={Position.Left} className="flow-handle" />
        <span className="mono">{data.kind.toUpperCase()}</span>
        <Handle type="source" position={Position.Right} className="flow-handle" />
      </div>
    );
  }
  return (
    <div
      className={`tm-graph-node ${data.selected ? "tm-node-selected" : ""}`}
      style={{ borderLeftColor: data.coreColor }}
    >
      <Handle type="target" position={Position.Left} className="flow-handle" />
      <div className="tm-graph-node-top">
        <strong className="mono">{data.taskId}</strong>
        <span className="tm-core-tag" style={{ color: data.coreColor }}>
          {data.coreLabel}
        </span>
      </div>
      <div className="tm-graph-node-meta">
        <span>
          {data.kind}
          {data.joinPolicy === "and" ? " | AND-join" : ""}
        </span>
        <span className="mono">{data.timingText}</span>
      </div>
      {data.locksText && <div className="tm-graph-node-locks mono">{data.locksText}</div>}
      <Handle type="source" position={Position.Right} className="flow-handle" />
    </div>
  );
}

const nodeTypes = { taskCard: TaskGraphCard };

function computeLayeredLayout(model: SystemModel): Map<string, { x: number; y: number }> {
  const ranks = new Map<string, number>();
  for (const t of model.tasks) ranks.set(t.id, 0);

  for (let iter = 0; iter < model.tasks.length + 2; iter += 1) {
    for (const dep of model.edges) {
      let maxSrc = 0;
      for (const s of dep.sources) {
        maxSrc = Math.max(maxSrc, ranks.get(s) ?? 0);
      }
      const nextRank = maxSrc + (dep.kind === "fork" || dep.kind === "join" ? 2 : 1);
      for (const t of dep.targets) {
        if ((ranks.get(t) ?? 0) < nextRank) {
          ranks.set(t, nextRank);
        }
      }
    }
  }

  const columns = new Map<number, string[]>();
  for (const t of model.tasks) {
    const r = ranks.get(t.id) ?? 0;
    const list = columns.get(r) ?? [];
    list.push(t.id);
    columns.set(r, list);
  }

  const positions = new Map<string, { x: number; y: number }>();
  for (const [col, ids] of columns.entries()) {
    ids.forEach((id, row) => {
      positions.set(id, { x: 60 + col * 240, y: 50 + row * 115 });
    });
  }
  return positions;
}

export function DependencyGraph({
  model,
  activePolicy,
  selectedTaskId,
  selectedEdgeId,
  disabled,
  onSelectTask,
  onSelectEdge,
  onUpdateTask,
  onAddEdge,
  onDeleteEdge,
}: {
  model: SystemModel;
  activePolicy: string;
  selectedTaskId: string | null;
  selectedEdgeId: string | null;
  disabled?: boolean;
  onSelectTask: (taskId: string) => void;
  onSelectEdge: (edgeId: string) => void;
  onUpdateTask: (taskId: string, updater: (prev: TaskSpec) => TaskSpec) => void;
  onAddEdge: (edge: Omit<DependencySpec, "id">) => void;
  onDeleteEdge: (edgeId: string) => void;
}) {
  const [newKind, setNewKind] = useState<DependencyKind>("seq");
  const [sourcesText, setSourcesText] = useState("");
  const [targetsText, setTargetsText] = useState("");
  const caps = policyCapabilities(activePolicy);

  const autoPositions = useMemo(() => computeLayeredLayout(model), [model]);

  const { nodes, edges } = useMemo(() => {
    const flowNodes: TaskFlowNode[] = model.tasks.map((task) => {
      const coreIdx = task.placement.core ?? 0;
      const coreColor =
        task.placement.allowed === "any"
          ? "#a7b5c6"
          : CORE_PALETTE[Math.abs(coreIdx) % CORE_PALETTE.length];
      const pos = task.position ?? autoPositions.get(task.id) ?? { x: 80, y: 80 };
      return {
        id: task.id,
        type: "taskCard",
        position: pos,
        data: {
          taskId: task.id,
          kind: task.kind,
          coreLabel: task.placement.allowed === "any" ? "any" : `c${coreIdx}`,
          coreColor,
          timingText: formatSegmentsSummary(task, model.timeUnit),
          locksText: task.locks.length > 0 ? `locks: ${task.locks.join(", ")}` : "",
          joinPolicy: task.joinPolicy,
          selected: task.id === selectedTaskId,
        },
      };
    });

    const flowEdges: Edge[] = [];
    for (const dep of model.edges) {
      const selected = dep.id === selectedEdgeId;
      const stroke =
        dep.kind === "alt" ? "#f3ca85" : dep.kind === "fork" || dep.kind === "join" ? "#bcb4ff" : "#7be3ce";

      if ((dep.kind === "fork" && dep.targets.length > 1) || (dep.kind === "join" && dep.sources.length > 1)) {
        const syncNodeId = `sync:${dep.id}`;
        const srcAnchor = dep.sources[0];
        const dstAnchor = dep.targets[0];
        const p1 =
          model.tasks.find((t) => t.id === srcAnchor)?.position ??
          autoPositions.get(srcAnchor) ??
          { x: 80, y: 80 };
        const p2 =
          model.tasks.find((t) => t.id === dstAnchor)?.position ??
          autoPositions.get(dstAnchor) ??
          { x: 320, y: 80 };

        flowNodes.push({
          id: syncNodeId,
          type: "taskCard",
          position: { x: (p1.x + p2.x) / 2 + 30, y: (p1.y + p2.y) / 2 + 12 },
          draggable: false,
          data: {
            taskId: syncNodeId,
            kind: dep.kind,
            coreLabel: "",
            coreColor: stroke,
            timingText: "",
            locksText: "",
            selected,
            isSync: true,
          },
        });

        dep.sources.forEach((src, i) => {
          flowEdges.push({
            id: `${dep.id}:in:${i}`,
            source: src,
            target: syncNodeId,
            markerEnd: { type: MarkerType.ArrowClosed, color: stroke },
            style: { stroke, strokeWidth: selected ? 2.4 : 1.6 },
            data: { depId: dep.id },
          });
        });
        dep.targets.forEach((dst, i) => {
          flowEdges.push({
            id: `${dep.id}:out:${i}`,
            source: syncNodeId,
            target: dst,
            markerEnd: { type: MarkerType.ArrowClosed, color: stroke },
            style: { stroke, strokeWidth: selected ? 2.4 : 1.6 },
            data: { depId: dep.id },
          });
        });
      } else {
        dep.sources.forEach((src, si) => {
          dep.targets.forEach((dst, ti) => {
            flowEdges.push({
              id: `${dep.id}:${si}:${ti}`,
              source: src,
              target: dst,
              label: dep.kind === "alt" ? "XOR branch" : dep.label || undefined,
              markerEnd: { type: MarkerType.ArrowClosed, color: stroke },
              style: {
                stroke,
                strokeWidth: selected ? 2.4 : 1.6,
                strokeDasharray: dep.kind === "alt" ? "5 4" : undefined,
              },
              data: { depId: dep.id },
            });
          });
        });
      }
    }

    return { nodes: flowNodes, edges: flowEdges };
  }, [model, autoPositions, selectedTaskId, selectedEdgeId]);

  const handleConnect = (connection: Connection) => {
    if (disabled || !connection.source || !connection.target) return;
    if (connection.source.startsWith("sync:") || connection.target.startsWith("sync:")) return;
    if (connection.source === connection.target) return;
    onAddEdge({
      kind: "seq",
      sources: [connection.source],
      targets: [connection.target],
    });
  };

  const submitManualEdge = () => {
    const parseIds = (raw: string) =>
      raw
        .split(/[\s,|]+/)
        .map((s) => s.trim())
        .filter(Boolean);
    const sources = parseIds(sourcesText);
    const targets = parseIds(targetsText);
    if (sources.length === 0 || targets.length === 0) return;
    const effectiveKind: DependencyKind =
      newKind === "seq" && targets.length > 1
        ? "fork"
        : newKind === "seq" && sources.length > 1
          ? "join"
          : newKind;
    onAddEdge({ kind: effectiveKind, sources, targets });
    setSourcesText("");
    setTargetsText("");
  };

  return (
    <div className="tm-dep-editor">
      {caps.forbidsDependencies && (
        <div className="wb-notice wb-notice-warning">
          <GitFork size={18} />
          <div>
            <h2>Dependencies disabled under {activePolicy.toUpperCase()}</h2>
            <p>
              The {activePolicy.toUpperCase()} scheduler supports independent tasks only. Remove
              dependency edges below or switch to fixed / RM / DM / PIP / PCP / SRP.
            </p>
          </div>
        </div>
      )}

      <div className="tm-toolbar">
        <select
          aria-label="New dependency kind"
          disabled={disabled}
          value={newKind}
          onChange={(e) => setNewKind(e.target.value as DependencyKind)}
        >
          <option value="seq">Sequential (A -&gt; B)</option>
          <option value="fork">AND Fork (A -&gt; B, C)</option>
          <option value="join">AND Join (A, B -&gt; C)</option>
          <option value="alt">XOR Branch (A -&gt; B | C)</option>
        </select>
        <input
          list="tm-dep-task-ids"
          disabled={disabled}
          placeholder={newKind === "join" ? "Sources: sensor, logger" : "Source task"}
          value={sourcesText}
          onChange={(e) => setSourcesText(e.target.value)}
        />
        <span className="mono">-&gt;</span>
        <input
          list="tm-dep-task-ids"
          disabled={disabled}
          placeholder={newKind === "fork" || newKind === "alt" ? "Targets: fusion, logger" : "Target task"}
          value={targetsText}
          onChange={(e) => setTargetsText(e.target.value)}
        />
        <datalist id="tm-dep-task-ids">
          {model.tasks.map((t) => (
            <option key={t.id} value={t.id} />
          ))}
        </datalist>
        <button
          type="button"
          className="wb-button wb-primary"
          disabled={disabled || !sourcesText.trim() || !targetsText.trim()}
          onClick={submitManualEdge}
        >
          <Plus size={14} /> Add edge
        </button>
      </div>

      <div className="tm-dep-canvas">
        <ReactFlow
          nodes={nodes}
          edges={edges}
          nodeTypes={nodeTypes}
          fitView
          onConnect={handleConnect}
          onNodeClick={(_, node) => {
            if (node.id.startsWith("sync:")) {
              onSelectEdge(node.id.slice("sync:".length));
            } else {
              onSelectTask(node.id);
            }
          }}
          onNodeDragStop={(_, node) => {
            if (!node.id.startsWith("sync:")) {
              onUpdateTask(node.id, (prev) => ({
                ...prev,
                position: { x: Math.round(node.position.x), y: Math.round(node.position.y) },
              }));
            }
          }}
          onEdgeClick={(_, edge) => {
            const depId = (edge.data as { depId?: string } | undefined)?.depId;
            if (depId) onSelectEdge(depId);
          }}
        >
          <Background variant={BackgroundVariant.Dots} gap={18} size={1} color="#283546" />
          <Controls showInteractive={false} />
        </ReactFlow>
      </div>

      {model.edges.length > 0 && (
        <section className="wb-panel">
          <h2>Declared dependencies ({model.edges.length})</h2>
          <div className="tm-edge-list">
            {model.edges.map((dep) => (
              <div
                key={dep.id}
                className={`tm-edge-pill ${dep.id === selectedEdgeId ? "tm-edge-selected" : ""}`}
                onClick={() => onSelectEdge(dep.id)}
              >
                <span className="tm-mini-pill">{dep.kind}</span>
                <span className="mono">
                  {dep.sources.join(dep.kind === "alt" ? " | " : ", ")} -&gt;{" "}
                  {dep.targets.join(dep.kind === "alt" ? " | " : ", ")}
                </span>
                {dep.label && <small className="mono">[{dep.label}]</small>}
                <button
                  type="button"
                  aria-label={`Delete ${dep.id}`}
                  disabled={disabled}
                  onClick={(e) => {
                    e.stopPropagation();
                    onDeleteEdge(dep.id);
                  }}
                >
                  <Trash2 size={13} />
                </button>
              </div>
            ))}
          </div>
        </section>
      )}
    </div>
  );
}
