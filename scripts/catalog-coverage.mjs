#!/usr/bin/env node

import { readFile, readdir } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

function parseStringList(source, name) {
  const declaration = new RegExp(
    `(?:export\\s+)?const\\s+${name}\\b[^=]*=\\s*\\[([\\s\\S]*?)\\]\\s*;`,
  );
  const match = source.match(declaration);
  if (!match) throw new Error(`Could not find ${name} list`);
  return [...match[1].matchAll(/"([^"]+)"/g)].map((entry) => entry[1]);
}

async function loadEntries(root, area) {
  const entries = [];
  for (const channel of ["official", "community"]) {
    const directory = path.join(root, area, channel);
    for (const file of (await readdir(directory)).filter((name) => name.endsWith(".json")).sort()) {
      entries.push({
        channel,
        file,
        ...JSON.parse(await readFile(path.join(directory, file), "utf8")),
      });
    }
  }
  return entries;
}

export function buildCoverage({ recipes, collectors, categories, categoryTags, platformTags }) {
  const recipeSites = new Map();
  for (const recipe of recipes) {
    const site = recipe.id.replace(/^market\.(?:official\.)?/, "");
    const row = recipeSites.get(site) ?? {
      site,
      official: [],
      community: [],
      platforms: new Set(),
    };
    row[recipe.channel].push(recipe.name ?? site);
    for (const platform of recipe.tags ?? []) {
      if (platformTags.includes(platform)) row.platforms.add(platform);
    }
    recipeSites.set(site, row);
  }

  const categoryRows = categoryTags.map((category) => {
    const row = {
      category,
      official: 0,
      community: 0,
      platforms: Object.fromEntries(platformTags.map((tag) => [tag, 0])),
    };
    for (const recipe of recipes) {
      if (!(categories[recipe.id] ?? []).includes(category)) continue;
      row[recipe.channel] += 1;
      for (const platform of recipe.tags ?? []) {
        if (platformTags.includes(platform)) row.platforms[platform] += 1;
      }
    }
    return row;
  });

  const collectorTags = new Map();
  for (const collector of collectors) {
    for (const tag of collector.meta?.tags ?? []) {
      const row = collectorTags.get(tag) ?? { tag, official: 0, community: 0 };
      row[collector.channel] += 1;
      collectorTags.set(tag, row);
    }
  }

  return {
    totals: {
      recipes: Object.fromEntries(
        ["official", "community"].map((channel) => [
          channel,
          recipes.filter((entry) => entry.channel === channel).length,
        ]),
      ),
      collectors: Object.fromEntries(
        ["official", "community"].map((channel) => [
          channel,
          collectors.filter((entry) => entry.channel === channel).length,
        ]),
      ),
    },
    recipeSites: [...recipeSites.values()]
      .map((row) => ({ ...row, platforms: [...row.platforms].sort() }))
      .sort((a, b) => a.site.localeCompare(b.site)),
    categoryRows,
    categoryGaps: categoryRows.flatMap((row) => {
      const gaps = [];
      const total = row.official + row.community;
      if (!total) {
        gaps.push(`${row.category}: no official or community recipes`);
        return gaps;
      }
      for (const channel of ["official", "community"]) {
        if (!row[channel]) gaps.push(`${row.category}: no ${channel} recipe`);
      }
      for (const platform of platformTags) {
        if (!row.platforms[platform]) gaps.push(`${row.category}: no ${platform} recipe`);
      }
      return gaps;
    }),
    collectorRows: [...collectors]
      .sort((a, b) => a.id.localeCompare(b.id))
      .map((collector) => ({
        id: collector.id,
        name: collector.name,
        channel: collector.channel,
        hosts: collector.source?.hosts ?? [],
        tags: collector.meta?.tags ?? [],
      })),
    collectorTags: [...collectorTags.values()].sort((a, b) => a.tag.localeCompare(b.tag)),
    platformTags,
  };
}

export function renderReport(report) {
  const lines = [
    "# Bundled catalog coverage",
    "",
    "Counts are derived from bundled recipe and collector JSON files. Recipe categories and platform dimensions come from the library's filter definitions.",
    "",
    "| Collection | Official | Community | Total |",
    "|---|---:|---:|---:|",
  ];
  for (const collection of ["recipes", "collectors"]) {
    const totals = report.totals[collection];
    lines.push(
      `| ${collection} | ${totals.official} | ${totals.community} | ${totals.official + totals.community} |`,
    );
  }

  lines.push(
    "",
    "## Recipe sites",
    "",
    "| Site id | Official recipes | Community recipes | Platforms |",
    "|---|---|---|---|",
  );
  for (const row of report.recipeSites) {
    lines.push(
      `| ${row.site} | ${row.official.join(", ") || "—"} | ${row.community.join(", ") || "—"} | ${row.platforms.join(", ") || "—"} |`,
    );
  }

  lines.push(
    "",
    "## Recipe category and platform coverage",
    "",
    `| Category | Official | Community | ${report.platformTags.join(" | ")} | Gaps |`,
    `|---|---:|---:|${report.platformTags.map(() => "---:").join("|")}|---|`,
  );
  for (const row of report.categoryRows) {
    const gaps = [];
    for (const channel of ["official", "community"]) if (!row[channel]) gaps.push(channel);
    for (const platform of report.platformTags) if (!row.platforms[platform]) gaps.push(platform);
    lines.push(
      `| ${row.category} | ${row.official} | ${row.community} | ${report.platformTags.map((tag) => row.platforms[tag]).join(" | ")} | ${gaps.join(", ") || "—"} |`,
    );
  }

  lines.push(
    "",
    "## Collectors",
    "",
    "| Id | Name | Channel | Source hosts | Tags |",
    "|---|---|---|---|---|",
  );
  for (const row of report.collectorRows) {
    lines.push(
      `| ${row.id} | ${row.name} | ${row.channel} | ${row.hosts.join(", ") || "—"} | ${row.tags.join(", ") || "—"} |`,
    );
  }
  lines.push(
    "",
    "Collector tags (not recipe subject categories):",
    report.collectorTags.length
      ? report.collectorTags
          .map(
            ({ tag, official, community }) =>
              `- ${tag}: official ${official}, community ${community}`,
          )
          .join("\n")
      : "- None.",
  );
  lines.push(
    "",
    "Collector platform coverage is not available: collector definitions do not declare mobile/desktop support. No platform support is inferred.",
  );
  lines.push(
    "",
    "## Gaps",
    "",
    report.categoryGaps.length
      ? report.categoryGaps.map((gap) => `- ${gap}`).join("\n")
      : "- No recipe category or platform gaps.",
  );
  if (!report.totals.recipes.community) lines.push("- Community recipe catalog is empty.");
  if (!report.totals.collectors.community) lines.push("- Community collector catalog is empty.");
  return `${lines.join("\n")}\n`;
}

async function main() {
  const [recipes, collectors, categories, filterSource] = await Promise.all([
    loadEntries(ROOT, "recipes"),
    loadEntries(ROOT, "collectors"),
    readFile(path.join(ROOT, "recipes", "categories.json"), "utf8").then(JSON.parse),
    readFile(path.join(ROOT, "src", "features", "library", "logic.ts"), "utf8"),
  ]);
  const report = buildCoverage({
    recipes,
    collectors,
    categories,
    categoryTags: parseStringList(filterSource, "CATEGORY_TAGS"),
    platformTags: parseStringList(filterSource, "PLATFORM_TAGS"),
  });
  process.stdout.write(renderReport(report));
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
