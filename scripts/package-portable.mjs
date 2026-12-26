// Assemble the portable package:
//
//   dist/rt-pn-portable/
//     rt-pn.exe                      Native GPUI desktop workbench
//     bin/ptpn.exe, bin/elf2tdg.exe  engine CLIs (staged sidecars)
//     examples/                      TDG / RTSL samples and ELF fixtures
//     run-rt-pn.cmd                  launcher that wires the env vars
//     README.txt
//     versions.json                  written by scripts/versions.mjs
//
// Then zip the folder to dist/RT-PN-<version>-portable-<arch>.zip.

import fs from "node:fs";
import path from "node:path";

import {
  bin,
  detectToolchain,
  ensureDir,
  exists,
  log,
  paths,
  readWorkspaceVersion,
  run,
  which,
} from "./lib.mjs";
import { collectManifest, writeManifest } from "./manifest.mjs";

const toolchain = detectToolchain({ required: true });
const version = readWorkspaceVersion();

const appBinary = path.join(paths.gpuiTarget, "release", bin("rt-pn"));
if (!exists(appBinary)) {
  console.error(`error: missing ${appBinary}\n  run \`just build\` first`);
  process.exit(1);
}

function copyInto(source, relativeTarget) {
  if (!exists(source)) {
    console.warn(`warning: file not found, skipping: ${source}`);
    return;
  }
  const target = path.join(paths.portable, relativeTarget);
  ensureDir(path.dirname(target));
  fs.copyFileSync(source, target);
}

fs.rmSync(paths.portable, { recursive: true, force: true });
ensureDir(path.join(paths.portable, "bin"));

copyInto(appBinary, bin("rt-pn"));
copyInto(path.join(paths.sidecars, bin("ptpn")), path.join("bin", bin("ptpn")));
copyInto(path.join(paths.sidecars, bin("elf2tdg")), path.join("bin", bin("elf2tdg")));

function copyTree(source, relativeTarget) {
  if (!exists(source)) {
    console.warn(`warning: example tree not found, skipping: ${source}`);
    return;
  }
  const target = path.join(paths.portable, relativeTarget);
  fs.rmSync(target, { recursive: true, force: true });
  fs.cpSync(source, target, { recursive: true });
}

copyTree(paths.ptpnExamples, path.join("examples", "ptpn"));
copyTree(paths.elf2tdgExamples, path.join("examples", "elf2tdg"));

const launcher = [
  "@echo off",
  "setlocal",
  'cd /d "%~dp0"',
  'set "PTPN_BIN=%~dp0bin\\ptpn.exe"',
  'set "ELF2TDG_BIN=%~dp0bin\\elf2tdg.exe"',
  'set "PTPN_EXAMPLES_DIR=%~dp0examples"',
  'if not defined PTPN_ARTIFACT_DIR set "PTPN_ARTIFACT_DIR=%~dp0artifacts"',
  'if not exist "%~dp0artifacts" mkdir "%~dp0artifacts"',
  'start "" "%~dp0rt-pn.exe" %*',
  "",
].join("\r\n");
fs.writeFileSync(path.join(paths.portable, "run-rt-pn.cmd"), launcher, "utf8");

const readme = [
  "RT-PN portable workbench",
  "=======================",
  "",
  `Version: ${version}   (${toolchain.triple})`,
  "",
  "Run:  run-rt-pn.cmd  [optional-model-or-elf-path]",
  "",
  "Contents:",
  "  rt-pn.exe          Native GPUI desktop workbench",
  "  bin\\ptpn.exe       Real-time scheduling analyzer (PTPN / WCRT / deadlock)",
  "  bin\\elf2tdg.exe    ELF -> CFG and static WCET extractor",
  "  examples\\ptpn      RTSL / TDG / DOT scheduling examples",
  "  examples\\elf2tdg   ELF fixtures and board timing profiles",
  "  versions.json      Exact engine commits and tool versions for this build",
  "",
  "The launcher points PTPN_BIN, ELF2TDG_BIN, and PTPN_EXAMPLES_DIR at the",
  "bundled binaries and keeps analysis artifacts inside this folder.",
  "",
  "Requirements:",
  "  - Windows x64 (Direct3D 11 GPU or software adapter; no WebView2 required).",
  "",
  "Source and documentation: https://github.com/kevindadi/RT-PN",
  "",
].join("\r\n");
fs.writeFileSync(path.join(paths.portable, "README.txt"), readme, "utf8");

// The manifest must exist before zipping so the archive is self-describing.
const manifest = collectManifest(toolchain);
writeManifest(paths.versions, manifest);
writeManifest(path.join(paths.portable, "versions.json"), manifest);
log(`wrote ${paths.versions} and ${path.join(paths.portable, "versions.json")}`);

// Zip the folder so the release artifact is a single file.
const zipName = `RT-PN-${version}-portable-${process.arch}.zip`;
const zipPath = path.join(paths.dist, zipName);
fs.rmSync(zipPath, { force: true });
const tar = which("tar");
if (tar) {
  run(tar, ["-a", "-c", "-f", zipPath, "-C", paths.dist, path.basename(paths.portable)]);
} else {
  run("powershell.exe", [
    "-NoProfile",
    "-Command",
    `Compress-Archive -Path '${paths.portable}' -DestinationPath '${zipPath}' -Force`,
  ]);
}
const megabytes = (fs.statSync(zipPath).size / (1024 * 1024)).toFixed(1);
log(`portable package: ${zipPath} (${megabytes} MB)`);
