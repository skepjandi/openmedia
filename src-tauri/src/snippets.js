(function (request) {
  "use strict";

  const TEXT_TYPES = new Set(["text", "search", "tel"]);
  const BLOCKED_AUTOCOMPLETE = /\b(one-time-code|current-password|new-password|cc-[a-z-]+)\b/i;
  const BLOCKED_NAME = /card|cvc|cvv|otp|one-?time|totp/i;
  const VARIABLE = /\{(date|time|cursor)\}/g;
  const TEXT_NODE = 3;
  let inserting = false;

  function pad(value) {
    return String(value).padStart(2, "0");
  }

  function resolve(template, now) {
    let text = "";
    let cursor = null;
    let last = 0;
    for (const match of template.matchAll(VARIABLE)) {
      text += template.slice(last, match.index);
      last = match.index + match[0].length;
      if (match[1] === "cursor") {
        if (cursor === null) cursor = text.length;
      } else if (match[1] === "date") {
        text += `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
      } else {
        text += `${pad(now.getHours())}:${pad(now.getMinutes())}`;
      }
    }
    text += template.slice(last);
    return { text, cursor: cursor ?? text.length };
  }

  function blocked(el) {
    return (
      BLOCKED_AUTOCOMPLETE.test(el.getAttribute("autocomplete") || "") ||
      BLOCKED_NAME.test(`${el.getAttribute("name") || ""} ${el.id || ""}`)
    );
  }

  function field(node) {
    if (!node || node.nodeType !== 1) return null;
    const host = node.closest("[contenteditable]");
    if (host) {
      if ((host.getAttribute("contenteditable") || "").toLowerCase() === "false") return null;
      return blocked(host) ? null : { rich: true, el: host };
    }
    if (node.tagName === "INPUT") {
      if (!TEXT_TYPES.has((node.getAttribute("type") || "text").toLowerCase())) return null;
    } else if (node.tagName !== "TEXTAREA") {
      return null;
    }
    return node.disabled || node.readOnly || blocked(node) ? null : { rich: false, el: node };
  }

  function currentRange() {
    const selection = window.getSelection();
    return selection && selection.rangeCount > 0 ? selection.getRangeAt(0) : null;
  }

  function textBeforeCaret(f) {
    if (!f.rich) {
      const el = f.el;
      if (el.selectionStart === null || el.selectionStart !== el.selectionEnd) return null;
      return el.value.slice(0, el.selectionStart);
    }
    const range = currentRange();
    if (!range || !range.collapsed || range.startContainer.nodeType !== TEXT_NODE) return null;
    return range.startContainer.data.slice(0, range.startOffset);
  }

  function matchTrigger(before, triggers) {
    let found = null;
    for (const entry of triggers) {
      if (!before.endsWith(entry.trigger)) continue;
      const start = before.length - entry.trigger.length;
      if (start > 0 && !/\s/.test(before[start - 1])) continue;
      if (!found || entry.trigger.length > found.trigger.length) found = entry;
    }
    return found;
  }

  function execInsert(text) {
    return typeof document.execCommand === "function" && document.execCommand("insertText", false, text);
  }

  function insertValue(el, removeBefore, text, cursor) {
    const end = el.selectionEnd;
    const start = end - removeBefore;
    el.setSelectionRange(start, end);
    if (!execInsert(text)) {
      el.setRangeText(text, start, end, "end");
      el.dispatchEvent(new Event("input", { bubbles: true }));
    }
    el.setSelectionRange(start + cursor, start + cursor);
  }

  function insertRich(el, removeBefore, text, cursor) {
    const selection = window.getSelection();
    const current = currentRange();
    if (!selection || !current || !el.contains(current.startContainer)) return false;
    const range = current.cloneRange();
    if (removeBefore > 0) range.setStart(range.startContainer, range.startOffset - removeBefore);
    selection.removeAllRanges();
    selection.addRange(range);
    if (execInsert(text)) {
      if (typeof selection.modify === "function") {
        const back = Array.from(text.slice(cursor)).length;
        for (let step = 0; step < back; step++) selection.modify("move", "backward", "character");
      }
      return true;
    }
    range.deleteContents();
    const node = document.createTextNode(text);
    range.insertNode(node);
    const caret = document.createRange();
    caret.setStart(node, cursor);
    caret.collapse(true);
    selection.removeAllRanges();
    selection.addRange(caret);
    el.dispatchEvent(new Event("input", { bubbles: true }));
    return true;
  }

  function insert(f, removeBefore, text, cursor) {
    inserting = true;
    try {
      if (f.rich) return insertRich(f.el, removeBefore, text, cursor);
      insertValue(f.el, removeBefore, text, cursor);
      return true;
    } finally {
      inserting = false;
    }
  }

  function onInput(event) {
    if (inserting || event.isComposing || event.inputType !== "insertText") return;
    const f = field(event.target);
    if (!f) return;
    const before = textBeforeCaret(f);
    if (before === null) return;
    const hit = matchTrigger(before, request.triggers);
    if (!hit) return;
    const { text, cursor } = resolve(hit.text, new Date());
    insert(f, hit.trigger.length, text, cursor);
  }

  if (request.mode === "insert") {
    if (location.origin !== request.origin) return { inserted: false };
    const f = field(document.activeElement);
    if (!f) return { inserted: false };
    const { text, cursor } = resolve(request.text, new Date());
    return { inserted: insert(f, 0, text, cursor) };
  }
  if (window.top !== window) return undefined;
  const enabled = Object.prototype.hasOwnProperty.call(request.sites, location.hostname)
    ? request.sites[location.hostname]
    : request.global;
  if (enabled) document.addEventListener("input", onInput, true);
  return undefined;
})
