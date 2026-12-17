import { useEffect } from "react";
import { create } from "zustand";
import { appError, useApp } from "../../app/store";
import { focusSession as focusIpc, type FocusRequest, type FocusStatus } from "../../shared/ipc";
import type { Session } from "../web/sessions";

/**
 * A focus session: for a set time only the sites the reader allowed may open, on this device.
 * Rust owns the state and refuses the navigations itself (`focus_session.rs`); the shell mirrors
 * the timer and covers the pages that must not show, through the same native block as limits.
 */
export const NO_FOCUS: FocusStatus = {
  active: false,
  remainingSeconds: 0,
  noEarlyExit: false,
  allowedSites: [],
};

export const MIN_MINUTES = 1;
export const MAX_MINUTES = 1440;
export const MAX_SITES = 50;

const NONE: ReadonlySet<string> = new Set();

interface FocusSessionStore {
  status: FocusStatus;
  /** When `status` was read, so the countdown can run without asking Rust every second. */
  readAt: number;
  loaded: boolean;
  /** Ids of the sessions whose address the running focus session does not allow. */
  blocked: ReadonlySet<string>;
}

export const useFocusSession = create<FocusSessionStore>(() => ({
  status: NO_FOCUS,
  readAt: Date.now(),
  loaded: false,
  blocked: NONE,
}));

let expiry: ReturnType<typeof setTimeout> | undefined;

function adopt(status: FocusStatus): FocusStatus {
  useFocusSession.setState({ status, readAt: Date.now(), loaded: true });
  clearTimeout(expiry);
  if (status.active) {
    expiry = setTimeout(
      () => {
        focusSession
          .load()
          .catch((error: unknown) => useApp.getState().reportError(appError(error)));
      },
      status.remainingSeconds * 1000 + 500,
    );
  }
  return status;
}

export const focusSession = {
  load: async () => adopt(await focusIpc.get()),
  start: async (request: FocusRequest) => adopt(await focusIpc.start(request)),
  end: async () => adopt(await focusIpc.end()),
};

/** The address Rust checks: a pinned domain without a scheme is read as https. */
export function addressOf(session: Session): string {
  const address = session.url ?? session.openedUrl;
  return address.includes("://") ? address : `https://${address}`;
}

/**
 * The sessions a running focus session does not allow, recomputed when the sessions or the
 * focus status change. Nothing is blocked while no focus session runs.
 */
export function useFocusBlocks(sessions: readonly Session[]): ReadonlySet<string> {
  const status = useFocusSession((state) => state.status);
  const blocked = useFocusSession((state) => state.blocked);
  useEffect(() => {
    if (!status.active) {
      if (useFocusSession.getState().blocked !== NONE) useFocusSession.setState({ blocked: NONE });
      return;
    }
    let current = true;
    void Promise.all(
      sessions.map(async (session) =>
        (await focusIpc.permits(addressOf(session))) ? null : session.id,
      ),
    )
      .then((ids) => {
        if (!current) return;
        const refused = ids.filter((id): id is string => id !== null);
        useFocusSession.setState({ blocked: refused.length === 0 ? NONE : new Set(refused) });
      })
      .catch((error: unknown) => useApp.getState().reportError(appError(error)));
    return () => {
      current = false;
    };
  }, [status, sessions]);
  return blocked;
}

/** Seconds left at `now`, counted down from when `status` was read; never negative. */
export function remainingAt(status: FocusStatus, readAt: number, now: number): number {
  return Math.max(0, status.remainingSeconds - Math.floor((now - readAt) / 1000));
}

export function durationSeconds(minutes: number): number {
  return Math.round(minutes * 60);
}

export function validMinutes(minutes: number): boolean {
  return Number.isInteger(minutes) && minutes >= MIN_MINUTES && minutes <= MAX_MINUTES;
}

/** Sites typed separated by commas, spaces or lines: trimmed, lowercased, de-duplicated. */
export function parseSites(text: string): string[] {
  const sites = text
    .split(/[\s,]+/)
    .map((site) => site.trim().toLowerCase())
    .filter((site) => site !== "");
  return [...new Set(sites)];
}
