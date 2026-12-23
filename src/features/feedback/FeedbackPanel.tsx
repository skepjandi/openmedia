import { useEffect, useState } from "react";
import { selectLocale, useApp } from "../../app/store";
import { describeError } from "../../i18n/errors";
import type { MessageKey } from "../../i18n/messages";
import { useT } from "../../i18n/useT";
import { ThumbIcon } from "../../shared/icons";
import { Spinner } from "../../shared/Spinner";
import { AccountRow, useShareAccount } from "../library/ShareParts";
import type { ShareErrorCode } from "../library/ipc";
import { useShare, type ShareFlow } from "../library/shareFlow";
import { useCanShare } from "../library/useCanShare";
import { field, primaryButton, quietBlockButton, quietButton } from "../settings/ui";
import { FeedbackLine } from "./FeedbackLine";
import { itemKey, useFeedback } from "./feedbackStore";
import { feedback, type ItemKind, type OwnReview, type Review, type Vote } from "./ipc";

export const MIN_REVIEW_CHARS = 3;
export const MAX_REVIEW_CHARS = 500;

interface ItemProps {
  kind: ItemKind;
  id: string;
}

/**
 * What people make of a bundled recipe or collector, and the reader's own say in it. Reading needs
 * no account; voting and reviewing use the GitHub sign-in that sharing uses. In Incognito the
 * counts and reviews can be read, and the account stays out of it.
 */
export function FeedbackPanel({ kind, id }: ItemProps) {
  const available = useCanShare();
  const incognito = useApp((state) => state.incognito.active);
  const signedIn = useFeedback((state) => state.mine !== null);
  const t = useT();
  if (!available) return null;
  return (
    <section
      aria-label={t("feedback.title")}
      className="flex flex-col gap-3 rounded-2xl border border-hair bg-paper/[0.035] p-4"
    >
      <div>
        <h3 className="font-semibold">{t("feedback.title")}</h3>
        <FeedbackLine kind={kind} id={id} />
      </div>
      {!incognito && (signedIn ? <OwnSay kind={kind} id={id} /> : <SignIn />)}
      <Reviews kind={kind} id={id} />
    </section>
  );
}

const SIGN_IN_ERRORS: Partial<Record<ShareErrorCode, MessageKey>> = {
  tooNew: "feedback.error.tooNew",
  offline: "feedback.error.offline",
  cancelled: "share.github.error.cancelled",
};

/** What went wrong with a sign-in, or null while nothing did. */
function signInError(flow: ShareFlow): MessageKey | null {
  switch (flow.phase) {
    case "timeout":
      return "share.github.error.timeout";
    case "refused":
      return "feedback.error.unavailable";
    case "failed":
      return (flow.errorCode && SIGN_IN_ERRORS[flow.errorCode]) ?? "feedback.error.unavailable";
    default:
      return null;
  }
}

function SignIn() {
  const loadMine = useFeedback((state) => state.loadMine);
  const { flow, begin, cancel, reset } = useShare();
  const t = useT();

  const done = flow.phase === "done";
  useEffect(() => {
    if (done) void loadMine().then(reset);
  }, [done, loadMine, reset]);

  if (flow.phase === "polling") {
    return (
      <div className="flex flex-col items-start gap-3">
        <Spinner label={t("share.github.waiting")} />
        <button type="button" onClick={cancel} className={quietButton}>
          {t("common.cancel")}
        </button>
      </div>
    );
  }
  if (flow.phase === "starting" || done) return <Spinner />;

  const failure = signInError(flow);
  return (
    <div className="flex flex-col gap-2">
      {failure && (
        <p role="alert" className="text-sm text-paper/70">
          {t(failure)}
        </p>
      )}
      <button
        type="button"
        onClick={() => {
          reset();
          begin(feedback.signIn);
        }}
        className={quietBlockButton}
      >
        {t("feedback.signIn")}
      </button>
      <p className="text-[13px] leading-snug text-paper/50">{t("feedback.signInNote")}</p>
    </div>
  );
}

/** The signed-in reader's vote and review. */
function OwnSay({ kind, id }: ItemProps) {
  const mine = useFeedback((state) => state.mine);
  const vote = useFeedback((state) => state.vote);
  const loadMine = useFeedback((state) => state.loadMine);
  const account = useShareAccount(false);
  const t = useT();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const own = mine?.votes.find((entry) => entry.kind === kind && entry.id === id)?.value ?? 0;
  const review = mine?.reviews.find((entry) => entry.kind === kind && entry.id === id) ?? null;

  /** Resolves true when it worked; what went wrong is shown here otherwise. */
  const run = async (action: () => Promise<unknown>): Promise<boolean> => {
    setBusy(true);
    setError(null);
    try {
      await action();
      return true;
    } catch (failure) {
      setError(describeError(failure, t));
      return false;
    } finally {
      setBusy(false);
    }
  };

  const voteButton = (value: Vote) => (
    <button
      type="button"
      aria-pressed={own === value}
      disabled={busy}
      onClick={() => void run(() => vote(kind, id, own === value ? 0 : value))}
      className={`flex min-h-11 flex-1 items-center justify-center gap-2 rounded-full border px-4 text-sm font-medium disabled:opacity-40 ${
        own === value ? "border-accent bg-accent/15 text-accent" : "border-hair text-paper/85"
      }`}
    >
      <ThumbIcon down={value === -1} />
      {t(value === 1 ? "feedback.like" : "feedback.dislike")}
    </button>
  );

  return (
    <div className="flex flex-col gap-3">
      <div className="flex gap-3">
        {voteButton(1)}
        {voteButton(-1)}
      </div>
      <OwnReviewForm
        key={itemKey(kind, id)}
        kind={kind}
        id={id}
        review={review}
        run={run}
        busy={busy}
      />
      {error && (
        <p role="alert" className="text-sm text-paper/70">
          {error}
        </p>
      )}
      {mine && (
        <AccountRow
          login={mine.login}
          onSignOut={() => void account.signOut().then(loadMine, loadMine)}
        />
      )}
    </div>
  );
}

