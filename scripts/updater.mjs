// Usage: yarn updater <command> [options]
//
//   keygen              make the updater signing key (once), print where it went
//   app                 build this machine's Windows or Linux installer with updater artifacts,
//                       upload it to the release for the current version, then refresh latest.json.
//                       Refuses macOS and mobile: those ship only through their stores (AGENTS.md)
//   notes               print this version's release notes (CI publishes them on the release)
//   manifest            rebuild latest.json for the current version from the release's assets
//
//   --dry-run           build and sign into release/updater/, publish nothing
//   --target <triple>   app: a Rust target other than this machine's (e.g. aarch64-pc-windows-msvc)
//   --no-manifest       app: leave latest.json to a later `yarn updater manifest` (CI does this,
//                       since several machines each add their own platform)
//   --notes "text"      app, manifest: the release notes shown by the updater
//   --force             keygen: replace an existing key (every installed app then rejects updates)
//   --github            keygen: also store the key as this repository's GitHub secrets
//
// The desktop binary updates itself through tauri-plugin-updater and a Minisign key (see
// docs/wiki/updates.md). Key: TAURI_SIGNING_PRIVATE_KEY (text or path), else <keys>/updater.key;
// its password, if it has one, in TAURI_SIGNING_PRIVATE_KEY_PASSWORD.
// <keys> is ~/.openmedia/updater, or OPENMEDIA_UPDATER_KEY_DIR. Settings may also live in ../.env.
// Publishing needs the GitHub CLI (`gh auth login`), or GH_TOKEN in CI. The repository is the
// `repository` of src-tauri/Cargo.toml, or UPDATER_REPO.
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import process from "node:process";
import { loadEnv } from "./lib/env.mjs";
import {
  LINUX_PACKAGE,
  UPDATER_ARTIFACT,
  buildLatestJson,
  platformKey,
  releaseAssetName,
} from "./lib/updater.mjs";
import { releaseNotes, releaseTitle } from "./lib/release-notes.mjs";

const root = path.resolve(import.meta.dirname, "..");
const tauriDir = path.join(root, "src-tauri");
const overlayFile = path.join(tauriDir, "tauri.updater.conf.json");

const env = loadEnv(root);
const argv = process.argv.slice(2);
const [command, ...args] = argv;
const flag = (name) => args.includes(name);
const option = (name) => {
  const at = args.indexOf(name);
  return at >= 0 ? args[at + 1] : undefined;
};

const fail = (message) => {
  console.error(`updater: ${message}`);
  process.exit(1);
};

