import { describe, expect, it, vi } from "vitest";
import { MESSAGE_SOURCES, loadMessages, useMessages } from "./catalog";
import { en } from "./locales/en";
import { LOCALES, resolveLocale } from "./locales";
import { createTranslator } from "./translate";

const SEPARATOR = " | ";
const placeholdersOf = (text: string) => [...new Set(text.match(/\{\w+\}/g) ?? [])].sort();

describe("catalog", () => {
  const keys = Object.keys(en);

  for (const locale of LOCALES) {
    it(`${locale.tag} has the English keys, placeholders and plural forms`, async () => {
      const messages = (await MESSAGE_SOURCES[locale.tag]()) as Record<string, string>;
      expect(Object.keys(messages).sort()).toEqual([...keys].sort());
      for (const key of keys) {
        const english = (en as Record<string, string>)[key];
        const forms = messages[key].split(SEPARATOR);
        expect(messages[key], key).not.toContain("\uFFFD");
        const isPlural = english.includes(SEPARATOR);
        expect(forms.length, key).toBe(isPlural ? locale.pluralForms.length : 1);
        for (const form of forms) {
          expect(placeholdersOf(form), key).toEqual(
            isPlural ? placeholdersOf(forms.join(" ")) : placeholdersOf(english),
          );
        }
        if (isPlural)
          expect(
            forms.every((form) => form.includes("{count}")),
            key,
          ).toBe(true);
      }
      expect(messages["guides.makeRecipe"]).not.toBe(messages["guides.customizeSite"]);
    });
  }
});

describe("createTranslator", () => {
  it("fills placeholders", () => {
    expect(createTranslator("en")("fab.openFavorite", { name: "Reddit" })).toBe("Open Reddit");
  });

  it("picks the plural form for the count", async () => {
    const en = createTranslator("en");
    expect(en("settings.historyCount", { count: 1 })).toBe("1 site");
    expect(en("settings.historyCount", { count: 3 })).toBe("3 sites");
    await loadMessages("ru");
    const ru = createTranslator("ru");
    const forms = (n: number) => ru("settings.historyCount", { count: n });
    expect(new Set([forms(1), forms(2), forms(5)]).size).toBe(3);
    expect(forms(21)).toBe(forms(1).replace("1", "21"));
  });
});

describe("loadMessages", () => {
  it("shows English until a language has loaded, then the language", async () => {
    expect(createTranslator("de")("common.back")).toBe("Back");
    await loadMessages("de");
    expect(createTranslator("de")("common.back")).toBe("Zurück");
  });

  it("keeps English when a language cannot be read, and tries again the next time", async () => {
    const failed = vi.spyOn(console, "error").mockImplementation(() => {});
    const source = vi.spyOn(MESSAGE_SOURCES, "fr").mockRejectedValueOnce(new Error("no file"));
    await loadMessages("fr");
    expect(failed).toHaveBeenCalled();
    expect(createTranslator("fr")("common.back")).toBe("Back");
    await loadMessages("fr");
    expect(source).toHaveBeenCalledTimes(2);
    expect(useMessages.getState().fr?.["common.back"]).toBe("Retour");
  });
});

describe("resolveLocale", () => {
  it("matches exact tags and base languages", () => {
    expect(resolveLocale("si")).toBe("si");
    expect(resolveLocale("de-AT")).toBe("de");
    expect(resolveLocale("pt-BR")).toBe("pt");
  });

  it("splits Chinese by script or region", () => {
    expect(resolveLocale("zh-CN")).toBe("zh-Hans");
    expect(resolveLocale("zh-TW")).toBe("zh-Hant");
    expect(resolveLocale("zh-Hant-HK")).toBe("zh-Hant");
  });

  it("returns null for languages that are not shipped", () => {
    expect(resolveLocale("xx")).toBeNull();
    expect(resolveLocale(null)).toBeNull();
  });
});
