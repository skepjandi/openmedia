import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { WIDGET_PALETTE, accentColor, contrastRatio } from "./widgetTheme";

const modes = ["dark", "light"] as const;

describe("widget theme palette", () => {
  it("keeps every accent legible against the widget surface, in both modes", () => {
    for (const mode of modes) {
      for (const [name, colors] of Object.entries(WIDGET_PALETTE.accents)) {
        expect(
          contrastRatio(colors[mode], WIDGET_PALETTE.surface[mode]),
          `${name} on ${mode}`,
        ).toBeGreaterThanOrEqual(3);
      }
    }
  });

  it("keeps the text colours legible against the surface", () => {
    for (const mode of modes) {
      expect(
        contrastRatio(WIDGET_PALETTE.text.primary[mode], WIDGET_PALETTE.surface[mode]),
        `primary on ${mode}`,
      ).toBeGreaterThanOrEqual(7);
      expect(
        contrastRatio(WIDGET_PALETTE.text.secondary[mode], WIDGET_PALETTE.surface[mode]),
        `secondary on ${mode}`,
      ).toBeGreaterThanOrEqual(4.5);
    }
  });

  it("names no accent twice and resolves auto to the platform's own colour", () => {
    const hexes = Object.values(WIDGET_PALETTE.accents).flatMap((c) => [c.dark, c.light]);
    expect(new Set(hexes).size).toBe(hexes.length);
    expect(accentColor("auto", "dark")).toBeNull();
    expect(accentColor("teal", "light")).toBe(WIDGET_PALETTE.accents.teal.light);
    expect(accentColor("not-an-accent", "dark")).toBeNull();
  });

  it("is the palette the Swift and Kotlin renderers draw", () => {
    const swift = readFileSync("src-tauri/gen/apple/Widgets/OpenMediaWidgets.swift", "utf8");
    const kotlin = readFileSync(
      "src-tauri/plugins/tauri-plugin-siteview/android/src/main/java/surf/openmedia/siteview/WidgetAccents.kt",
      "utf8",
    );
    for (const colors of Object.values(WIDGET_PALETTE.accents)) {
      for (const hex of [colors.dark, colors.light]) {
        const digits = hex.slice(1);
        expect(swift.toLowerCase(), hex).toContain(`0x${digits}`);
        expect(kotlin.toLowerCase(), hex).toContain(`0xff${digits}`);
      }
    }
  });
});
