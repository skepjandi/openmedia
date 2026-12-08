import { appError, useApp } from "../../app/store";
import type { MessageKey } from "../../i18n/messages";
import { useT } from "../../i18n/useT";
import { library, updates } from "../../shared/ipc";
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

/** A quiet text button for tight places, such as the top of the first-run guide. */
export function ReportIssueLink({ className }: { className?: string }) {
  const t = useT();
  return (
    <button type="button" onClick={() => void openIssue("bug")} className={className}>
      {t("settings.report")}
    </button>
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
      <button
        type="button"
        onClick={() => void openIssue(kind)}
        className={`${quietButton} shrink-0 whitespace-nowrap`}
      >
        {t("settings.reportOpen")}
      </button>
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
      <button
        type="button"
        onClick={() => void openIssue(kind)}
        className={`${quietBlockButton} min-h-11`}
      >
        {t(text.label)}
      </button>
    </div>
  );
}
