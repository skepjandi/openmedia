const NEW_ISSUE_URL = "https://github.com/skepjandi/openmedia/issues/new";

/** What a person can open an issue about from inside the app. */
export type IssueKind = "bug" | "feature" | "recipe" | "collector";

/** The operating system as a person would name it, for the report. Nothing here identifies the user. */
export function platformName(userAgent: string = navigator.userAgent): string {
  if (/Android/i.test(userAgent)) return "Android";
  if (/iPhone|iPad|iPod/i.test(userAgent)) return "iOS";
  if (/Macintosh/.test(userAgent)) return "macOS";
  if (/Windows NT/.test(userAgent)) return "Windows";
  if (/Linux/.test(userAgent)) return "Linux";
  return "unknown";
}

interface IssueForm {
  title: string;
  /** The file under .github/ISSUE_TEMPLATE. The repository has blank issues off, so a link without one lands on the template chooser and loses its prefill; the template also supplies the label whoever files it. */
  template: string;
  /** The questions the person fills in on GitHub, each followed by room to answer. */
  questions: string[];
}

const FORMS: Record<IssueKind, IssueForm> = {
  bug: {
    title: "",
    template: "bug_report.md",
    questions: [
      "**What happened / expected**",
      "**Steps to reproduce**",
      "**Site and recipe involved (if any)**",
    ],
  },
  feature: {
    title: "Feature request: ",
    template: "feature_request.md",
    questions: ["**Problem**", "**Proposed solution**"],
  },
  recipe: {
    title: "Recipe request: ",
    template: "recipe_request.md",
    questions: [
      "**Site address** (for example https://example.com)",
      "**What should change** (hide, remove or restyle which part of the site?)",
    ],
  },
  collector: {
    title: "Collector request: ",
    template: "collector_request.md",
    questions: [
      "**Site or sites to read** (addresses)",
      "**What to track** (prices, scores, listings, anything that changes)",
    ],
  },
};

/**
 * The address of a new GitHub issue with its questions filled in as far as the app knows: its
 * version and the operating system. The user reads and edits it on GitHub before anything is
 * submitted; the app sends nothing itself.
 */
export function issueUrl(
  kind: IssueKind,
  version: string | null,
  platform: string = platformName(),
): string {
  const form = FORMS[kind];
  const body = [
    ...form.questions.flatMap((question) => [question, "", ""]),
    "**Platform** (macOS / iOS / Android / Windows / Linux, app version)",
    `${platform}, OpenMedia ${version ?? "unknown version"}`,
    "",
  ].join("\n");
  const query = new URLSearchParams({ template: form.template, body });
  if (form.title) query.set("title", form.title);
  return `${NEW_ISSUE_URL}?${query.toString()}`;
}
