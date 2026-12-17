import { create } from "zustand";
import { pageTools, type PageAuditReport } from "../../shared/ipc";

export type AuditStatus = "idle" | "running" | "done" | "error";

interface AuditState {
  /** The panel is on screen. */
  open: boolean;
  status: AuditStatus;
  /** The last completed measurement; kept while a new one runs. */
  report: PageAuditReport | null;
  /** The text of the last failure. */
  error: string | null;
  /** The selector currently outlined on the page, if any. */
  highlighted: string | null;
  /** Opens the panel and measures the page in front. */
  openPanel: () => void;
  /** Measures the page in front again. */
  run: () => Promise<void>;
  /** Outlines one finding's element; the same selector again, or an unknown one, takes the outline down. */
  highlight: (selector: string) => Promise<void>;
  /** Takes the panel and the outline down. */
  closePanel: () => void;
}

/** Each request carries its number, so a slow answer to an older one cannot overwrite a newer. */
let latest = 0;

const initial = {
  open: false,
  status: "idle" as AuditStatus,
  report: null,
  error: null,
  highlighted: null,
};

export const useAudit = create<AuditState>((set, get) => ({
  ...initial,

  openPanel: () => {
    set({ open: true });
    void get().run();
  },

  run: async () => {
    const mine = ++latest;
    set({ status: "running", error: null, highlighted: null });
    void pageTools.auditHighlight("").catch(() => {});
    try {
      const report = await pageTools.audit();
      if (mine === latest) set({ report, status: "done" });
    } catch (error) {
      if (mine === latest) set({ status: "error", error: String(error) });
    }
  },

  highlight: async (selector) => {
    if (get().highlighted === selector) {
      set({ highlighted: null });
      await pageTools.auditHighlight("").catch(() => {});
      return;
    }
    const mine = ++latest;
    try {
      const state = await pageTools.auditHighlight(selector);
      if (mine === latest) set({ highlighted: state === "shown" ? selector : null });
    } catch (error) {
      if (mine === latest) set({ highlighted: null, error: String(error) });
    }
  },

  closePanel: () => {
    latest += 1;
    if (get().open) void pageTools.auditHighlight("").catch(() => {});
    set(initial);
  },
}));
