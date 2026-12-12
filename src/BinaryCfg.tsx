import { useEffect, useMemo, useState } from "react";
import "@xyflow/react/dist/style.css";
import {
  Background,
  Controls,
  Handle,
  MarkerType,
  Position,
  ReactFlow,
  type Edge,
  type Node,
  type NodeProps,
} from "@xyflow/react";
import { Eye, Play, RefreshCw, X } from "lucide-react";

import { normalizeHexAddress, type LoopBoundRow } from "./binary/hardwareProfile";
import { useI18n } from "./i18n/context";
import { TermHelp } from "./i18n/TermHelp";
import { Mermaid } from "./Mermaid";
import type {
  BinaryCfgBlock,
  BinaryCfgEdge,
  BinaryFunctionCfg,
  BinaryFunctionRow,
} from "./types";

const str = (value: unknown): string => (typeof value === "string" ? value : "");

function cfgText(cfg: BinaryFunctionCfg): string {
  const lines: string[] = [];
  const source = cfg.source ?? {};
  const instructionCount = cfg.blocks.reduce(
    (sum, block) => sum + (block.instructions?.length ?? 0),
    0,
  );
  lines.push(`${cfg.name || cfg.selector}  @ ${cfg.address || "-"}`);
  lines.push(
    `${cfg.kind || "function"} | ${cfg.language || "-"} | ` +
      `${cfg.blocks.length} blocks | ${cfg.edges.length} edges | ${instructionCount} instructions`,
  );
  const file = str(source.file);
  if (file) lines.push(`source: ${file}:${str(source.line)}`);
  lines.push("", "BLOCKS");
  for (const block of cfg.blocks) {
    const cyclesMin = block.cycles?.min;
    const cyclesMax = block.cycles?.max;
    const cycles =
      cyclesMin === undefined && cyclesMax === undefined
        ? ""
        : `  cycles ${cyclesMin ?? "?"}-${cyclesMax ?? "?"}`;
    lines.push(
      `  ${block.address ?? block.id}  size=${block.size ?? "?"}  ` +
        `${block.terminator ?? "fallthrough"}${cycles}`,
    );
    for (const instruction of block.instructions ?? []) {
      const sourceLocation = instruction.source?.file
        ? `   ; ${instruction.source.file}:${instruction.source.line ?? "?"}`
        : "";
      const text =
        instruction.text ??
        `${instruction.mnemonic ?? ""} ${instruction.operands ?? ""}`.trim();
      lines.push(`    ${instruction.address ?? "-"}  ${text}${sourceLocation}`);
    }
    if ((block.calls ?? []).length > 0) {
      const targets = (block.calls ?? [])
        .map((call) => {
          const target =
            (call.target_function as string | undefined) ??
            (call.target as string | undefined) ??
            (call.site as string | undefined);
          return target ?? "call";
        })
        .join(", ");
      lines.push(`    -> ${targets}`);
    }
    lines.push("");
  }
  return lines.join("\n");
}

type CfgNodeData = {
  block: BinaryCfgBlock;
  entry: boolean;
  selected: boolean;
  onPath: boolean;
  loopBound?: number;
  onSelect?: () => void;
};

type CfgNode = Node<CfgNodeData, "cfgBlock">;

const EDGE_COLORS: Record<string, string> = {
  fallthrough: "#4a6f96",
  branch: "#4fa3ff",
  call: "#b49bff",
  return: "#67e8a2",
};

function cyclesLabel(block: BinaryCfgBlock): string {
  const min = block.cycles?.min;
  const max = block.cycles?.max;
  if (min === undefined && max === undefined) return "";
  return min === max ? `${max} cy` : `${min ?? "?"}..${max ?? "?"} cy`;
}

function CfgBlockCard({ data }: NodeProps<CfgNode>) {
  const block = data.block;
  const instructions = block.instructions?.length ?? 0;
  return (
    <div
      className={`cfg-node ${data.entry ? "entry" : ""} ${data.selected ? "selected" : ""} ${
        data.onPath ? "on-path" : ""
      } term-${(block.terminator ?? "none").replace(/[^a-z]/g, "")}`}
    >
      <Handle type="target" position={Position.Left} className="flow-handle" />
      <div className="cfg-node-head">
        <span className="cfg-node-address">{block.address ?? block.id}</span>
        {data.entry && <span className="cfg-node-entry">ENTRY</span>}
        {data.loopBound !== undefined && (
          <span className="cfg-node-loop">x{data.loopBound}</span>
        )}
      </div>
      <div className="cfg-node-meta">
        <span>{block.terminator ?? "fallthrough"}</span>
        <span>{cyclesLabel(block)}</span>
      </div>
      <div className="cfg-node-foot">
        <span>{instructions} insn</span>
        {(block.calls?.length ?? 0) > 0 && <span>{block.calls!.length} call</span>}
      </div>
      <button
        type="button"
        className="cfg-node-pick nodrag nopan"
        aria-label={`Inspect block ${block.address ?? block.id}`}
        aria-pressed={data.selected}
        onClick={data.onSelect}
      />
      <Handle type="source" position={Position.Right} className="flow-handle" />
    </div>
  );
}

