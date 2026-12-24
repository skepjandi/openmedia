import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { LOCALES } from "../../i18n/locales";

const RES = "src-tauri/plugins/tauri-plugin-siteview/android/src/main/res";
const IOS = "src-tauri/gen/apple/Widgets";

const androidFolder = (tag: string) =>
  tag === "en"
    ? "values"
    : tag === "id"
      ? "values-in"
      : tag.includes("-")
        ? `values-b+${tag.replace("-", "+")}`
        : `values-${tag}`;

const androidText = (tag: string) => {
  const xml = readFileSync(join(RES, androidFolder(tag), "widget_strings.xml"), "utf8");
  const rows = [...xml.matchAll(/<string name="(\w+)"( translatable="false")?>([^<]*)<\/string>/g)];
  return new Map(rows.filter((row) => !row[2]).map((row) => [row[1], row[3]]));
};

const catalog = JSON.parse(readFileSync(join(IOS, "Localizable.xcstrings"), "utf8")) as {
  strings: Record<string, { localizations: Record<string, { stringUnit: { value: string } }> }>;
};

const slots = (text: string) => text.match(/%(\d\$)?[@sd]/g) ?? [];

describe("home-screen widget text", () => {
  for (const { tag } of LOCALES) {
    it(`${tag} says everything the widgets show`, () => {
      const english = androidText("en");
      const android = androidText(tag);
      expect([...android.keys()].sort()).toEqual([...english.keys()].sort());
      for (const [key, text] of english) {
        expect(android.get(key), key).toBeTruthy();
        expect(slots(android.get(key) ?? ""), key).toEqual(slots(text));
      }
      for (const [key, { localizations }] of Object.entries(catalog.strings)) {
        const text = localizations[tag]?.stringUnit.value;
        expect(text, key).toBeTruthy();
        expect(slots(text), key).toEqual(slots(localizations.en.stringUnit.value));
      }
    });
  }

  it("names only text that exists", () => {
    const swift = readFileSync(join(IOS, "OpenMediaWidgets.swift"), "utf8");
    const used = [...swift.matchAll(/"(widget\.\w+)"/g)].map((match) => match[1]);
    expect([...new Set(used)].sort()).toEqual(Object.keys(catalog.strings).sort());

    const folders = readdirSync(RES).filter((name) => name.startsWith("values"));
    const translated = folders.filter((name) =>
      readdirSync(join(RES, name)).includes("widget_strings.xml"),
    );
    expect(translated.sort()).toEqual(LOCALES.map(({ tag }) => androidFolder(tag)).sort());
  });
});
