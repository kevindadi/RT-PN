export type TaskKind = "normal" | "periodic" | "aperiodic" | "sporadic" | "interrupt";
export type TimeUnit = "us" | "ms" | "s" | "cycles";
export type DependencyKind = "seq" | "fork" | "join" | "alt";

export interface ModelOrigin {
  kind: "rtsl" | "dot" | "json" | "elf";
  path: string;
  sha256?: string;
}

export interface LockSpec {
  id: string;
  kind: "mutex" | "spin";
  note?: string;
}

export interface IrqSpec {
  id: string;
  vector?: number;
  irqNumber?: number;
  priority?: number;
  taskId?: string;
}

export interface TaskActivation {
  period?: number;
  mit?: number;
  offset?: number;
  jitter?: number;
  start: boolean;
  startTokens?: number;
  end: boolean;
}

export type AllowedCores = "any" | number[];

export interface TaskPlacement {
  core?: number;
  allowed?: AllowedCores;
}

export interface TimingSegment {
  min: number | null;
  max: number | null;
  label: string;
  preemptible?: boolean;
  priority?: number;
}

export type TimingSource =
  | {
      kind: "manual";
      provenance: "model" | "estimated" | "certified" | "measured";
      method?: string;
      artifact?: string;
    }
  | {
      kind: "pending";
      runs?: number;
      timeout?: number;
      artifact?: string;
    }
  | {
      kind: "elf2tdg";
      runId: string;
      elfPath?: string;
      root: string;
      functionId?: string;
      bcetCycles?: number;
      wcetCycles: number;
      frequencyHz?: number;
      status: "bounded" | "partial" | "unbounded" | "unknown";
      split: "whole" | "by-lock-events" | "manual";
      artifactSha256?: string;
    };

export interface TaskIrqMeta {
  vector?: number;
  irqNumber?: number;
}

export interface NodePosition {
  x: number;
  y: number;
}

export interface TaskSpec {
  id: string;
  kind: TaskKind;
  activation: TaskActivation;
  deadline?: number;
  priority?: number;
  placement: TaskPlacement;
  locks: string[];
  segments: TimingSegment[];
  timing: TimingSource;
  preemptible?: boolean;
  joinPolicy?: "or" | "and";
  irq?: TaskIrqMeta;
  position?: NodePosition;
}

export interface ChainSpec {
  id: string;
  tasks: string[];
  deadline?: number;
}

export interface DependencySpec {
  id: string;
  kind: DependencyKind;
  sources: string[];
  targets: string[];
  label?: string;
  syncNodeId?: string;
  syncCore?: number;
  syncPriority?: number;
  syncTime?: [number, number];
}

export interface SystemModel {
  name: string;
  cores: number;
  coresPerCpu: number;
  timeUnit: TimeUnit;
  policy: string;
  taskPlaceCapacity: number;
  tasks: TaskSpec[];
  locks: LockSpec[];
  edges: DependencySpec[];
  interrupts: IrqSpec[];
  corePolicies?: Record<string, string>;
  chains?: ChainSpec[];
  origin: ModelOrigin;
}

export interface ModelDiagnostic {
  code: string;
  severity: "error" | "warning" | "hint";
  message: string;
  taskId?: string;
  field?: string;
  fix?: string;
}

export interface ModelDescription {
  description: string;
  computedPriorities: Record<string, number>;
}

export interface ElfLockEventCandidate {
  site: string;
  operation: string;
  api: string;
  functionId: string;
  suggestedLock: string;
}

export interface ElfTaskCandidate {
  id: string;
  name: string;
  functionId: string;
  address: string;
  rootKind: string;
  suggestedKind: TaskKind;
  includedByDefault: boolean;
  coreId: number;
  irqNumber?: number | null;
  vectorNumber?: number | null;
  bcetCycles?: number | null;
  wcetCycles: number;
  timeNs?: number | null;
  status: "bounded" | "partial" | "unbounded" | "unknown";
  confidence: string;
  lockEvents: ElfLockEventCandidate[];
}

export interface ElfDependencyCandidate {
  kind: string;
  fromFunction: string;
  toFunction: string;
  fromTask?: string | null;
  toTask?: string | null;
  api: string;
  confidence: string;
}

export interface ElfSystemCandidates {
  artifactPath: string;
  elfPath: string;
  profileSha256?: string | null;
  cores: number;
  coreId: number;
  frequencyHz?: number | null;
  tasks: ElfTaskCandidate[];
  dependencies: ElfDependencyCandidate[];
  caveats: string[];
}

