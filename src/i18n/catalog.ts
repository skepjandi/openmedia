import { create } from "zustand";
import { en } from "./locales/en";
import type { Locale } from "./locales";
import type { Messages } from "./messages";

/**
 * Where each language's messages come from. English is part of the app's first script, because
 * every other language falls back to it; the rest are files of their own, so a launch parses the
 * reader's language and not all of them.
 */
export const MESSAGE_SOURCES: Record<Locale, () => Promise<Messages>> = {
  en: () => Promise.resolve(en),
  de: () => import("./locales/de").then((file) => file.de),
  fr: () => import("./locales/fr").then((file) => file.fr),
  es: () => import("./locales/es").then((file) => file.es),
  pt: () => import("./locales/pt").then((file) => file.pt),
  it: () => import("./locales/it").then((file) => file.it),
  nl: () => import("./locales/nl").then((file) => file.nl),
  sv: () => import("./locales/sv").then((file) => file.sv),
  pl: () => import("./locales/pl").then((file) => file.pl),
  cs: () => import("./locales/cs").then((file) => file.cs),
  ro: () => import("./locales/ro").then((file) => file.ro),
  el: () => import("./locales/el").then((file) => file.el),
  ru: () => import("./locales/ru").then((file) => file.ru),
  uk: () => import("./locales/uk").then((file) => file.uk),
  tr: () => import("./locales/tr").then((file) => file.tr),
  ar: () => import("./locales/ar").then((file) => file.ar),
  ur: () => import("./locales/ur").then((file) => file.ur),
  "zh-Hans": () => import("./locales/zh-Hans").then((file) => file.zhHans),
  "zh-Hant": () => import("./locales/zh-Hant").then((file) => file.zhHant),
  ja: () => import("./locales/ja").then((file) => file.ja),
  ko: () => import("./locales/ko").then((file) => file.ko),
  th: () => import("./locales/th").then((file) => file.th),
  vi: () => import("./locales/vi").then((file) => file.vi),
  id: () => import("./locales/id").then((file) => file.id),
  ms: () => import("./locales/ms").then((file) => file.ms),
  hi: () => import("./locales/hi").then((file) => file.hi),
  bn: () => import("./locales/bn").then((file) => file.bn),
  ta: () => import("./locales/ta").then((file) => file.ta),
  si: () => import("./locales/si").then((file) => file.si),
};

/** The languages loaded so far. A component that shows text re-renders when its language arrives. */
export const useMessages = create<Partial<Record<Locale, Messages>>>(() => ({ en }));

/** Loads a language's messages; until then, and if its file cannot be read, English shows. */
export async function loadMessages(locale: Locale): Promise<void> {
  if (useMessages.getState()[locale]) return;
  try {
    const messages = await MESSAGE_SOURCES[locale]();
    useMessages.setState({ [locale]: messages });
  } catch (error) {
    console.error(`the ${locale} messages could not be loaded`, error);
  }
}
