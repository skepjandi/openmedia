import React from "react";
import ReactDOM from "react-dom/client";
import { loadMessages } from "./i18n/catalog";
import { detectLocale } from "./i18n/locales";
import { prefetchStartup } from "./shared/ipc";
import { fitScreensAboveKeyboard } from "./shared/keyboardFit";
import { isAndroid, isIos, isStorelessDesktop } from "./shared/platform";
import { followSystemTextSize } from "./shared/textSize";
import { App } from "./app/App";
import { TITLE_BAR_SIZE } from "./features/desktop/titleBar";
import "./index.css";

// The saved state is on its way while React renders; `App` claims it when it mounts.
prefetchStartup();
void loadMessages(detectLocale());

if (isAndroid()) document.documentElement.dataset.platform = "android";
else if (isStorelessDesktop()) {
  document.documentElement.dataset.platform = "desktop";
  // Everything the shell lays out below the status bar on a phone starts below the title bar here.
  document.documentElement.style.setProperty("--safe-top", `${TITLE_BAR_SIZE}px`);
  if (/Linux/.test(navigator.userAgent)) document.documentElement.dataset.linux = "true";
}

if (isIos()) {
  fitScreensAboveKeyboard();
  followSystemTextSize();
}

const root = document.getElementById("root");
if (!root) throw new Error("missing #root");

ReactDOM.createRoot(root).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
