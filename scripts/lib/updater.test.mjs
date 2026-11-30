import fs from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";
import { buildLatestJson, platformKey, releaseAssetName } from "./updater.mjs";

describe("latest.json", () => {
  const signatures = new Map([
    ["OpenMedia_1.0.0_linux-x86_64.AppImage.sig", "SIGL\n"],
    ["OpenMedia_1.0.0_windows-x86_64.exe.sig", "SIGW\n"],
    ["OpenMedia_1.0.0_darwin-universal.app.tar.gz.sig", "SIGA\n"],
  ]);
  const base = {
    version: "1.0.0",
    notes: "n",
    pubDate: "2026-11-10T00:00:00.000Z",
    downloadBase: "https://example.test/dl",
    signatures,
  };

  it("lists each signed Windows and Linux installer and ignores .deb packages", () => {
    const latest = buildLatestJson({
      ...base,
      assetNames: [
        "OpenMedia_1.0.0_linux-x86_64.AppImage",
        "OpenMedia_1.0.0_linux-x86_64.AppImage.sig",
        "OpenMedia_1.0.0_linux-x86_64.deb",
        "OpenMedia_1.0.0_windows-x86_64.exe",
      ],
    });
    expect(Object.keys(latest.platforms).sort()).toEqual(["linux-x86_64", "windows-x86_64"]);
    expect(latest.platforms["windows-x86_64"]).toEqual({
      signature: "SIGW",
      url: "https://example.test/dl/OpenMedia_1.0.0_windows-x86_64.exe",
    });
  });

  it("never lists a macOS build, even a signed one", () => {
    const latest = buildLatestJson({
      ...base,
      assetNames: ["OpenMedia_1.0.0_darwin-universal.app.tar.gz"],
    });
    expect(latest.platforms).toEqual({});
  });

  it("skips an installer without a signature or built for another version", () => {
    const latest = buildLatestJson({
      ...base,
      assetNames: ["OpenMedia_1.0.0_linux-aarch64.AppImage", "OpenMedia_0.9.0_windows-x86_64.exe"],
    });
    expect(latest.platforms).toEqual({});
  });

  it("names assets the way it parses them", () => {
    expect(releaseAssetName("1.0.0", platformKey("x86_64-unknown-linux-gnu"), "deb")).toBe(
      "OpenMedia_1.0.0_linux-x86_64.deb",
    );
    expect(() => platformKey("aarch64-apple-darwin")).toThrow();
    expect(() => platformKey("riscv64-unknown-none")).toThrow();
  });
});

describe("configuration", () => {
  const root = path.resolve(import.meta.dirname, "../..");
  const read = (file) => fs.readFileSync(path.join(root, file), "utf8");

  it("points the desktop updater at the repository the app and the CLI publish to", () => {
    const repo = read("src-tauri/Cargo.toml").match(/^repository\s*=\s*"([^"]+)"/m)[1];
    const { plugins } = JSON.parse(read("src-tauri/tauri.updater.conf.json"));
    expect(plugins.updater.endpoints).toEqual([`${repo}/releases/latest/download/latest.json`]);
  });

  it("embeds a real updater key", () => {
    const { plugins } = JSON.parse(read("src-tauri/tauri.updater.conf.json"));
    expect(Buffer.from(plugins.updater.pubkey, "base64").toString()).toMatch(/minisign public key/);
  });
});
