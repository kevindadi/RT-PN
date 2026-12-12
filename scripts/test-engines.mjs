// Engine tests:
//   elf2tdg  cargo test --workspace
//   ptpn     CLI smoke tests against the release binary (the full gtest suite
//            lives in the engine repository and runs on its Linux CI)
//
// Fixtures that need cross toolchains (arm-none-eabi-gcc, g++) report skips in
// the upstream tests, so this stays runnable on a plain Windows host.

import fs from "node:fs";
import path from "node:path";

import { bin, capture, detectToolchain, ensureDir, exists, paths, run, scratchEnv } from "./lib.mjs";

const toolchain = detectToolchain({ required: true });
ensureDir(paths.smoke);

const ptpn = path.join(paths.ptpnBuild, bin("ptpn"));
const out = (name) => path.join(paths.smoke, name);

function requireFile(file) {
  if (!exists(file)) throw new Error(`expected output was not produced: ${file}`);
}

try {
  // ---- ptpn: v2.0 TDG JSON CLI smoke sequence -------------------------------
  if (!exists(ptpn)) throw new Error(`missing ${ptpn}; run \`just engines\` first`);

  run(
    ptpn,
    [
      "analyze",
      "-f", path.join(paths.root, "examples", "ptpn", "motivating-examples", "hw.json"),
      "--no-analysis",
      "--export-tdg", out("hw.tdg.mmd"),
      "--export-ptpn", out("hw.ptpn.dot"),
      "--export-wcet", out("hw.wcet.json"),
    ],
    { cwd: paths.ptpnEngine },
  );
  requireFile(out("hw.tdg.mmd"));
  requireFile(out("hw.ptpn.dot"));
  requireFile(out("hw.wcet.json"));
  if (!fs.readFileSync(out("hw.tdg.mmd"), "utf8").includes("flowchart")) {
    throw new Error("ptpn analyze --export-tdg did not emit a Mermaid flowchart");
  }

  const checkEnvelope = JSON.parse(
    capture(ptpn, ["check", "-f", "test/fixtures/introduction/demo-pending.json", "--diagnostics", "json"], {
      cwd: paths.ptpnEngine,
    }),
  );
  if (checkEnvelope.ok !== true || (checkEnvelope.result?.pending_measurements?.length ?? 0) !== 1) {
    throw new Error("demo-pending.json should report ok=true with 1 pending measurement");
  }

  const inspectEnvelope = JSON.parse(
    capture(ptpn, ["inspect", "-f", "test/fixtures/introduction/demo.json", "--diagnostics", "json"], {
      cwd: paths.ptpnEngine,
    }),
  );
  if (inspectEnvelope.ok !== true || !(inspectEnvelope.result?.description?.length > 0)) {
    throw new Error("ptpn inspect returned no semantics description");
  }

  console.log("\nptpn CLI smoke tests passed.");

  // ---- elf2tdg: workspace unit/integration tests --------------------------
  // `loads_current_test_executable` loads its own test binary and asserts a
  // non-empty COFF symbol table. MSVC-linked PE files carry their symbols in a
  // PDB instead, so the assertion only holds on the upstream Linux/ELF CI.
  run(
    toolchain.cargo,
    [
      "test",
      "--manifest-path", path.join(paths.elf2tdgEngine, "Cargo.toml"),
      "--workspace",
      "--locked",
      "--",
      "--skip", "loader::tests::loads_current_test_executable",
    ],
    { env: { CARGO_TARGET_DIR: paths.cargoTarget, ...scratchEnv() } },
  );
  console.log("\nelf2tdg cargo tests passed.");
} catch (error) {
  console.error(`\nerror: ${error.message}`);
  process.exit(1);
}
