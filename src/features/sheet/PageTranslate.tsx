import { useRef, useState } from "react";
import { useModalFocus } from "../../shared/useModalFocus";
import { describeError } from "../../i18n/errors";
import { useT } from "../../i18n/useT";
import { pageTranslate, type PageTranslateMode, type PageTranslatePreview } from "../../shared/ipc";
import { isStorelessDesktop } from "../../shared/platform";
import { ProRow } from "../paywall/ProRow";
import { useEntitlementStore } from "../paywall/store";
import { Segmented } from "../settings/Segmented";
import { usePageTranslate } from "./pageTranslateStore";

interface PageTranslateProps {
  onBack: () => void;
}

export function PageTranslate({ onBack }: PageTranslateProps) {
  const t = useT();
  const hasPro = useEntitlementStore((state) => state.status === "pro");
  const isPro = isStorelessDesktop() || hasPro;
  const active = usePageTranslate((state) => state.active);
  const translated = usePageTranslate((state) => state.translated);
  const applied = usePageTranslate((state) => state.applied);
  const storeError = usePageTranslate((state) => state.error);
  const start = usePageTranslate((state) => state.start);
  const restore = usePageTranslate((state) => state.restore);
  const [targetLanguage, setTargetLanguage] = useState("");
  const [mode, setMode] = useState<PageTranslateMode>("bilingual");
  const [preview, setPreview] = useState<PageTranslatePreview | null>(null);
  const [consent, setConsent] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const overlay = useRef<HTMLElement>(null);
  useModalFocus(overlay);

  const prepare = async () => {
    setError(null);
    setConsent(false);
    setPreview(null);
    try {
      setPreview(await pageTranslate.prepare(targetLanguage.trim(), mode));
    } catch (caught) {
      setError(describeError(caught, t));
    }
  };

  const send = () => {
    if (!preview || !consent) return;
    const id = preview.id;
    setPreview(null);
    setConsent(false);
    void start(id);
  };

  return (
    <section
      ref={overlay}
      role="dialog"
      aria-label={t("pageTools.pageTranslateTitle")}
      aria-modal="true"
      className="fixed inset-0 z-[100] flex flex-col bg-ink px-4 pt-[calc(var(--safe-top)+1rem)] pb-[calc(var(--safe-bottom)+1rem)] text-paper"
    >
      <header className="flex shrink-0 items-center gap-3 border-b border-current/15 pb-3">
        <button
          type="button"
          className="min-h-11 rounded-full px-3 py-2 text-sm font-medium active:bg-black/10"
          onClick={onBack}
        >
          {t("common.back")}
        </button>
        <h1 className="min-w-0 flex-1 truncate text-lg font-semibold">
          {t("pageTools.pageTranslateTitle")}
        </h1>
      </header>
      <div className="min-h-0 flex-1 overflow-y-auto">
        <div className="mx-auto max-w-2xl space-y-4 py-6">
          {!isPro && <ProRow />}
          {isPro && (
            <>
              <Segmented
                label={t("pageTools.pageTranslateMode")}
                value={mode}
                onChange={setMode}
                options={[
                  { value: "bilingual", label: t("pageTools.pageTranslateBilingual") },
                  { value: "replace", label: t("pageTools.pageTranslateReplace") },
                ]}
              />
              <div className="flex flex-wrap items-end gap-2">
                <label className="flex min-w-0 flex-1 flex-col gap-1 text-sm">
                  {t("pageTools.translateTo")}
                  <input
                    value={targetLanguage}
                    onChange={(event) => setTargetLanguage(event.target.value)}
                    maxLength={60}
                    className="rounded-lg border border-current/20 bg-transparent px-2 py-1.5 outline-none focus:border-current/50"
                  />
                </label>
                <button
                  type="button"
                  disabled={!targetLanguage.trim() || active}
                  onClick={() => void prepare()}
                  className="rounded-lg border border-current/20 px-3 py-2 text-sm disabled:opacity-40"
                >
                  {t("pageTools.previewRequest")}
                </button>
              </div>
              {(error ?? storeError) && (
                <p role="alert" className="text-sm">
                  {error ?? storeError}
                </p>
              )}
              {preview && (
                <div className="space-y-2">
                  <p className="text-sm">
                    {preview.model
                      ? t("pageTools.previewSentToModel", {
                          provider: preview.providerName,
                          model: preview.model,
                        })
                      : t("pageTools.previewSentTo", { provider: preview.providerName })}
                  </p>
                  <p className="text-sm opacity-70">
                    {t("pageTools.pageTranslateUnits", { count: preview.units })} ·{" "}
                    {t("pageTools.pageTranslateSkipped", { count: preview.skipped })}
                  </p>
                  <pre className="max-h-48 overflow-auto whitespace-pre-wrap rounded-lg bg-black/10 p-2 text-xs">
                    {preview.payload}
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
                    disabled={!consent}
                    onClick={send}
                    className="rounded-lg border border-current/20 px-3 py-2 text-sm disabled:opacity-40"
                  >
                    {t("pageTools.sendTranslation")}
                  </button>
                </div>
              )}
              {(active || applied > 0) && (
                <p className="text-sm">{t("pageTools.pageTranslateApplied", { count: applied })}</p>
              )}
              {translated && (
                <button
                  type="button"
                  onClick={() => void restore()}
                  className="rounded-lg border border-current/20 px-3 py-2 text-sm"
                >
                  {t("pageTools.pageTranslateRestore")}
                </button>
              )}
            </>
          )}
        </div>
      </div>
    </section>
  );
}
