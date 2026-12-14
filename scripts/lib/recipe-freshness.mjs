// How old is each bundled recipe's `meta.lastVerified`? A date is a promise that someone opened the
// real site and checked the selectors, so an old or missing one tells a maintainer where to look.
// Nothing here reads a site, and nothing is a failure by default: a stale date is a prompt to
// review, not proof that a recipe is broken (see "Keeping recipes fresh" in docs/wiki/recipe-library.md).
import fs from "node:fs";
import path from "node:path";

export const DEFAULT_MAX_AGE_DAYS = 90;
const DAY_MS = 24 * 60 * 60 * 1000;
const DATE = /^\d{4}-\d{2}-\d{2}$/;

/** Whole days from the verification date to `now`; null when the text is not a real calendar date. */
function daysSince(text, now) {
  if (!DATE.test(text)) return null;
  const verified = new Date(`${text}T00:00:00Z`);
  if (Number.isNaN(verified.getTime()) || verified.toISOString().slice(0, 10) !== text) return null;
  const today = new Date(`${now.toISOString().slice(0, 10)}T00:00:00Z`);
  return Math.round((today.getTime() - verified.getTime()) / DAY_MS);
}

/**
 * One finding per recipe: `ok`, `stale` (older than `maxAgeDays`), `missing`, `invalid` (not a
 * `YYYY-MM-DD` date) or `future` (after `now`, so a typo).
 */
export function assess(recipes, now, maxAgeDays = DEFAULT_MAX_AGE_DAYS) {
  return recipes.map(({ id, lastVerified }) => {
    if (lastVerified === undefined || lastVerified === null || lastVerified === "") {
      return { id, status: "missing", lastVerified: null, ageDays: null };
    }
    const ageDays = typeof lastVerified === "string" ? daysSince(lastVerified, now) : null;
    if (ageDays === null) return { id, status: "invalid", lastVerified, ageDays: null };
    if (ageDays < 0) return { id, status: "future", lastVerified, ageDays };
    return { id, status: ageDays > maxAgeDays ? "stale" : "ok", lastVerified, ageDays };
  });
}

/** The bundled recipes under `recipes/official` and `recipes/community`, as `{ id, lastVerified, file }`. */
export function readBundled(root) {
  const found = [];
  for (const tier of ["official", "community"]) {
    const dir = path.join(root, "recipes", tier);
    if (!fs.existsSync(dir)) continue;
    for (const name of fs
      .readdirSync(dir)
      .filter((file) => file.endsWith(".json"))
      .sort()) {
      const file = path.join("recipes", tier, name);
      const recipe = JSON.parse(fs.readFileSync(path.join(root, file), "utf8"));
      found.push({ id: recipe.id, lastVerified: recipe.meta?.lastVerified, file });
    }
  }
  return found;
}

export function problems(findings) {
  return findings.filter((finding) => finding.status !== "ok");
}

/** A line a maintainer can act on, without a verdict on whether the recipe works. */
export function describe(finding) {
  switch (finding.status) {
    case "missing":
      return `${finding.id}: no meta.lastVerified; nobody has recorded checking it against the site`;
    case "invalid":
      return `${finding.id}: meta.lastVerified ${JSON.stringify(finding.lastVerified)} is not a YYYY-MM-DD date`;
    case "future":
      return `${finding.id}: meta.lastVerified ${finding.lastVerified} is in the future`;
    case "stale":
      return `${finding.id}: last verified ${finding.lastVerified} (${finding.ageDays} days ago)`;
    default:
      return `${finding.id}: verified ${finding.lastVerified} (${finding.ageDays} days ago)`;
  }
}
