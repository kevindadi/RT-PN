import {
  normalizeSystemModel,
  type ModelDiagnostic,
  type SystemModel,
} from "./systemModel";

export interface PolicyCapabilities {
  ignoresPriority: boolean;
  forbidsLocks: boolean;
  forbidsDependencies: boolean;
  requiresDeadline: boolean;
  requiresDeterministicSegments: boolean;
  priorityNote: string;
}

export function policyCapabilities(policy: string): PolicyCapabilities {
  const id = policy || "fixed";
  if (id === "rm") {
    return {
      ignoresPriority: true,
      forbidsLocks: false,
      forbidsDependencies: false,
      requiresDeadline: false,
      requiresDeterministicSegments: false,
      priorityNote: "Computed from period (shorter period = higher priority)",
    };
  }
  if (id === "dm") {
    return {
      ignoresPriority: true,
      forbidsLocks: false,
      forbidsDependencies: false,
      requiresDeadline: false,
      requiresDeterministicSegments: false,
      priorityNote: "Computed from deadline (shorter deadline = higher priority)",
    };
  }
  if (id === "edf") {
    return {
      ignoresPriority: true,
      forbidsLocks: true,
      forbidsDependencies: false,
      requiresDeadline: true,
      requiresDeterministicSegments: false,
      priorityNote: "Ordered dynamically by earliest job deadline per core (supports chains & AND-joins)",
    };
  }
  if (id === "fifo") {
    return {
      ignoresPriority: true,
      forbidsLocks: true,
      forbidsDependencies: true,
      requiresDeadline: false,
      requiresDeterministicSegments: false,
      priorityNote: "Ordered non-preemptively by job arrival per core",
    };
  }
  if (id === "llf") {
    return {
      ignoresPriority: true,
      forbidsLocks: true,
      forbidsDependencies: true,
      requiresDeadline: true,
      requiresDeterministicSegments: true,
      priorityNote: "Ordered by least laxity; requires deterministic segments (min = max)",
    };
  }
  return {
    ignoresPriority: false,
    forbidsLocks: false,
    forbidsDependencies: false,
    requiresDeadline: false,
    requiresDeterministicSegments: false,
    priorityNote: "Higher integer value = higher scheduling priority",
  };
}

