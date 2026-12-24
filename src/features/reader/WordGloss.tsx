import { type CSSProperties, type MouseEvent, useCallback, useEffect, useState } from "react";
import { selectLocale, useApp } from "../../app/store";
import { describeError } from "../../i18n/errors";
import type { Locale } from "../../i18n/locales";
import { useT } from "../../i18n/useT";
import { type PreparedGloss, vocabulary, wordGloss } from "../../shared/ipc";
import { phraseFromSelection, sentenceAt, wordAt } from "./glossText";

/** Set to "true" once the reader has approved sending a lookup, so later lookups go straight through. */
export const GLOSS_CONSENT_KEY = "openmedia.wordGloss.consent";
/** The reader's look-up switch. It is off until the reader turns it on. */
export const GLOSS_TOGGLE_KEY = "openmedia.wordGloss";

export interface GlossLookup {
  word: string;
  sentence: string;
}

const BLOCKS = "p,li,h1,h2,h3,h4,h5,h6,blockquote,td,th,dd,dt,figcaption,pre";

/** The text of the block holding a point (`node`, `offset`), and the index of that point within it. */
function locate(node: Node, offset: number): { text: string; index: number } | null {
  const element = node instanceof Element ? node : node.parentElement;
  const block = element?.closest(BLOCKS) ?? element;
  if (!block) return null;
  const range = document.createRange();
  range.selectNodeContents(block);
  const text = range.toString();
  range.setEnd(node, offset);
  return { text, index: range.toString().length };
}

/**
 * The word or phrase a tap or selection in the reader points at, with the sentence it sits in.
 * Links and controls keep their own behaviour, and `null` means there is nothing to look up.
 */
export function lookupFromClick(
  event: MouseEvent<HTMLElement>,
  locale: Locale,
): GlossLookup | null {
  const target = event.target;
  if (!(target instanceof Element) || target.closest("a, button, input, textarea, select")) {
    return null;
  }
  const selection = window.getSelection();
  if (selection && !selection.isCollapsed && selection.rangeCount > 0) {
    const phrase = phraseFromSelection(selection.toString());
    const range = selection.getRangeAt(0);
    const place = locate(range.startContainer, range.startOffset);
    const sentence = phrase && place ? sentenceAt(place.text, place.index, locale) : null;
    return phrase && sentence ? { word: phrase, sentence } : null;
  }
  const caret = document.caretRangeFromPoint(event.clientX, event.clientY);
  const place = caret && locate(caret.startContainer, caret.startOffset);
  if (!place) return null;
  const hit = wordAt(place.text, place.index, locale);
  const sentence = hit && sentenceAt(place.text, place.index, locale);
  return hit && sentence ? { word: hit.word, sentence } : null;
}

/**
 * The gloss for one lookup. The first lookup shows the exact text that will be sent and waits for
 * the reader to approve it. After that, lookups send directly and the text stays one click away.
 */
export function GlossCard({
  lookup,
  sourceUrl,
  look,
  onClose,
}: {
  lookup: GlossLookup;
  sourceUrl: string;
  look: CSSProperties;
  onClose: () => void;
}) {
  const t = useT();
  const locale = useApp(selectLocale);
  const [prepared, setPrepared] = useState<PreparedGloss | null>(null);
  const [needsConsent, setNeedsConsent] = useState(false);
  const [consent, setConsent] = useState(false);
  const [gloss, setGloss] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const sendGloss = useCallback(
    async (id: string) => {
      setNeedsConsent(false);
      setBusy(true);
      setError(null);
      try {
        setGloss(await wordGloss.send(id));
        localStorage.setItem(GLOSS_CONSENT_KEY, "true");
      } catch (failure) {
        setError(describeError(failure, t));
      } finally {
        setBusy(false);
      }
    },
    [t],
  );

  useEffect(() => {
    let active = true;
    let job: PreparedGloss | null = null;
    wordGloss
      .prepare(lookup.word, lookup.sentence, locale)
      .then(async (next) => {
        if (!active) {
          void wordGloss.cancel(next.id).catch(() => {});
          return;
        }
        job = next;
        setPrepared(next);
        if (localStorage.getItem(GLOSS_CONSENT_KEY) === "true") {
          await sendGloss(next.id);
        } else {
          setNeedsConsent(true);
        }
      })
      .catch((failure: unknown) => {
        if (active) setError(describeError(failure, t));
      });
    return () => {
      active = false;
      if (job) void wordGloss.cancel(job.id).catch(() => {});
    };
  }, [lookup.word, lookup.sentence, locale, sendGloss, t]);

  const save = async () => {
    if (gloss === null) return;
    setError(null);
    setBusy(true);
    try {
      await vocabulary.save(lookup.word, gloss, sourceUrl);
      setSaved(true);
    } catch (failure) {
      setError(describeError(failure, t));
    } finally {
      setBusy(false);
    }
  };

  return (
    <aside
      aria-label={t("gloss.title")}
      style={look}
      className="sticky bottom-0 z-30 mt-6 rounded-xl border border-current/20 p-4 shadow-lg"
    >
      <p className="text-sm font-semibold">{lookup.word}</p>
      {error && (
        <p role="alert" className="mt-2 text-sm">
          {error}
        </p>
      )}
      {needsConsent && prepared && (
        <div className="mt-3 space-y-2">
          <p className="text-sm">
            {prepared.model
              ? t("pageTools.previewSentToModel", {
                  provider: prepared.providerName,
                  model: prepared.model,
                })
              : t("pageTools.previewSentTo", { provider: prepared.providerName })}
          </p>
          <pre className="max-h-40 overflow-auto whitespace-pre-wrap rounded-lg bg-black/10 p-2 text-xs">
            {prepared.payload}
          </pre>
          <label className="flex items-start gap-2 text-sm">
            <input
              type="checkbox"
              checked={consent}
              onChange={(event) => setConsent(event.target.checked)}
            />
            {t("pageTools.sendPreview")}
          </label>
          <button
            type="button"
            disabled={!consent || busy}
            onClick={() => void sendGloss(prepared.id)}
            className="rounded-lg border border-current/20 px-3 py-2 text-sm disabled:opacity-40"
          >
            {t("gloss.send")}
          </button>
        </div>
      )}
      {gloss === null && !needsConsent && !error && (
        <p className="mt-2 text-sm opacity-70">{t("gloss.loading")}</p>
      )}
      {gloss !== null && (
        <div className="mt-2 space-y-2">
          <p className="whitespace-pre-wrap text-sm">{gloss}</p>
          {prepared && (
            <details className="text-xs">
              <summary className="cursor-pointer">{t("gloss.whatWasSent")}</summary>
              <pre className="mt-1 max-h-40 overflow-auto whitespace-pre-wrap rounded-lg bg-black/10 p-2">
                {prepared.payload}
              </pre>
            </details>
          )}
          <button
            type="button"
            disabled={saved || busy}
            onClick={() => void save()}
            className="rounded-lg border border-current/20 px-3 py-2 text-sm disabled:opacity-40"
          >
            {saved ? t("gloss.saved") : t("gloss.save")}
          </button>
        </div>
      )}
      <button
        type="button"
        onClick={onClose}
        className="mt-3 block rounded-lg px-3 py-2 text-sm underline"
      >
        {t("gloss.close")}
      </button>
    </aside>
  );
}
