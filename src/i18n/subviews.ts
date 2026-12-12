import type { Locale } from "./glossary";

export interface SubviewStrings {
  elfSub: {
    memColName: string;
    memColKind: string;
    memColStart: string;
    memColSize: string;
    memColExec: string;
    memColFetchWait: string;
    memColReadWait: string;
    memColWriteWait: string;
    ovClassLabel: string;
    ovMnemonicLabel: string;
    ovMnemonicPlaceholder: string;
    ovMinLabel: string;
    ovMaxLabel: string;
    ovAddBtn: string;
    ovEmptyHint: string;
    ovTotalInsn: string;
    ovClassesPresent: string;
    ovUnknownCount: string;
    fnColName: string;
    fnColAddr: string;
    fnColKind: string;
    fnColSize: string;
    fnColBlocks: string;
    fnColCalls: string;
    fnColAction: string;
    fnEmptyMatch: string;
    rootColName: string;
    rootColKind: string;
    rootColAddr: string;
    rootColConfidence: string;
    rootColAction: string;
    concColKind: string;
    concColApi: string;
    concColSite: string;
    concColTarget: string;
    cfgEmptyPrompt: string;
    cfgLoadingPrompt: string;
    cfgTryAgain: string;
    cfgClearPathBtn: string;
    cfgColAddr: string;
    cfgColAsm: string;
    cfgColSrc: string;
    cfgNoInsnHint: string;
    cfgCurrentLoopBadge: string;
    cacheHitCoverage: string;
    cacheBlocksAnalyzed: string;
    cacheBlocksFallback: string;
    cacheMissPenalty: string;
    cacheSizeWays: string;
    dcacheAccesses: string;
    dcacheResolved: string;
    dcacheLineAccesses: string;
    memAccesses: string;
    memMapped: string;
    memUnmapped: string;
    memTotalWait: string;
    branchModel: string;
    branchCount: string;
    branchFallback: string;
    branchPenalty: string;
    mcCores: string;
    mcAnalyzedCore: string;
    mcExtraCycles: string;
    compareHeading: string;
    compareDesc: string;
    compareProfileA: string;
    compareProfileB: string;
    compareNoProfile: string;
    compareRunBtn: string;
    compareRunningBtn: string;
    bridgeColUse: string;
    bridgeColTask: string;
    bridgeColRootKind: string;
    bridgeColCycles: string;
    bridgeColStatus: string;
    bridgeColModelKind: string;
    bridgeColCore: string;
    bridgeColPrio: string;
    bridgeColPeriod: string;
    bridgeColDeadline: string;
    bridgeColLocks: string;
    bridgeKindPeriodic: string;
    bridgeKindAperiodic: string;
    bridgeKindNormal: string;
    bridgeKindInterrupt: string;
    bridgeDepImport: string;
    bridgeDepKind: string;
    bridgeDepFrom: string;
    bridgeDepTo: string;
    bridgeDepApi: string;
    bridgeDepConf: string;
    bridgeExtracting: string;
  };
  ptpnSub: {
    policyCatFp: string;
    policyCatClassic: string;
    policyCatLock: string;
    solverReductionLabel: string;
    solverRedNone: string;
    solverRedUpper: string;
    solverRedCone: string;
    solverRedSym: string;
    solverRedScreen: string;
    solverCanonLabel: string;
    solverCanonEq: string;
    solverCanonMaxLower: string;
    solverCanonInter: string;
    solverHorizonLabel: string;
    solverHorizonPlaceholder: string;
    solverRecoveryLabel: string;
    solverFocusModeLabel: string;
    solverFocusNone: string;
    solverFocusPrio: string;
    solverFocusDom: string;
    solverFocusTaskLabel: string;
    solverExtrapToggle: string;
    solverStopMissToggle: string;
    solverCertPeriodicToggle: string;
    solverMaxSuspToggle: string;
    solverSuspThreshLabel: string;
    solverSuspTaskLabel: string;
    resColTask: string;
    resColCore: string;
    resColBcrt: string;
    resColWcrt: string;
    resColDeadline: string;
    resColSlack: string;
    resColStatus: string;
    resColDetails: string;
    resExpandBtn: string;
    resHideBtn: string;
    resMissed: string;
    resUnobserved: string;
    resExact: string;
    resCapped: string;
    resBound: string;
    resNoTasks: string;
    resHistoryTitle: string;
    resCompareRunsBtn: string;
    sweepCardTitle: string;
    sweepCardDesc: string;
    sweepRunBtn: string;
    sweepRunningBtn: string;
    sweepAdoptBtn: string;
    sweepActiveBadge: string;
    sweepColPolicy: string;
    sweepColStatus: string;
    sweepColMaxWcrt: string;
    sweepColStates: string;
    sweepColDeadlocks: string;
    sweepColElapsed: string;
    sweepColAction: string;
    semanticsTheoryDisclosure: string;
    describeModelTitle: string;
    describeModelBtn: string;
    replayComparePoliciesBtn: string;
    replayExportHtmlBtn: string;
    replayExportJsonBtn: string;
    replayPlayBtn: string;
    replayPauseBtn: string;
    replayPrevBtn: string;
    replayNextBtn: string;
    replayResetBtn: string;
    replayInitialEvent: string;
    replayDeadlockReachedEvent: string;
    replayEventLockAcquire: string;
    replayEventLockRelease: string;
    replayEventTaskFinish: string;
    replayEventTaskStart: string;
    replayEventStepGeneric: string;
  };
}

