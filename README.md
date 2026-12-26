# RT-PN

Native GPU-accelerated desktop workbench for real-time scheduling verification
and embedded firmware timing analysis, built with **Rust + Zed GPUI**
(`gpui-kit` / `gpui`).

RT-PN drives two external analysis engines kept as git submodules:

- **[PrioritizedTPN](https://github.com/kevindadi/PrioritizedTPN)** (`engines/prioritized-tpn`,
  C++20 CLI `ptpn`): Priority Timed Petri Net lowering, state-class reachability,
  WCRT decomposition, deadlock counterexamples, and core allocation.
- **elf2tdg** (`engines/elf2tdg`, Rust CLI `elf2tdg`): ELF binary inspection,
  control-flow graph extraction (schema 2.4+), static cycle/cache/pipeline/branch
  WCET analysis, and concurrency/lock site discovery.

## Guided Workflows

On launch, RT-PN opens a Home screen with two guided 4-step pipelines, recent
cached firmware analyses (SQLite workspace history), and engine health status.
Files (`.rtsl`, `.json`, `.dot`, `.rtpn`, `.elf`, `.out`, `.axf`, `.txt`,
`.log`) can also be dropped directly onto the window or passed on the command
line.

### 1. Scheduling Verification Pipeline (Design-First / PTPN)

1. **System Modeling** — `Task Table` (filter, sort, multi-select batch edits,
   persistent `Task Inspector` with `2*L + 1` segment editor and ELF reverse
   bridge), `Dependencies` (interactive layered DAG), `Cores & Locks` (per-core
   utilization lanes, automated `Explore Allocations` Pareto search, lock
   priority-ceiling matrix, end-to-end chains), `DSL Source` (two-way `RTSL v1`,
   `TDG JSON`, `Graphviz DOT`), and collapsible `Problems` diagnostics.
2. **Policy & Solver** — 11 scheduling policies (`PIP`, `PCP`, `SRP`, `Fixed`,
   `Fixed Resume`, `Fixed Restart`, `RM`, `DM`, `EDF`, `LLF`, `FIFO`),
   tie-breaking (`FIFO` / `Arbitrary`), 3 verification presets (`Exact
   Certified`, `Fast Over-Approximation`, `Quick Bug Hunt`), exploration
   budgets (`Max State Classes`, `Timeout`, `Memory Limit`), and advanced formal
   solver options (reduction passes, DBM canonicalization, k-extrapolation,
   periodic non-completion certification, continuous suspension analysis).
3. **Verdict & Benchmark** — `Verdict & WCRT` (schedulability & deadlock banner,
   per-task BCRT/WCRT/slack table with expandable `R = Q + C + S` stacked
   decomposition, chains, and `Run History` diff), `Timing Windows` (visual
   response-time envelopes vs. deadlines), and `Policy Benchmark & Rules`
   (parallel 11-policy sweep, `ptpn inspect` restatement, and formal firing
   semantics).
4. **Replay & Evidence** — `Simulator & Replay` (dual-mode interactive P-TPN
   Token-Game with stopwatch preemption and Exact SCG witness replay for
   deadlock, task WCRT, periodic non-completion, chain WCRT, and shortest SCG
   paths, plus offline `.replay.html`/`.replay.json` export), `Policy Compare`
   (synchronized multi-policy side-by-side replay with offline HTML/JSON export),
   `Petri Net` & `State Space` interactive GPU canvases, `Lowered DAG`, and
   virtualized `Report Inspector`.

### 2. Firmware Timing Pipeline (Code-First / ELF)

1. **Target & Hardware** — Architecture-aware target presets, visual managed
   board profile configurator (13 CPU models, clock MHz, pipeline, LRU
   I/D-Cache, branch predictor, multicore bus interference, memory regions and
   wait states, instruction cycle overrides, IPET vs. longest-path solver, flow
   facts, `--require-safe`, `--list-passes`) or external `.toml` profiles, plus
   per-loop iteration bounds synchronized with Step 2 CFG.
2. **Code & Control Flow** — `Overview`, searchable `Functions` directory,
   interactive GPU `CFG & Disassembly` explorer (WCET path highlighting, DWARF
   source annotations, outgoing call navigation, inline loop-bound staging,
   linear assembly), `Memory Map`, and virtualized `Report Inspector` for
   structured text reports (`elf2tdg --view cfg --format text`).
3. **Timing & WCET** — `Entry WCET Summary` (one-click worst-path highlight on
   CFG, Markdown/JSON export), `Caches & Microarch`, parallel `Profile A/B
   Compare`, and SQLite `Run History Diff`.
4. **Task Bridge** — Review extracted roots, ISRs, locks, and spawn edges,
   convert period/deadline units (`ms` / `us` / `cycles`), and promote into a
   PTPN `SystemModel` (or sync updated ELF cycles into an existing model
   without overwriting periods or priorities).

### Standalone Report Inspector

