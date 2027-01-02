import { appError, useApp } from "../../app/store";
import type { Translate } from "../../i18n/translate";
import { library, type HttpRequest } from "../../shared/ipc";
import { confirmAction } from "../confirm/confirmAction";

/** One question at a time: a second one would dismiss the first and answer it no. */
let queue: Promise<void> = Promise.resolve();
const waiting = new Set<string>();

async function answer({ session, url }: HttpRequest, t: Translate): Promise<void> {
  const open = () => useApp.getState().sessions.some((entry) => entry.id === session);
  if (!open()) return;
  // Before the question, or the load timer would run on while the reader reads it.
  useApp.getState().holdForHttp(session, url);
  let remember = false;
  if (await library.httpRequestNeedsApproval(url)) {
    const host = new URL(url).host;
    const proceed = await confirmAction(t("httpConsent.warning", { host }), {
      confirmLabel: t("pause.continue"),
      cancelLabel: t("common.cancel"),
    });
    if (!proceed) {
      useApp.getState().declineHttp(session);
      return;
    }
    remember =
      !useApp.getState().incognito.active &&
      (await confirmAction(t("httpConsent.remember", { host }), {
        confirmLabel: t("collectors.library.yes"),
        cancelLabel: t("collectors.library.no"),
      }));
  }
  if (!open()) return;
  if (useApp.getState().sessions.find((entry) => entry.id === session)?.unopened === "asking")
    useApp.getState().restartPage(session);
  await library.allowHttpRequest(session, url, remember);
}

/**
 * Asks the reader about an HTTP address a page wants to load, and loads it if they agree. Requests
 * are answered in turn; one already waiting for the same session and address is not asked twice.
 */
export function askHttpConsent(request: HttpRequest, t: Translate): Promise<void> {
  const key = `${request.session}\n${request.url}`;
  if (waiting.has(key)) return queue;
  waiting.add(key);
  queue = queue
    .then(() => answer(request, t))
    .catch((error: unknown) => useApp.getState().reportError(appError(error)))
    .finally(() => waiting.delete(key));
  return queue;
}