export function createEmptySystemModel(name = "new_system"): SystemModel {
  return {
    name,
    cores: 2,
    coresPerCpu: 1,
    timeUnit: "ms",
    policy: "fixed_prior_with_resume",
    taskPlaceCapacity: 1,
    tasks: [
      {
        id: "sensor",
        kind: "periodic",
        activation: { period: 100, start: true, end: false },
        deadline: 100,
        priority: 110,
        placement: { core: 0 },
        locks: [],
        segments: [{ min: 2, max: 3, label: "exec" }],
        timing: { kind: "manual", provenance: "estimated", method: "design" },
      },
      {
        id: "control",
        kind: "aperiodic",
        activation: { start: false, end: true },
        deadline: 100,
        priority: 100,
        placement: { core: 1 },
        locks: [],
        segments: [{ min: 3, max: 5, label: "exec" }],
        timing: { kind: "manual", provenance: "estimated", method: "design" },
      },
    ],
    locks: [],
    edges: [
      {
        id: "dep_1",
        kind: "seq",
        sources: ["sensor"],
        targets: ["control"],
      },
    ],
    interrupts: [],
    corePolicies: {},
    chains: [],
    origin: { kind: "rtsl", path: "" },
  };
}

export function segmentLabelsForLocks(locks: string[]): string[] {
  if (locks.length === 0) return ["exec"];
  const n = locks.length;
  const count = 2 * n + 1;
  const labels: string[] = [];
  for (let idx = 0; idx < count; idx += 1) {
    if (idx === 0) {
      labels.push(`pre:${locks[0]}`);
    } else if (idx < n) {
      labels.push(`hold:${locks[idx - 1]} -> pre:${locks[idx]}`);
    } else if (idx === n) {
      labels.push(`cs:${locks[n - 1]}`);
    } else if (idx < 2 * n) {
      const released = locks[2 * n - idx];
      const held = locks[2 * n - idx - 1];
      labels.push(`post:${released} (hold:${held})`);
    } else {
      labels.push("tail");
    }
  }
  return labels;
}

export function normalizeTaskSegments(task: TaskSpec): TaskSpec {
  const dedupLocks: string[] = [];
  for (const raw of task.locks) {
    const trimmed = raw.trim();
    if (trimmed && !dedupLocks.includes(trimmed)) {
      dedupLocks.push(trimmed);
    }
  }
  const labels = segmentLabelsForLocks(dedupLocks);
  const isPending =
    task.timing.kind === "pending" &&
    (task.segments.length === 0 ||
      task.segments.every((seg) => seg.min === null && seg.max === null));

  const nextSegments: TimingSegment[] = labels.map((label, idx) => {
    const existing = task.segments[idx];
    if (existing !== undefined) {
      return {
        min: existing.min,
        max: existing.max,
        label,
        ...(existing.preemptible !== undefined ? { preemptible: existing.preemptible } : {}),
        ...(existing.priority !== undefined ? { priority: existing.priority } : {}),
      };
    }
    if (isPending) {
      return { min: null, max: null, label };
    }
    if (task.timing.kind === "elf2tdg") {
      if (task.timing.split === "whole" && idx === 0) {
        const lo = Math.max(0, Math.floor(task.timing.bcetCycles ?? task.timing.wcetCycles));
        const hi = Math.max(lo, Math.ceil(task.timing.wcetCycles));
        return { min: lo, max: hi, label };
      }
      return { min: 0, max: 0, label };
    }
    return { min: 1, max: 1, label };
  });

  return {
    ...task,
    locks: dedupLocks,
    segments: nextSegments,
  };
}

export function normalizeSystemModel(model: SystemModel): SystemModel {
  const cores = Math.max(1, Math.round(model.cores || 1));
  const coresPerCpu = Math.max(1, Math.round(model.coresPerCpu || 1));
  const taskPlaceCapacity = Math.max(1, Math.round(model.taskPlaceCapacity || 1));
  const tasks = model.tasks.map(normalizeTaskSegments);

  const lockMap = new Map<string, LockSpec>();
  for (const lock of model.locks) {
    const id = lock.id.trim();
    if (id) {
      lockMap.set(id, {
        ...lock,
        id,
        kind:
          lock.kind === "spin" || lock.kind === "mutex"
            ? lock.kind
            : id.startsWith("spin")
              ? "spin"
              : "mutex",
      });
    }
  }
  for (const task of tasks) {
    for (const lockId of task.locks) {
      if (!lockMap.has(lockId)) {
        lockMap.set(lockId, {
          id: lockId,
          kind: lockId.startsWith("spin") ? "spin" : "mutex",
        });
      }
    }
  }

  return {
    ...model,
    name: model.name.trim() || "system_model",
    cores,
    coresPerCpu,
    taskPlaceCapacity,
    policy: model.policy.trim() || "fixed",
    tasks,
    locks: Array.from(lockMap.values()),
  };
}

