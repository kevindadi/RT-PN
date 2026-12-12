import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";

const root = new URL("../src", import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1");
const extensions = new Set([".ts", ".tsx", ".css"]);
const offenders = [];

function walk(directory) {
  for (const name of readdirSync(directory)) {
    const path = join(directory, name);
    const stats = statSync(path);
    if (stats.isDirectory()) {
      walk(path);
      continue;
    }
    if (!extensions.has(name.slice(name.lastIndexOf(".")))) continue;
    const rel = relative(root, path).replace(/\\/g, "/");
    const raw = readFileSync(path, "utf8");

    // src/i18n/** holds localized zh-CN / en-US strings in UTF-8; ensure no BOM or U+FFFD corruption.
    if (rel.startsWith("i18n/")) {
      if (raw.charCodeAt(0) === 0xfeff) {
        offenders.push(`${path}:1: unexpected UTF-8 BOM in i18n dictionary`);
      }
      if (raw.includes("\ufffd")) {
        offenders.push(`${path}:1: replacement character U+FFFD detected in i18n dictionary`);
      }
      continue;
    }

    const lines = raw.split("\n");
    lines.forEach((line, index) => {
      for (const character of line) {
        if (character.codePointAt(0) > 0x7f) {
          offenders.push(
            `${path}:${index + 1}: non-ASCII character U+` +
              character.codePointAt(0).toString(16).toUpperCase().padStart(4, "0") +
              " (place localized strings in src/i18n/)",
          );
          break;
        }
      }
    });
  }
}

walk(root);
if (offenders.length > 0) {
  console.error("UI source encoding check failed:");
  for (const offender of offenders) console.error(offender);
  process.exit(1);
}
console.log("UI encoding check passed: src/ components are ASCII-clean and src/i18n/ is valid UTF-8.");
