import { useMemo } from "react";
import { selectLocale, useApp } from "../app/store";
import { useMessages } from "./catalog";
import { createTranslator, type Translate } from "./translate";

/**
 * The translator for the language the app is in. It changes when the user picks another one, and
 * when that language's messages have loaded.
 */
export function useT(): Translate {
  const locale = useApp(selectLocale);
  const messages = useMessages((loaded) => loaded[locale]);
  // eslint-disable-next-line react-hooks/exhaustive-deps -- `createTranslator` reads `messages`
  return useMemo(() => createTranslator(locale), [locale, messages]);
}