export function taskExecutionRange(task: TaskSpec): { min: number | null; max: number | null } {
  if (task.segments.length === 0) return { min: null, max: null };
  let minSum = 0;
  let maxSum = 0;
  for (const seg of task.segments) {
    if (seg.min === null || seg.max === null) {
      return { min: null, max: null };
    }
    minSum += seg.min;
    maxSum += seg.max;
  }
  return { min: minSum, max: maxSum };
}

export function formatSegmentsSummary(task: TaskSpec, unit: TimeUnit): string {
  const range = taskExecutionRange(task);
  if (range.min === null || range.max === null) {
    return "pending";
  }
  const suffix = unit === "cycles" ? " cy" : ` ${unit}`;
  if (task.segments.length === 1) {
    return range.min === range.max
      ? `${range.max}${suffix}`
      : `${range.min}..${range.max}${suffix}`;
  }
  return `${range.min}..${range.max}${suffix} (${task.segments.length} segs)`;
}

/** Human-readable diff between two SystemModel snapshots to explain WCRT changes. */
export function diffSystemModels(before: SystemModel | null | undefined, after: SystemModel | null | undefined): string[] {
  if (!before || !after) return [];
  const diffs: string[] = [];
  if (before.cores !== after.cores) {
    diffs.push(`system cores: ${before.cores} -> ${after.cores}`);
  }
  if (before.policy !== after.policy) {
    diffs.push(`model policy: ${before.policy} -> ${after.policy}`);
  }
  if (before.timeUnit !== after.timeUnit) {
    diffs.push(`time unit: ${before.timeUnit} -> ${after.timeUnit}`);
  }
  const beforeTasks = new Map(before.tasks.map((t) => [t.id, t]));
  const afterTasks = new Map(after.tasks.map((t) => [t.id, t]));

  for (const id of beforeTasks.keys()) {
    if (!afterTasks.has(id)) diffs.push(`removed task ${id}`);
  }
  for (const [id, next] of afterTasks.entries()) {
    const prev = beforeTasks.get(id);
    if (!prev) {
      diffs.push(`added task ${id} (core ${next.placement.core ?? 0})`);
      continue;
    }
    if (prev.kind !== next.kind) {
      diffs.push(`${id} kind: ${prev.kind} -> ${next.kind}`);
    }
    if ((prev.placement.core ?? 0) !== (next.placement.core ?? 0)) {
      diffs.push(`${id} core: ${prev.placement.core ?? 0} -> ${next.placement.core ?? 0}`);
    }
    if ((prev.priority ?? 100) !== (next.priority ?? 100)) {
      diffs.push(`${id} priority: ${prev.priority ?? 100} -> ${next.priority ?? 100}`);
    }
    if ((prev.activation.period ?? 0) !== (next.activation.period ?? 0)) {
      diffs.push(`${id} period: ${prev.activation.period ?? "-"} -> ${next.activation.period ?? "-"}`);
    }
    if ((prev.deadline ?? 0) !== (next.deadline ?? 0)) {
      diffs.push(`${id} deadline: ${prev.deadline ?? "-"} -> ${next.deadline ?? "-"}`);
    }
    if (prev.locks.join(",") !== next.locks.join(",")) {
      diffs.push(`${id} locks: [${prev.locks.join(", ")}] -> [${next.locks.join(", ")}]`);
    }
    const prevSegs = prev.segments.map((s) => `${s.min ?? "?"}..${s.max ?? "?"}`).join(", ");
    const nextSegs = next.segments.map((s) => `${s.min ?? "?"}..${s.max ?? "?"}`).join(", ");
    if (prevSegs !== nextSegs) {
      diffs.push(`${id} segments: [${prevSegs}] -> [${nextSegs}]`);
    }
  }
  if (before.edges.length !== after.edges.length) {
    diffs.push(`dependencies: ${before.edges.length} -> ${after.edges.length}`);
  }
  return diffs;
}