/** Synchronous client-side field & model rules (runs immediately on keystroke). */
export function validateModelLocal(
  rawModel: SystemModel,
  policyOverride?: string,
): ModelDiagnostic[] {
  const model = normalizeSystemModel(rawModel);
  const effectivePolicy = policyOverride || model.policy || "fixed";
  const caps = policyCapabilities(effectivePolicy);
  const diagnostics: ModelDiagnostic[] = [];
  const seenIds = new Set<string>();
  const validTasks = new Set(model.tasks.map((t) => t.id));

  for (const task of model.tasks) {
    if (!task.id.trim()) {
      diagnostics.push({
        code: "E-VAL-200",
        severity: "error",
        message: "Task identifier cannot be empty.",
        taskId: task.id,
        field: "id",
      });
    } else if (seenIds.has(task.id)) {
      diagnostics.push({
        code: "E-VAL-201",
        severity: "error",
        message: `Duplicate task identifier "${task.id}".`,
        taskId: task.id,
        field: "id",
        fix: "Rename one of the duplicate tasks.",
      });
    }
    seenIds.add(task.id);

    if (task.id.includes("__")) {
      diagnostics.push({
        code: "E-VAL-202",
        severity: "error",
        message: `Task "${task.id}" contains "__", which is reserved for implicit fork/join nodes.`,
        taskId: task.id,
        field: "id",
      });
    }
    if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(task.id)) {
      diagnostics.push({
        code: "E-SYN-101",
        severity: "warning",
        message: `Task "${task.id}" contains non-identifier characters; RTSL export will sanitize it.`,
        taskId: task.id,
        field: "id",
      });
    }

    if (task.kind === "periodic") {
      if (!task.activation.period || task.activation.period <= 0) {
        diagnostics.push({
          code: "E-VAL-206",
          severity: "error",
          message: `Periodic task "${task.id}" requires a positive period.`,
          taskId: task.id,
          field: "period",
          fix: "Enter a period > 0.",
        });
      }
    } else if (task.activation.period !== undefined && task.activation.period > 0) {
      diagnostics.push({
        code: "E-VAL-205",
        severity: "warning",
        message: `Task "${task.id}" sets a period while kind is "${task.kind}" (period is ignored unless kind is periodic).`,
        taskId: task.id,
        field: "period",
        fix: "Change task kind to periodic or clear period.",
      });
    }

    if (task.kind === "sporadic") {
      diagnostics.push({
        code: "E-UNS-003",
        severity: "error",
        message: `Task "${task.id}" is sporadic, which is not yet implemented by the PTPN runtime.`,
        taskId: task.id,
        field: "kind",
        fix: "Use a periodic reference scenario if appropriate.",
      });
    }

    if (task.kind === "interrupt") {
      diagnostics.push({
        code: "E-UNS-005",
        severity: "hint",
        message: `Task "${task.id}" is marked interrupt: lowered without hardware IRQ preemption semantics (on roadmap).`,
        taskId: task.id,
        field: "kind",
      });
    }

    if (task.deadline !== undefined && task.deadline < 0) {
      diagnostics.push({
        code: "E-VAL-208",
        severity: "error",
        message: `Task "${task.id}" has a negative deadline.`,
        taskId: task.id,
        field: "deadline",
      });
    }

    if (task.placement.allowed === "any") {
      diagnostics.push({
        code: "E-VAL-218",
        severity: "warning",
        message: `Task "${task.id}" uses "core any": run Explore Allocations to bind concrete cores before verification.`,
        taskId: task.id,
        field: "core",
      });
    } else if (Array.isArray(task.placement.allowed) && task.placement.allowed.length > 1) {
      diagnostics.push({
        code: "E-VAL-218",
        severity: "hint",
        message: `Task "${task.id}" allows cores {${task.placement.allowed.join(", ")}}; verification uses core ${task.placement.core ?? task.placement.allowed[0]} unless Explore Allocations is run.`,
        taskId: task.id,
        field: "core",
      });
    }

    if (task.kind === "sporadic" && (task.activation.mit === undefined || task.activation.mit <= 0)) {
      diagnostics.push({
        code: "E-VAL-207",
        severity: "error",
        message: `Sporadic task "${task.id}" requires a positive minimum inter-arrival time (MIT).`,
        taskId: task.id,
        field: "mit",
        fix: "Set a positive MIT value.",
      });
    }
    if (task.activation.offset !== undefined && task.activation.offset < 0) {
      diagnostics.push({
        code: "E-VAL-027",
        severity: "error",
        message: `Task "${task.id}" release offset must be >= 0.`,
        taskId: task.id,
        field: "offset",
      });
    }
    if (task.activation.jitter !== undefined && task.activation.jitter < 0) {
      diagnostics.push({
        code: "E-VAL-027",
        severity: "error",
        message: `Task "${task.id}" release jitter must be >= 0.`,
        taskId: task.id,
        field: "jitter",
      });
    }

    if (
      task.placement.core !== undefined &&
      (task.placement.core < 0 || task.placement.core >= model.cores)
    ) {
      diagnostics.push({
        code: "E-VAL-209",
        severity: "error",
        message: `Task "${task.id}" core ${task.placement.core} is out of range 0..${model.cores - 1}.`,
        taskId: task.id,
        field: "core",
        fix: `Select a core between 0 and ${model.cores - 1}, or increase system cores.`,
      });
    }

    for (const lock of task.locks) {
      const declared = model.locks.find((item) => item.id === lock);
      const validKind =
        declared?.kind === "mutex" ||
        declared?.kind === "spin" ||
        lock.startsWith("mutex") ||
        lock.startsWith("spin");
      if (!validKind) {
        diagnostics.push({
          code: "E-VAL-014",
          severity: "error",
          message: `Lock "${lock}" on "${task.id}" must start with "mutex" or "spin", or be declared with an explicit resource kind.`,
          taskId: task.id,
          field: "locks",
          fix: `Rename "${lock}" to "mutex_${lock}" or "spin_${lock}", or declare it in Resources.`,
        });
      }
      if (lock.includes("__")) {
        diagnostics.push({
          code: "E-VAL-202",
          severity: "error",
          message: `Lock "${lock}" on "${task.id}" cannot contain "__".`,
          taskId: task.id,
          field: "locks",
        });
      }
    }

    if (caps.forbidsLocks && task.locks.length > 0) {
      diagnostics.push({
        code: "E-UNS-001",
        severity: "error",
        message: `Policy "${effectivePolicy}" does not allow locks on task "${task.id}".`,
        taskId: task.id,
        field: "locks",
        fix: "Remove locks or select fixed / pip / pcp / srp.",
      });
    }

    if (caps.requiresDeadline) {
      const hasDeadline =
        (task.deadline !== undefined && task.deadline > 0) ||
        (task.kind === "periodic" && (task.activation.period ?? 0) > 0);
      if (!hasDeadline) {
        diagnostics.push({
          code: "E-UNS-001",
          severity: "error",
          message: `Policy "${effectivePolicy}" requires a positive deadline on task "${task.id}".`,
          taskId: task.id,
          field: "deadline",
        });
      }
    }

    for (const seg of task.segments) {
      if (seg.min === null || seg.max === null) {
        diagnostics.push({
          code: "E-VAL-213",
          severity: "error",
          message: `Task "${task.id}" segment "${seg.label}" has pending timing bounds.`,
          taskId: task.id,
          field: "segments",
          fix: "Fill min and max execution time in the inspector.",
        });
      } else if (seg.min < 0 || seg.max < seg.min) {
        diagnostics.push({
          code: "E-VAL-212",
          severity: "error",
          message: `Task "${task.id}" segment "${seg.label}" must satisfy 0 <= min <= max (got [${seg.min}, ${seg.max}]).`,
          taskId: task.id,
          field: "segments",
        });
      } else if (caps.requiresDeterministicSegments && seg.min !== seg.max) {
        diagnostics.push({
          code: "E-UNS-001",
          severity: "error",
          message: `Policy "${effectivePolicy}" requires deterministic segments (min = max) on "${task.id}".`,
          taskId: task.id,
          field: "segments",
        });
      }
    }

    if (task.timing.kind === "elf2tdg") {
      if (task.locks.length > 0 && task.timing.split === "whole") {
        diagnostics.push({
          code: "W-ELF-LOCK-SPLIT",
          severity: "warning",
          message: `Task "${task.id}" holds lock(s) [${task.locks.join(", ")}] with unsplit ELF timing (split: whole). Critical section defaults to 0 cycles; lock blocking under PIP/PCP/SRP is optimistic unless split manually.`,
          taskId: task.id,
          field: "segments",
          fix: "Adjust pre/critical/post segments manually in the inspector if modeling lock contention.",
        });
      }
      if (task.timing.status !== "bounded") {
        diagnostics.push({
          code: "W-ELF-PARTIAL",
          severity: "warning",
          message: `Task "${task.id}" uses "${task.timing.status}" static timing from ELF root "${task.timing.root}" (not a bounded WCET).`,
          taskId: task.id,
          field: "timing",
        });
      }
    }
  }

  if (caps.forbidsDependencies && model.edges.length > 0) {
    diagnostics.push({
      code: "E-UNS-001",
      severity: "error",
      message: `Policy "${effectivePolicy}" supports independent tasks only; ${model.edges.length} dependency edge(s) must be removed or another policy chosen.`,
      field: "edges",
    });
  }

  for (const dep of model.edges) {
    for (const endpoint of [...dep.sources, ...dep.targets]) {
      if (!validTasks.has(endpoint)) {
        diagnostics.push({
          code: "E-VAL-204",
          severity: "error",
          message: `Dependency "${dep.id}" references unknown task "${endpoint}".`,
          field: "edges",
        });
      }
    }
  }

  // Check if non-periodic tasks have neither start nor incoming edge
  const hasIncoming = new Set<string>();
  for (const dep of model.edges) {
    for (const target of dep.targets) hasIncoming.add(target);
  }
  for (const task of model.tasks) {
    if (task.kind !== "periodic" && !task.activation.start && !hasIncoming.has(task.id)) {
      diagnostics.push({
        code: "W-ACT-001",
        severity: "warning",
        message: `Task "${task.id}" is non-periodic, not marked "start", and has no incoming dependency; it will never be released.`,
        taskId: task.id,
        field: "activation",
        fix: 'Enable "Start at t=0", make it periodic, or connect an incoming dependency.',
      });
    }
  }

  const seenChains = new Set<string>();
  for (const chain of model.chains ?? []) {
    if (!chain.id.trim() || seenChains.has(chain.id)) {
      diagnostics.push({
        code: "E-VAL-004",
        severity: "error",
        message: `Duplicate or empty end-to-end chain ID "${chain.id}".`,
        field: "chains",
      });
    }
    seenChains.add(chain.id);
    if (chain.tasks.length === 0) {
      diagnostics.push({
        code: "E-VAL-033",
        severity: "error",
        message: `End-to-end chain "${chain.id}" must contain at least one task.`,
        field: "chains",
      });
    }
    for (const tname of chain.tasks) {
      if (!validTasks.has(tname)) {
        diagnostics.push({
          code: "E-VAL-020",
          severity: "error",
          message: `Chain "${chain.id}" references unknown task "${tname}".`,
          field: "chains",
        });
      }
    }
    if (chain.deadline !== undefined && chain.deadline < 0) {
      diagnostics.push({
        code: "E-VAL-007",
        severity: "error",
        message: `Chain "${chain.id}" deadline must be >= 0.`,
        field: "chains",
      });
    }
  }

  return diagnostics;
}

export function mergeDiagnostics(
  local: ModelDiagnostic[],
  engine: ModelDiagnostic[],
): ModelDiagnostic[] {
  const merged = [...local];
  for (const item of engine) {
    const duplicate = merged.some(
      (existing) =>
        existing.code === item.code &&
        existing.taskId === item.taskId &&
        (existing.field === item.field || !item.field),
    );
    if (!duplicate) {
      merged.push(item);
    }
  }
  return merged;
}

export function diagnosticsForTask(
  diagnostics: ModelDiagnostic[],
  taskId: string,
  field?: string,
): ModelDiagnostic[] {
  return diagnostics.filter(
    (d) => d.taskId === taskId && (field === undefined || d.field === field),
  );
}

export function highestSeverity(
  diagnostics: ModelDiagnostic[],
): "error" | "warning" | "hint" | null {
  if (diagnostics.some((d) => d.severity === "error")) return "error";
  if (diagnostics.some((d) => d.severity === "warning")) return "warning";
  if (diagnostics.some((d) => d.severity === "hint")) return "hint";
  return null;
}