Large `.txt` / `.log` reports (including `elf2tdg` and `ptpn` outputs) open in a
zero-copy virtualized line viewer with category/outline filtering, regex search,
review marks (`Reviewed` / `Flagged` / `Bookmarked`), inline notes, session
save/load, baseline diffing, and Markdown export.

## Prerequisites & Build

- Rust (MSVC toolchain on Windows)
- CMake 3.27+, Ninja, and Visual Studio C++ Build Tools (static MSVC build of `ptpn`)
- Node.js 20+ (used solely for dependency-free build/packaging scripts under `scripts/`; no `npm install` needed)
- `just` (`winget install --id Casey.Just`)

```bash
git submodule update --init --recursive
just doctor    # verify detected CMake/Ninja/C++/rustc toolchains
just dev       # build/stage engines and launch RT-PN (debug)
just build     # build optimized native release binary (target/release/rt-pn)
just dist      # assemble self-contained portable folder + zip in dist/
just test      # run engine tests, workspace Rust tests, and e2e smoke tests
```

Engine discovery:
- **Debug builds** (`just dev`): `PTPN_BIN` / `ELF2TDG_BIN` → sidecar next to
  the executable (`bin/`) → repository build trees (`build/bin/`, `build/ptpn/bin/`,
  `build/cargo/release/`) → `PATH`.
- **Release builds** (`just dist`): explicit env override (flagged as
  `EXTERNAL`) → sidecar next to `rt-pn.exe` (`bin/`) → error.

## Keyboard Shortcuts

- **Global / Modeling**: `Ctrl+Z` undo, `Ctrl+Y` / `Ctrl+Shift+Z` redo
- **Simulator & Replay**: `Space` play/pause, `←`/`→` step back/forward,
  `1`–`9` fire enabled transition, `r` reset, `t` toggle Token-Game / Exact SCG,
  `f` reset canvas view
- **Report Inspector**: `j`/`k` or `↑`/`↓` move cursor, `PgUp`/`PgDn`/`g`/`G`
  jump, `n`/`N` next/prev alert, `e` next error, `1` mark reviewed, `2` flag
  issue, `3` bookmark, `h` hide disassembly, `/` focus filter, `c` copy line

## Repository Layout

```text
Cargo.toml                  Root Rust workspace (rt-pn-core + rt-pn-gpui)
crates/rt-pn-core/          Shared pure-Rust domain kernel
  src/binary.rs             elf2tdg orchestration, hardware profile compiler, ELF -> SystemModel bridge
  src/cli.rs                ptpn orchestration, policy sweep, core allocation, policy compare lanes
  src/system_model.rs       SystemModel (TDG JSON v2 + bfc3ba7, RTSL, DOT), local/CLI validation, diff
  src/simulator.rs          Dual-mode P-TPN Token-Game & Exact SCG witness simulator
  src/triage.rs             Zero-copy virtualized report indexer, filters, sessions, baseline diff
  src/project.rs            .rtpn v2 project persistence, CLI args, Markdown/JSON/HTML exporters
  src/workspace.rs          SQLite workspace history for cached firmware runs
  src/layout.rs             Deterministic layered 2D graph layout for Petri nets & SCGs
  src/engine.rs             Engine CLI discovery policy (debug vs. release)
  src/dot.rs, graph.rs, model.rs, workbench.rs
crates/rt-pn-gpui/          Native Zed GPUI desktop workbench (`rt-pn` binary)
  src/main.rs               Application entry point
  src/app.rs                Root shell, top bar, project persistence, drag-and-drop, engine log
  src/home_view.rs          Guided Home screen, workflow cards, recent firmware analyses
  src/binary_workspace.rs   4-step Firmware Timing Pipeline (ELF)
  src/ptpn_workspace.rs     4-step Scheduling Verification Pipeline (PTPN)
  src/ptpn_modeling.rs      Task table helpers, allocation Pareto UI, Problems panel
  src/ptpn_metrics_panel.rs Verdict/WCRT breakdown, timing windows, policy benchmark & semantics
  src/ptpn_canvas.rs        GPU-painted Petri net, SCG, dependency DAG, and core Gantt canvases
  src/report_inspector.rs   Virtualized high-speed text report inspector
  src/model_store.rs        50-step Undo/Redo model store & run snapshot history
  src/theme.rs              Dark engineering design tokens
  build.rs                  16 MiB Windows stack reserve
engines/prioritized-tpn/    C++20 scheduling analyzer submodule
engines/elf2tdg/            Rust ELF -> CFG / WCET extractor submodule
examples/                   Self-contained scheduling & firmware examples
scripts/                    Dependency-free build, staging, e2e, and portable packaging scripts
Justfile                    Unified build & test entry point
```

## License

MIT — see [LICENSE](LICENSE). Bundled engines:
[PrioritizedTPN](https://github.com/kevindadi/PrioritizedTPN) (MIT) and
`elf2tdg` (MIT OR Apache-2.0).
