(function (request) {
  "use strict";

  const TEXT_TYPES = new Set(["text", "search", "tel"]);
  const BLOCKED_AUTOCOMPLETE = /\b(one-time-code|current-password|new-password|cc-[a-z-]+)\b/i;
  const BLOCKED_NAME = /card|cvc|cvv|otp|one-?time|totp/i;
  const VARIABLE = /\{(date|time|cursor)\}/g;
  const TEXT_NODE = 3;
  // The text field focused last, kept for an insert that comes after the keyboard was closed. The
  // iOS plugin keeps the same record in the isolated world, which is the one its insert runs in.
  const LAST_FIELD = Symbol.for("openmedia.lastField");
  const RECORDED =
    'textarea,[contenteditable]:not([contenteditable="false"]),input:not([type]),' +
    'input[type="text" i],input[type="search" i],input[type="tel" i]';
  // Input types nobody types in: focus on one does not mean the reader is in another field.
  const NOT_TYPED = /^(button|checkbox|color|file|image|radio|range|reset|submit)$/;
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
    return node.matches(":disabled") || node.readOnly || blocked(node)
      ? null
      : { rich: false, el: node };
  }

  function rendered(el) {
    for (let node = el; node; node = node.parentElement || node.getRootNode().host) {
      if (node.hidden || node.inert || getComputedStyle(node).display === "none") return false;
    }
    return getComputedStyle(el).visibility !== "hidden";
  }

  /** Whether the focus is where the reader types, or may be typing out of this script's sight. */
  function typing(el) {
    if (!el) return false;
    if (el.tagName === "INPUT") return !NOT_TYPED.test(el.type);
    return (
      el.tagName === "TEXTAREA" ||
      el.tagName === "IFRAME" ||
      !!el.shadowRoot ||
      !!el.closest('[contenteditable]:not([contenteditable="false"])')
    );
  }

  /** The focused field, or, with nothing being typed in, the one focused last if it still serves. */
  function target() {
    const focused = document.activeElement;
    const now = field(focused);
    if (now || typing(focused)) return now;
    const last = document[LAST_FIELD];
    if (!last || !last.el.isConnected || last.path !== location.pathname) return null;
    const f = field(last.el);
    return f && rendered(f.el) ? { ...f, range: last.range } : null;
  }

  // Focuses a field the reader had left, its caret where it was (an input keeps its own).
  function restore(f) {
    f.el.focus({ preventScroll: true });
    const selection = window.getSelection();
    if (!f.rich || !selection) return;
    let range = f.range;
    if (!range || !f.el.contains(range.startContainer)) {
      range = document.createRange();
      range.selectNodeContents(f.el);
      range.collapse(false);
    }
    selection.removeAllRanges();
    selection.addRange(range);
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
    // `execCommand` writes where the focus is, which has to be this field.
    if (document.activeElement !== el || !execInsert(text)) {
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

  function record(event) {
    const el = event.target;
    if (el && el.nodeType === 1 && el.matches(RECORDED)) {
      document[LAST_FIELD] = { el, path: location.pathname, range: null };
    }
  }

  function recordCaret(event) {
    const last = document[LAST_FIELD];
    const range = currentRange();
    if (last && last.el === event.target && range && last.el.contains(range.startContainer)) {
      last.range = range.cloneRange();
    }
  }

  function forget() {
    delete document[LAST_FIELD];
  }

  if (request.mode === "insert") {
    if (location.origin !== request.origin) return { inserted: false };
    const f = target();
    if (!f) return { inserted: false };
    if (!f.el.contains(document.activeElement)) restore(f);
    const { text, cursor } = resolve(request.text, new Date());
    return { inserted: insert(f, 0, text, cursor) };
  }
  if (window.top !== window) return undefined;
  document.addEventListener("focusin", record, true);
  document.addEventListener("focusout", recordCaret, true);
  window.addEventListener("pagehide", forget);
  const enabled = Object.prototype.hasOwnProperty.call(request.sites, location.hostname)
    ? request.sites[location.hostname]
    : request.global;
  if (enabled) document.addEventListener("input", onInput, true);
  return undefined;
})
