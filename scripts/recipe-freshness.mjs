// Reports which bundled recipes have an old, missing or malformed `meta.lastVerified`.
// Offline and read-only: it never opens a site and never edits a recipe.
//
//   node scripts/recipe-freshness.mjs [--max-days 90] [--now YYYY-MM-DD] [--strict] [--github]
//
// The exit status is 0 unless `--strict` is given and some recipe is not `ok`. `--github` adds one
// workflow warning per finding and a job summary; it never opens an issue.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  assess,
  DEFAULT_MAX_AGE_DAYS,
  describe,
  problems,
  readBundled,
} from "./lib/recipe-freshness.mjs";

const args = process.argv.slice(2);
const flag = (name) => args.includes(name);
const value = (name) => {
  const at = args.indexOf(name);
  return at >= 0 ? args[at + 1] : undefined;
};

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const maxDays = Number(value("--max-days") ?? DEFAULT_MAX_AGE_DAYS);
const now = value("--now") ? new Date(`${value("--now")}T00:00:00Z`) : new Date();
if (!Number.isFinite(maxDays) || maxDays < 1 || Number.isNaN(now.getTime())) {
  console.error(
    "usage: recipe-freshness.mjs [--max-days N] [--now YYYY-MM-DD] [--strict] [--github]",
  );
  process.exit(2);
}

const bundled = readBundled(root);
const files = new Map(bundled.map((recipe) => [recipe.id, recipe.file]));
const findings = assess(bundled, now, maxDays);
for (const finding of findings) console.log(describe(finding));

const flagged = problems(findings);
console.log(
  `\n${flagged.length} of ${findings.length} recipes need a look (older than ${maxDays} days, missing or malformed).`,
);

if (flag("--github")) {
  for (const finding of flagged) {
    console.log(`::warning file=${files.get(finding.id)}::${describe(finding)}`);
  }
  const summary = process.env.GITHUB_STEP_SUMMARY;
  if (summary) {
    const lines = flagged.map((finding) => `- ${describe(finding)}`);
    fs.appendFileSync(
      summary,
      `## Recipe freshness\n\n${flagged.length} of ${findings.length} recipes need a look.\n\n${lines.join("\n")}\n`,
    );
  }
}

process.exit(flag("--strict") && flagged.length ? 1 : 0);
