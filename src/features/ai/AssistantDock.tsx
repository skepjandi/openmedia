import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { stepLabel } from "./ActivityList";
import { AssistantPanel } from "./AssistantPanel";
import { TintedGlass } from "../../shared/TintedGlass";
import { DialogAction } from "../../shared/DialogAction";

/**
 * Sits at the bottom while the command bar is closed, so the page stays visible under the preview
 * the assistant applied. Long steps (reading, sending) show only a chip with the step running.
 */
export function AssistantDock() {
  const assistant = useApp((s) => s.assistant);
  const sheet = useApp((s) => s.sheet);
  const openSheet = useApp((s) => s.openSheet);
  const cancel = useApp((s) => s.cancelAssistant);
  const t = useT();
  if (sheet !== "none" || assistant.status === "idle") return null;

  const card =
    assistant.status === "proposal" ||
    assistant.status === "accepting" ||
    assistant.status === "accepted" ||
    assistant.status === "rejected" ||
    assistant.status === "answered";
  const running = assistant.steps[assistant.steps.length - 1];
  const busyText =
    running && running.status === "running"
      ? stepLabel(running, assistant.provider ?? t("assistant.theModel"), t)
      : t("assistant.working");

  return (
    <section
      aria-label={t("assistant.label")}
      data-hit=""
      data-glass-host=""
      className="assistant-dock glass fixed inset-x-3 bottom-[calc(var(--safe-bottom)+12px)] z-40 flex max-h-[70vh] flex-col rounded-3xl"
    >
      <TintedGlass />
      <div className="min-h-0 overflow-y-auto p-3">
        {card ? (
          <AssistantPanel state={assistant} compact />
        ) : (
          <div className="flex items-center justify-between gap-3 px-2 text-sm text-paper/80">
            <span>
              {assistant.status === "preparing" || assistant.status === "sending"
                ? busyText
                : t("assistant.needsYou")}
            </span>
            <span className="flex gap-2">
              <DialogAction onClick={() => cancel()}>{t("common.cancel")}</DialogAction>
              {(assistant.status === "preview" || assistant.status === "error") && (
                <DialogAction tone="primary" onClick={() => openSheet("assistant")}>
                  {t("assistant.review")}
                </DialogAction>
              )}
            </span>
          </div>
        )}
      </div>
    </section>
  );
}
