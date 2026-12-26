// Remove generated build outputs. Engine checkouts and release archives in
// dist/ (except the portable staging folder) are kept.

import fs from "node:fs";

import { log, paths } from "./lib.mjs";

const targets = [
  paths.build,
  paths.portable,
];

for (const target of targets) {
  if (fs.existsSync(target)) {
    fs.rmSync(target, { recursive: true, force: true });
    log(`removed ${target}`);
  }
}

console.log("\nClean.");
