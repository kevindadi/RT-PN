// Stage the two engine CLIs into build/bin/ so dev runs, e2e tests, and the
// portable packager all consume the exact same binaries.

import fs from "node:fs";
import path from "node:path";

import { bin, ensureDir, exists, log, paths } from "./lib.mjs";

function stageEngine(name, source) {
  if (!exists(source)) {
    throw new Error(`missing ${source}\n  run \`just engines\` first`);
  }
  const target = path.join(paths.sidecars, bin(name));
  fs.copyFileSync(source, target);
  const size = (fs.statSync(target).size / (1024 * 1024)).toFixed(1);
  log(`staged ${name} -> ${target} (${size} MB)`);

  // Mirror into target/release/bin/ when a release build directory exists so
  // running target/release/rt-pn directly locates bundled sidecars.
  const releaseDir = path.join(paths.gpuiTarget, "release");
  if (fs.existsSync(releaseDir)) {
    const releaseBin = path.join(releaseDir, "bin");
    ensureDir(releaseBin);
    fs.copyFileSync(source, path.join(releaseBin, bin(name)));
  }
  return target;
}

try {
  ensureDir(paths.sidecars);
  stageEngine("ptpn", path.join(paths.ptpnBuild, "bin", bin("ptpn")));
  stageEngine("elf2tdg", path.join(paths.cargoTarget, "release", bin("elf2tdg")));
} catch (error) {
  console.error(`\nerror: ${error.message}`);
  process.exit(1);
}

console.log(`\nEngine binaries staged in ${paths.sidecars}`);
