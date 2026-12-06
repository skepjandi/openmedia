import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { expect, it } from "vitest";
import { readBuilds, readVersions, writeBuild, writeVersion } from "./version.mjs";

const root = path.resolve(import.meta.dirname, "../..");

function sandbox() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "version-"));
  for (const file of [
    "package.json",
    "src-tauri/tauri.conf.json",
    "src-tauri/gen/apple/Widgets/Info.plist",
  ]) {
    fs.mkdirSync(path.dirname(path.join(dir, file)), { recursive: true });
    fs.copyFileSync(path.join(root, file), path.join(dir, file));
  }
  return dir;
}

const plist = (dir) =>
  fs.readFileSync(path.join(dir, "src-tauri/gen/apple/Widgets/Info.plist"), "utf8");

it("the committed widget extension carries the app version and iOS build number", () => {
  const { conf } = readVersions(root);
  const [ios] = readBuilds(root);
  const text = plist(root);
  expect(text).toMatch(new RegExp(`CFBundleShortVersionString</key>\\s*<string>${conf}</string>`));
  expect(text).toMatch(new RegExp(`CFBundleVersion</key>\\s*<string>${ios}</string>`));
});

it("a version and build bump also updates the widget extension", () => {
  const dir = sandbox();
  writeVersion(dir, "9.8.7");
  writeBuild(dir, 4242);
  const text = plist(dir);
  expect(text).toMatch(/CFBundleShortVersionString<\/key>\s*<string>9\.8\.7<\/string>/);
  expect(text).toMatch(/CFBundleVersion<\/key>\s*<string>4242<\/string>/);
  fs.rmSync(dir, { recursive: true });
});
