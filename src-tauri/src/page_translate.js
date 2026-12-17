(function (request) {
  // Page translation's in-page half. Rust evaluates this in the isolated world with one request:
  // { op: "scan", dirtyOnly } collects visible text the page has not translated yet,
  // { op: "apply", url, mode, items: [{ text, translation }] } writes translations in,
  // { op: "restore" } puts every original back. Page state lives under one symbol on the window.
  var KEY = Symbol.for("openmedia.pageTranslate");
  var MARK = "openmedia-translation";
  var MAX_UNIT_CHARS = 1000;
  var MAX_UNITS = 400;
  var MAX_SCAN_CHARS = 30000;
  var MAX_NODES = 5000;
  var SKIP_TAGS = {
    SCRIPT: 1, STYLE: 1, NOSCRIPT: 1, TEXTAREA: 1, INPUT: 1, SELECT: 1, OPTION: 1, CODE: 1,
    PRE: 1, KBD: 1, SAMP: 1, SVG: 1, MATH: 1, CANVAS: 1, IFRAME: 1, TEMPLATE: 1, OBJECT: 1
  };

  var state = window[KEY];
  if (!state) {
    state = window[KEY] = {
      records: [],
      tracked: new WeakMap(),
      pending: [],
      dirty: true,
      observer: null
    };
  }

  function skipped(element) {
    for (var e = element; e && e.nodeType === 1; e = e.parentElement) {
      if (SKIP_TAGS[e.tagName] || e.getAttribute("translate") === "no" ||
          e.classList.contains("notranslate") || e.classList.contains(MARK) ||
          e.isContentEditable) {
        return true;
      }
    }
    return false;
  }

  function shown(element) {
    if (element.getClientRects().length === 0) return false;
    return getComputedStyle(element).visibility !== "hidden";
  }

  function collect(root) {
    var units = new Map();
    var chars = 0;
    var visited = 0;
    var walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    for (var node = walker.nextNode(); node; node = walker.nextNode()) {
      if (++visited > MAX_NODES) break;
      if (state.tracked.has(node)) continue;
      var text = node.data.trim();
      if (text.length === 0 || text.length > MAX_UNIT_CHARS || !/\p{L}/u.test(text)) continue;
      var parent = node.parentElement;
      if (!parent || skipped(parent) || !shown(parent)) continue;
      var unit = units.get(text);
      if (!unit) {
        if (units.size >= MAX_UNITS || chars + text.length > MAX_SCAN_CHARS) break;
        chars += text.length;
        unit = { text: text, tag: parent.tagName.toLowerCase(), nodes: [] };
        units.set(text, unit);
      }
      unit.nodes.push(node);
    }
    return Array.from(units.values());
  }

  function watch() {
    if (state.observer || typeof MutationObserver === "undefined") return;
    state.observer = new MutationObserver(function () { state.dirty = true; });
    state.observer.observe(document.body || document.documentElement, {
      childList: true, subtree: true, characterData: true
    });
  }

  function restore() {
    var restored = 0;
    state.records.forEach(function (record) {
      if (record.span) {
        record.span.remove();
        restored += 1;
      } else if (record.node.isConnected && record.node.data === record.written) {
        record.node.data = record.original;
        restored += 1;
      }
    });
    state.records = [];
    state.tracked = new WeakMap();
    state.pending = [];
    state.dirty = true;
    if (state.observer) {
      state.observer.disconnect();
      state.observer = null;
    }
    return { restored: restored };
  }

  function scan(request) {
    if (request.dirtyOnly && !state.dirty) return { url: location.href, units: [] };
    state.dirty = false;
    state.pending = collect(document.body || document.documentElement);
    return {
      url: location.href,
      units: state.pending.map(function (unit) { return { text: unit.text, tag: unit.tag }; })
    };
  }

  function apply(request) {
    if (location.href !== request.url) return { applied: 0, moved: true };
    var byText = new Map(state.pending.map(function (unit) { return [unit.text, unit]; }));
    var applied = 0;
    request.items.forEach(function (item) {
      var unit = byText.get(item.text);
      if (!unit) return;
      unit.nodes.forEach(function (node) {
        if (!node.isConnected || state.tracked.has(node) || node.data.trim() !== unit.text) return;
        var record = { node: node, original: node.data, written: null, span: null };
        if (request.mode === "replace") {
          var lead = node.data.match(/^\s*/)[0];
          var trail = node.data.match(/\s*$/)[0];
          record.written = lead + item.translation + trail;
          node.data = record.written;
        } else {
          var span = document.createElement("span");
          span.className = MARK;
          span.dir = "auto";
          span.style.display = "block";
          span.textContent = item.translation;
          node.parentNode.insertBefore(span, node.nextSibling);
          record.span = span;
        }
        state.tracked.set(node, true);
        state.records.push(record);
        applied += 1;
      });
    });
    state.pending = [];
    watch();
    return { applied: applied, moved: false };
  }

  function run(request) {
    if (request.op === "scan") return scan(request);
    if (request.op === "apply") return apply(request);
    return restore();
  }

  return JSON.stringify(run(request));
})