/** Fast client-side RTSL serializer so Source view stays responsive. */
export function serializeRtslPreview(rawModel: SystemModel): string {
  const model = normalizeSystemModel(rawModel);
  const rtslUnit = model.timeUnit === "s" ? "s" : "ms";
  const suffix = model.timeUnit === "ms" || model.timeUnit === "s" ? rtslUnit : "";
  const safeId = (value: string) => {
    const cleaned = value.replace(/[^A-Za-z0-9_]/g, "_").replace(/__+/g, "_");
    if (!cleaned || /^[0-9]/.test(cleaned)) return `t_${cleaned}`;
    return cleaned;
  };
  const lines: string[] = [];
  if (model.timeUnit === "cycles" || model.timeUnit === "us") {
    lines.push(`// Note: 1 RTSL tick represents 1 ${model.timeUnit} in this model.`);
  }
  lines.push(`system ${safeId(model.name)} {`);
  lines.push(`  cpus ${model.cores}`);
  lines.push(`  cores_per_cpu ${model.coresPerCpu}`);
  lines.push(`  time_unit ${rtslUnit}`);
  lines.push(`  policy ${model.policy}`);
  lines.push("");

  for (const task of model.tasks) {
    lines.push(`  task ${safeId(task.id)}: ${task.kind} {`);
    if (task.kind === "periodic" && task.activation.period !== undefined) {
      lines.push(`    period ${Math.round(task.activation.period)}${suffix}`);
    }
    if (task.kind === "sporadic" && task.activation.mit !== undefined) {
      lines.push(`    mit ${Math.round(task.activation.mit)}${suffix}`);
    }
    if (task.deadline !== undefined && task.deadline > 0) {
      lines.push(`    deadline ${Math.round(task.deadline)}${suffix}`);
    }
    if (task.priority !== undefined) {
      lines.push(`    priority ${Math.round(task.priority)}`);
    }
    if (task.placement.allowed === "any") {
      lines.push("    core any");
    } else if (Array.isArray(task.placement.allowed) && task.placement.allowed.length > 1) {
      lines.push(`    core {${task.placement.allowed.join(", ")}}`);
    } else if (task.placement.core !== undefined) {
      lines.push(`    core ${task.placement.core}`);
    }
    if (task.locks.length > 0) {
      lines.push(`    locks ${task.locks.join(", ")}`);
    }

    const isPending =
      task.timing.kind === "pending" &&
      task.segments.some((s) => s.min === null || s.max === null);
    if (isPending && task.timing.kind === "pending") {
      const runs = task.timing.runs ?? 10;
      const timeout = task.timing.timeout ?? 2;
      lines.push(`    time measured by llm { runs ${runs}, timeout ${timeout} }`);
    } else {
      const segs = task.segments.map(
        (s) => `[${Math.floor(s.min ?? 0)}, ${Math.ceil(s.max ?? 0)}]`,
      );
      const segText = segs.length === 1 ? segs[0] : `[ ${segs.join(", ")} ]`;
      let prov = "estimated";
      if (task.timing.kind === "manual") {
        if (task.timing.provenance === "certified") {
          prov = `certified by "${task.timing.method || "tool"}"`;
        } else if (task.timing.provenance === "measured") {
          prov = "measured by llm { runs 20, timeout 5 }";
        } else if (task.timing.method) {
          prov = `estimated by "${task.timing.method}"`;
        }
      } else if (task.timing.kind === "elf2tdg") {
        prov = `estimated by "elf2tdg:${task.timing.root}:${task.timing.status}"`;
      }
      lines.push(`    time ${segText} ${prov}`);
    }
    lines.push("  }");
    lines.push("");
  }

  for (const task of model.tasks) {
    if (task.activation.start) lines.push(`  start ${safeId(task.id)}`);
  }
  for (const task of model.tasks) {
    if (task.activation.end) lines.push(`  end ${safeId(task.id)}`);
  }
  if (model.edges.length > 0) lines.push("");

  for (const dep of model.edges) {
    if (dep.sources.length === 0 || dep.targets.length === 0) continue;
    const fmtSide = (ids: string[], brace: boolean) => {
      const safe = ids.map(safeId);
      if (safe.length === 1) return safe[0];
      if (dep.kind === "alt" || !brace) return safe.join(" | ");
      return `{${safe.join(", ")}}`;
    };
    lines.push(
      `  ${fmtSide(dep.sources, dep.kind === "join")} -> ${fmtSide(dep.targets, dep.kind === "fork")}`,
    );
  }
  lines.push("}");
  return lines.join("\n");
}