export const SUBVIEW_STRINGS: Record<Locale, SubviewStrings> = {
  zh: {
    elfSub: {
      memColName: "区段名称",
      memColKind: "介质类型",
      memColStart: "起始地址",
      memColSize: "容量大小",
      memColExec: "可取指",
      memColFetchWait: "取指等待(cy)",
      memColReadWait: "读等待(cy)",
      memColWriteWait: "写等待(cy)",
      ovClassLabel: "按指令类别覆盖",
      ovMnemonicLabel: "或指定单条助记符 (可选)",
      ovMnemonicPlaceholder: "例如 ldr / sdiv",
      ovMinLabel: "最小周期",
      ovMaxLabel: "最大周期",
      ovAddBtn: "添加周期覆盖规则",
      ovEmptyHint: "当前无自定义覆盖规则，全部使用所选芯片内核的内置标准指令周期表。",
      ovTotalInsn: "静态指令总数",
      ovClassesPresent: "命中指令类别数",
      ovUnknownCount: "未识别回退助记符",
      fnColName: "函数名称",
      fnColAddr: "入口地址",
      fnColKind: "角色类别",
      fnColSize: "字节数",
      fnColBlocks: "基本块数",
      fnColCalls: "调用数",
      fnColAction: "控制流",
      fnEmptyMatch: "没有匹配当前筛选条件的函数。",
      rootColName: "执行入口名称",
      rootColKind: "入口类型",
      rootColAddr: "入口地址 / 函数",
      rootColConfidence: "识别置信度",
      rootColAction: "操作",
      concColKind: "并发原语类型",
      concColApi: "识别到的运行时 API",
      concColSite: "调用指令地址",
      concColTarget: "关联目标 / 锁",
      cfgEmptyPrompt: "请在上方下拉框选择要查看的函数。",
      cfgLoadingPrompt: "正在提取控制流与反汇编指令：",
      cfgTryAgain: "重新加载",
      cfgClearPathBtn: "清除路径高亮",
      cfgColAddr: "指令地址",
      cfgColAsm: "反汇编指令",
      cfgColSrc: "源码位置 (DWARF)",
      cfgNoInsnHint: "当前保存的控制流快照未包含单条反汇编明细，点击“刷新当前函数”可即时提取。",
      cfgCurrentLoopBadge: "已设循环上限",
      cacheHitCoverage: "静态可界定块比例",
      cacheBlocksAnalyzed: "已分析基本块数",
      cacheBlocksFallback: "保守未命中回退块数",
      cacheMissPenalty: "单次未命中惩罚",
      cacheSizeWays: "缓存容量与相联度",
      dcacheAccesses: "数据访存指令总数",
      dcacheResolved: "静态地址已解析数",
      dcacheLineAccesses: "跨越缓存行访问数",
      memAccesses: "访存总次数",
      memMapped: "命中存储区段映射数",
      memUnmapped: "未映射地址访存数",
      memTotalWait: "累计额外等待周期",
      branchModel: "预测器模型",
      branchCount: "已分析条件分支数",
      branchFallback: "保守惩罚分支数",
      branchPenalty: "单次误预测冲刷惩罚",
      mcCores: "系统总核数",
      mcAnalyzedCore: "当前分析核编号",
      mcExtraCycles: "多核总线仲裁附加周期",
      compareHeading: "多板级硬件配置 A/B 对比实验",
      compareDesc: "在同一固件上分别以两套板级配置运行，直观量化开启 Cache、分支预测或改变等待周期前后的各入口 WCET 增减（Δ = B - A）：",
      compareProfileA: "基准配置 A",
      compareProfileB: "对比配置 B",
      compareNoProfile: "无板级配置（仅 CPU 基础指令表）",
      compareRunBtn: "运行 A/B 对比分析",
      compareRunningBtn: "正在对比计算...",
      bridgeColUse: "纳入",
      bridgeColTask: "任务 ID 与入口地址",
      bridgeColRootKind: "原始入口",
      bridgeColCycles: "固件局部周期 [BCET..WCET]",
      bridgeColStatus: "收敛状态",
      bridgeColModelKind: "调度激活类型",
      bridgeColCore: "绑定核心",
      bridgeColPrio: "优先级",
      bridgeColPeriod: "激活周期",
      bridgeColDeadline: "相对截止期",
      bridgeColLocks: "关联全局锁",
      bridgeKindPeriodic: "周期任务 (Periodic)",
      bridgeKindAperiodic: "事件/依赖触发 (Aperiodic)",
      bridgeKindNormal: "单次任务 (One-shot)",
      bridgeKindInterrupt: "硬件中断 (ISR)",
      bridgeDepImport: "导入",
      bridgeDepKind: "触发类型",
      bridgeDepFrom: "源入口/任务",
      bridgeDepTo: "目标入口/任务",
      bridgeDepApi: "RTOS/运行时 API",
      bridgeDepConf: "置信度",
      bridgeExtracting: "正在从固件控制流中提取执行入口、锁事件与唤醒关系...",
    },
    ptpnSub: {
      policyCatFp: "固定优先级调度类",
      policyCatClassic: "速率/截止期/先来先服务类",
      policyCatLock: "实时互斥锁防反转协议类（含锁模型推荐）",
      solverReductionLabel: "状态空间加速约简 (Reduction)",
      solverRedNone: "无约简（完整精确状态类图 SCG）",
      solverRedUpper: "上界时钟区域合并 (Upper-bound merging)",
      solverRedCone: "单任务因果锥投影 (Cone projection)",
      solverRedSym: "对称商图约简 (Symmetry quotient)",
      solverRedScreen: "两阶段 HiGHS 线性规划筛选",
      solverCanonLabel: "时钟区域范式化策略 (DBM Canonicalization)",
      solverCanonEq: "完全相等才合并 (Equality · 精确)",
      solverCanonMaxLower: "最大下界合并 (Max lower bound)",
      solverCanonInter: "交集合并 (Intersection)",
      solverHorizonLabel: "验证时间视界上限 (Horizon)",
      solverHorizonPlaceholder: "留空表示无限制",
      solverRecoveryLabel: "单次抢占上下文恢复开销",
      solverFocusModeLabel: "单任务聚焦加速模式",
      solverFocusNone: "全局所有任务完整验证",
      solverFocusPrio: "高优因果裁剪 (--priority-wcrt)",
      solverFocusDom: "响应时间支配裁剪 (--response-dominance)",
      solverFocusTaskLabel: "聚焦目标任务 ID",
      solverExtrapToggle: "启用时钟常数 k-外推加速收敛",
      solverStopMissToggle: "遇首个截止期违例或死锁即刻停止",
      solverCertPeriodicToggle: "检查并生成周期过载不完成证书",
      solverMaxSuspToggle: "评估任务最大连续被抢占/挂起时长",
      solverSuspThreshLabel: "连续挂起报警阈值",
      solverSuspTaskLabel: "挂起检查目标任务 (留空为全部)",
      resColTask: "任务名称",
      resColCore: "所在核",
      resColBcrt: "最短响应 BCRT",
      resColWcrt: "最坏响应 WCRT",
      resColDeadline: "截止期 Deadline",
      resColSlack: "安全裕度 Slack",
      resColStatus: "判定结论",
      resColDetails: "瓶颈拆解与轨迹",
      resExpandBtn: "展开瓶颈分析",
      resHideBtn: "收起详情",
      resMissed: "超期违例",
      resUnobserved: "未触发完成",
      resExact: "精确",
      resCapped: "预算截断",
      resBound: "安全上界",
      resNoTasks: "本次验证未返回单任务响应时间指标。",
      resHistoryTitle: "运行历史快照与模型修改对比 (Run Diff)",
      resCompareRunsBtn: "对比最近两次运行与模型参数差异",
      sweepCardTitle: "多调度策略一键横评台 (Policy Benchmark)",
      sweepCardDesc: "在当前任务模型上自动遍历运行全部 11 种调度与锁协议，直观对比哪种策略能消除死锁并取得最小的最大响应时间（WCRT）：",
      sweepRunBtn: "一键横评全部调度策略",
      sweepRunningBtn: "正在横评策略",
      sweepAdoptBtn: "采纳此策略",
      sweepActiveBadge: "当前使用",
      sweepColPolicy: "调度策略 / 锁协议",
      sweepColStatus: "验证结论",
      sweepColMaxWcrt: "全局最大 WCRT",
      sweepColStates: "状态类数",
      sweepColDeadlocks: "死锁状态数",
      sweepColElapsed: "耗时",
      sweepColAction: "操作",
      semanticsTheoryDisclosure: "查看当前调度策略的形式化数学规则与状态变迁图解（Mermaid）",
      describeModelTitle: "分析器有效优先级与锁嵌套结构复述 (ptpn inspect)",
      describeModelBtn: "刷新模型调度语义复述",
      replayComparePoliciesBtn: "多策略同屏同步轨迹对比",
      replayExportHtmlBtn: "导出离线交互 HTML 播放器",
      replayExportJsonBtn: "导出轨迹 JSON",
      replayPlayBtn: "自动播放",
      replayPauseBtn: "暂停",
      replayPrevBtn: "上一步",
      replayNextBtn: "下一步",
      replayResetBtn: "回到初始",
      replayInitialEvent: "初始状态：所有起始任务释放就绪，等待调度器分派上核。",
      replayDeadlockReachedEvent: "到达死锁状态：当前已无任何可执行或可推进的变迁，相关任务陷入循环等待！",
      replayEventLockAcquire: "资源加锁事件：触发变迁 {tr}（任务请求并获取互斥/自旋锁进入临界区）",
      replayEventLockRelease: "资源解锁事件：触发变迁 {tr}（任务离开临界区并释放锁，唤醒等待队列）",
      replayEventTaskFinish: "任务执行完成：触发变迁 {tr}（当前激活实例跑完并更新响应时间）",
      replayEventTaskStart: "任务分派/推进：触发变迁 {tr}（调度器选中最高优先级就绪任务上核执行）",
      replayEventStepGeneric: "状态推进变迁：{tr}（累计时刻 t = {t}）",
    },
  },
  en: {
    elfSub: {
      memColName: "Region",
      memColKind: "Kind",
      memColStart: "Start addr",
      memColSize: "Size",
      memColExec: "Exec",
      memColFetchWait: "Fetch wait",
      memColReadWait: "Read wait",
      memColWriteWait: "Write wait",
      ovClassLabel: "Instruction class",
      ovMnemonicLabel: "Or specific mnemonic (optional)",
      ovMnemonicPlaceholder: "e.g. ldr / sdiv",
      ovMinLabel: "Min cycles",
      ovMaxLabel: "Max cycles",
      ovAddBtn: "Add cycle override",
      ovEmptyHint: "No custom overrides active; built-in CPU core timing table applies.",
      ovTotalInsn: "Total static instructions",
      ovClassesPresent: "Active classes",
      ovUnknownCount: "Fallback mnemonics",
      fnColName: "Function",
      fnColAddr: "Address",
      fnColKind: "Kind",
      fnColSize: "Bytes",
      fnColBlocks: "Blocks",
      fnColCalls: "Calls",
      fnColAction: "Control flow",
      fnEmptyMatch: "No functions match the current filter.",
      rootColName: "Execution root",
      rootColKind: "Kind",
      rootColAddr: "Address / Function",
      rootColConfidence: "Confidence",
      rootColAction: "Action",
      concColKind: "Primitive",
      concColApi: "Runtime API",
      concColSite: "Call site",
      concColTarget: "Target / Lock",
      cfgEmptyPrompt: "Select a function from the picker above.",
      cfgLoadingPrompt: "Loading control flow and disassembly for ",
      cfgTryAgain: "Retry",
      cfgClearPathBtn: "Clear path highlight",
      cfgColAddr: "Address",
      cfgColAsm: "Instruction",
      cfgColSrc: "Source (DWARF)",
      cfgNoInsnHint: "No per-instruction disassembly in cached summary; click Reload Function to extract.",
      cfgCurrentLoopBadge: "Loop bound",
      cacheHitCoverage: "Bounded block coverage",
      cacheBlocksAnalyzed: "Blocks analyzed",
      cacheBlocksFallback: "Conservative fallback blocks",
      cacheMissPenalty: "Miss penalty",
      cacheSizeWays: "Capacity & ways",
      dcacheAccesses: "Memory accesses",
      dcacheResolved: "Statically resolved addresses",
      dcacheLineAccesses: "Cache-line accesses",
      memAccesses: "Total accesses",
      memMapped: "Mapped region accesses",
      memUnmapped: "Unmapped accesses",
      memTotalWait: "Total added wait cycles",
      branchModel: "Predictor model",
      branchCount: "Conditional branches analyzed",
      branchFallback: "Fallback branches",
      branchPenalty: "Mispredict flush penalty",
      mcCores: "Total cores",
      mcAnalyzedCore: "Analyzed core_id",
      mcExtraCycles: "Added bus contention cycles",
      compareHeading: "A/B Board Profile Timing Comparison",
      compareDesc: "Run two hardware configurations on the same ELF binary to quantify per-root WCET deltas (Delta = B - A):",
      compareProfileA: "Baseline Profile A",
      compareProfileB: "Candidate Profile B",
      compareNoProfile: "No board profile (built-in CPU table only)",
      compareRunBtn: "Run A/B Comparison",
      compareRunningBtn: "Comparing...",
      bridgeColUse: "Include",
      bridgeColTask: "Task ID & Entry",
      bridgeColRootKind: "Root kind",
      bridgeColCycles: "Local cycles [BCET..WCET]",
      bridgeColStatus: "Status",
      bridgeColModelKind: "Activation kind",
      bridgeColCore: "Core",
      bridgeColPrio: "Priority",
      bridgeColPeriod: "Period",
      bridgeColDeadline: "Deadline",
      bridgeColLocks: "Global locks",
      bridgeKindPeriodic: "Periodic",
      bridgeKindAperiodic: "Aperiodic (event/dep)",
      bridgeKindNormal: "Normal (one-shot)",
      bridgeKindInterrupt: "Interrupt (ISR)",
      bridgeDepImport: "Import",
      bridgeDepKind: "Kind",
      bridgeDepFrom: "From",
      bridgeDepTo: "To",
      bridgeDepApi: "Runtime API",
      bridgeDepConf: "Confidence",
      bridgeExtracting: "Extracting execution roots, lock events, and spawn edges...",
    },
    ptpnSub: {
      policyCatFp: "Fixed-Priority Preemptive / Non-Preemptive",
      policyCatClassic: "Rate / Deadline / FIFO Dynamic Schedulers",
      policyCatLock: "Real-Time Lock Protocols (Recommended when using mutexes)",
      solverReductionLabel: "State-space reduction pass",
      solverRedNone: "None (full exact SCG)",
      solverRedUpper: "Upper-bound zone merging",
      solverRedCone: "Per-task cone projection",
      solverRedSym: "Symmetry quotient",
      solverRedScreen: "Two-stage HiGHS LP screen",
      solverCanonLabel: "DBM zone canonicalization",
      solverCanonEq: "Equality (exact)",
      solverCanonMaxLower: "Max lower bound",
      solverCanonInter: "Intersection",
      solverHorizonLabel: "WCRT time horizon",
      solverHorizonPlaceholder: "Unlimited",
      solverRecoveryLabel: "Preemption recovery cost",
      solverFocusModeLabel: "Single-task focused WCRT",
      solverFocusNone: "All tasks (full model)",
      solverFocusPrio: "Priority causal pruning (--priority-wcrt)",
      solverFocusDom: "Response dominance (--response-dominance)",
      solverFocusTaskLabel: "Target task ID",
      solverExtrapToggle: "Enable k-extrapolation",
      solverStopMissToggle: "Stop on first deadline miss or deadlock",
      solverCertPeriodicToggle: "Certify periodic non-completion",
      solverMaxSuspToggle: "Evaluate max continuous suspension",
      solverSuspThreshLabel: "Suspension alert threshold",
      solverSuspTaskLabel: "Target task (blank = all)",
      resColTask: "Task",
      resColCore: "Core",
      resColBcrt: "BCRT",
      resColWcrt: "WCRT [lb, ub]",
      resColDeadline: "Deadline",
      resColSlack: "Slack",
      resColStatus: "Verdict",
      resColDetails: "Breakdown & Trace",
      resExpandBtn: "Inspect breakdown",
      resHideBtn: "Hide",
      resMissed: "Missed",
      resUnobserved: "Unobserved",
      resExact: "Exact",
      resCapped: "Capped",
      resBound: "Bound",
      resNoTasks: "This run returned no per-task response-time metrics.",
      resHistoryTitle: "Run History & Model Diff",
      resCompareRunsBtn: "Compare last two runs & model changes",
      sweepCardTitle: "Multi-Policy Benchmark (Policy Sweep)",
      sweepCardDesc: "Evaluate all 11 scheduling and lock policies on the active model side-by-side to compare schedulability, max WCRT, and deadlocks:",
      sweepRunBtn: "Benchmark All Policies",
      sweepRunningBtn: "Benchmarking",
      sweepAdoptBtn: "Adopt policy",
      sweepActiveBadge: "Active",
      sweepColPolicy: "Policy / Protocol",
      sweepColStatus: "Verdict",
      sweepColMaxWcrt: "Max WCRT",
      sweepColStates: "States",
      sweepColDeadlocks: "Deadlocks",
      sweepColElapsed: "Time",
      sweepColAction: "Action",
      semanticsTheoryDisclosure: "Inspect formal state-class & firing semantics diagrams for the active policy (Mermaid)",
      describeModelTitle: "Analyzer Effective Priority & Lock Restatement (ptpn inspect)",
      describeModelBtn: "Refresh semantic restatement",
      replayComparePoliciesBtn: "Compare policies side-by-side",
      replayExportHtmlBtn: "Export offline HTML player",
      replayExportJsonBtn: "Export trace JSON",
      replayPlayBtn: "Play",
      replayPauseBtn: "Pause",
      replayPrevBtn: "Step back",
      replayNextBtn: "Step forward",
      replayResetBtn: "Reset",
      replayInitialEvent: "Initial state: initial tasks are released and ready for dispatch.",
      replayDeadlockReachedEvent: "Deadlock reached: no enabled transitions remain; active tasks are blocked circularly.",
      replayEventLockAcquire: "Lock acquisition: fired {tr} (task enters critical section holding lock)",
      replayEventLockRelease: "Lock release: fired {tr} (task exits critical section and releases lock)",
      replayEventTaskFinish: "Job completion: fired {tr} (task instance finishes execution)",
      replayEventTaskStart: "Task dispatch / segment start: fired {tr} (scheduler dispatches highest-priority ready job)",
      replayEventStepGeneric: "Transition fired: {tr} (elapsed time t = {t})",
    },
  },
};
