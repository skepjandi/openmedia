import { useState } from "react";
import { describeError } from "../../i18n/errors";
import { useT } from "../../i18n/useT";
import { pageTranslate, type PageTranslateMode, type PageTranslatePreview } from "../../shared/ipc";
import { isStorelessDesktop } from "../../shared/platform";
import { ProRow } from "../paywall/ProRow";
import { useEntitlementStore } from "../paywall/store";
import { Segmented } from "../settings/Segmented";
import { field, quietButton } from "../settings/ui";
import { PanelScreen } from "./PanelScreen";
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
    <PanelScreen
      title={t("pageTools.pageTranslateTitle")}
      help={t("help.tool.pageTranslate")}
      onBack={onBack}
    >
      <div>
        <div className="mx-auto max-w-2xl space-y-4">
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
                    className={field}
                  />
                </label>
                <button
                  type="button"
                  disabled={!targetLanguage.trim() || active}
                  onClick={() => void prepare()}
                  className={quietButton}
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
                  <pre className="max-h-48 overflow-auto whitespace-pre-wrap rounded-xl border border-hair bg-paper/[0.05] p-3 text-xs">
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
                  <button type="button" disabled={!consent} onClick={send} className={quietButton}>
                    {t("pageTools.sendTranslation")}
                  </button>
                </div>
              )}
              {(active || applied > 0) && (
                <p className="text-sm">{t("pageTools.pageTranslateApplied", { count: applied })}</p>
              )}
              {translated && (
                <button type="button" onClick={() => void restore()} className={quietButton}>
                  {t("pageTools.pageTranslateRestore")}
                </button>
              )}
            </>
          )}
        </div>
      </div>
    </PanelScreen>
  );
}