const nodeTypes = { cfgBlock: CfgBlockCard };
const BLOCK_WIDTH = 204;
const BLOCK_HEIGHT = 90;
const HANDLE_SIZE = 6;

function layoutCfg(
  blocks: BinaryCfgBlock[],
  edges: BinaryCfgEdge[],
  entry: string | null,
): { nodes: CfgNode[]; edges: Edge[] } {
  const ids = new Set(blocks.map((block) => block.id));
  const validEdges = edges.filter((edge) => ids.has(edge.from) && ids.has(edge.to));
  const adjacency = new Map<string, string[]>();
  const indegree = new Map<string, number>();
  for (const block of blocks) {
    adjacency.set(block.id, []);
    indegree.set(block.id, 0);
  }
  for (const edge of validEdges) {
    adjacency.get(edge.from)!.push(edge.to);
    indegree.set(edge.to, (indegree.get(edge.to) ?? 0) + 1);
  }
  const levels = new Map<string, number>();
  const start = entry && ids.has(entry) ? entry : blocks[0]?.id;
  const queue: string[] = [];
  if (start) {
    levels.set(start, 0);
    queue.push(start);
  } else {
    for (const block of blocks) {
      if ((indegree.get(block.id) ?? 0) === 0) {
        levels.set(block.id, 0);
        queue.push(block.id);
      }
    }
  }
  while (queue.length > 0) {
    const current = queue.shift() as string;
    const level = levels.get(current) ?? 0;
    for (const next of adjacency.get(current) ?? []) {
      if (!levels.has(next)) {
        levels.set(next, level + 1);
        queue.push(next);
      }
    }
  }
  for (const block of blocks) {
    if (!levels.has(block.id)) levels.set(block.id, 0);
  }
  const rows = new Map<number, number>();
  const nodes: CfgNode[] = blocks.map((block) => {
    const level = levels.get(block.id) ?? 0;
    const row = rows.get(level) ?? 0;
    rows.set(level, row + 1);
    return {
      id: block.id,
      type: "cfgBlock",
      position: { x: level * 300, y: row * 130 },
      width: BLOCK_WIDTH,
      height: BLOCK_HEIGHT,
      ariaLabel: `Basic block ${block.address ?? block.id}`,
      handles: [
        {
          type: "target",
          position: Position.Left,
          x: 0,
          y: (BLOCK_HEIGHT - HANDLE_SIZE) / 2,
          width: HANDLE_SIZE,
          height: HANDLE_SIZE,
        },
        {
          type: "source",
          position: Position.Right,
          x: BLOCK_WIDTH - HANDLE_SIZE,
          y: (BLOCK_HEIGHT - HANDLE_SIZE) / 2,
          width: HANDLE_SIZE,
          height: HANDLE_SIZE,
        },
      ],
      data: { block, entry: block.id === start, selected: false, onPath: false },
    };
  });
  const flowEdges: Edge[] = validEdges.map((edge, index) => ({
    id: `edge-${index}`,
    source: edge.from,
    target: edge.to,
    label: edge.kind ?? "",
    type: "smoothstep",
    animated: Boolean(edge.conditional),
    markerEnd: { type: MarkerType.ArrowClosed, width: 14, height: 14 },
    style: { stroke: EDGE_COLORS[edge.kind ?? ""] ?? "#4a6f96" },
    labelStyle: {
      fill: "#9fc0de",
      fontSize: 9,
      fontFamily: "Cascadia Code, monospace",
    },
    labelBgStyle: { fill: "#0b1422", fillOpacity: 0.9 },
  }));
  return { nodes, edges: flowEdges };
}

