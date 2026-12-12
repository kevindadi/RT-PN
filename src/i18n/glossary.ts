export type Locale = "zh" | "en";

export interface GlossaryEntry {
  title: string;
  plain: string;
  tip: string;
}

export type GlossaryKey =
  | "wcet"
  | "bcet"
  | "ipet"
  | "longest_path"
  | "flow_facts"
  | "loop_bound"
  | "board_profile"
  | "wait_states"
  | "icache"
  | "dcache"
  | "branch_prediction"
  | "multicore_interference"
  | "execution_roots"
  | "max_block_cycles"
  | "root_status"
  | "lock_split_whole"
  | "unknown_mnemonics"
  | "layered_system"
  | "ptpn"
  | "wcrt"
  | "bcrt"
  | "slack"
  | "wcrt_decomposition"
  | "state_classes"
  | "deadlock"
  | "scheduling_policy"
  | "tie_rule"
  | "segments_2l1"
  | "core_allocation"
  | "reduction_pass"
  | "zone_canonicalization"
  | "k_extrapolation"
  | "periodic_non_completion"
  | "continuous_suspension";

export const GLOSSARY: Record<GlossaryKey, Record<Locale, GlossaryEntry>> = {
  wcet: {
    zh: {
      title: "WCET · 最坏执行时间 (Worst-Case Execution Time)",
      plain: "一段代码或函数在单核无外部任务抢占前提下，可能消耗的最大 CPU 周期数或最长时间。",
      tip: "静态周期数属于基于微架构模型的估算值；需配合循环迭代上限（Loop Bounds）才能对含循环的函数收敛。",
    },
    en: {
      title: "WCET · Worst-Case Execution Time",
      plain: "The maximum local CPU cycles or time a function/entry point can take on hardware without task preemption.",
      tip: "Requires bounded loop counts and a target CPU/board profile to converge on functions with loops.",
    },
  },
  bcet: {
    zh: {
      title: "BCET · 最短执行时间 (Best-Case Execution Time)",
      plain: "函数沿最快分支、最少缓存未命中路径执行时所需的最小 CPU 周期数。",
      tip: "在调度验证中，过短的 BCET 同样可能改变锁竞争时序并诱发多核死锁（时序异常），因此需与 WCET 组成区间 [BCET, WCET]。",
    },
    en: {
      title: "BCET · Best-Case Execution Time",
      plain: "The minimum CPU cycles required along the fastest control-flow path.",
      tip: "Early task completions can trigger lock contention or scheduling anomalies, so PTPN verifies full [BCET, WCET] intervals.",
    },
  },
  ipet: {
    zh: {
      title: "IPET · 隐式路径枚举法 (Implicit Path Enumeration)",
      plain: "把控制流图与循环约束转化为整数线性规划（ILP / microlp）问题求解全局最长执行路径，是工业界主流 WCET 求解方法。",
      tip: "相比纯图上的最长路径搜索，IPET 能精确融合外部流事实（F4/FFX）中的复杂分支互斥与循环关系。",
    },
    en: {
      title: "IPET · Implicit Path Enumeration Technique",
      plain: "Formulates CFG flow conservation and loop bounds as an Integer Linear Program (ILP) via microlp to solve the worst-case execution count of each block.",
      tip: "Recommended when using external F4/FFX flow-fact constraints.",
    },
  },
  longest_path: {
    zh: {
      title: "CFG 最长路径求解 (CFG Longest Path)",
      plain: "在展开循环上界后的控制流有向图上直接搜索累计周期最大的执行路径，并给出具体经过的基本块序列。",
      tip: "速度极快，且可直接点击“查看最长路径”在控制流图上高亮热点基本块路径。",
    },
    en: {
      title: "CFG Longest-Path Solver",
      plain: "Finds the maximum-cycle execution path across the loop-bounded control-flow graph and outputs the exact block witness path.",
      tip: "Click View Path on any entry point to highlight the worst-case block sequence on the CFG.",
    },
  },
  flow_facts: {
    zh: {
      title: "Flow Facts · 流事实约束 (.ff / .ffx)",
      plain: "由编译器或工程师提供的外部程序流约束文件（如 OTAWA F4 / FFX 格式），用于声明循环最大次数或不可达分支。",
      tip: "可在第 1 步硬件与求解设置中添加一个或多个 .ff / .ffx 文件参与 IPET 求解。",
    },
    en: {
      title: "Flow Facts (.ff / .ffx)",
      plain: "External program-flow annotations (OTAWA F4 or FFX XML format) specifying loop iteration bounds and infeasible paths.",
      tip: "Attach .ff/.ffx files in Step 1 Hardware & Solver Setup to tighten WCET bounds.",
    },
  },
  loop_bound: {
    zh: {
      title: "Loop Bound · 循环迭代上限",
      plain: "静态分析无法自动猜出所有循环最多跑几次，因此需要设定默认循环上限，或针对特定循环头基本块地址指定精确迭代次数。",
      tip: "可直接在第 2 步控制流图（CFG）中选中循环头基本块输入次数，点击“重新运行分析”即可自动生效。",
    },
    en: {
      title: "Loop Iteration Bound",
      plain: "Maximum number of iterations a loop body may execute during one invocation of the entry function.",
      tip: "Select a loop-header basic block in the CFG view to set a per-loop bound; re-running applies it automatically.",
    },
  },
  board_profile: {
    zh: {
      title: "Board Profile · 板级硬件微架构配置",
      plain: "描述目标开发板除 CPU 指令表以外的硬件时序特性：主频、Flash/SRAM 等待周期、I/D-Cache、分支预测与多核总线干扰。",
      tip: "现在您只需在界面表单中勾选配置，运行分析时系统会自动生成受管配置文件，无需手动保存 .toml 文件。",
    },
    en: {
      title: "Board Hardware Profile",
      plain: "Describes board-level timing characteristics beyond basic instruction costs: clock frequency, Flash/RAM wait states, caches, branch predictor, and WCET loop bounds.",
      tip: "Visual form edits are automatically staged when you run analysis—no manual TOML file saving required.",
    },
  },
  wait_states: {
    zh: {
      title: "Wait States · 存储器等待周期",
      plain: "高频 MCU（如 168MHz STM32F4）访问低速片上 Flash 时每次取指或读写需要额外停顿等待的 CPU 周期数。",
      tip: "合理配置 Flash 与 SRAM 地址区间及等待周期可显著提升访存密集型代码的时序还原度。",
    },
    en: {
      title: "Memory Wait States",
      plain: "Extra stall cycles incurred when a fast CPU core fetches instructions or reads/writes data from slower Flash or peripheral regions.",
      tip: "Match the address map and Flash wait states to your linker script and clock setup.",
    },
  },
  icache: {
    zh: {
      title: "I-Cache · 指令缓存静态分析",
      plain: "通过抽象解释追踪指令缓存行状态，区分必然命中（Always Hit）与可能未命中（Miss Penalty）的取指开销。",
      tip: "未解析出的间接跳转块会按保守未命中（Fallback）计入惩罚周期。",
    },
    en: {
      title: "I-Cache Static Analysis",
      plain: "Tracks LRU instruction-cache states across CFG paths to bound instruction-fetch miss penalties.",
      tip: "Blocks with unresolved indirect control flow fall back conservatively to cache-miss penalties.",
    },
  },
  dcache: {
    zh: {
      title: "D-Cache · 数据缓存静态分析",
      plain: "统计加载/存储指令的数据访存次数、可静态解析地址比例以及缓存未命中带来的额外总线延迟。",
      tip: "指针指向未知地址的访存无法静态锁定缓存行，将采用保守延迟估算。",
    },
    en: {
      title: "D-Cache Static Analysis",
      plain: "Analyzes load/store memory accesses, statically resolved address ratios, and data-cache miss penalties.",
      tip: "Unresolved pointer accesses are accounted for conservatively.",
    },
  },
  branch_prediction: {
    zh: {
      title: "Branch Prediction · 分支预测惩罚",
      plain: "评估条件跳转指令在静态预测（如后向跳转预测命中 BTFN）或双比特动态预测器下的误预测冲刷流水线开销。",
      tip: "Cortex-M3/M4 常见跳转惩罚为 1~3 周期；更高阶内核冲刷代价更高。",
    },
    en: {
      title: "Branch Prediction Penalty",
      plain: "Models pipeline flush penalties on conditional branches under static (e.g., BTFN) or 2-bit bimodal predictors.",
      tip: "Typical Cortex-M branch flush penalty is 1-3 cycles.",
    },
  },
  multicore_interference: {
    zh: {
      title: "Multicore Interference · 多核共享总线干扰预算",
      plain: "多核 MCU/SoC 同时访问共享 Flash 或 SRAM 时产生的总线仲裁额外等待周期预算（Access-Budget 模型）。",
      tip: "单核芯片保持关闭即可；双核/多核固件可开启以获得更保守的局部耗时上界。",
    },
    en: {
      title: "Multicore Bus Interference Budget",
      plain: "Accounts for extra contention cycles when sibling CPU cores concurrently access shared memory buses.",
      tip: "Leave disabled for single-core MCUs; enable for dual/multi-core shared-memory firmware.",
    },
  },
  execution_roots: {
    zh: {
      title: "Execution Roots · 执行入口（ISR / 任务 / 启动函数）",
      plain: "从中断向量表、RTOS 任务创建 API（如 FreeRTOS/RTIC/Embassy）及符号表中自动识别出的独立执行起点。",
      tip: "这些入口正是第 4 步桥接为“系统调度任务”的候选对象。",
    },
    en: {
      title: "Execution Roots (Tasks / ISRs / Startup)",
      plain: "Independent execution entry points recovered from interrupt vector tables, RTOS spawn APIs, and ELF entry symbols.",
      tip: "Execution roots serve as the candidate tasks when bridging into the PTPN scheduling model.",
    },
  },
  max_block_cycles: {
    zh: {
      title: "单块最大周期 vs 函数总 WCET",
      plain: "函数列表中的“单块最大周期”仅代表该函数内部最重那一个无分支基本块（Basic Block）的耗时，并非整个函数的总执行时间！",
      tip: "要看包含完整调用链和循环展开的总耗时，请查看“第 3 步：时序与 WCET 结果”中的入口 WCET 表。",
    },
    en: {
      title: "Max Single-Block Cycles vs. Function WCET",
      plain: "Max Block Cycles in the function directory shows only the heaviest single basic block inside that function—NOT the total execution time of the whole function.",
      tip: "Check Step 3 (Timing & WCET Results) for full call-tree and loop-bounded entry-point WCET.",
    },
  },
  root_status: {
    zh: {
      title: "入口收敛状态：已收敛 / 单轮主循环 / 未设上界",
      plain: "• 已收敛 (bounded)：所有循环和调用均已闭合得出确定上界；\n• 单轮主循环估算 (partial)：RTOS 任务常含 while(1) 无限死循环，系统已按设定的循环次数截断估算单轮迭代耗时；\n• 未设上界 (unbounded)：存在无界循环或递归，需补充循环上限。",
      tip: "对于含 while(1) 的 RTOS 任务，显示“单轮主循环估算 (partial)”属于正常现象，检查循环上限设为 1（代表每次激活跑一轮）即可用于周期调度建模。",
    },
    en: {
      title: "Convergence Status: Bounded / Partial / Unbounded",
      plain: "• Bounded: All paths and loops converged to a finite upper bound.\n• Partial (Loop-capped): Typical for RTOS tasks with infinite while(1) superloops capped by non-terminating loop bounds.\n• Unbounded: Unbounded loop or recursion remains; supply loop bounds.",
      tip: "For an infinite RTOS task loop, cap the outer superloop to 1 iteration to represent one job activation.",
    },
  },
  lock_split_whole: {
    zh: {
      title: "锁临界区分段说明 (Critical-Section Splitting)",
      plain: "二进制提取器能识别任务调用了哪把 RTOS 锁，但默认将整段函数周期归入单段耗时，尚未自动切分为“加锁前 / 临界区内 / 解锁后”三段。",
      tip: "导入到 PTPN 任务模型后，可在右侧“任务检查器 -> 执行分段”中按实际业务拆分临界区长度，以精确分析锁阻塞时间。",
    },
    en: {
      title: "Unsplit Lock Critical-Section Timing",
      plain: "elf2tdg detects RTOS lock calls inside the root but initially assigns the cycle bound to the whole task rather than splitting pre-lock / critical-section / post-lock intervals.",
      tip: "After bridging to PTPN, refine the 2*L+1 execution segments in the Task Inspector for exact lock-blocking analysis.",
    },
  },
  unknown_mnemonics: {
    zh: {
      title: "Unknown Mnemonics · 未内置细分类指令数",
      plain: "当前芯片内置周期表中未单独列出助记符、自动回退到默认（other）周期开销的特殊指令条数（如协处理器或少见系统指令）。",
      tip: "若数量大于 0，可在“硬件配置 -> 指令周期覆盖”中为特定助记符手动指定精确周期区间。",
    },
    en: {
      title: "Unknown / Fallback Mnemonics",
      plain: "Instructions not explicitly listed in the built-in core timing table that fell back to the generic 'other' cycle cost.",
      tip: "Add custom mnemonic cycle overrides in Hardware Setup if special instructions appear on hot paths.",
    },
  },
  layered_system: {
    zh: {
      title: "分层系统松弛估算 (State-Equation Relaxation)",
      plain: "elf2tdg 在不展开完整调度状态空间的前提下，利用状态方程线性松弛给出的粗粒度多任务耗时近似。",
      tip: "仅作快速静态参考；真正的精确抢占、锁协议与死锁证明请点击“第 4 步：桥接至调度模型”使用 PTPN 引擎完成。",
    },
    en: {
      title: "Layered System Relaxation",
      plain: "Coarse state-equation linear relaxation computed inside elf2tdg without full scheduler state-space exploration.",
      tip: "Use Step 4 (Task Bridge) to run exact preemption, lock-protocol, and deadlock verification in PTPN.",
    },
  },
  ptpn: {
    zh: {
      title: "PTPN · 带优先级时间 Petri 网 (Priority Timed Petri Net)",
      plain: "一种融合了连续时间区间约束（时钟区域 DBM）、多核处理器分配、抢占语义与互斥/自旋锁协议的形式化数学模型。",
      tip: "RT-PN 会自动将您填写的任务表与依赖图编译为底层 PTPN 网络并穷举所有可能时序交错，捕获测试难以复现的极端死锁与超期。",
    },
    en: {
      title: "PTPN · Priority Timed Petri Net",
      plain: "Formal mathematical model combining dense-time intervals (DBM clock zones), multicore affinities, preemption policies, and lock protocols.",
      tip: "Automatically compiled from your Task Table & Dependency Graph to exhaustively prove absence of deadlocks and deadline misses.",
    },
  },
  wcrt: {
    zh: {
      title: "WCRT · 最坏响应时间 (Worst-Case Response Time)",
      plain: "从任务被触发激活（释放）开始，计入排队等待、高优先级抢占、锁阻塞及自身执行，直到彻底完成的最长端到端耗时。",
      tip: "区别于单函数局部 WCET：WCRT 包含了多任务并发抢占和等锁时间。只要所有任务的 WCRT <= Deadline（即裕度 Slack >= 0）且无死锁，系统即满足硬实时可调度！",
    },
    en: {
      title: "WCRT · Worst-Case Response Time",
      plain: "Maximum end-to-end elapsed time from task release/activation to completion, including queueing, higher-priority preemptions, lock blocking, and execution.",
      tip: "Unlike local WCET, WCRT accounts for multi-task interference. A task meets hard real-time guarantees when WCRT <= Deadline.",
    },
  },
  bcrt: {
    zh: {
      title: "BCRT · 最短响应时间 (Best-Case Response Time)",
      plain: "任务从触发到最快完成的耗时下界，与 WCRT 共同构成任务完成时间抖动窗口 [BCRT, WCRT]。",
      tip: "完成时间窗口越宽，说明系统响应抖动（Jitter）越大。",
    },
    en: {
      title: "BCRT · Best-Case Response Time",
      plain: "Minimum observed response time from release to completion; [BCRT, WCRT] defines the response-time jitter window.",
      tip: "Wide [BCRT, WCRT] windows indicate high scheduling jitter.",
    },
  },
  slack: {
    zh: {
      title: "Slack · 截止期时间裕度 (Deadline - WCRT)",
      plain: "任务截止期（Deadline）减去最坏响应时间（WCRT）剩余的安全余量。",
      tip: "Slack >= 0 表示按时完成；Slack < 0（红色）表示发生截止期违例（Deadline Miss），需提高优先级、优化代码耗时或迁移核心。",
    },
    en: {
      title: "Deadline Slack (Deadline - WCRT)",
      plain: "Remaining safety margin before the task's relative deadline expires.",
      tip: "Negative slack indicates a proven deadline miss under worst-case phasing.",
    },
  },
  wcrt_decomposition: {
    zh: {
      title: "R = Q + C + S · 响应时间瓶颈分解",
      plain: "将最坏响应时间拆解为三大来源：\n• Q (Queueing)：释放后等待首次上核调度的排队延迟；\n• C (Service)：任务自身在 CPU 上真正干活的执行时间；\n• S (Interference / Blocking)：运行中途被高优先级抢占、抢占恢复开销、自旋等待及互斥锁阻塞的时间。",
      tip: "通过颜色占比一眼定位超期根因：Q/Preempt 大说明同核高优任务太挤；Lock/Spin 大说明临界区过长或需要换 PIP/PCP 锁协议。",
    },
    en: {
      title: "R = Q + C + S Response-Time Decomposition",
      plain: "Breaks down total WCRT into:\n• Q (Queue): Initial wait before first dispatch;\n• C (Service): Pure CPU execution time;\n• S (Suspension/Interference): Preemptions, context recovery, spin wait, and mutex lock blocking.",
      tip: "Pinpoints whether a deadline miss comes from CPU overload, priority inversion, or long lock critical sections.",
    },
  },
  state_classes: {
    zh: {
      title: "State Classes · 可达状态等价类 (SCG)",
      plain: "由于时间是连续区间，验证引擎将具有相同 Token 分布（Marking）和等价时钟不等式区域（DBM Zone）的无穷多个具体时刻合并为一个“状态等价类”。",
      tip: "状态类数量反映了并发交错复杂度。若达到最大状态上限被截断（Incomplete），可在第 2 步调大状态上限或开启加速约简模式。",
    },
    en: {
      title: "State Classes (State-Class Graph / SCG)",
      plain: "Symbolic equivalence classes pairing a discrete Petri-net token marking with a convex clock-zone (DBM) of dense-time constraints.",
      tip: "If exploration hits the state budget limit, increase the budget or switch to Fast Over-Approximation mode.",
    },
  },
  deadlock: {
    zh: {
      title: "Deadlock · 可达死锁与反例路径",
      plain: "系统进入某个状态后没有任何变迁可以继续触发（常见于跨核或嵌套互斥锁循环等待，例如 T1 持 L1 等 L2、T2 持 L2 等 L1）。",
      tip: "一旦发现死锁，点击“回放死锁反例”即可像看录像一样一步步复现从初始状态走到死锁的确切触发序列。",
    },
    en: {
      title: "Reachable Deadlock & Counterexample",
      plain: "A reachable system state where tasks block circularly (typically nested mutex/spinlock acquisition) and cannot progress.",
      tip: "Click Replay Counterexample to step through the shortest exact sequence of events leading to the deadlock.",
    },
  },
  scheduling_policy: {
    zh: {
      title: "Scheduling Policy · 实时调度与资源锁协议",
      plain: "决定多个就绪任务谁先上核、抢占后是断点续跑（Resume）还是重头执行（Restart），以及持锁低优任务被阻塞时如何防止优先级反转（如 PIP 优先级继承、PCP 优先级天花板、SRP 栈资源策略）。",
      tip: "不知道选哪个好？可在第 3 步“多策略对比横评”中一键跑完所有兼容策略直接看对比结果！",
    },
    en: {
      title: "Scheduling Policy & Lock Protocol",
      plain: "Governs dispatch order, preemption behavior (resume vs. restart), and priority-inversion protection on locks (PIP, PCP, SRP).",
      tip: "Use the Policy Benchmark tab in Step 3 to test and compare all compatible policies on your model automatically.",
    },
  },
  tie_rule: {
    zh: {
      title: "Tie Rule · 同优先级仲裁规则 (FIFO vs Arbitrary)",
      plain: "当同一个核上有两个优先级完全相同的任务同时就绪时：\n• FIFO：按先来后到顺序确定性调度；\n• Arbitrary：允许任意先后顺序（探索所有可能交错，更保守严格）。",
      tip: "若希望验证对调度器同优实现细节完全免疫的最坏情况，可选 Arbitrary。",
    },
    en: {
      title: "Equal-Priority Tie-Breaking (FIFO vs. Arbitrary)",
      plain: "• FIFO: Dispatches equal-priority ready tasks in arrival order.\n• Arbitrary: Explores all non-deterministic orderings among equal-priority ready tasks (more conservative).",
      tip: "Use unique task priorities or Arbitrary tie-breaking for strict scheduler-independent bounds.",
    },
  },
  segments_2l1: {
    zh: {
      title: "2*L + 1 执行分段规则（含锁任务的临界区结构）",
      plain: "当一个任务依次使用 L 把锁时，其执行过程自然划分为 2*L + 1 个连续时间段：例如使用 1 把锁（L=1）时为 3 段：[加锁前计算] -> [持有锁临界区] -> [释放锁后收尾]。",
      tip: "在右侧任务检查器中添加或移除锁时，系统会自动为您调整对应的分段槽位，只需填入各段 [最小, 最大] 耗时即可。",
    },
    en: {
      title: "2*L + 1 Execution Segments (Lock Critical Sections)",
      plain: "A task acquiring L locks sequentially divides into 2*L + 1 timing intervals (e.g., for 1 lock: Pre-lock -> Critical Section -> Post-lock).",
      tip: "Adding or removing a lock in the Task Inspector automatically updates the segment slots.",
    },
  },
  core_allocation: {
    zh: {
      title: "Core Allocation · 多核自动分配寻优",
      plain: "将部分或全部任务的核心设为“任意核心 (Any Core)”或候选核集合后，引擎会自动搜索并验证不同分核方案，找出无死锁且最大 WCRT / 核负载最优的帕累托前沿（Pareto Front）方案。",
      tip: "找到最优方案后点击“一键采纳分核方案”，即可自动写回任务表。",
    },
    en: {
      title: "Automated Multicore Allocation Search",
      plain: "Searches candidate task-to-core assignments for tasks marked 'Any Core' (or core subsets) and ranks Pareto-optimal deadlock-free mappings.",
      tip: "Click Adopt Assignment on any Pareto candidate to apply its core mapping to your model.",
    },
  },
  reduction_pass: {
    zh: {
      title: "State-Space Reduction · 状态空间加速约简",
      plain: "针对状态爆炸的大型系统提供的安全上界约简技术：如上界区域合并（Upper-bound merging）、单任务因果锥投影（Cone projection）、对称商图（Symmetry）与两阶段线性规划筛选（HiGHS screen）。",
      tip: "标准规模模型建议选“无约简 (精确模式)”；当状态数超过数万导致超时，可切换至“大规模快速收敛”预设。",
    },
    en: {
      title: "State-Space Reduction Passes",
      plain: "Sound reduction and over-approximation techniques (upper-bound zone merging, cone-of-influence projection, symmetry quotient, HiGHS LP screening) to tame state explosion.",
      tip: "Keep 'None (Exact SCG)' for exact certification; enable reductions when large models hit state limits.",
    },
  },
  zone_canonicalization: {
    zh: {
      title: "Zone Canonicalization · 时钟区域合并策略",
      plain: "决定两个离散状态相同时如何比较与合并它们的时钟约束矩阵（DBM）：Equality（仅完全相等才合并，100% 精确）、Max-lower / Intersection（更激进地合并相似状态以换取速度）。",
      tip: "日常验证保持默认的 Equality 即可。",
    },
    en: {
      title: "DBM Zone Canonicalization",
      plain: "Controls when two state classes with identical markings are merged: Equality (exact), Max-lower, or Intersection.",
      tip: "Keep Equality for exact timing verification.",
    },
  },
  k_extrapolation: {
    zh: {
      title: "k-Extrapolation · 时钟常数上界外推",
      plain: "当累计时钟超过模型中出现的最大时间常数 k 后对时钟区域做抽象外推，强制无限增长的时钟区域有限收敛。",
      tip: "适用于周期跨度差异极大导致状态空间不收敛的模型。",
    },
    en: {
      title: "k-Extrapolation",
      plain: "Abstracts clock differences exceeding the model's maximum timing constant k to accelerate finite convergence.",
      tip: "Useful when widely separated periods cause large state graphs.",
    },
  },
  periodic_non_completion: {
    zh: {
      title: "Periodic Non-Completion · 周期过载不完成证书",
      plain: "证明某个周期任务在最坏交错下永远积压、无法在下一周期到来前追平的环路反例证书（包含前缀路径 Prefix 与无限积压环 Cycle）。",
      tip: "勾选后若发现过载环路，可在第 4 步轨迹回放器中可视化观看该过载循环。",
    },
    en: {
      title: "Periodic Non-Completion Certificate",
      plain: "A formal lasso witness (prefix + repeating cycle) proving a periodic task accumulates unbounded backlog.",
      tip: "When detected, replay the prefix-and-cycle witness directly in Step 4 Trace Replay.",
    },
  },
  continuous_suspension: {
    zh: {
      title: "Continuous Suspension · 最大连续挂起时长检查",
      plain: "统计任务在运行期间单次连续失去 CPU（被抢占或等锁挂起）的最长持续时间上下界，并可设定报警阈值。",
      tip: "适用于对中断延迟或传感器采样连续停顿敏感的控制任务。",
    },
    en: {
      title: "Max Continuous Suspension Bound",
      plain: "Measures the longest single uninterrupted interval during which an active task remains preempted or blocked.",
      tip: "Useful for control tasks sensitive to starvation gaps.",
    },
  },
};