// On Windows `yarn` is yarn.cmd, which Node (20.12+) refuses to spawn without a shell. Arguments are
// quoted because a shell splits them (release notes contain spaces).
const needsShell = (cmd) => process.platform === "win32" && cmd === "yarn";
const quote = (arg) => (/[\s"]/.test(arg) ? `"${arg.replaceAll('"', '\\"')}"` : arg);

const run = (cmd, cmdArgs, options = {}) => {
  console.log(`\n$ ${[cmd, ...cmdArgs].join(" ")}`);
  const shell = needsShell(cmd);
  const result = spawnSync(cmd, shell ? cmdArgs.map(quote) : cmdArgs, {
    cwd: root,
    stdio: "inherit",
    shell,
    ...options,
    env: { ...env, ...options.env },
  });
  if (result.error) fail(`${cmd} ${cmdArgs[0] ?? ""} could not start: ${result.error.message}`);
  if (result.status !== 0) fail(`${cmd} ${cmdArgs[0] ?? ""} failed (exit ${result.status})`);
};

/** Runs a command and returns its output; null when it exits non-zero. */
const capture = (cmd, cmdArgs) => {
  const result = spawnSync(cmd, cmdArgs, { cwd: root, encoding: "utf8", env });
  return result.status === 0 ? result.stdout : null;
};

// ---- project facts ----

const version = JSON.parse(fs.readFileSync(path.join(tauriDir, "tauri.conf.json"), "utf8")).version;

function repository() {
  if (env.UPDATER_REPO) return env.UPDATER_REPO;
  const cargo = fs.readFileSync(path.join(tauriDir, "Cargo.toml"), "utf8");
  const match = cargo.match(/^repository\s*=\s*"https:\/\/github\.com\/([^"/]+\/[^"/]+?)"/m);
  return match?.[1] ?? fail("src-tauri/Cargo.toml has no GitHub `repository`; set UPDATER_REPO");
}

const keyDir = () => env.OPENMEDIA_UPDATER_KEY_DIR || path.join(os.homedir(), ".openmedia/updater");

const gh = (...ghArgs) => run("gh", [...ghArgs, "--repo", repository()]);
const ghOutput = (...ghArgs) => capture("gh", [...ghArgs, "--repo", repository()]);

/** Title and notes for this version, from the commits since the previous v* release tag. */
function changes() {
  const tags = (capture("git", ["tag", "--list", "v*", "--sort=-v:refname"]) ?? "")
    .split("\n")
    .filter((tag) => tag && tag !== `v${version}`);
  const previousTag = tags[0];
  const range = previousTag ? [`${previousTag}..HEAD`] : ["--max-count=60"];
  const subjects = (capture("git", ["log", "--no-merges", "--format=%s", ...range]) ?? "")
    .split("\n")
    .filter(Boolean);
  return {
    title: releaseTitle(version, subjects),
    notes: releaseNotes({ version, previousTag, subjects, repository: repository() }),
  };
}

function ensureRelease(tag, { title, notes, prerelease }) {
  if (ghOutput("release", "view", tag) !== null) return;
  const target = tag.startsWith("v")
    ? ["--target", capture("git", ["rev-parse", "HEAD"]).trim()]
    : [];
  const created = capture("gh", [
    "release",
    "create",
    tag,
    "--title",
    title,
    "--notes",
    notes,
    ...target,
    prerelease ? "--prerelease" : "--latest",
    "--repo",
    repository(),
  ]);
  // The Windows and Linux CI jobs race to create the same release; the loser just uses it.
  if (created === null && ghOutput("release", "view", tag) === null)
    fail(`could not create release ${tag}`);
}

const upload = (tag, files) => gh("release", "upload", tag, ...files, "--clobber");

// ---- keygen ----

function keygen() {
  const dir = keyDir();
  const updaterKey = path.join(dir, "updater.key");
  if (fs.existsSync(updaterKey) && !flag("--force"))
    fail(
      `a key already exists in ${dir}. Replacing it locks out every installed app; use --force if you mean it`,
    );
  fs.mkdirSync(dir, { recursive: true, mode: 0o700 });

  fs.rmSync(updaterKey, { force: true });
  fs.rmSync(`${updaterKey}.pub`, { force: true });
  const password = env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ?? "";
  // The password is passed by environment, not on the command line (which `run` prints).
  run("yarn", ["tauri", "signer", "generate", "--ci", "--write-keys", updaterKey], {
    env: { TAURI_SIGNING_PRIVATE_KEY_PASSWORD: password },
  });
  const overlay = JSON.parse(fs.readFileSync(overlayFile, "utf8"));
  overlay.plugins.updater.pubkey = fs.readFileSync(`${updaterKey}.pub`, "utf8").trim();
  fs.writeFileSync(overlayFile, `${JSON.stringify(overlay, null, 2)}\n`);

  if (flag("--github")) {
    const secrets = { TAURI_SIGNING_PRIVATE_KEY: fs.readFileSync(updaterKey, "utf8").trim() };
    // GitHub refuses an empty secret; an unset one reads as empty in a workflow, which is right.
    if (password) secrets.TAURI_SIGNING_PRIVATE_KEY_PASSWORD = password;
    // The value goes in on stdin: it would otherwise be printed with the command line and show in
    // the process list.
    for (const [name, value] of Object.entries(secrets)) {
      console.log(`\n$ gh secret set ${name} --repo ${repository()}`);
      const result = spawnSync("gh", ["secret", "set", name, "--repo", repository()], {
        cwd: root,
        input: value,
        stdio: ["pipe", "inherit", "inherit"],
        env,
      });
      if (result.status !== 0) fail(`gh secret set ${name} failed (exit ${result.status})`);
    }
  }

  console.log(`
updater: the private key is in ${dir}. Back it up; it is not in the repository and cannot be
recovered. Commit the public half, which this just wrote:
  ${path.relative(root, overlayFile)}`);
}

// ---- app ----

function hostTriple() {
  const info = capture("rustc", ["-vV"]) ?? fail("rustc is not installed");
  return info.match(/^host: (.+)$/m)?.[1] ?? fail("could not read the host target from rustc");
}

function updaterKeyEnv() {
  const given = env.TAURI_SIGNING_PRIVATE_KEY;
  const file = path.join(keyDir(), "updater.key");
  if (!given && !fs.existsSync(file))
    fail("no updater key: run `yarn updater keygen` or set TAURI_SIGNING_PRIVATE_KEY");
  return {
    TAURI_SIGNING_PRIVATE_KEY: given || file,
    TAURI_SIGNING_PRIVATE_KEY_PASSWORD: env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ?? "",
  };
}

function findFiles(dir, pattern) {
  if (!fs.existsSync(dir)) return [];
  return fs
    .readdirSync(dir, { recursive: true })
    .filter((name) => pattern.test(name))
    .map((name) => path.join(dir, name));
}

const BUNDLES = { windows: "nsis", linux: "appimage,deb" };

const STORE_ONLY = `iOS, Android and macOS ship only through their stores and are never published as releases (AGENTS.md, "Platforms and Pricing"). \`yarn updater app\` builds Windows and Linux installers; run it on one of those systems.`;

function buildApp() {
  const triple = option("--target") ?? hostTriple();
  if (/apple|android/.test(triple)) fail(`target ${triple}: ${STORE_ONLY}`);
  let key;
  try {
    key = platformKey(triple);
  } catch (error) {
    fail(`${error.message}. ${STORE_ONLY}`);
  }
  const system = key.split("-")[0];
  run(
    "yarn",
    [
      "tauri",
      "build",
      "--config",
      path.relative(root, overlayFile),
      "--features",
      "self-update",
      "--bundles",
      BUNDLES[system],
      ...(option("--target") ? ["--target", triple] : []),
    ],
    { env: updaterKeyEnv() },
  );

  const targetRoot = env.CARGO_TARGET_DIR
    ? path.resolve(env.CARGO_TARGET_DIR)
    : path.join(tauriDir, "target");
  const bundleDir = path.join(targetRoot, option("--target") ? triple : "", "release/bundle");
  const artifact = findFiles(bundleDir, UPDATER_ARTIFACT[system]).find((file) =>
    fs.existsSync(`${file}.sig`),
  );
  if (!artifact)
    fail(
      `the build left no signed updater artifact under ${bundleDir} (is TAURI_SIGNING_PRIVATE_KEY the key the config trusts?)`,
    );

  const out = path.join(root, "release/updater", `app-${version}-${key}`);
  fs.rmSync(out, { recursive: true, force: true });
  fs.mkdirSync(out, { recursive: true });
  const extension = artifact.match(/(exe|AppImage)$/)[1];
  const updaterName = releaseAssetName(version, key, extension);
  fs.copyFileSync(artifact, path.join(out, updaterName));
  fs.copyFileSync(`${artifact}.sig`, path.join(out, `${updaterName}.sig`));
  const deb = findFiles(bundleDir, LINUX_PACKAGE)[0];
  if (system === "linux" && deb)
    fs.copyFileSync(deb, path.join(out, releaseAssetName(version, key, "deb")));
  return fs.readdirSync(out).map((name) => path.join(out, name));
}

function publishApp() {
  const files = buildApp();
  console.log(`updater: built ${files.map((file) => path.basename(file)).join(", ")}`);
  if (flag("--dry-run")) return console.log("updater: dry run, nothing published");
  const { title, notes } = changes();
  ensureRelease(`v${version}`, { title, notes: option("--notes") ?? notes });
  upload(`v${version}`, files);
  if (!flag("--no-manifest")) publishManifest();
}

// ---- latest.json ----

function publishManifest() {
  const tag = `v${version}`;
  const listing =
    ghOutput("release", "view", tag, "--json", "assets") ??
    fail(`there is no release ${tag}; run \`yarn updater app\` first`);
  const assetNames = JSON.parse(listing).assets.map((asset) => asset.name);
  const signatures = new Map();
  for (const name of assetNames.filter((n) => n.endsWith(".sig")))
    signatures.set(
      name,
      ghOutput("release", "download", tag, "--pattern", name, "--output", "-") ??
        fail(`could not download ${name}`),
    );

  const latest = buildLatestJson({
    version,
    notes: option("--notes") ?? changes().notes,
    pubDate: new Date().toISOString(),
    downloadBase: `https://github.com/${repository()}/releases/download/${tag}`,
    assetNames,
    signatures,
  });
  if (Object.keys(latest.platforms).length === 0)
    fail(`release ${tag} has no signed desktop installers`);

  const out = path.join(root, "release/updater");
  fs.mkdirSync(out, { recursive: true });
  const file = path.join(out, "latest.json");
  fs.writeFileSync(file, `${JSON.stringify(latest, null, 2)}\n`);
  console.log(`updater: latest.json covers ${Object.keys(latest.platforms).join(", ")}`);
  if (flag("--dry-run")) return;
  upload(tag, [file]);
}

// ---- main ----

const commands = {
  keygen,
  app: publishApp,
  manifest: publishManifest,
  notes: () => console.log(changes().notes),
};

if (command in commands) commands[command]();
else fail(`unknown command "${command}". Usage: yarn updater keygen|app|manifest|notes [options]`);
