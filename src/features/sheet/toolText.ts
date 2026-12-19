import type { MessageKey } from "../../i18n/messages";
import type { SheetTool } from "../../shared/sheetTools";

/** The name each sheet tool goes by in the sheet. */
export const SHEET_TOOL_LABELS: Record<SheetTool, MessageKey> = {
  find: "pageTools.find",
  pickElement: "pageTools.pickElement",
  audit: "pageTools.audit",
  reader: "pageTools.reader",
  saveOffline: "pageTools.saveOffline",
  savedPages: "pageTools.savedPages",
  snippets: "pageTools.snippets",
  qrCode: "pageTools.qrCode",
  rewrite: "pageTools.rewrite",
  pageTranslate: "pageTools.pageTranslate",
  share: "pageTools.share",
  saveMedia: "pageTools.saveMedia",
  saveImage: "pageTools.saveImage",
  saveFullPage: "pageTools.saveFullPage",
  myDetails: "pageTools.myDetails",
  fill: "pageTools.fill",
  desktop: "pageTools.desktopSite",
  clearData: "pageTools.clearData",
};

/** What each sheet tool does, in a sentence or two. */
export const SHEET_TOOL_HELP: Record<SheetTool, MessageKey> = {
  find: "help.tool.find",
  pickElement: "help.tool.pickElement",
  audit: "help.tool.audit",
  reader: "help.tool.reader",
  saveOffline: "help.tool.saveOffline",
  savedPages: "help.tool.savedPages",
  snippets: "help.tool.snippets",
  qrCode: "help.tool.qrCode",
  rewrite: "help.tool.rewrite",
  pageTranslate: "help.tool.pageTranslate",
  share: "help.tool.share",
  saveMedia: "help.tool.saveMedia",
  saveImage: "help.tool.saveImage",
  saveFullPage: "help.tool.saveFullPage",
  myDetails: "help.tool.myDetails",
  fill: "help.tool.fill",
  desktop: "help.tool.desktop",
  clearData: "help.tool.clearData",
};
