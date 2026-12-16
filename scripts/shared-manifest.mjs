#!/usr/bin/env node
// Writes or checks shared/MANIFEST.sha256: one `<sha256>  shared/<path>` line per file under
// shared/, sorted by path, in the format `sha256sum -c` reads. The share Worker keeps its own
// copies of the script-policy and collector vectors; its CI checks them against this manifest.

import { createHash } from "node:crypto";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const sharedDir = join(root, "shared");
const manifestPath = join(sharedDir, "MANIFEST.sha256");

function filesUnder(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) return filesUnder(path);
    return entry.isFile() ? [path] : [];
  });
}

function render() {
  return filesUnder(sharedDir)
    .map((path) => relative(sharedDir, path).split(sep).join("/"))
    .filter((path) => path !== "MANIFEST.sha256")
    .sort()
    .map((path) => {
      const digest = createHash("sha256")
        .update(readFileSync(join(sharedDir, path)))
        .digest("hex");
      return `${digest}  shared/${path}\n`;
    })
    .join("");
}

const mode = process.argv[2];
if (mode !== "--write" && mode !== "--check") {
  console.error("usage: node scripts/shared-manifest.mjs --write | --check");
  process.exit(2);
}

const expected = render();

if (mode === "--write") {
  writeFileSync(manifestPath, expected);
} else if (!existsSync(manifestPath) || readFileSync(manifestPath, "utf8") !== expected) {
  console.error(
    "shared/MANIFEST.sha256 is out of date; run node scripts/shared-manifest.mjs --write",
  );
  process.exit(1);
}
