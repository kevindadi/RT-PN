import { useCallback, useReducer } from "react";
import {
  createEmptySystemModel,
  normalizeSystemModel,
  normalizeTaskSegments,
  type ChainSpec,
  type DependencySpec,
  type ElfSystemCandidates,
  type LockSpec,
  type SystemModel,
  type TaskSpec,
} from "./systemModel";

export interface ModelHistoryState {
  past: SystemModel[];
  present: SystemModel | null;
  future: SystemModel[];
  dirty: boolean;
  version: number;
}

export type ModelAction =
  | { type: "load"; model: SystemModel; markDirty?: boolean }
  | { type: "clear" }
  | { type: "mark_saved"; path?: string }
  | {
      type: "update_system";
      patch: Partial<
        Pick<
          SystemModel,
          | "name"
          | "cores"
          | "coresPerCpu"
          | "timeUnit"
          | "policy"
          | "taskPlaceCapacity"
          | "corePolicies"
          | "chains"
        >
      >;
    }
  | { type: "update_task"; taskId: string; updater: (task: TaskSpec) => TaskSpec }
  | { type: "rename_task"; oldId: string; newId: string }
  | { type: "add_task"; task?: Partial<TaskSpec> }
  | { type: "delete_tasks"; taskIds: string[] }
  | { type: "batch_update_tasks"; taskIds: string[]; updater: (task: TaskSpec) => TaskSpec }
  | { type: "apply_allocation"; assignment: Array<{ task: string; core: number }> }
  | { type: "upsert_lock"; lock: LockSpec }
  | { type: "delete_lock"; lockId: string }
  | { type: "upsert_chain"; chain: ChainSpec }
  | { type: "delete_chain"; chainId: string }
  | { type: "add_edge"; edge: Omit<DependencySpec, "id"> }
  | { type: "update_edge"; edgeId: string; patch: Partial<DependencySpec> }
  | { type: "delete_edge"; edgeId: string }
  | { type: "refresh_elf_timings"; candidates: ElfSystemCandidates; runId: string }
  | { type: "undo" }
  | { type: "redo" };

const MAX_HISTORY = 50;

function commit(state: ModelHistoryState, nextRaw: SystemModel): ModelHistoryState {
  const next = normalizeSystemModel(nextRaw);
  const past = state.present ? [...state.past.slice(-(MAX_HISTORY - 1)), state.present] : state.past;
  return {
    past,
    present: next,
    future: [],
    dirty: true,
    version: state.version + 1,
  };
}

function uniqueTaskId(existing: TaskSpec[], base = "task"): string {
  const ids = new Set(existing.map((t) => t.id));
  let index = existing.length + 1;
  while (ids.has(`${base}_${index}`)) index += 1;
  return `${base}_${index}`;
}

function uniqueEdgeId(existing: DependencySpec[]): string {
  const ids = new Set(existing.map((e) => e.id));
  let index = existing.length + 1;
  while (ids.has(`dep_${index}`)) index += 1;
  return `dep_${index}`;
}

