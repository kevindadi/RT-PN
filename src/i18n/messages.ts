import type { Locale } from "./glossary";

export interface Messages {
  common: {
    langSwitchLabel: string;
    langZh: string;
    langEn: string;
    close: string;
    cancel: string;
    copy: string;
    copied: string;
    export: string;
    exportMd: string;
    exportJson: string;
    runOutput: string;
    fileMenu: string;
    workflowGuide: string;
    backToHome: string;
    resumeWorkspace: string;
    openProject: string;
    saveProject: string;
    openExample: string;
    unsavedChanges: string;
    loadingView: string;
    nextStep: string;
    stepPrefix: string;
  };
  home: {
    heroTitle: string;
    heroSubtitle: string;
    ptpnStep1: string;
    ptpnStep2: string;
    ptpnStep3: string;
    ptpnTitle: string;
    ptpnDesc: string;
    openModel: string;
    newModel: string;
    tryModelExample: string;
    elfStep1: string;
    elfStep2: string;
    elfStep3: string;
    elfTitle: string;
    elfDesc: string;
    openElf: string;
    tryElfExample: string;
    recentFirmware: string;
    runsCount: string;
    history: string;
    latestRun: string;
    pastRun: string;
    compareLastTwo: string;
    removeFromHistory: string;
    confirmRemoveHistory: string;
    engineUnavailable: string;
  };
  nav: {
    firmwareWorkspaceTitle: string;
    ptpnWorkspaceTitle: string;
    switchToLinkedElf: string;
    switchToPromotedModel: string;
    badgePickCpu: string;
    badgeFunctions: string;
    badgeRoots: string;
    badgeReady: string;
    elfSteps: {
      hardware: { title: string; hint: string };
      code: { title: string; hint: string };
      timing: { title: string; hint: string };
      bridge: { title: string; hint: string };
    };
    ptpnSteps: {
      modeling: { title: string; hint: string };
      solver: { title: string; hint: string };
      results: { title: string; hint: string };
      evidence: { title: string; hint: string };
    };
  };
  stages: {
    tasks: { label: string; title: string; subtitle: string };
    dependencies: { label: string; title: string; subtitle: string };
    resources: { label: string; title: string; subtitle: string };
    source: { label: string; title: string; subtitle: string };
    configurationPtpn: { label: string; title: string; subtitle: string };
    configurationElf: { label: string; title: string; subtitle: string };
    results: { label: string; title: string; subtitle: string };
    timeline: { label: string; title: string; subtitle: string };
    semantics: { label: string; title: string; subtitle: string };
    replay: { label: string; title: string; subtitle: string };
    ptpn: { label: string; title: string; subtitle: string };
    state: { label: string; title: string; subtitle: string };
    dag: { label: string; title: string; subtitle: string };
    report: { label: string; title: string; subtitle: string };
    overview: { label: string; title: string; subtitle: string };
    elf: { label: string; title: string; subtitle: string };
    functions: { label: string; title: string; subtitle: string };
    cfg: { label: string; title: string; subtitle: string };
    analysis: { label: string; title: string; subtitle: string };
    mapping: { label: string; title: string; subtitle: string };
  };
  toolbar: {
    newTaskModel: string;
    openElfFile: string;
    openModelFile: string;
    runTimingAnalysis: string;
    rerunTimingDirty: string;
    runVerification: string;
    rerunVerificationDirty: string;
    analyzing: string;
    cancelRun: string;
    exploreAllocations: string;
    checkModel: string;
    policyPrefix: string;
    overridePrefix: string;
    tieFifo: string;
    tieArbitrary: string;
    displayedRun: string;
    modelEditedNotice: string;
    configEditedNotice: string;
    unassignedCoresHint: string;
  };
  guide: {
    title: string;
    ptpnHeading: string;
    ptpnSteps: Array<{ bold: string; text: string }>;
    elfHeading: string;
    elfSteps: Array<{ bold: string; text: string }>;
  };
  elf: {
    quickSetupTitle: string;
    quickSetupDesc: string;
    detectedArchLabel: string;
    recommendedPresetBtn: string;
    browseCfgOnlyBtn: string;
    customizeHardwareBtn: string;
    presetCards: {
      m4Quick: { title: string; desc: string };
      m7Cache: { title: string; desc: string };
      riscvQuick: { title: string; desc: string };
      aarch64Quick: { title: string; desc: string };
      x86Quick: { title: string; desc: string };
    };
    configModeTitle: string;
    configModeSubtitle: string;
    modeManagedLabel: string;
    modeManagedDesc: string;
    modeExternalLabel: string;
    modeExternalDesc: string;
    autoStageBadge: string;
    cpuModelLabel: string;
    cpuAutoOption: string;
    coreClockMhzLabel: string;
    wcetSolverLabel: string;
    wcetSolverLongest: string;
    wcetSolverIpet: string;
    certGateLabel: string;
    certGateDesc: string;
    boardProfileSelectLabel: string;
    noBoardProfileOption: string;
    browseProfileBtn: string;
    addFlowFactsBtn: string;
    exportTomlBtn: string;
    applyAndRunBtn: string;
    microArchHeading: string;
    microArchDesc: string;
    enableWcetToggle: string;
    enablePipelineToggle: string;
    enableIcacheToggle: string;
    enableDcacheToggle: string;
    enableMulticoreToggle: string;
    branchPredictorLabel: string;
    branchNone: string;
    branchBtfn: string;
    branchBimodal: string;
    branchStaticNt: string;
    branchStaticT: string;
    mispredictPenaltyLabel: string;
    icacheSizeLabel: string;
    icachePenaltyLabel: string;
    dcacheSizeLabel: string;
    dcachePenaltyLabel: string;
    mcTotalCoresLabel: string;
    mcCoreIdLabel: string;
    mcInterferenceLabel: string;
    memoryMapHeading: string;
    memoryMapDesc: string;
    addMemoryRegionBtn: string;
    loopBoundsHeading: string;
    loopBoundsDesc: string;
    defaultLoopBoundLabel: string;
    nontermLoopLabel: string;
    nontermLoopToggle: string;
    loopAddrPlaceholder: string;
    addLoopBoundBtn: string;
    insnOverridesHeading: string;
    coverageHeading: string;
    passPlanHeading: string;
    overviewCards: {
      imageEyebrow: string;
      arch: string;
      entry: string;
      elfType: string;
      symbols: string;
      debugInfo: string;
      fileSize: string;
      yes: string;
      no: string;
      noDebugWarn: string;
      timingEyebrow: string;
      noTimingModelTitle: string;
      noTimingModelAction: string;
      core: string;
      frequency: string;
      boardProfile: string;
      builtinTableOnly: string;
      structureEyebrow: string;
      functionsCount: string;
      blocksCount: string;
      callsCount: string;
      rootsCount: string;
      concurrencyCount: string;
      diagnosticsCount: string;
      rootsPanelTitle: string;
      rootsPanelDesc: string;
      concurrencyPanelTitle: string;
      hotBlocksTitle: string;
      hotBlocksSubtitle: string;
      goToStep3Btn: string;
      goToCfgBtn: string;
    };
    elfSectionRenderedTab: string;
    elfSectionTextTab: string;
    elfSectionLargeHint: string;
    functionsSearchPlaceholder: string;
    functionsAllKinds: string;
    functionsOpenCfgBtn: string;
    maxBlockCyclesCol: string;
    cfgFunctionPickerLabel: string;
    cfgViewGraph: string;
    cfgViewAsmText: string;
    cfgViewMermaid: string;
    cfgProgramGraphBtn: string;
    cfgReloadBtn: string;
    cfgLongestPathBadge: string;
    cfgBlockSelectedEyebrow: string;
    cfgSetLoopBoundLabel: string;
    cfgSetLoopBoundBtn: string;
    cfgLoopBoundStagedHint: string;
    cfgCallsEyebrow: string;
    cfgJumpToCalleeTitle: string;
    timingReadyBannerTitle: string;
    timingNoModelBannerTitle: string;
    timingNoWcetBannerTitle: string;
    timingNoWcetBannerDesc: string;
    timingEnableWcetQuickBtn: string;
    timingEditHardwareBtn: string;
    timingBridgeCtaBtn: string;
    timingTabs: {
      summary: string;
      wcet: string;
      cache: string;
      memory: string;
      branch: string;
      pipeline: string;
      multicore: string;
      system: string;
      compare: string;
    };
    statusBounded: string;
    statusPartial: string;
    statusUnbounded: string;
    statusUnknown: string;
    statusBoundedHint: string;
    statusPartialHint: string;
    statusUnboundedHint: string;
    entryWcetTableTitle: string;
    entryCol: string;
    kindCol: string;
    statusCol: string;
    cyclesCol: string;
    physTimeCol: string;
    evidenceCol: string;
    viewWorstPathBtn: string;
    caveatsDisclosureTitle: string;
    bridgeBannerTitle: string;
    bridgeBannerDesc: string;
    bridgeBuildBtn: string;
    bridgeRefreshBtn: string;
    bridgeRefreshedNote: string;
    bridgeInputUnitLabel: string;
    bridgeUnitMs: string;
    bridgeUnitUs: string;
    bridgeUnitCycles: string;
    bridgeNoFreqUnitHint: string;
    bridgeFreqUnitHint: string;
    bridgeUnboundedWarnTitle: string;
    bridgeUnboundedWarnDesc: string;
    bridgeLockSplitWarnTitle: string;
    bridgeLockSplitWarnDesc: string;
    bridgeRootsHeading: string;
    bridgeTargetCoresLabel: string;
    bridgeDepsHeading: string;
    bridgeDepsDesc: string;
  };
  ptpn: {
    presetHeading: string;
    presetSubtitle: string;
    presetExactTitle: string;
    presetExactDesc: string;
    presetFastTitle: string;
    presetFastDesc: string;
    presetHuntTitle: string;
    presetHuntDesc: string;
    presetCustomBadge: string;
    policySectionHeading: string;
    policySectionDesc: string;
    activePolicyLabel: string;
    tieRuleLabel: string;
    budgetHeading: string;
    budgetDesc: string;
    stateLimitLabel: string;
    timeLimitLabel: string;
    memLimitLabel: string;
    advancedSolverDisclosure: string;
    advancedSolverDesc: string;
    runNowBtn: string;
    verdictDeadlock: string;
    verdictUnschedulable: string;
    verdictSchedulable: string;
    verdictDeadlockFree: string;
    verdictInconclusive: string;
    verdictDeadlockDesc: string;
    verdictCertifiedDesc: string;
    verdictCandidateDeadlockDesc: string;
    verdictInconclusiveDesc: string;
    replayCounterexampleBtn: string;
    replayWitnessBtn: string;
    openStateGraphBtn: string;
    openBenchmarkBtn: string;
    incompleteBannerTitle: string;
    incompleteBannerDesc: string;
    adjustBudgetBtn: string;
    factStates: string;
    factMisses: string;
    factElapsed: string;
    factPeakClocks: string;
    taskTimingHeading: string;
    taskTimingSubtitle: string;
    chainsHeading: string;
    chainsSubtitle: string;
    visualTimelineHeading: string;
    visualTimelineSubtitle: string;
    rawTimelineDisclosure: string;
    inlineGraphTabVisual: string;
    inlineGraphTabText: string;
    inlineGraphFullscreenBtn: string;
    replaySemanticEventLabel: string;
  };
}

