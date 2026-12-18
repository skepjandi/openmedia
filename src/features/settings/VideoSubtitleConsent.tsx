import { useState } from "react";
import { describeError } from "../../i18n/errors";
import { useT } from "../../i18n/useT";
import { videoSubtitles, type VideoSubtitlePreview } from "../../shared/ipc";
import { useVideoSubtitleSession } from "./videoSubtitleStore";

interface VideoSubtitleConsentProps {
  targetLanguage: string;
}

export function VideoSubtitleConsent({ targetLanguage }: VideoSubtitleConsentProps) {
  const t = useT();
  const [preview, setPreview] = useState<VideoSubtitlePreview | null>(null);
  const [consent, setConsent] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const active = useVideoSubtitleSession((state) => state.active);
  const applied = useVideoSubtitleSession((state) => state.applied);
  const storeError = useVideoSubtitleSession((state) => state.error);
  const start = useVideoSubtitleSession((state) => state.start);

  const prepare = async () => {
    setError(null);
    setPreview(null);
    setConsent(false);
    try {
      setPreview(await videoSubtitles.prepare(targetLanguage.trim()));
    } catch (caught) {
      setError(describeError(caught, t));
    }
  };

  const send = () => {
    if (!preview || !consent) return;
    const { id } = preview;
    setPreview(null);
    setConsent(false);
    void start(id);
  };

  return (
    <div className="space-y-3 px-4 py-3">
      <button
        type="button"
        disabled={!targetLanguage.trim() || active}
        onClick={() => void prepare()}
        className="rounded-lg border border-current/20 px-3 py-2 text-sm disabled:opacity-40"
      >
        {t("pageTools.previewRequest")}
      </button>
      {(error ?? storeError) && (
        <p role="alert" className="text-sm">
          {error ?? storeError}
        </p>
      )}
      {(active || applied > 0) && (
        <p className="text-sm">{t("pageTools.pageTranslateApplied", { count: applied })}</p>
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
            {t("settings.videoSubtitlesSummary", {
              cues: preview.cues,
              chars: preview.chars,
              redacted: preview.redacted,
            })}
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
            onClick={() => void send()}
            className="rounded-lg border border-current/20 px-3 py-2 text-sm disabled:opacity-40"
          >
            {t("pageTools.sendTranslation")}
          </button>
          <button
            type="button"
            onClick={() => {
              void videoSubtitles.cancel(preview.id);
              setPreview(null);
              setConsent(false);
            }}
            className="rounded-lg border border-current/20 px-3 py-2 text-sm"
          >
            {t("common.cancel")}
          </button>
        </div>
      )}
    </div>
  );
}
