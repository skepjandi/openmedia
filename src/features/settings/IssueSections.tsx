import { useState, type ReactNode } from "react";
import { appError, useApp } from "../../app/store";
import type { MessageKey } from "../../i18n/messages";
import { useT } from "../../i18n/useT";
import { library, updates } from "../../shared/ipc";
import { Spinner } from "../../shared/Spinner";
import { Group, Section, quietBlockButton, quietButton } from "./ui";
import { issueUrl, type IssueKind } from "./issueLinks";

/**
 * Opens a new GitHub issue in the system browser with the app version and system filled in. The
 * user reviews it there; the app itself sends nothing.
 */
export async function openIssue(kind: IssueKind): Promise<void> {
  const version = await updates.info().then(
    (info) => info.version,
    () => null,
  );
  await library.openExternal(issueUrl(kind, version)).catch((error: unknown) => {
    useApp.setState({ error: appError(error) });
  });
}

/** Long enough for the ring to be seen even when the browser opens at once. */
const MIN_FEEDBACK_MS = 500;

const PRESS =
  "relative transition-[scale,background-color] duration-150 ease-(--ease-spring) active:scale-[0.96] active:bg-paper/[0.08] motion-reduce:transition-none motion-reduce:active:scale-100";

/**
 * A button that opens an issue and answers the tap: it dips under the finger, then shows a ring in
 * place of nothing moving while the version is read and the browser is asked to open. The label
 * keeps its space, so nothing around it shifts.
 */
function IssueButton({
  kind,
  className,
  children,
}: {
  kind: IssueKind;
  className: string;
  children: ReactNode;
}) {
  const [opening, setOpening] = useState(false);
  const open = () => {
    if (opening) return;
    setOpening(true);
    void Promise.all([
      openIssue(kind),
      new Promise((done) => setTimeout(done, MIN_FEEDBACK_MS)),
    ]).finally(() => setOpening(false));
  };
  return (
    <button type="button" onClick={open} aria-busy={opening} className={`${PRESS} ${className}`}>
      <span className={opening ? "invisible" : undefined}>{children}</span>
      {opening && (
        <span className="absolute inset-0 grid place-items-center">
          <Spinner size={16} />
        </span>
      )}
    </button>
  );
}

/** A quiet text button for tight places, such as the top of the first-run guide. */
export function ReportIssueLink({ className }: { className: string }) {
  const t = useT();
  return (
    <IssueButton kind="bug" className={className}>
      {t("settings.report")}
    </IssueButton>
  );
}

export function ReportIssueSection() {
  const t = useT();
  return (
    <Section title={t("settings.report")}>
      <Group>
        <IssueRow note={t("settings.reportNote")} kind="bug" />
      </Group>
    </Section>
  );
}

export function RequestFeatureSection() {
  const t = useT();
  return (
    <Section title={t("request.feature")}>
      <Group>
        <IssueRow note={t("request.featureNote")} kind="feature" />
      </Group>
    </Section>
  );
}

function IssueRow({ note, kind }: { note: string; kind: IssueKind }) {
  const t = useT();
  return (
    <div className="flex items-center justify-between gap-3 px-4 py-3.5">
      <div className="min-w-0 text-sm text-paper/55">{note}</div>
      <IssueButton kind={kind} className={`${quietButton} shrink-0 whitespace-nowrap`}>
        {t("settings.reportOpen")}
      </IssueButton>
    </div>
  );
}

const REQUEST_TEXT = {
  recipe: { label: "request.recipe", note: "request.recipeNote" },
  collector: { label: "request.collector", note: "request.collectorNote" },
} as const satisfies Record<"recipe" | "collector", { label: MessageKey; note: MessageKey }>;

/**
 * Asks for something the library does not have yet: a line saying how, and a button that opens a
 * GitHub issue for it. For people who cannot or would rather not set up an AI key to make it.
 */
export function RequestCard({ kind }: { kind: "recipe" | "collector" }) {
  const t = useT();
  const text = REQUEST_TEXT[kind];
  return (
    <div className="flex flex-col gap-2">
      <p className="px-1 text-[13px] leading-snug text-paper/50">{t(text.note)}</p>
      <IssueButton kind={kind} className={`${quietBlockButton} min-h-11`}>
        {t(text.label)}
      </IssueButton>
    </div>
  );
}