export const MESSAGES: Record<Locale, Messages> = {
  zh: {
    common: {
      langSwitchLabel: "切换界面语言 / Switch language",
      langZh: "中文",
      langEn: "EN",
      close: "关闭",
      cancel: "取消",
      copy: "复制文本",
      copied: "已复制到剪贴板",
      export: "导出报告",
      exportMd: "导出 Markdown 报告",
      exportJson: "导出 JSON 数据",
      runOutput: "引擎运行日志",
      fileMenu: "文件与工程",
      workflowGuide: "操作指南",
      backToHome: "返回工作台首页",
      resumeWorkspace: "返回当前工作区",
      openProject: "打开工程 (.rtpn)",
      saveProject: "保存工程 (.rtpn)",
      openExample: "载入内置示例",
      unsavedChanges: "有未保存的模型修改",
      loadingView: "正在加载视图...",
      nextStep: "推荐下一步",
      stepPrefix: "步骤",
    },
    home: {
      heroTitle: "嵌入式实时系统时序与调度验证工作台",
      heroSubtitle:
        "从编译后的固件 ELF 提取代码控制流与硬件周期上界（WCET），或直接建立多核多任务模型，进行形式化可调度性与死锁验证（PTPN）。",
      ptpnStep1: "1. 任务与锁建模",
      ptpnStep2: "2. 策略与求解配置",
      ptpnStep3: "3. WCRT 与死锁验证",
      ptpnTitle: "调度与死锁验证（设计先行 / PTPN）",
      ptpnDesc:
        "在交互式表格与依赖图中配置 CPU 核心、优先级、周期、截止期、互斥/自旋锁及分段耗时，或导入 RTSL / DOT / TDG JSON 进行形式化验证。",
      openModel: "打开任务模型",
      newModel: "新建空白模型",
      tryModelExample: "体验调度示例",
      elfStep1: "1. 选芯片导入 ELF",
      elfStep2: "2. 代码 CFG 与 WCET",
      elfStep3: "3. 桥接至任务模型",
      elfTitle: "固件时序分析与任务提取（代码先行 / ELF）",
      elfDesc:
        "反汇编 ELF 固件，结合目标芯片、存储器等待周期、I/D-Cache 与循环上界估算各入口函数的 BCET/WCET，并一键生成 PTPN 调度任务模型。",
      openElf: "打开 ELF 固件",
      tryElfExample: "体验固件示例",
      recentFirmware: "最近分析的固件工程",
      runsCount: "次分析记录",
      history: "历史快照",
      latestRun: "最新记录",
      pastRun: "历史记录",
      compareLastTwo: "对比最近两次结果",
      removeFromHistory: "从最近列表移除",
      confirmRemoveHistory: "确定要清理该固件的本地缓存记录吗？",
      engineUnavailable: "未就绪",
    },
    nav: {
      firmwareWorkspaceTitle: "固件时序分析流水线 (ELF)",
      ptpnWorkspaceTitle: "实时调度验证流水线 (PTPN)",
      switchToLinkedElf: "切换至已关联的 ELF 固件工作区",
      switchToPromotedModel: "前往已生成的调度任务模型",
      badgePickCpu: "待选芯片",
      badgeFunctions: "函数",
      badgeRoots: "入口",
      badgeReady: "已产出",
      elfSteps: {
        hardware: { title: "1. 目标硬件配置", hint: "芯片内核、主频、Cache 与循环上界" },
        code: { title: "2. 代码与控制流", hint: "固件概览、函数目录、CFG 与汇编" },
        timing: { title: "3. 时序与 WCET 结果", hint: "入口周期上界、访存瓶颈与对比" },
        bridge: { title: "4. 桥接至调度模型", hint: "换算周期时间并生成 PTPN 任务" },
      },
      ptpnSteps: {
        modeling: { title: "1. 系统任务建模", hint: "任务表、依赖图、多核锁与源码" },
        solver: { title: "2. 策略与求解设置", hint: "调度协议、求解预设档位与预算" },
        results: { title: "3. 验证结论与横评", hint: "死锁判定、WCRT 分解与多策略对比" },
        evidence: { title: "4. 轨迹回放与证据", hint: "反例动画回放、Petri 网与状态图" },
      },
    },
    stages: {
      tasks: {
        label: "任务与耗时表",
        title: "任务参数与执行分段表",
        subtitle: "配置各任务的绑定核心、优先级、激活周期、截止期、持锁列表与执行时间区间；点击任意行可在右侧检查器精细编辑。",
      },
      dependencies: {
        label: "任务依赖图",
        title: "任务前驱/后继依赖关系图",
        subtitle: "可视化连接顺序触发（Seq）、并行分叉（AND Fork）、同步汇合（AND Join）与条件分支（XOR）依赖。",
      },
      resources: {
        label: "多核与锁资源",
        title: "处理器核心、锁资源与自动分核寻优",
        subtitle: "管理目标芯片核心数、单核利用率负载、互斥锁/自旋锁天花板，以及对未固定核心任务执行自动分核寻优。",
      },
      source: {
        label: "DSL 源码导入/导出",
        title: "RTSL / TDG JSON / DOT 文本双向同步",
        subtitle: "查看、直接编辑或导出任务模型的文本定义，修改后可一键反向同步回可视化模型。",
      },
      configurationPtpn: {
        label: "策略与求解配置",
        title: "实时调度协议与形式化求解器设置",
        subtitle: "选择调度与锁保护协议、验证精度预设档位及状态空间搜索预算。",
      },
      configurationElf: {
        label: "目标芯片与硬件配置",
        title: "目标处理器、板级微架构与 WCET 求解设置",
        subtitle: "选定芯片指令模型、主频、Flash/SRAM 等待周期、缓存与循环迭代上限；所有修改在点击“运行时序分析”时自动生效。",
      },
      results: {
        label: "结论与 WCRT 总览",
        title: "可调度性与死锁验证结论",
        subtitle: "审阅系统死锁判定、各任务最坏响应时间（WCRT）、截止期裕度（Slack）及 R = Q + C + S 阻塞来源分解。",
      },
      timeline: {
        label: "响应时间窗口图",
        title: "任务响应时间区间与截止期包络图",
        subtitle: "直观对比每个任务的 [最短响应 BCRT, 最坏响应 WCRT] 完成窗口与截止期红线。",
      },
      semantics: {
        label: "多策略横评与语义",
        title: "多调度策略一键横评与形式化规则图解",
        subtitle: "在同一模型上一键横评 RM / DM / EDF / PIP / PCP / SRP 等策略的表现，并查看当前策略的状态类与触发语义图。",
      },
      replay: {
        label: "轨迹动画回放",
        title: "状态空间反例与最坏响应轨迹回放",
        subtitle: "单步或自动播放死锁反例路径、最坏响应轨迹（WCRT Witness）或多策略同屏对比，并可导出独立离线 HTML 播放器。",
      },
      ptpn: {
        label: "Petri 网结构",
        title: "带优先级时间 Petri 网（PTPN）结构图",
        subtitle: "直接交互缩放查看编译生成的库所（Places）、时间变迁（Transitions）与有向弧，或切换查看底层结构文本。",
      },
      state: {
        label: "可达状态空间",
        title: "可达状态等价类图（State-Class Graph）",
        subtitle: "交互浏览探索出的离散 Token 分布与连续时钟区域等价类节点及变迁边。",
      },
      dag: {
        label: "编译任务流图",
        title: "分析器降维任务图（Lowered TDG）",
        subtitle: "查看验证引擎编译展开后的确定性任务依赖图（Mermaid 流程图与文本摘要）。",
      },
      report: {
        label: "完整验证报告",
        title: "分析器原始验证报告与模型假设",
        subtitle: "审阅完整命令行级分析报告与隐式假设说明，支持一键导出 Markdown 或 JSON 归档。",
      },
      overview: {
        label: "固件概览",
        title: "ELF 固件映像与提取结构总览",
        subtitle: "查看识别出的指令集架构、当前生效的时序模型、执行入口（ISR/任务）、并发锁调用点与局部热点块。",
      },
      elf: {
        label: "内存段分布",
        title: "ELF 段与加载器内存布局图",
        subtitle: "可视化浏览固件各 Section / Segment 在地址空间中的分布（图形化视图与原始结构双视图）。",
      },
      functions: {
        label: "函数目录",
        title: "反汇编函数索引目录",
        subtitle: "按函数名、地址或类型（中断 ISR / 任务 / 普通函数）检索函数，点击任意函数即可打开其交互式控制流图。",
      },
      cfg: {
        label: "控制流与反汇编",
        title: "函数控制流图（CFG）与基本块反汇编",
        subtitle: "查看基本块跳转结构、指令级反汇编与周期区间，支持直接在图中标注循环迭代上限或高亮显示 WCET 最长路径。",
      },
      analysis: {
        label: "入口 WCET 与访存",
        title: "固件静态时序与微架构瓶颈结果",
        subtitle: "查看各执行入口的周期与时间上界、指令覆盖率、I/D-Cache 命中/回退统计及多板级配置 A/B 对比。",
      },
      mapping: {
        label: "桥接至调度模型",
        title: "将固件入口与周期上界桥接为 PTPN 调度任务模型",
        subtitle: "勾选需要纳入系统级调度验证的任务/中断入口，以毫秒/微秒或周期填写激活周期与截止期，一键生成可编辑的 PTPN 模型。",
      },
    },
    toolbar: {
      newTaskModel: "新建任务模型",
      openElfFile: "打开 ELF 固件 (.elf/.axf/.out)",
      openModelFile: "打开任务模型 (RTSL/DOT/JSON)",
      runTimingAnalysis: "运行时序分析",
      rerunTimingDirty: "重新分析时序 (配置已改)",
      runVerification: "运行调度验证",
      rerunVerificationDirty: "重新运行验证 (已修改)",
      analyzing: "正在分析...",
      cancelRun: "终止运行",
      exploreAllocations: "自动寻优分核",
      checkModel: "校验模型",
      policyPrefix: "调度策略",
      overridePrefix: "临时覆盖策略",
      tieFifo: "同优仲裁: FIFO 先来先服务",
      tieArbitrary: "同优仲裁: Arbitrary 任意顺序",
      displayedRun: "当前展示结果基于",
      modelEditedNotice: "任务模型在此之后已有修改，请点击右上角“重新运行验证”刷新结论。",
      configEditedNotice: "配置参数已更新，点击右上角运行按钮后生效（自动同步受管配置）。",
      unassignedCoresHint: "模型含“任意核心”待分配任务，建议先自动寻优分核",
    },
    guide: {
      title: "RT-PN 双工作区全流程操作指南",
      ptpnHeading: "路径一：设计先行 — 实时调度与死锁验证（PTPN）",
      ptpnSteps: [
        {
          bold: "1. 建立或导入系统任务模型：",
          text: "在“1. 系统任务建模”中通过任务表、依赖关系图与多核锁矩阵直观录入任务，或直接打开 RTSL / DOT / TDG JSON 文件。",
        },
        {
          bold: "2. 选择调度协议与求解档位：",
          text: "在“2. 策略与求解设置”中选定调度策略（如固定优先级、EDF、PIP 优先级继承、PCP 优先级天花板）与“精确认证 / 快速收敛 / 缺陷定位”预设档位。",
        },
        {
          bold: "3. 查看 WCRT 分解与多策略横评：",
          text: "点击右上角“运行调度验证”，在“3. 验证结论与横评”查看是否可调度、是否存在死锁、每个任务的 R=Q+C+S 阻塞构成，或一键横评 11 种调度策略。",
        },
        {
          bold: "4. 动画回放反例与导出证据：",
          text: "若发现死锁或超期，前往“4. 轨迹回放与证据”像看录像一样单步复现反例轨迹、浏览交互式 Petri 网与状态空间图，并保存 .rtpn 工程或离线报告。",
        },
      ],
      elfHeading: "路径二：代码先行 — 固件 WCET 提取并桥接至 PTPN（ELF）",
      elfSteps: [
        {
          bold: "1. 打开 ELF 并一键匹配目标硬件：",
          text: "导入 .elf/.axf 固件后，在“1. 目标硬件配置”一键应用推荐的芯片预设（如 Cortex-M4/M7、RISC-V）或调整主频、Flash 等待周期、Cache 与循环上界（无需手动保存 TOML 文件，运行即自动生效）。",
        },
        {
          bold: "2. 浏览控制流图并微调循环上界：",
          text: "在“2. 代码与控制流”检索中断 ISR 与任务函数，在交互式 CFG 图上查看基本块汇编指令与周期，直接选中循环头设置精确循环次数。",
        },
        {
          bold: "3. 审阅各执行入口 WCET 与硬件瓶颈：",
          text: "在“3. 时序与 WCET 结果”查看每个入口函数的周期与微秒/毫秒耗时上界，点击“查看最长路径”可回到 CFG 高亮最坏执行路径。",
        },
        {
          bold: "4. 一键桥接生成多任务调度模型：",
          text: "进入“4. 桥接至调度模型”，直接用 ms / us 填写各入口的激活周期与截止期（系统按主频自动换算 CPU 周期），一键进入 PTPN 工作区完成多任务抢占与死锁验证！",
        },
      ],
    },
    elf: {
      quickSetupTitle: "第一步：为当前固件选择目标芯片与时序模型",
      quickSetupDesc:
        "当前固件已完成反汇编与控制流提取，但尚未绑定处理器指令周期模型。请一键选择匹配的目标芯片预设，系统将自动启用内置指令周期表与 WCET 路径分析：",
      detectedArchLabel: "从 ELF 文件头识别到的指令集架构",
      recommendedPresetBtn: "一键应用推荐预设并分析 WCET",
      browseCfgOnlyBtn: "暂不配置时间，先浏览控制流图",
      customizeHardwareBtn: "详细自定义硬件与缓存参数",
      presetCards: {
        m4Quick: {
          title: "ARM Cortex-M4 标准微控制器 (168 MHz)",
          desc: "含 Flash 等待周期、3 级流水线分支惩罚与默认循环上界 (8 次)，适合 STM32F4 / GD32F4 等固件快速产出 WCET。",
        },
        m7Cache: {
          title: "ARM Cortex-M7 高性能内核 (216 MHz + I/D-Cache)",
          desc: "启用 16KB LRU 指令/数据缓存、双比特分支预测与 WCET 最长路径分析，适合 STM32F7 / H7 等带缓存固件。",
        },
        riscvQuick: {
          title: "RISC-V 32 位嵌入式核 (100 MHz)",
          desc: "启用 riscv32-bounded 指令周期表、片上存储映射与默认循环上界，产出各入口静态周期上界。",
        },
        aarch64Quick: {
          title: "ARM AArch64 64 位应用/实时核 (1.0 GHz)",
          desc: "启用 aarch64-bounded 指令周期模型、I/D-Cache 与默认循环上界估算。",
        },
        x86Quick: {
          title: "x86-64 通用处理器静态估算 (3.0 GHz)",
          desc: "启用 x86-64 基础指令分类周期表与控制流最长路径估算。",
        },
      },
      configModeTitle: "目标硬件与 WCET 求解配置",
      configModeSubtitle:
        "在此设定的所有芯片、缓存、存储器等待周期与循环上界，点击“运行时序分析”时均会自动生成受管配置并立即生效，无需手动另存文件。",
      modeManagedLabel: "可视化硬件配置器（推荐 · 自动同步生效）",
      modeManagedDesc: "通过直观表单配置主频、Flash/SRAM 等待周期、I/D-Cache、多核干扰与循环上界",
      modeExternalLabel: "绑定现有外部 / 示例 .toml 板级文件",
      modeExternalDesc: "直接选用预设或磁盘上的 .toml 板级配置文件（同样支持叠加 CFG 中标注的循环上界）",
      autoStageBadge: "所见即所得 · 运行时自动编译并注入板级配置",
      cpuModelLabel: "目标处理器内核 (CPU Timing Model)",
      cpuAutoOption: "自动识别（需 ELF 含芯片属性或由板级文件指定）",
      coreClockMhzLabel: "CPU 主频 (MHz)",
      wcetSolverLabel: "WCET 路径求解引擎",
      wcetSolverLongest: "CFG 最长路径搜索（快速，支持高亮具体路径块）",
      wcetSolverIpet: "IPET 整数线性规划（microlp，融合复杂流事实约束）",
      certGateLabel: "严格安全门禁",
      certGateDesc: "要求所有入口均得出有界安全上界（--require-safe，存在未闭合循环时报错）",
      boardProfileSelectLabel: "选择板级配置文件 (.toml)",
      noBoardProfileOption: "不使用板级文件（仅按 CPU 基础指令表算单块周期，不计算入口 WCET）",
      browseProfileBtn: "从磁盘选择 .toml...",
      addFlowFactsBtn: "添加外部流事实 (.ff / .ffx)",
      exportTomlBtn: "导出当前配置为 .toml",
      applyAndRunBtn: "应用配置并立即运行时序分析",
      microArchHeading: "微架构特性开关（流水线 / 缓存 / 分支预测 / 多核干扰）",
      microArchDesc: "按目标开发板硬件手册勾选启用的微架构时序模块：",
      enableWcetToggle: "开启入口级 WCET 路径上界分析 ([wcet])",
      enablePipelineToggle: "启用 Cortex-M4 顺序流水线资源/依赖调度 ([pipeline])",
      enableIcacheToggle: "启用 LRU 指令缓存静态分析 (I-Cache)",
      enableDcacheToggle: "启用 LRU 数据缓存静态分析 (D-Cache)",
      enableMulticoreToggle: "启用多核共享总线访存干扰预算 ([multicore])",
      branchPredictorLabel: "分支预测器模型",
      branchNone: "关闭（不额外计入误预测冲刷惩罚）",
      branchBtfn: "静态预测：后向跳转预测命中 (BTFN，常见于嵌入式核)",
      branchBimodal: "动态预测：2-bit 双模态饱和计数器 (Bimodal)",
      branchStaticNt: "静态预测：一律预测不跳转 (Static Not-Taken)",
      branchStaticT: "静态预测：一律预测跳转 (Static Taken)",
      mispredictPenaltyLabel: "分支误预测惩罚 (周期)",
      icacheSizeLabel: "I-Cache 容量 (字节)",
      icachePenaltyLabel: "I-Cache 未命中惩罚 (周期)",
      dcacheSizeLabel: "D-Cache 容量 (字节)",
      dcachePenaltyLabel: "D-Cache 未命中惩罚 (周期)",
      mcTotalCoresLabel: "芯片总核数",
      mcCoreIdLabel: "当前分析核编号 (core_id)",
      mcInterferenceLabel: "取指 / 数据读 / 数据写 并发干扰惩罚 (周期)",
      memoryMapHeading: "存储器地址区间与等待周期 (Memory Wait States)",
      memoryMapDesc: "配置链接脚本对应的 Flash / SRAM / 外设地址段及取指、读写额外停顿周期：",
      addMemoryRegionBtn: "新增存储区段",
      loopBoundsHeading: "循环迭代上限配置 (Loop Bounds)",
      loopBoundsDesc:
        "静态 WCET 分析必须知道循环最多执行多少次。您也可以在“第 2 步：控制流图”中直接点击循环基本块一键添加至此列表：",
      defaultLoopBoundLabel: "全局默认循环上限 (未单独指定的循环)",
      nontermLoopLabel: "RTOS 任务无限主循环处理",
      nontermLoopToggle: "对 while(1) 死循环按上限截断以估算单轮耗时（结果标记为“单轮主循环估算”）",
      loopAddrPlaceholder: "循环头基本块地址，如 0x080001a4",
      addLoopBoundBtn: "添加指定地址循环上限",
      insnOverridesHeading: "高级：指令分类覆盖率与自定义周期覆盖",
      coverageHeading: "指令分类覆盖统计",
      passPlanHeading: "开发者诊断：elf2tdg 内部活跃分析流水线 (--list-passes)",
      overviewCards: {
        imageEyebrow: "固件映像信息 (ELF IMAGE)",
        arch: "指令集架构",
        entry: "复位/程序入口地址",
        elfType: "映像类型",
        symbols: "符号表 (函数名)",
        debugInfo: "DWARF 调试信息 (源码行号)",
        fileSize: "文件体积",
        yes: "已包含",
        no: "缺失",
        noDebugWarn: "提示：当前 ELF 不含 DWARF 调试信息，仍可正常反汇编分析周期，但无法显示对应的 C/Rust 源码文件名与行号。",
        timingEyebrow: "当前生效的硬件时序模型",
        noTimingModelTitle: "尚未选择芯片时序模型",
        noTimingModelAction: "前往第 1 步配置目标芯片",
        core: "目标内核",
        frequency: "运行主频",
        boardProfile: "板级配置",
        builtinTableOnly: "仅内置指令周期表",
        structureEyebrow: "提取到的程序控制流结构",
        functionsCount: "函数总数",
        blocksCount: "基本块 (Basic Blocks)",
        callsCount: "函数调用点",
        rootsCount: "执行入口 (ISR/任务)",
        concurrencyCount: "RTOS 并发/锁调用点",
        diagnosticsCount: "提取诊断提示",
        rootsPanelTitle: "识别到的执行入口（中断向量 ISR / RTOS 任务 / 启动入口）",
        rootsPanelDesc: "点击任意入口可直接查看其控制流图与反汇编代码：",
        concurrencyPanelTitle: "识别到的并发唤醒与锁操作调用点",
        hotBlocksTitle: "局部最重基本块排行（按单基本块最大周期排序）",
        hotBlocksSubtitle:
          "注意：此处展示的是函数内“单个无分支基本块”的最大周期（用于定位密集计算基本块），并非整函数含循环的总 WCET。查看完整入口总耗时请前往第 3 步。",
        goToStep3Btn: "前往第 3 步：查看各入口总 WCET 结果",
        goToCfgBtn: "打开控制流图",
      },
      elfSectionRenderedTab: "可视化段内存布局图",
      elfSectionTextTab: "原始加载器文本视图",
      elfSectionLargeHint: "当前固件段布局图较大，已自动切换为高性能文本视图。",
      functionsSearchPlaceholder: "搜索函数名称、Demangled 符号或十六进制地址...",
      functionsAllKinds: "全部函数类型",
      functionsOpenCfgBtn: "查看 CFG",
      maxBlockCyclesCol: "单块最大周期",
      cfgFunctionPickerLabel: "快速切换函数",
      cfgViewGraph: "交互式控制流图",
      cfgViewAsmText: "线性汇编清单",
      cfgViewMermaid: "Mermaid 流程图",
      cfgProgramGraphBtn: "全程序调用总图",
      cfgReloadBtn: "刷新当前函数",
      cfgLongestPathBadge: "已高亮 WCET 最坏执行路径块",
      cfgBlockSelectedEyebrow: "选中基本块反汇编明细",
      cfgSetLoopBoundLabel: "设为循环头上限 (次)",
      cfgSetLoopBoundBtn: "应用循环上限",
      cfgLoopBoundStagedHint: "已加入循环上限列表！点击右上角“重新分析时序”即自动生效。",
      cfgCallsEyebrow: "本基本块发起的函数调用（点击跳转）",
      cfgJumpToCalleeTitle: "点击跳转到被调函数的控制流图",
      timingReadyBannerTitle: "静态时序与入口 WCET 估算就绪",
      timingNoModelBannerTitle: "尚未启用处理器时序模型",
      timingNoWcetBannerTitle: "已计算基本块指令周期，但尚未开启入口级 WCET 路径汇总",
      timingNoWcetBannerDesc:
        "当前仅指定了 CPU 内核而未开启板级 [wcet] 路径求解。点击右侧按钮即可一键启用循环有界 WCET 汇总并算出所有入口的总耗时！",
      timingEnableWcetQuickBtn: "一键开启入口 WCET 分析并重跑",
      timingEditHardwareBtn: "调整硬件与循环参数",
      timingBridgeCtaBtn: "下一步：桥接至 PTPN 调度任务模型",
      timingTabs: {
        summary: "入口 WCET 汇总",
        wcet: "最长路径与求解详情",
        cache: "指令/数据缓存 (Cache)",
        memory: "数据访存等待 (Memory)",
        branch: "分支预测开销",
        pipeline: "流水线模型",
        multicore: "多核总线干扰",
        system: "粗粒度松弛参考",
        compare: "多板级配置 A/B 对比",
      },
      statusBounded: "已收敛上界",
      statusPartial: "单轮主循环估算",
      statusUnbounded: "循环未设上界",
      statusUnknown: "待分析",
      statusBoundedHint: "所有分支与循环均已闭合收敛",
      statusPartialHint: "含不终止任务主循环，已按循环上界截断估算单次激活耗时",
      statusUnboundedHint: "存在未标注上限的循环或递归，请补充循环上界",
      entryWcetTableTitle: "各执行入口（ISR / 任务 / 启动函数）静态 WCET 汇总",
      entryCol: "执行入口名称",
      kindCol: "入口类别",
      statusCol: "收敛状态",
      cyclesCol: "最坏耗时 (CPU 周期)",
      physTimeCol: "换算物理时间",
      evidenceCol: "最坏路径追溯",
      viewWorstPathBtn: "在 CFG 中高亮路径",
      caveatsDisclosureTitle: "静态时序模型边界与假设说明（重要提示）",
      bridgeBannerTitle: "第四步：将固件局部 WCET 提升为系统级 PTPN 调度任务模型",
      bridgeBannerDesc:
        "elf2tdg 已为您提取出独立执行入口、局部周期区间、RTOS 锁调用与任务唤醒关系。请补充系统级调度属性（分配核心、优先级、激活周期与截止期），即可前往 PTPN 工作区验证多任务抢占响应时间与死锁！",
      bridgeBuildBtn: "生成调度模型并前往 PTPN 验证",
      bridgeRefreshBtn: "仅将最新固件周期同步回现有模型",
      bridgeRefreshedNote: "已更新现有任务模型中的固件周期区间（保留了您原有的周期、截止期与优先级设置）。",
      bridgeInputUnitLabel: "周期与截止期填写单位",
      bridgeUnitMs: "毫秒 (ms · 自动换算周期)",
      bridgeUnitUs: "微秒 (us · 自动换算周期)",
      bridgeUnitCycles: "原始 CPU 周期 (cycles)",
      bridgeNoFreqUnitHint: "当前未配置主频，时间单位固定为 CPU 周期 (cycles)。如需按毫秒/微秒填写，请先在第 1 步设置芯片主频。",
      bridgeFreqUnitHint: "当前主频 {mhz} MHz：您填写的 {unit} 将自动精确换算为整数 CPU 周期写入底层验证模型。",
      bridgeUnboundedWarnTitle: "部分勾选的入口尚未得出闭合的 WCET 上界",
      bridgeUnboundedWarnDesc:
        "未闭合入口将退回使用静态基本块周期累加值作为近似。建议先在第 1 步开启入口 WCET 并确认循环上界。",
      bridgeLockSplitWarnTitle: "含锁任务的临界区分段说明",
      bridgeLockSplitWarnDesc:
        "已自动关联检测到的 RTOS 锁。由于二进制层暂未自动切分“加锁前 / 临界区内 / 解锁后”三段周期，生成模型后临界区默认初值为 0，您可在 PTPN 右侧“任务检查器 -> 执行分段”中按需微调临界区长度。",
      bridgeRootsHeading: "候选执行入口与调度属性映射表",
      bridgeTargetCoresLabel: "目标系统总 CPU 核心数：",
      bridgeDepsHeading: "自动识别的任务触发 / 唤醒依赖关系",
      bridgeDepsDesc: "勾选需要导入为 PTPN 任务前驱依赖边的 RTOS 唤醒或异步触发调用：",
    },
    ptpn: {
      presetHeading: "验证求解模式预设（一键配置形式化引擎）",
      presetSubtitle: "根据您的模型规模与验证目标选择合适的分析档位，无需手动调整底层时钟区域参数：",
      presetExactTitle: "精确认证模式（推荐 · Exact Certified）",
      presetExactDesc: "完整展开可达状态等价类图，100% 精确计算各任务 WCRT 并严格证明无死锁与无超期。",
      presetFastTitle: "大规模快速收敛（Fast Over-Approximation）",
      presetFastDesc: "启用上界时钟区域合并（upper-bound）与 k-外推，大幅压缩状态空间，快速求取安全响应时间上界。",
      presetHuntTitle: "快速缺陷猎杀（Quick Bug Hunt）",
      presetHuntDesc: "开启遇首个截止期违例或死锁即刻停止搜索（--stop-on-miss），最快输出反例复现轨迹。",
      presetCustomBadge: "自定义高级参数组合",
      policySectionHeading: "实时调度策略与资源锁协议",
      policySectionDesc: "选择操作系统内核调度器规则；若模型包含互斥锁，强烈建议选择 PIP / PCP / SRP 防止优先级反转：",
      activePolicyLabel: "生效调度与锁协议",
      tieRuleLabel: "同优先级就绪仲裁规则",
      budgetHeading: "状态探索资源预算上限",
      budgetDesc: "为防止指数级状态爆炸耗尽内存，设置单次验证的状态类数量、墙钟时间与内存安全上限（填 0 表示不限制时间/内存）：",
      stateLimitLabel: "最大状态等价类数",
      timeLimitLabel: "超时时间上限 (秒)",
      memLimitLabel: "内存占用上限 (MB)",
      advancedSolverDisclosure: "高级形式化求解器选项（PTPN v2.0 约简、DBM 范式化、挂起检查与单任务聚焦）",
      advancedSolverDesc: "面向形式化验证研究人员的精细控制参数：",
      runNowBtn: "立即运行调度与死锁验证",
      verdictDeadlock: "发现可达死锁（存在任务循环阻塞）",
      verdictUnschedulable: "系统不可调度（发现截止期超期或死锁）",
      verdictSchedulable: "验证通过：系统可调度且无死锁",
      verdictDeadlockFree: "验证通过：未发现可达死锁",
      verdictInconclusive: "验证未完全闭合（结果仅供参考）",
      verdictDeadlockDesc: "引擎已构造出从初始状态触发至死锁状态的最短反例序列，点击右侧按钮即可动画单步回放。",
      verdictCertifiedDesc: "已完成全部 {states} 个可达状态等价类的穷举验证，所有边界均获形式化证明。",
      verdictCandidateDeadlockDesc: "探索图中包含疑似死锁状态，但尚未重构出完整反例轨迹。",
      verdictInconclusiveDesc: "搜索提前触及预算上限或包含近似约简，请检查下方预算警告后再下定论。",
      replayCounterexampleBtn: "动画回放死锁反例",
      replayWitnessBtn: "动画回放最坏响应轨迹",
      openStateGraphBtn: "查看可达状态空间图",
      openBenchmarkBtn: "多调度策略一键横评",
      incompleteBannerTitle: "状态空间探索未完备（触及搜索上限截断）",
      incompleteBannerDesc: "本次运行因达到最大状态数或时间限制而提前停止，当前 WCRT 仅为已探索前缀下的下界观察值。",
      adjustBudgetBtn: "调大预算或开启快速收敛预设",
      factStates: "已探索状态等价类",
      factMisses: "已证实超期任务数",
      factElapsed: "求解器耗时",
      factPeakClocks: "峰值时钟维度 / 内存",
      taskTimingHeading: "各任务响应时间（BCRT / WCRT）与截止期裕度明细",
      taskTimingSubtitle:
        "点击任务名称可跳回任务表修改属性；点击右侧“展开瓶颈分析”可查看 R = Q(排队) + C(执行) + S(抢占/等锁) 可视化分解条与单任务最坏轨迹回放。",
      chainsHeading: "端到端任务链（End-to-End Chains）延迟上界",
      chainsSubtitle: "跨多级触发任务序列的累计响应延迟与链级截止期检查：",
      visualTimelineHeading: "各任务响应时间窗口与截止期可视化对比",
      visualTimelineSubtitle: "蓝色/青色区间条代表任务从最短响应（BCRT）到最坏响应（WCRT）的完成时间跨度，竖线代表截止期（Deadline）红线：",
      rawTimelineDisclosure: "查看分析器原始 ASCII 时间窗口文本",
      inlineGraphTabVisual: "交互式可视化网络图",
      inlineGraphTabText: "分析器结构化文本",
      inlineGraphFullscreenBtn: "全屏放大预览",
      replaySemanticEventLabel: "当前步物理事件解读",
    },
  },
  en: {
    common: {
      langSwitchLabel: "Switch interface language / 切换语言",
      langZh: "中文",
      langEn: "EN",
      close: "Close",
      cancel: "Cancel",
      copy: "Copy text",
      copied: "Copied to clipboard",
      export: "Export report",
      exportMd: "Export Markdown report",
      exportJson: "Export JSON payload",
      runOutput: "Engine log",
      fileMenu: "File & Project",
      workflowGuide: "Workflow guide",
      backToHome: "Back to home",
      resumeWorkspace: "Resume workspace",
      openProject: "Open project (.rtpn)",
      saveProject: "Save project (.rtpn)",
      openExample: "Load bundled example",
      unsavedChanges: "Unsaved model changes",
      loadingView: "Loading view...",
      nextStep: "Recommended next step",
      stepPrefix: "Step",
    },
    home: {
      heroTitle: "Real-Time Firmware Timing & Scheduling Workbench",
      heroSubtitle:
        "Extract control-flow graphs and hardware cycle bounds (WCET) from compiled ELF firmware, or model multicore real-time tasks directly for Priority Timed Petri Net (PTPN) verification.",
      ptpnStep1: "1. Task & Lock Model",
      ptpnStep2: "2. Policy & Solver",
      ptpnStep3: "3. WCRT & Deadlock Proof",
      ptpnTitle: "Scheduling & Deadlock Verification (Design-First / PTPN)",
      ptpnDesc:
        "Configure CPU cores, priorities, periods, deadlines, mutex/spin locks, and execution segments interactively, or import RTSL, DOT, and TDG JSON specifications.",
      openModel: "Open task model",
      newModel: "New blank model",
      tryModelExample: "Try scheduling example",
      elfStep1: "1. Target & ELF Import",
      elfStep2: "2. CFG & Local WCET",
      elfStep3: "3. Bridge to Task Model",
      elfTitle: "Firmware Timing & Task Extraction (Code-First / ELF)",
      elfDesc:
        "Disassemble ELF binaries, model memory wait states, I/D-caches, and loop-bounded WCET per entry point, then promote roots into a PTPN task model.",
      openElf: "Open ELF binary",
      tryElfExample: "Try firmware example",
      recentFirmware: "Recent firmware analyses",
      runsCount: "runs",
      history: "History",
      latestRun: "Latest",
      pastRun: "Run",
      compareLastTwo: "Compare last two runs",
      removeFromHistory: "Remove from history",
      confirmRemoveHistory: "Remove cached analyses for this firmware?",
      engineUnavailable: "unavailable",
    },
    nav: {
      firmwareWorkspaceTitle: "Firmware Timing Pipeline (ELF)",
      ptpnWorkspaceTitle: "Scheduling Verification Pipeline (PTPN)",
      switchToLinkedElf: "Switch to linked ELF workspace",
      switchToPromotedModel: "Open promoted task model",
      badgePickCpu: "Pick CPU",
      badgeFunctions: "fn",
      badgeRoots: "roots",
      badgeReady: "Ready",
      elfSteps: {
        hardware: { title: "1. Target & Hardware", hint: "CPU core, clock, caches & loop bounds" },
        code: { title: "2. Code & Control Flow", hint: "Overview, functions, CFG & disassembly" },
        timing: { title: "3. Timing & WCET Results", hint: "Entry WCET bounds, cache & comparison" },
        bridge: { title: "4. Bridge to Task Model", hint: "Convert units & promote to PTPN tasks" },
      },
      ptpnSteps: {
        modeling: { title: "1. System Modeling", hint: "Tasks, dependencies, cores/locks & DSL" },
        solver: { title: "2. Policy & Solver Setup", hint: "Scheduler protocol, presets & budgets" },
        results: { title: "3. Verdict & Benchmark", hint: "Deadlocks, WCRT breakdown & sweep" },
        evidence: { title: "4. Trace Replay & Evidence", hint: "Animated traces, Petri net & state graph" },
      },
    },
    stages: {
      tasks: {
        label: "Task Table",
        title: "Task parameters & timing segments",
        subtitle: "Configure core bindings, priorities, periods, deadlines, locks, and execution intervals; select any row to edit details in the right inspector.",
      },
      dependencies: {
        label: "Dependencies",
        title: "Task dependency graph",
        subtitle: "Connect sequential, parallel AND fork/join, and XOR branch dependencies across tasks.",
      },
      resources: {
        label: "Cores & Locks",
        title: "CPU cores, locks & automated core allocation",
        subtitle: "Manage core counts, per-core utilization lanes, mutex/spin locks, and automated Pareto core allocation search.",
      },
      source: {
        label: "DSL Source I/O",
        title: "RTSL / TDG JSON / DOT two-way source",
        subtitle: "Inspect, edit, or export textual DSL representations and sync edits back to the visual model.",
      },
      configurationPtpn: {
        label: "Policy & Solver",
        title: "Scheduling policy & formal solver configuration",
        subtitle: "Select scheduler and lock protocols, verification accuracy presets, and state-space exploration budgets.",
      },
      configurationElf: {
        label: "Target & Hardware",
        title: "Target CPU, microarchitecture & WCET solver configuration",
        subtitle: "Configure CPU timing model, clock, memory wait states, caches, and loop bounds; changes are staged automatically on run.",
      },
      results: {
        label: "Verdict & WCRT",
        title: "Schedulability & deadlock verification results",
        subtitle: "Review deadlock proofs, per-task worst-case response times (WCRT), slack, and R = Q + C + S interference breakdown.",
      },
      timeline: {
        label: "Timing Windows",
        title: "Response-time envelopes & deadline margins",
        subtitle: "Visually compare [BCRT, WCRT] completion windows against per-task deadlines.",
      },
      semantics: {
        label: "Policy Benchmark & Rules",
        title: "Multi-policy benchmark & formal scheduling semantics",
        subtitle: "Sweep all scheduling policies side-by-side on your model and inspect formal state-class & firing semantics.",
      },
      replay: {
        label: "Trace Replay",
        title: "Interactive state-space & counterexample replay",
        subtitle: "Step through deadlock counterexamples, WCRT witnesses, or multi-policy comparisons, and export standalone HTML players.",
      },
      ptpn: {
        label: "Petri Net",
        title: "Priority Timed Petri Net (PTPN) structure",
        subtitle: "Explore compiled places, timed transitions, and arcs interactively, or switch to structured text.",
      },
      state: {
        label: "State Space",
        title: "Explored State-Class Graph (SCG)",
        subtitle: "Browse symbolic state equivalence classes and transition edges interactively.",
      },
      dag: {
        label: "Lowered DAG",
        title: "Analyzer-lowered task graph (TDG)",
        subtitle: "Inspect the deterministic Mermaid flowchart and lowered task summary emitted by the engine.",
      },
      report: {
        label: "Full Report",
        title: "Analyzer verification report & assumptions",
        subtitle: "Read full engine output and implicit assumptions, or export Markdown/JSON reports.",
      },
      overview: {
        label: "Overview",
        title: "ELF firmware image & recovered structure",
        subtitle: "Inspect detected architecture, active timing model, execution roots (ISRs/tasks), lock sites, and hot basic blocks.",
      },
      elf: {
        label: "Memory Map",
        title: "ELF sections & loader layout",
        subtitle: "Visualize ELF segments and sections in memory (rendered diagram and raw loader listing).",
      },
      functions: {
        label: "Functions",
        title: "Disassembled function directory",
        subtitle: "Filter functions by name, address, or kind (ISR/task/normal) and open any function's control-flow graph.",
      },
      cfg: {
        label: "CFG & Disassembly",
        title: "Function control-flow graph & block disassembly",
        subtitle: "Inspect basic blocks, assembly instructions, and cycle ranges; annotate loop bounds inline or highlight worst-case paths.",
      },
      analysis: {
        label: "Entry WCET & Caches",
        title: "Static firmware timing & microarchitecture results",
        subtitle: "Review entry-point cycle/time bounds, instruction coverage, cache behavior, and A/B board profile comparisons.",
      },
      mapping: {
        label: "Task Bridge",
        title: "Bridge ELF entry bounds into a PTPN scheduling model",
        subtitle: "Select recovered tasks/ISRs, enter periods and deadlines in ms, us, or cycles, and build an editable PTPN task model.",
      },
    },
    toolbar: {
      newTaskModel: "New task model",
      openElfFile: "Open ELF binary (.elf/.axf/.out)",
      openModelFile: "Open task model (RTSL/DOT/JSON)",
      runTimingAnalysis: "Run timing analysis",
      rerunTimingDirty: "Re-run timing (config updated)",
      runVerification: "Run verification",
      rerunVerificationDirty: "Re-run verification (modified)",
      analyzing: "Analyzing...",
      cancelRun: "Cancel run",
      exploreAllocations: "Auto-allocate cores",
      checkModel: "Check model",
      policyPrefix: "Policy",
      overridePrefix: "Override",
      tieFifo: "Tie: FIFO",
      tieArbitrary: "Tie: Arbitrary",
      displayedRun: "Displayed run",
      modelEditedNotice: "Task model was edited after this run; click Re-run verification to refresh results.",
      configEditedNotice: "Configuration updated; click Run in the top bar to apply automatically.",
      unassignedCoresHint: "Some tasks use 'Any Core'; run auto-allocation first",
    },
    guide: {
      title: "RT-PN Dual-Workspace Workflow Guide",
      ptpnHeading: "Path 1: Design-First Scheduling & Deadlock Verification (PTPN)",
      ptpnSteps: [
        {
          bold: "1. Build or import a task model:",
          text: "Use Step 1 (System Modeling) to edit tasks, dependencies, cores, and locks visually, or load RTSL / DOT / TDG JSON files.",
        },
        {
          bold: "2. Choose policy & solver preset:",
          text: "In Step 2 (Policy & Solver Setup), pick a scheduler/lock protocol (FP, EDF, PIP, PCP, SRP) and choose Exact Certified, Fast Over-Approximation, or Quick Bug Hunt.",
        },
        {
          bold: "3. Inspect WCRT breakdown & benchmark policies:",
          text: "Run verification to review schedulability, R=Q+C+S response-time breakdowns, and one-click multi-policy benchmarks in Step 3.",
        },
        {
          bold: "4. Replay counterexamples & export proofs:",
          text: "Step through animated deadlock or WCRT traces, inspect interactive Petri-net and state-space graphs in Step 4, and export reports or .rtpn projects.",
        },
      ],
      elfHeading: "Path 2: Firmware-First WCET Extraction & Task Bridge (ELF)",
      elfSteps: [
        {
          bold: "1. Open ELF & pick target hardware:",
          text: "Apply a recommended MCU preset (Cortex-M4/M7, RISC-V, AArch64) or customize clock, Flash wait states, caches, and loop bounds—managed profiles are staged automatically on run.",
        },
        {
          bold: "2. Explore CFG & annotate loop bounds:",
          text: "Browse ISRs and functions in Step 2, inspect block assembly and cycle costs on the interactive CFG, and set per-loop bounds directly on loop headers.",
        },
        {
          bold: "3. Review entry-point WCET & bottlenecks:",
          text: "Check per-root cycle and physical time bounds in Step 3 and click Highlight Path to trace worst-case blocks on the CFG.",
        },
        {
          bold: "4. Bridge to PTPN scheduling verification:",
          text: "In Step 4, enter periods and deadlines in ms, us, or cycles and promote recovered roots into the PTPN workspace for multi-task preemption and deadlock verification.",
        },
      ],
    },
    elf: {
      quickSetupTitle: "Step 1: Select Target CPU & Timing Model for This Firmware",
      quickSetupDesc:
        "Control flow has been recovered, but no CPU instruction timing model is bound yet. Pick a recommended hardware preset below to enable instruction cycle costs and entry-point WCET analysis immediately:",
      detectedArchLabel: "Detected ELF instruction-set architecture",
      recommendedPresetBtn: "Apply recommended preset & analyze WCET",
      browseCfgOnlyBtn: "Browse CFG without timing first",
      customizeHardwareBtn: "Customize hardware & cache details",
      presetCards: {
        m4Quick: {
          title: "ARM Cortex-M4 Standard MCU (168 MHz)",
          desc: "Includes Flash wait states, pipeline branch penalty, and default loop bound (8) for quick STM32F4-class WCET estimation.",
        },
        m7Cache: {
          title: "ARM Cortex-M7 High-Performance MCU (216 MHz + I/D-Cache)",
          desc: "Enables 16 KB LRU I/D-caches, bimodal branch predictor, and WCET longest-path analysis.",
        },
        riscvQuick: {
          title: "RISC-V 32 Embedded Core (100 MHz)",
          desc: "Enables riscv32-bounded timing table, on-chip Flash/RAM map, and loop-bounded entry WCET.",
        },
        aarch64Quick: {
          title: "ARM AArch64 64-bit Core (1.0 GHz)",
          desc: "Enables aarch64-bounded timing model, I/D-caches, and loop-bounded WCET estimation.",
        },
        x86Quick: {
          title: "x86-64 General-Purpose Core (3.0 GHz)",
          desc: "Enables x86-64 instruction class timing table and CFG longest-path WCET estimation.",
        },
      },
      configModeTitle: "Target Hardware & WCET Solver Setup",
      configModeSubtitle:
        "All CPU, clock, cache, memory wait-state, and loop-bound settings configured here are staged automatically into a managed profile whenever you click Run Timing Analysis—no manual file saving required.",
      modeManagedLabel: "Visual Hardware Configurator (Recommended · Auto-staged)",
      modeManagedDesc: "Configure clock, Flash/SRAM wait states, I/D-caches, multicore budgets, and loop bounds via form controls",
      modeExternalLabel: "Use External / Bundled .toml Board Profile",
      modeExternalDesc: "Bind an existing .toml file on disk (inline loop bounds set on the CFG are still merged automatically)",
      autoStageBadge: "WYSIWYG · Managed board profile compiled automatically on run",
      cpuModelLabel: "Target CPU Timing Model",
      cpuAutoOption: "Auto-detect (from ELF attributes or board profile)",
      coreClockMhzLabel: "Core Clock (MHz)",
      wcetSolverLabel: "WCET Path Solver",
      wcetSolverLongest: "CFG Longest Path (fast, highlights block witness path)",
      wcetSolverIpet: "IPET / ILP via microlp (fuses F4/FFX flow-fact constraints)",
      certGateLabel: "Strict Safety Gate",
      certGateDesc: "Require finite safe upper bounds on all roots (--require-safe)",
      boardProfileSelectLabel: "Board Profile (.toml)",
      noBoardProfileOption: "No board profile (per-block instruction costs only; no entry WCET)",
      browseProfileBtn: "Browse .toml file...",
      addFlowFactsBtn: "Attach Flow Facts (.ff / .ffx)",
      exportTomlBtn: "Export current config as .toml",
      applyAndRunBtn: "Apply & Run Timing Analysis Now",
      microArchHeading: "Microarchitecture Modules (Pipeline / Caches / Branch / Multicore)",
      microArchDesc: "Enable hardware timing models matching your target MCU/SoC:",
      enableWcetToggle: "Enable entry-point WCET path analysis ([wcet])",
      enablePipelineToggle: "Enable Cortex-M4 in-order pipeline schedule ([pipeline])",
      enableIcacheToggle: "Enable LRU Instruction Cache analysis (I-Cache)",
      enableDcacheToggle: "Enable LRU Data Cache analysis (D-Cache)",
      enableMulticoreToggle: "Enable multicore bus interference budget ([multicore])",
      branchPredictorLabel: "Branch Predictor Model",
      branchNone: "Disabled (no extra mispredict penalty)",
      branchBtfn: "Static: Backward-Taken / Forward-Not-Taken (BTFN)",
      branchBimodal: "Dynamic: 2-bit Bimodal Predictor",
      branchStaticNt: "Static: Always Not-Taken",
      branchStaticT: "Static: Always Taken",
      mispredictPenaltyLabel: "Mispredict Penalty (cycles)",
      icacheSizeLabel: "I-Cache Size (bytes)",
      icachePenaltyLabel: "I-Cache Miss Penalty (cy)",
      dcacheSizeLabel: "D-Cache Size (bytes)",
      dcachePenaltyLabel: "D-Cache Miss Penalty (cy)",
      mcTotalCoresLabel: "Total CPU Cores",
      mcCoreIdLabel: "Analyzed core_id",
      mcInterferenceLabel: "Fetch / Read / Write Interference (cy)",
      memoryMapHeading: "Memory Regions & Wait States",
      memoryMapDesc: "Map Flash, SRAM, and peripheral address ranges with fetch/read/write stall cycles:",
      addMemoryRegionBtn: "Add memory region",
      loopBoundsHeading: "Loop Iteration Bounds",
      loopBoundsDesc:
        "Bound loop iterations for finite WCET convergence. Loop bounds set on blocks in Step 2 (CFG) appear here automatically:",
      defaultLoopBoundLabel: "Default loop bound (unannotated loops)",
      nontermLoopLabel: "Infinite RTOS Superloops",
      nontermLoopToggle: "Cap non-terminating while(1) task loops to estimate single-activation cost (marks status loop-capped)",
      loopAddrPlaceholder: "Loop header block address, e.g. 0x080001a4",
      addLoopBoundBtn: "Add per-loop bound",
      insnOverridesHeading: "Advanced: Instruction Coverage & Custom Cycle Overrides",
      coverageHeading: "Instruction-Class Coverage",
      passPlanHeading: "Developer Diagnostics: Active elf2tdg Pass Plan (--list-passes)",
      overviewCards: {
        imageEyebrow: "FIRMWARE IMAGE",
        arch: "Architecture",
        entry: "Entry address",
        elfType: "ELF type",
        symbols: "Symbol table",
        debugInfo: "DWARF debug info",
        fileSize: "File size",
        yes: "Present",
        no: "Missing",
        noDebugWarn: "Note: DWARF debug info is absent. Disassembly and cycle analysis work normally, though C/Rust source file:line mappings are unavailable.",
        timingEyebrow: "ACTIVE HARDWARE TIMING MODEL",
        noTimingModelTitle: "No CPU timing model selected",
        noTimingModelAction: "Configure target CPU in Step 1",
        core: "Target core",
        frequency: "Core clock",
        boardProfile: "Board profile",
        builtinTableOnly: "Built-in instruction table only",
        structureEyebrow: "RECOVERED PROGRAM STRUCTURE",
        functionsCount: "Functions",
        blocksCount: "Basic blocks",
        callsCount: "Call sites",
        rootsCount: "Execution roots (ISR/Task)",
        concurrencyCount: "RTOS spawn/lock sites",
        diagnosticsCount: "Diagnostics",
        rootsPanelTitle: "Recovered Execution Roots (ISRs / RTOS Tasks / Startup)",
        rootsPanelDesc: "Click any root to inspect its control-flow graph and disassembly:",
        concurrencyPanelTitle: "Recovered Concurrency & Lock Call Sites",
        hotBlocksTitle: "Heaviest Single Basic Blocks (Ranked by Max Block Cycles)",
        hotBlocksSubtitle:
          "Note: Values below reflect the heaviest single branch-free basic block inside each function—NOT whole-function loop-bounded WCET. Open Step 3 for full entry-point WCET.",
        goToStep3Btn: "Go to Step 3: Entry-Point WCET Results",
        goToCfgBtn: "Inspect CFG",
      },
      elfSectionRenderedTab: "Visual Memory Layout Diagram",
      elfSectionTextTab: "Raw Loader Text Listing",
      elfSectionLargeHint: "Layout diagram exceeds inline rendering limit; showing high-capacity text listing.",
      functionsSearchPlaceholder: "Search function name, demangled symbol, or hex address...",
      functionsAllKinds: "All function kinds",
      functionsOpenCfgBtn: "Open CFG",
      maxBlockCyclesCol: "Max block cycles",
      cfgFunctionPickerLabel: "Switch function",
      cfgViewGraph: "Interactive CFG",
      cfgViewAsmText: "Linear Assembly",
      cfgViewMermaid: "Mermaid Flowchart",
      cfgProgramGraphBtn: "Whole-program call graph",
      cfgReloadBtn: "Reload function",
      cfgLongestPathBadge: "WCET worst-case path highlighted",
      cfgBlockSelectedEyebrow: "SELECTED BASIC BLOCK DISASSEMBLY",
      cfgSetLoopBoundLabel: "Loop bound (iterations)",
      cfgSetLoopBoundBtn: "Stage loop bound",
      cfgLoopBoundStagedHint: "Loop bound staged! Click Re-run timing in the top bar to apply.",
      cfgCallsEyebrow: "OUTGOING CALLS IN THIS BLOCK (CLICK TO JUMP)",
      cfgJumpToCalleeTitle: "Jump to callee function CFG",
      timingReadyBannerTitle: "Static Timing & Entry-Point WCET Estimates Ready",
      timingNoModelBannerTitle: "No CPU Instruction Timing Model Configured",
      timingNoWcetBannerTitle: "Block Cycles Computed, but Entry-Point WCET Aggregation Is Off",
      timingNoWcetBannerDesc:
        "A CPU model is active without a [wcet] board profile section. Click Enable Entry WCET to compute loop-bounded worst-case cycles across all execution roots.",
      timingEnableWcetQuickBtn: "Enable Entry WCET & Re-run Now",
      timingEditHardwareBtn: "Edit Hardware & Loop Bounds",
      timingBridgeCtaBtn: "Next: Bridge to PTPN Task Model",
      timingTabs: {
        summary: "Entry WCET Summary",
        wcet: "Worst-Path & Solver Details",
        cache: "I/D-Caches",
        memory: "Data Memory Wait",
        branch: "Branch Prediction",
        pipeline: "Pipeline",
        multicore: "Multicore Bus",
        system: "Coarse Relaxation",
        compare: "Board Profile A/B Compare",
      },
      statusBounded: "Bounded",
      statusPartial: "Single-Loop Capped",
      statusUnbounded: "Unbounded Loop",
      statusUnknown: "Unknown",
      statusBoundedHint: "All paths and loops converged to a finite upper bound",
      statusPartialHint: "Non-terminating RTOS superloop capped by configured loop bound",
      statusUnboundedHint: "Unbounded loop or recursion detected; add a loop bound",
      entryWcetTableTitle: "Static Entry-Point WCET Summary (ISRs / Tasks / Startup)",
      entryCol: "Entry point",
      kindCol: "Kind",
      statusCol: "Convergence",
      cyclesCol: "Worst-case cycles",
      physTimeCol: "Physical time",
      evidenceCol: "Worst-path witness",
      viewWorstPathBtn: "Highlight path on CFG",
      caveatsDisclosureTitle: "Static Timing Model Scope & Assumptions",
      bridgeBannerTitle: "Step 4: Promote Firmware Local WCET into a System-Level PTPN Task Model",
      bridgeBannerDesc:
        "elf2tdg recovered execution roots, local cycle bounds, RTOS lock call sites, and spawn edges. Supply system scheduling attributes (cores, priorities, periods, and deadlines) to verify multi-task response times and deadlocks in PTPN.",
      bridgeBuildBtn: "Build Task Model & Verify in PTPN",
      bridgeRefreshBtn: "Sync Updated ELF Cycles into Existing Model",
      bridgeRefreshedNote: "Updated ELF cycle bounds in the active task model without overwriting periods or priorities.",
      bridgeInputUnitLabel: "Period & Deadline Input Unit",
      bridgeUnitMs: "Milliseconds (ms -> auto cycles)",
      bridgeUnitUs: "Microseconds (us -> auto cycles)",
      bridgeUnitCycles: "Raw CPU Cycles (cycles)",
      bridgeNoFreqUnitHint: "No core clock frequency is configured; enter periods and deadlines in CPU cycles (or set MHz in Step 1 first).",
      bridgeFreqUnitHint: "Core clock {mhz} MHz: values entered in {unit} are converted automatically into exact integer CPU cycles.",
      bridgeUnboundedWarnTitle: "Some selected entry points lack a converged WCET bound",
      bridgeUnboundedWarnDesc:
        "Unbounded roots fall back to static block cycle sums. Enable Entry WCET and loop bounds in Step 1 for tighter bounds.",
      bridgeLockSplitWarnTitle: "Critical-section segment note for locked tasks",
      bridgeLockSplitWarnDesc:
        "Detected RTOS locks are attached automatically. Because pre-lock / critical-section / post-lock cycle splitting is not yet automated in binary extraction, critical-section duration initializes to 0 cycles and can be refined in the PTPN Task Inspector.",
      bridgeRootsHeading: "Candidate Execution Roots & Scheduling Attributes",
      bridgeTargetCoresLabel: "Target system CPU cores:",
      bridgeDepsHeading: "Recovered Concurrency & Spawn Dependencies",
      bridgeDepsDesc: "Select recovered spawn / callback edges to import as task precedence dependencies:",
    },
    ptpn: {
      presetHeading: "Solver Verification Presets",
      presetSubtitle: "Pick an exploration profile suited to your model scale and verification goal:",
      presetExactTitle: "Exact Certified (Recommended)",
      presetExactDesc: "Explores the full exact State-Class Graph to prove deadlock freedom and exact per-task WCRT.",
      presetFastTitle: "Fast Over-Approximation",
      presetFastDesc: "Enables upper-bound zone merging and k-extrapolation to compress state spaces on complex multicore models.",
      presetHuntTitle: "Quick Bug Hunt",
      presetHuntDesc: "Stops immediately on the first deadline miss or deadlock (--stop-on-miss) for rapid counterexample triage.",
      presetCustomBadge: "Custom advanced solver settings",
      policySectionHeading: "Real-Time Scheduling Policy & Lock Protocol",
      policySectionDesc: "Select the OS scheduler rule; for models with mutex locks, PIP / PCP / SRP prevent unbounded priority inversion:",
      activePolicyLabel: "Active scheduling & lock policy",
      tieRuleLabel: "Equal-priority tie-breaking",
      budgetHeading: "Exploration Resource Budgets",
      budgetDesc: "Bound maximum state classes, wall-clock seconds, and memory (enter 0 to disable time or memory caps):",
      stateLimitLabel: "Max state classes",
      timeLimitLabel: "Timeout (seconds)",
      memLimitLabel: "Memory limit (MB)",
      advancedSolverDisclosure: "Advanced Formal Solver Options (PTPN v2.0 reductions, DBM canonicalization, suspension & focused WCRT)",
      advancedSolverDesc: "Fine-grained symbolic model-checking controls:",
      runNowBtn: "Run Scheduling & Deadlock Verification Now",
      verdictDeadlock: "Reachable Deadlock Found",
      verdictUnschedulable: "Unschedulable (Deadline Miss or Deadlock)",
      verdictSchedulable: "Verified: Schedulable & Deadlock-Free",
      verdictDeadlockFree: "Verified: No Reachable Deadlock Found",
      verdictInconclusive: "Verification Inconclusive (Bounded / Partial)",
      verdictDeadlockDesc: "Shortest counterexample path from initial state to deadlock is ready for step-by-step replay.",
      verdictCertifiedDesc: "Exhaustive exploration completed across {states} state equivalence classes.",
      verdictCandidateDeadlockDesc: "Candidate deadlock states were observed, though no counterexample trace was reconstructed.",
      verdictInconclusiveDesc: "Exploration stopped at budget limits or used over-approximation; review warnings before concluding.",
      replayCounterexampleBtn: "Replay deadlock trace",
      replayWitnessBtn: "Replay WCRT witness",
      openStateGraphBtn: "Inspect state space",
      openBenchmarkBtn: "Compare all policies",
      incompleteBannerTitle: "State-space exploration incomplete (budget reached)",
      incompleteBannerDesc: "Search limits stopped this run early; reported WCRT values reflect only the explored prefix.",
      adjustBudgetBtn: "Increase budget or switch preset",
      factStates: "Explored state classes",
      factMisses: "Proven deadline misses",
      factElapsed: "Solver duration",
      factPeakClocks: "Peak clocks / RSS",
      taskTimingHeading: "Per-Task Response Times (BCRT / WCRT) & Deadline Slack",
      taskTimingSubtitle:
        "Click a task name to edit its parameters, or expand Details to inspect the R = Q + C + S response-time breakdown and replay its worst-case trace.",
      chainsHeading: "End-to-End Task Chains",
      chainsSubtitle: "Aggregate latency bounds certified across multi-task precedence chains:",
      visualTimelineHeading: "Visual Response-Time Envelopes vs. Deadlines",
      visualTimelineSubtitle: "Bars span from Best-Case (BCRT) to Worst-Case Response Time (WCRT) relative to each task's deadline marker:",
      rawTimelineDisclosure: "View raw analyzer ASCII timeline output",
      inlineGraphTabVisual: "Interactive Visual Graph",
      inlineGraphTabText: "Structured Analyzer Text",
      inlineGraphFullscreenBtn: "Fullscreen preview",
      replaySemanticEventLabel: "Human-readable step event",
    },
  },
};
