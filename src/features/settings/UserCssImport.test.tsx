// @vitest-environment jsdom
import { act, createElement, useState } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { PreparedUserCss } from "../../shared/ipc";
import { UserCssAssistantPanel } from "./UserCssImport";

vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));

const prepared: PreparedUserCss = {
  id: "preview-1",
  providerName: "Fixture",
  model: "mock",
  chars: 18,
  tokenEstimate: 3,
  payload: 'SYSTEM MESSAGE\nFixed prompt\n\nUSER MESSAGE\n{"userCss":"redacted CSS"}',
};
const send = vi.fn();
const cancel = vi.fn();
let host: HTMLDivElement;
let root: Root;

function Harness() {
  const [consent, setConsent] = useState(false);
  return createElement(UserCssAssistantPanel, {
    prepared,
    consent,
    busy: false,
    onConsentChange: setConsent,
    onSend: send,
    onCancel: cancel,
  });
}

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  send.mockClear();
  cancel.mockClear();
});

afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
});

describe("UserCSS assistant consent", () => {
  it("previews the exact payload and disables sending until consent", async () => {
    await act(async () => root.render(createElement(Harness)));
    expect(host.querySelector("pre")?.textContent).toBe(prepared.payload);
    const sendButton = [...host.querySelectorAll("button")].find(
      (button) => button.textContent === "usercss.assistantSend",
    );
    expect(sendButton?.disabled).toBe(true);

    const consent = host.querySelector<HTMLInputElement>('input[type="checkbox"]');
    expect(consent).not.toBeNull();
    await act(async () => consent?.click());
    expect(sendButton?.disabled).toBe(false);
    await act(async () => sendButton?.click());
    expect(send).toHaveBeenCalledOnce();
    expect(cancel).not.toHaveBeenCalled();
  });
});