function OwnReviewForm({
  kind,
  id,
  review,
  run,
  busy,
}: ItemProps & {
  review: OwnReview | null;
  run: (action: () => Promise<unknown>) => Promise<boolean>;
  busy: boolean;
}) {
  const saveReview = useFeedback((state) => state.saveReview);
  const deleteReview = useFeedback((state) => state.deleteReview);
  const t = useT();
  const [draft, setDraft] = useState<string | null>(null);

  if (draft === null) {
    return review ? (
      <div className="flex flex-col gap-2">
        <p className="text-sm leading-snug [overflow-wrap:anywhere]">{review.text}</p>
        {review.hidden && <p className="text-[13px] text-paper/55">{t("feedback.hidden")}</p>}
        <div className="flex gap-2">
          <button
            type="button"
            disabled={busy}
            onClick={() => setDraft(review.text)}
            className={quietButton}
          >
            {t("common.edit")}
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={() => void run(() => deleteReview(kind, id))}
            className={quietButton}
          >
            {t("common.delete")}
          </button>
        </div>
      </div>
    ) : (
      <button type="button" onClick={() => setDraft("")} className={quietBlockButton}>
        {t("feedback.write")}
      </button>
    );
  }

  const length = [...draft.trim()].length;
  return (
    <form
      className="flex flex-col gap-2"
      onSubmit={(event) => {
        event.preventDefault();
        void run(() => saveReview(kind, id, draft)).then((saved) => saved && setDraft(null));
      }}
    >
      <textarea
        value={draft}
        onChange={(event) => setDraft(event.target.value)}
        aria-label={t("feedback.write")}
        placeholder={t("feedback.placeholder")}
        maxLength={MAX_REVIEW_CHARS}
        rows={3}
        className={field}
      />
      <p className="text-[13px] leading-snug text-paper/50">{t("feedback.rules")}</p>
      <div className="flex gap-2">
        <button
          type="submit"
          disabled={busy || length < MIN_REVIEW_CHARS}
          className={primaryButton}
        >
          {t("feedback.publish")}
        </button>
        <button
          type="button"
          disabled={busy}
          onClick={() => setDraft(null)}
          className={quietButton}
        >
          {t("common.cancel")}
        </button>
      </div>
    </form>
  );
}

/** The item's reviews, asked for only when the reader wants them: the request names the item. */
function Reviews({ kind, id }: ItemProps) {
  const count = useFeedback((state) => state.totals[itemKey(kind, id)]?.reviews ?? 0);
  const t = useT();
  const [reviews, setReviews] = useState<Review[] | null>(null);
  const [next, setNext] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = async (before: string | null) => {
    setBusy(true);
    setError(null);
    try {
      const page = await feedback.reviews(kind, id, before);
      setReviews((current) => [...(before === null ? [] : (current ?? [])), ...page.reviews]);
      setNext(page.next);
    } catch (failure) {
      setError(describeError(failure, t));
    } finally {
      setBusy(false);
    }
  };

  if (count === 0 && reviews === null) {
    return <p className="text-sm text-paper/55">{t("feedback.none")}</p>;
  }
  return (
    <div className="flex flex-col gap-3">
      {reviews && (
        <ul className="divide-y divide-hair">
          {reviews.map((review) => (
            <ReviewRow key={review.id} review={review} />
          ))}
        </ul>
      )}
      {error && (
        <p role="alert" className="text-sm text-paper/70">
          {error}
        </p>
      )}
      {(reviews === null || next !== null) && (
        <button
          type="button"
          disabled={busy}
          onClick={() => void load(next)}
          className={quietBlockButton}
        >
          {t(reviews === null ? "feedback.show" : "feedback.more")}
        </button>
      )}
    </div>
  );
}

function ReviewRow({ review }: { review: Review }) {
  const login = useFeedback((state) => state.mine?.login ?? null);
  const locale = useApp(selectLocale);
  const t = useT();
  const [report, setReport] = useState<"open" | "sent" | { error: string }>("open");

  const send = async () => {
    try {
      await feedback.report(review.id);
      setReport("sent");
    } catch (failure) {
      setReport({ error: describeError(failure, t) });
    }
  };

  return (
    <li className="flex flex-col gap-1 py-3">
      <div className="flex items-center gap-2 text-xs text-paper/55">
        <span className="font-medium text-paper/80">@{review.login}</span>
        {review.vote !== null && (
          <span
            role="img"
            aria-label={t(review.vote === 1 ? "feedback.like" : "feedback.dislike")}
            className="[&_svg]:size-3.5"
          >
            <ThumbIcon down={review.vote === -1} />
          </span>
        )}
        <span>{new Date(review.createdAt * 1000).toLocaleDateString(locale)}</span>
        {login !== null && login !== review.login && report !== "sent" && (
          <button type="button" onClick={() => void send()} className="ms-auto text-accent">
            {t("feedback.report")}
          </button>
        )}
      </div>
      <p className="text-sm leading-snug [overflow-wrap:anywhere]">{review.text}</p>
      {report !== "open" && (
        <p role="status" className="text-xs text-paper/55">
          {report === "sent" ? t("feedback.reported") : report.error}
        </p>
      )}
    </li>
  );
}