function BlockInstructions({
  block,
  existingBound,
  onSetLoopBound,
  onJumpToCallee,
  onTriggerRerun,
}: {
  block: BinaryCfgBlock;
  existingBound?: number;
  onSetLoopBound?: (headerAddress: string, bound: number) => void;
  onJumpToCallee?: (selector: string) => void;
  onTriggerRerun?: () => void;
}) {
  const { m, s } = useI18n();
  const [boundDraft, setBoundDraft] = useState(String(existingBound ?? 16));
  const [stagedFeedback, setStagedFeedback] = useState(false);

  useEffect(() => {
    setBoundDraft(String(existingBound ?? 16));
    setStagedFeedback(false);
  }, [block.id, existingBound]);

  return (
    <div className="cfg-instructions">
      <div className="cfg-inst-head">
        <div className="wb-panel-heading" style={{ marginBottom: 4 }}>
          <span className="sem-eyebrow">{m.elf.cfgBlockSelectedEyebrow}</span>
          {existingBound !== undefined && (
            <span className="wb-step-badge wb-step-badge-ok mono">
              {s.elfSub.cfgCurrentLoopBadge}: {existingBound}x
            </span>
          )}
        </div>
        <div className="mono" style={{ fontWeight: 600, fontSize: 13.5 }}>
          {block.address ?? block.id}
        </div>
        <div className="mono faint">
          {block.terminator ?? "fallthrough"} | {cyclesLabel(block) || "-"} |{" "}
          {block.size ?? "?"} B
        </div>

        {onSetLoopBound && block.address && (
          <div className="cfg-loop-box">
            <label className="tm-inline-toggle">
              <span>
                {m.elf.cfgSetLoopBoundLabel} <TermHelp term="loop_bound" />
              </span>
              <input
                type="number"
                min={1}
                className="tm-small-num"
                aria-label={m.elf.cfgSetLoopBoundLabel}
                value={boundDraft}
                onChange={(e) => setBoundDraft(e.target.value)}
              />
            </label>
            <button
              type="button"
              className="wb-button tm-mini-btn"
              onClick={() => {
                const n = Math.max(1, Math.round(Number(boundDraft) || 1));
                onSetLoopBound(block.address!, n);
                setStagedFeedback(true);
              }}
            >
              {m.elf.cfgSetLoopBoundBtn}
            </button>
          </div>
        )}
        {stagedFeedback && (
          <div className="cfg-staged-hint">
            <span>{m.elf.cfgLoopBoundStagedHint}</span>
            {onTriggerRerun && (
              <button
                type="button"
                className="wb-button wb-primary tm-mini-btn"
                onClick={onTriggerRerun}
              >
                <Play size={12} /> {m.toolbar.rerunTimingDirty}
              </button>
            )}
          </div>
        )}
      </div>

      {Boolean(block.instructions?.length) ? (
        <table className="bin-table cfg-inst-table">
          <thead>
            <tr>
              <th align="left">{s.elfSub.cfgColAddr}</th>
              <th align="left">{s.elfSub.cfgColAsm}</th>
              <th align="left">{s.elfSub.cfgColSrc}</th>
            </tr>
          </thead>
          <tbody>
            {(block.instructions ?? []).map((instruction, index) => (
              <tr
                key={`${instruction.address}-${index}`}
                className={
                  instruction.is_call
                    ? "insn-call"
                    : instruction.is_conditional
                      ? "insn-branch"
                      : instruction.is_return
                        ? "insn-return"
                        : ""
                }
              >
                <td className="mono">{instruction.address ?? "-"}</td>
                <td className="mono cfg-insn-text">
                  {instruction.text ??
                    `${instruction.mnemonic ?? ""} ${instruction.operands ?? ""}`}
                </td>
                <td className="mono faint">
                  {instruction.source?.file
                    ? `${instruction.source.file.split(/[\\/]/).pop()}:${instruction.source.line ?? "?"}`
                    : "-"}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      ) : (
        <p className="wb-muted" style={{ padding: 12 }}>
          {s.elfSub.cfgNoInsnHint}
        </p>
      )}

      {(block.calls?.length ?? 0) > 0 && (
        <div className="cfg-block-calls">
          <span className="sem-eyebrow">{m.elf.cfgCallsEyebrow}</span>
          <div className="tm-edge-list" style={{ marginTop: 6 }}>
            {(block.calls ?? []).map((call, index) => {
              const rawTarget = String(
                (call.target_function as string | undefined) ??
                  (call.target as string | undefined) ??
                  (call.site as string | undefined) ??
                  "call",
              );
              const cleanSelector = rawTarget.replace(/^fn:/, "");
              return onJumpToCallee && !call.unresolved ? (
                <button
                  key={index}
                  type="button"
                  className="cfg-call-chip cfg-call-chip-btn mono"
                  title={m.elf.cfgJumpToCalleeTitle}
                  onClick={() => onJumpToCallee(cleanSelector)}
                >
                  -&gt; {cleanSelector}
                </button>
              ) : (
                <span key={index} className="cfg-call-chip mono">
                  {rawTarget}
                </span>
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
}

export function BinaryCfg({
  cfg,
  loading,
  error,
  selector,
  functionRows,
  loopBounds,
  highlightPath,
  hasProgramGraph,
  onSelectFunction,
  onClearHighlightPath,
  onOpenProgramGraph,
  onReload,
  onSetLoopBound,
  onTriggerRerun,
}: {
  cfg: BinaryFunctionCfg | null;
  loading: boolean;
  error: string | null;
  selector: string;
  functionRows?: BinaryFunctionRow[];
  loopBounds?: LoopBoundRow[];
  highlightPath?: string[] | null;
  hasProgramGraph?: boolean;
  onSelectFunction?: (selector: string) => void;
  onClearHighlightPath?: () => void;
  onOpenProgramGraph?: () => void;
  onReload: () => void;
  onSetLoopBound?: (headerAddress: string, bound: number) => void;
  onTriggerRerun?: () => void;
}) {
  const { m, s } = useI18n();
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [view, setView] = useState<"graph" | "text" | "mmd">("graph");

  useEffect(() => {
    setSelectedId(cfg?.entry ?? cfg?.blocks[0]?.id ?? null);
  }, [cfg]);

  const loopBoundMap = useMemo(() => {
    const map = new Map<string, number>();
    for (const lb of loopBounds ?? []) {
      map.set(normalizeHexAddress(lb.header).toLowerCase(), lb.bound);
    }
    return map;
  }, [loopBounds]);

  const boundForBlock = (b: BinaryCfgBlock | null): number | undefined => {
    if (!b?.address) return undefined;
    return loopBoundMap.get(normalizeHexAddress(b.address).toLowerCase());
  };

  const layout = useMemo(() => {
    if (!cfg) return { nodes: [], edges: [] };
    return layoutCfg(cfg.blocks, cfg.edges, cfg.entry);
  }, [cfg]);

  const pathSet = useMemo(() => new Set(highlightPath ?? []), [highlightPath]);
  const nodes = useMemo(
    () =>
      layout.nodes.map((node) => ({
        ...node,
        data: {
          ...node.data,
          selected: node.id === selectedId,
          onPath: pathSet.has(node.id),
          loopBound: boundForBlock(node.data.block),
          onSelect: () => setSelectedId(node.id),
        },
      })),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [layout.nodes, pathSet, selectedId, loopBoundMap],
  );

  const edges = useMemo(() => {
    if (!highlightPath?.length) return layout.edges;
    const steps = new Map<string, Set<string>>();
    for (let index = 1; index < highlightPath.length; index += 1) {
      const source = highlightPath[index - 1];
      const targets = steps.get(source) ?? new Set<string>();
      targets.add(highlightPath[index]);
      steps.set(source, targets);
    }
    return layout.edges.map((edge) =>
      steps.get(edge.source)?.has(edge.target)
        ? {
            ...edge,
            animated: false,
            style: { ...edge.style, stroke: "#f3ca85", strokeWidth: 2.2 },
            markerEnd: {
              type: MarkerType.ArrowClosed,
              width: 14,
              height: 14,
              color: "#f3ca85",
            },
          }
        : edge,
    );
  }, [highlightPath, layout.edges]);

  const selectedBlock = cfg?.blocks.find((block) => block.id === selectedId) ?? null;
  const activeView = view === "mmd" && !cfg?.cfg_mermaid ? "graph" : view;
  const highlightedCount = nodes.filter((node) => node.data.onPath).length;
  const instructionCount =
    cfg?.blocks.reduce((sum, block) => sum + (block.instructions?.length ?? 0), 0) ?? 0;

  return (
    <div className="bin-cfg">
      <div className="cfg-toolbar">
        <div className="cfg-toolbar-title">
          {functionRows && functionRows.length > 0 && onSelectFunction ? (
            <label className="cfg-fn-picker">
              <span>{m.elf.cfgFunctionPickerLabel}:</span>
              <select
                className="mono"
                value={
                  functionRows.find(
                    (r) =>
                      r.address === cfg?.address ||
                      r.name === cfg?.name ||
                      r.address === selector ||
                      r.name === selector,
                  )?.address ||
                  functionRows.find((r) => r.name === selector)?.name ||
                  ""
                }
                onChange={(e) => {
                  if (e.target.value) onSelectFunction(e.target.value);
                }}
              >
                {!cfg && <option value="">--</option>}
                {functionRows.map((row, idx) => {
                  const val = row.address || row.name || row.id || "";
                  return (
                    <option key={`${val}-${idx}`} value={val}>
                      {row.name || row.address || "fn"} {row.address ? `(${row.address})` : ""}
                    </option>
                  );
                })}
              </select>
            </label>
          ) : (
            <h3>{cfg?.name || selector}</h3>
          )}
          {cfg && (
            <div className="mono faint" style={{ marginTop: 4 }}>
              {cfg.name} @ {cfg.address || "-"} | {cfg.blocks.length} blocks |{" "}
              {cfg.edges.length} edges | {instructionCount} insns
            </div>
          )}
        </div>

        <div className="cfg-toolbar-actions">
          <div className="cfg-tabs">
            {(
              [
                ["graph", m.elf.cfgViewGraph],
                ["text", m.elf.cfgViewAsmText],
                ["mmd", m.elf.cfgViewMermaid],
              ] as const
            )
              .filter(([val]) => val !== "mmd" || Boolean(cfg?.cfg_mermaid))
              .map(([val, label]) => (
                <button
                  key={val}
                  type="button"
                  className={`wb-button tm-mini-btn ${activeView === val ? "wb-primary" : ""}`}
                  aria-pressed={activeView === val}
                  onClick={() => setView(val)}
                >
                  {label}
                </button>
              ))}
          </div>

          <button type="button" className="wb-button tm-mini-btn" onClick={onReload}>
            <RefreshCw size={13} /> {m.elf.cfgReloadBtn}
          </button>

          {hasProgramGraph && onOpenProgramGraph && (
            <button type="button" className="wb-button tm-mini-btn" onClick={onOpenProgramGraph}>
              <Eye size={13} /> {m.elf.cfgProgramGraphBtn}
            </button>
          )}
        </div>
      </div>

      {loading ? (
        <div className="bin-cfg-empty">
          <RefreshCw size={20} className="spin" />
          <p role="status">
            {s.elfSub.cfgLoadingPrompt} <strong className="mono">{selector}</strong>
          </p>
        </div>
      ) : error ? (
        <div className="bin-cfg-empty">
          <p className="wb-error-text" role="alert">
            {error}
          </p>
          <button type="button" className="wb-button" onClick={onReload}>
            {s.elfSub.cfgTryAgain}
          </button>
        </div>
      ) : !cfg ? (
        <div className="bin-cfg-empty">
          <p>{s.elfSub.cfgEmptyPrompt}</p>
        </div>
      ) : activeView === "graph" ? (
        <div className="cfg-evidence-grid">
          <div className="cfg-graph">
            {pathSet.size > 0 && (
              <div className="cfg-path-badge">
                <span>
                  {m.elf.cfgLongestPathBadge} ({highlightedCount}/{pathSet.size})
                </span>
                {onClearHighlightPath && (
                  <button
                    type="button"
                    className="wb-button wb-icon"
                    title={s.elfSub.cfgClearPathBtn}
                    onClick={onClearHighlightPath}
                  >
                    <X size={13} />
                  </button>
                )}
              </div>
            )}
            <ReactFlow
              nodes={nodes}
              edges={edges}
              nodeTypes={nodeTypes}
              fitView
              fitViewOptions={{ padding: 0.18 }}
              minZoom={0.2}
              maxZoom={1.6}
              nodesDraggable={false}
              nodesConnectable={false}
              proOptions={{ hideAttribution: true }}
            >
              <Background gap={22} size={1} color="#14283f" />
              <Controls showInteractive={false} />
            </ReactFlow>
          </div>
          {selectedBlock && (
            <BlockInstructions
              block={selectedBlock}
              existingBound={boundForBlock(selectedBlock)}
              onSetLoopBound={onSetLoopBound}
              onJumpToCallee={onSelectFunction}
              onTriggerRerun={onTriggerRerun}
            />
          )}
        </div>
      ) : activeView === "text" ? (
        <pre className="cfg-text">{cfgText(cfg)}</pre>
      ) : (
        <div className="cfg-mermaid">
          <Mermaid chart={cfg.cfg_mermaid} />
        </div>
      )}

      {cfg && cfg.caveats.length > 0 && (
        <details className="wb-panel wb-disclosure cfg-caveats">
          <summary>{m.elf.caveatsDisclosureTitle}</summary>
          <ul>
            {cfg.caveats.map((caveat) => (
              <li key={caveat}>{caveat}</li>
            ))}
          </ul>
        </details>
      )}
    </div>
  );
}
