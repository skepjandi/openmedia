import type { Translate } from "../../i18n/translate";
import { formatDuration } from "./format";
import type { OpenPolicy } from "./policy";

export type OpenControlKind = "dailyLimit" | "sessionSeconds" | "minimumGapSeconds";

/** The values each open control offers, and the one switching it on starts with. */
export const OPEN_CHOICES: Record<OpenControlKind, { values: readonly number[]; initial: number }> =
  {
    dailyLimit: { values: [1, 2, 3, 5, 10, 20], initial: 3 },
    sessionSeconds: { values: [300, 600, 900, 1800, 3600], initial: 900 },
    minimumGapSeconds: { values: [300, 900, 1800, 3600, 7200], initial: 900 },
  };

export const NO_OPEN_POLICY: OpenPolicy = {
  dailyLimit: null,
  sessionSeconds: null,
  minimumGapSeconds: null,
};

export function withControl(
  policy: OpenPolicy,
  kind: OpenControlKind,
  value: number | null,
): OpenPolicy {
  return { ...policy, [kind]: value };
}

/** A short line for a site's row, or `null` while none of its open controls is on. */
export function openSummary(policy: OpenPolicy | undefined, t: Translate): string | null {
  if (!policy) return null;
  const parts: string[] = [];
  if (policy.dailyLimit !== null) parts.push(t("usage.opens.perDay", { value: policy.dailyLimit }));
  if (policy.sessionSeconds !== null) {
    parts.push(
      t("usage.opens.sessionSummary", { value: formatDuration(policy.sessionSeconds, t) }),
    );
  }
  if (policy.minimumGapSeconds !== null) {
    parts.push(t("usage.opens.gapSummary", { value: formatDuration(policy.minimumGapSeconds, t) }));
  }
  return parts.length === 0 ? null : parts.join(" · ");
}