export function modelReducer(state: ModelHistoryState, action: ModelAction): ModelHistoryState {
  switch (action.type) {
    case "load":
      return {
        past: [],
        present: normalizeSystemModel(action.model),
        future: [],
        dirty: Boolean(action.markDirty),
        version: state.version + 1,
      };
    case "clear":
      return { past: [], present: null, future: [], dirty: false, version: state.version + 1 };
    case "mark_saved":
      if (!state.present) return state;
      return {
        ...state,
        present: action.path
          ? { ...state.present, origin: { ...state.present.origin, path: action.path } }
          : state.present,
        dirty: false,
      };
    case "undo": {
      if (state.past.length === 0 || !state.present) return state;
      const previous = state.past[state.past.length - 1];
      return {
        past: state.past.slice(0, -1),
        present: previous,
        future: [state.present, ...state.future],
        dirty: true,
        version: state.version + 1,
      };
    }
    case "redo": {
      if (state.future.length === 0 || !state.present) return state;
      const [next, ...rest] = state.future;
      return {
        past: [...state.past, state.present],
        present: next,
        future: rest,
        dirty: true,
        version: state.version + 1,
      };
    }
    case "update_system": {
      if (!state.present) return state;
      return commit(state, { ...state.present, ...action.patch });
    }
    case "update_task": {
      if (!state.present) return state;
      const tasks = state.present.tasks.map((task) =>
        task.id === action.taskId ? normalizeTaskSegments(action.updater(task)) : task,
      );
      return commit(state, { ...state.present, tasks });
    }
    case "rename_task": {
      if (!state.present) return state;
      const trimmed = action.newId.trim();
      if (!trimmed || trimmed === action.oldId) return state;
      if (state.present.tasks.some((t) => t.id === trimmed)) return state;
      const tasks = state.present.tasks.map((t) =>
        t.id === action.oldId ? { ...t, id: trimmed } : t,
      );
      const edges = state.present.edges.map((edge) => ({
        ...edge,
        sources: edge.sources.map((s) => (s === action.oldId ? trimmed : s)),
        targets: edge.targets.map((t) => (t === action.oldId ? trimmed : t)),
      }));
      const chains = (state.present.chains ?? []).map((chain) => ({
        ...chain,
        tasks: chain.tasks.map((t) => (t === action.oldId ? trimmed : t)),
      }));
      return commit(state, { ...state.present, tasks, edges, chains });
    }
    case "add_task": {
      const current = state.present ?? createEmptySystemModel();
      const id = action.task?.id?.trim() || uniqueTaskId(current.tasks);
      const newTask: TaskSpec = normalizeTaskSegments({
        id,
        kind: action.task?.kind ?? "periodic",
        activation: action.task?.activation ?? { period: 100, start: true, end: true },
        deadline: action.task?.deadline ?? 100,
        priority: action.task?.priority ?? 100,
        placement: action.task?.placement ?? { core: 0 },
        locks: action.task?.locks ?? [],
        segments: action.task?.segments ?? [{ min: 1, max: 2, label: "exec" }],
        timing: action.task?.timing ?? { kind: "manual", provenance: "estimated" },
        irq: action.task?.irq,
        position: action.task?.position,
      });
      return commit(state, { ...current, tasks: [...current.tasks, newTask] });
    }
    case "delete_tasks": {
      if (!state.present || action.taskIds.length === 0) return state;
      const removeSet = new Set(action.taskIds);
      const tasks = state.present.tasks.filter((t) => !removeSet.has(t.id));
      const edges = state.present.edges
        .map((edge) => ({
          ...edge,
          sources: edge.sources.filter((s) => !removeSet.has(s)),
          targets: edge.targets.filter((t) => !removeSet.has(t)),
        }))
        .filter((edge) => edge.sources.length > 0 && edge.targets.length > 0);
      const chains = (state.present.chains ?? []).map((chain) => ({
        ...chain,
        tasks: chain.tasks.filter((t) => !removeSet.has(t)),
      }));
      return commit(state, { ...state.present, tasks, edges, chains });
    }
    case "batch_update_tasks": {
      if (!state.present || action.taskIds.length === 0) return state;
      const targetSet = new Set(action.taskIds);
      const tasks = state.present.tasks.map((task) =>
        targetSet.has(task.id) ? normalizeTaskSegments(action.updater(task)) : task,
      );
      return commit(state, { ...state.present, tasks });
    }
    case "apply_allocation": {
      if (!state.present || action.assignment.length === 0) return state;
      const map = new Map(action.assignment.map((a) => [a.task, a.core]));
      const tasks = state.present.tasks.map((task) => {
        const assigned = map.get(task.id);
        if (assigned === undefined) return task;
        return {
          ...task,
          placement: {
            core: assigned,
            allowed: Array.isArray(task.placement.allowed) ? task.placement.allowed : undefined,
          },
        };
      });
      return commit(state, { ...state.present, tasks });
    }
    case "upsert_lock": {
      if (!state.present) return state;
      const id = action.lock.id.trim();
      if (!id) return state;
      const normalizedLock: LockSpec = {
        ...action.lock,
        id,
        kind:
          action.lock.kind === "spin" || action.lock.kind === "mutex"
            ? action.lock.kind
            : id.startsWith("spin")
              ? "spin"
              : "mutex",
      };
      const exists = state.present.locks.some((l) => l.id === id);
      const locks = exists
        ? state.present.locks.map((l) => (l.id === id ? normalizedLock : l))
        : [...state.present.locks, normalizedLock];
      return commit(state, { ...state.present, locks });
    }
    case "upsert_chain": {
      if (!state.present) return state;
      const id = action.chain.id.trim();
      if (!id) return state;
      const current = state.present.chains ?? [];
      const nextChain: ChainSpec = { ...action.chain, id };
      const exists = current.some((c) => c.id === id);
      const chains = exists
        ? current.map((c) => (c.id === id ? nextChain : c))
        : [...current, nextChain];
      return commit(state, { ...state.present, chains });
    }
    case "delete_chain": {
      if (!state.present) return state;
      const chains = (state.present.chains ?? []).filter((c) => c.id !== action.chainId);
      return commit(state, { ...state.present, chains });
    }
    case "delete_lock": {
      if (!state.present) return state;
      const locks = state.present.locks.filter((l) => l.id !== action.lockId);
      const tasks = state.present.tasks.map((task) =>
        task.locks.includes(action.lockId)
          ? normalizeTaskSegments({
              ...task,
              locks: task.locks.filter((id) => id !== action.lockId),
            })
          : task,
      );
      return commit(state, { ...state.present, locks, tasks });
    }
    case "add_edge": {
      if (!state.present) return state;
      const id = uniqueEdgeId(state.present.edges);
      return commit(state, {
        ...state.present,
        edges: [...state.present.edges, { ...action.edge, id }],
      });
    }
    case "update_edge": {
      if (!state.present) return state;
      const edges = state.present.edges.map((edge) =>
        edge.id === action.edgeId ? { ...edge, ...action.patch } : edge,
      );
      return commit(state, { ...state.present, edges });
    }
    case "delete_edge": {
      if (!state.present) return state;
      const edges = state.present.edges.filter((edge) => edge.id !== action.edgeId);
      return commit(state, { ...state.present, edges });
    }
    case "refresh_elf_timings": {
      if (!state.present) return state;
      const byRoot = new Map(action.candidates.tasks.map((c) => [c.name, c]));
      const byFn = new Map(action.candidates.tasks.map((c) => [c.functionId, c]));
      const tasks = state.present.tasks.map((task) => {
        if (task.timing.kind !== "elf2tdg") return task;
        const match =
          (task.timing.functionId ? byFn.get(task.timing.functionId) : undefined) ??
          byRoot.get(task.timing.root);
        if (!match) return task;
        const nextTiming = {
          ...task.timing,
          runId: action.runId,
          elfPath: action.candidates.elfPath || task.timing.elfPath,
          bcetCycles: match.bcetCycles ?? undefined,
          wcetCycles: match.wcetCycles,
          frequencyHz: action.candidates.frequencyHz ?? task.timing.frequencyHz,
          status: match.status,
          artifactSha256: action.candidates.profileSha256 ?? task.timing.artifactSha256,
        };
        const updated: TaskSpec = { ...task, timing: nextTiming };
        if (nextTiming.split === "whole" && updated.segments.length > 0) {
          const lo = Math.max(0, Math.floor(nextTiming.bcetCycles ?? nextTiming.wcetCycles));
          const hi = Math.max(lo, Math.ceil(nextTiming.wcetCycles));
          updated.segments = updated.segments.map((seg, idx) =>
            idx === 0 ? { ...seg, min: lo, max: hi } : seg,
          );
        }
        return normalizeTaskSegments(updated);
      });
      return commit(state, { ...state.present, tasks });
    }
    default:
      return state;
  }
}

export function useModelStore() {
  const [state, dispatch] = useReducer(modelReducer, {
    past: [],
    present: null,
    future: [],
    dirty: false,
    version: 0,
  });

  const loadModel = useCallback((model: SystemModel, markDirty = false) => {
    dispatch({ type: "load", model, markDirty });
  }, []);

  const clearModel = useCallback(() => dispatch({ type: "clear" }), []);

  return {
    model: state.present,
    dirty: state.dirty,
    version: state.version,
    canUndo: state.past.length > 0,
    canRedo: state.future.length > 0,
    dispatch,
    loadModel,
    clearModel,
  };
}
