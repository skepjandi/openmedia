(function (request) {
  "use strict";

  var FIELD_TYPES = ["", "text", "search", "email", "url", "tel", "password"];
  var SENSITIVE_TYPE = /^password$/i;
  var SENSITIVE_HINT = /pass|otp|one-time|cvc|cvv|card|ssn|pin\b|cc-|current-password|new-password/i;

  function editingHost(el) {
    if (!el || el.disabled || el.readOnly) return null;
    if (el.tagName === "TEXTAREA") return el;
    if (el.tagName === "INPUT") {
      var type = (el.getAttribute("type") || "").toLowerCase();
      return FIELD_TYPES.indexOf(type) === -1 ? null : el;
    }
    if (!el.isContentEditable) return null;
    var host = el;
    while (host.parentElement && host.parentElement.isContentEditable) {
      host = host.parentElement;
    }
    return host;
  }

  function isSensitive(el) {
    var type = el.getAttribute("type") || "";
    var hints = [
      el.getAttribute("autocomplete"),
      el.getAttribute("name"),
      el.getAttribute("aria-label"),
      el.id,
    ].join(" ");
    return SENSITIVE_TYPE.test(type) || SENSITIVE_HINT.test(hints);
  }

  function isControl(el) {
    return el.tagName === "INPUT" || el.tagName === "TEXTAREA";
  }

  function textOf(el) {
    if (isControl(el)) return el.value;
    return typeof el.innerText === "string" ? el.innerText : el.textContent;
  }

  function normalize(text) {
    return text.replace(/\r\n?/g, "\n").replace(/\n+$/, "");
  }

  function controlSelection(field) {
    var start = field.selectionStart;
    var end = field.selectionEnd;
    if (start == null || end == null || start === end) return null;
    return { start: start, end: end, text: field.value.slice(start, end) };
  }

  function pageSelection(host) {
    var selection = window.getSelection ? window.getSelection() : null;
    if (!selection || selection.rangeCount === 0 || selection.isCollapsed) return null;
    if (host && !host.contains(selection.anchorNode)) return null;
    return selection.toString();
  }

  function nonBlank(text) {
    return text != null && text.trim() !== "";
  }

  function read() {
    var host = editingHost(document.activeElement);
    if (host) {
      var selected = isControl(host)
        ? (controlSelection(host) || {}).text
        : pageSelection(host);
      var scope = nonBlank(selected) ? "selection" : "field";
      var text = nonBlank(selected) ? selected : textOf(host);
      if (nonBlank(text)) {
        return {
          origin: location.origin,
          scope: scope,
          editable: true,
          sensitive: isSensitive(host),
          text: text,
        };
      }
    }
    var page = pageSelection(null);
    if (!nonBlank(page)) return null;
    return {
      origin: location.origin,
      scope: "selection",
      editable: false,
      sensitive: false,
      text: page,
    };
  }

  function setControlValue(field, value) {
    var descriptor = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(field), "value");
    if (descriptor && descriptor.set) {
      descriptor.set.call(field, value);
    } else {
      field.value = value;
    }
    field.dispatchEvent(new Event("input", { bubbles: true }));
    field.dispatchEvent(new Event("change", { bubbles: true }));
  }

  function writeControl(field, plan) {
    var range = plan.scope === "selection" ? controlSelection(field) : null;
    var unchanged =
      plan.scope === "selection" ? range !== null && range.text === plan.original : field.value === plan.original;
    if (!unchanged) return "changed";
    var result = field.tagName === "INPUT" ? plan.result.replace(/\r?\n/g, " ") : plan.result;
    var expected =
      plan.scope === "field"
        ? result
        : field.value.slice(0, range.start) + result + field.value.slice(range.end);
    field.focus();
    if (plan.scope === "field") field.select();
    if (typeof document.execCommand === "function") {
      document.execCommand("insertText", false, result);
    }
    if (field.value !== expected) setControlValue(field, expected);
    return field.value === expected ? "written" : "unsupported";
  }

  function fragmentOf(text) {
    var fragment = document.createDocumentFragment();
    text.split("\n").forEach(function (line, index) {
      if (index > 0) fragment.appendChild(document.createElement("br"));
      fragment.appendChild(document.createTextNode(line));
    });
    return fragment;
  }

  function selectAllIn(host) {
    var selection = window.getSelection();
    var all = document.createRange();
    all.selectNodeContents(host);
    selection.removeAllRanges();
    selection.addRange(all);
  }

  function replaceByDom(host, plan) {
    if (plan.scope === "field") {
      while (host.firstChild) host.removeChild(host.firstChild);
      host.appendChild(fragmentOf(plan.result));
    } else {
      var selection = window.getSelection();
      if (selection.rangeCount === 0) return;
      var current = selection.getRangeAt(0);
      current.deleteContents();
      current.insertNode(fragmentOf(plan.result));
    }
    host.dispatchEvent(new Event("input", { bubbles: true }));
  }

  function writeEditable(host, plan) {
    if (plan.scope === "selection") {
      if (pageSelection(host) !== plan.original) return "changed";
    } else {
      if (textOf(host) !== plan.original) return "changed";
      selectAllIn(host);
    }
    host.focus();
    if (typeof document.execCommand === "function") {
      document.execCommand("insertText", false, plan.result);
    }
    var wanted = normalize(plan.result);
    if (!landed(host, plan, wanted)) {
      replaceByDom(host, plan);
    }
    return landed(host, plan, wanted) ? "written" : "unsupported";
  }

  function landed(host, plan, wanted) {
    var after = normalize(textOf(host));
    return plan.scope === "field" ? after === wanted : after.indexOf(wanted) !== -1;
  }

  function write(plan) {
    var host = editingHost(document.activeElement);
    if (!host || location.origin !== plan.origin) return { outcome: "moved" };
    if (isSensitive(host)) return { outcome: "unsupported" };
    var outcome = isControl(host) ? writeControl(host, plan) : writeEditable(host, plan);
    return { outcome: outcome };
  }

  if (request.mode === "write") return write(request.plan);
  return read();
})
