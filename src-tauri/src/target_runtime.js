(function targetRuntime(rules) {
  var stateKey = Symbol.for("openmedia.targetRuntime");
  var prior = window[stateKey];
  if (prior) prior.stop();

  var maxMatches = 500;
  var maxWork = 10000;
  var maxNodesPerScope = 1000;
  var maxQueuedNodes = 1000;
  var wordPattern;
  try {
    wordPattern = new RegExp("[\\p{L}\\p{N}\\p{M}]+", "gu");
  } catch (_) {
    wordPattern = /[A-Za-z0-9]+/g;
  }
  var counters = rules.map(function () { return 0; });
  var maxKeyChars = 200;
  var maxLabelChars = 80;
  var blocks = rules.map(function (rule) {
    if (!rule.block) return null;
    return {
      recipe: rule.block.recipe,
      rule: rule.block.rule,
      key: rule.block.key,
      blocked: new Set(rule.block.blocked || []),
      allowed: new Set(rule.block.allowed || [])
    };
  });
  var muteTokens = rules.map(function (rule) {
    return (rule.muteWords || []).map(function (word) {
      return wordTokens(word);
    }).filter(function (tokens) { return tokens.length > 0; });
  });
  var active = true;
  var scheduled = false;
  var queued = new Set();
  var marked = [];
  var recorded = new WeakSet();
  var token = Math.random().toString(36).slice(2);
  var attr = "data-om-target-" + token;
  var style = document.createElement("style");
  style.setAttribute("data-openmedia-target", "");
  style.textContent = rules.map(function (rule, i) {
    var declarations = Object.keys(rule.declarations).map(function (property) {
      return property + ":" + rule.declarations[property] + " !important;";
    }).join("");
    return revealCss(rule.reveal, "[" + attr + "~=\"" + i + "\"]", declarations);
  }).join("\n");
  (document.head || document.documentElement).appendChild(style);

  function revealCss(reveal, selector, declarations) {
    var block = "{" + declarations + "}";
    if (reveal === "hover") {
      return "@media (hover: hover){:is(" + selector + "):not(:hover):not(:focus-within)" + block + "}" +
        "@media not all and (hover: hover){:is(" + selector + "):not(:active)" + block + "}";
    }
    if (reveal === "press") return ":is(" + selector + "):not(:active)" + block;
    return selector + block;
  }

  function valueMatches(actual, predicate, caseInsensitive) {
    if (!predicate) return true;
    var source = String(actual || "").replace(/\s+/g, " ").trim();
    var expected = String(predicate.equals !== undefined ? predicate.equals : predicate.contains).replace(/\s+/g, " ").trim();
    if (caseInsensitive) {
      source = source.toLowerCase();
      expected = expected.toLowerCase();
    }
    return predicate.equals !== undefined ? source === expected : source.indexOf(expected) !== -1;
  }
  function implicitRole(el) {
    var tag = el.localName;
    if (tag === "a" && el.hasAttribute("href")) return "link";
    if (tag === "button") return "button";
    if (tag === "nav") return "navigation";
    if (tag === "main") return "main";
    if (tag === "aside") return "complementary";
    if (tag === "header") return "banner";
    if (tag === "footer") return "contentinfo";
    if (tag === "form") return "form";
    if (tag === "select") return "combobox";
    if (tag === "textarea") return "textbox";
    if (tag === "input") {
      var type = (el.getAttribute("type") || "text").toLowerCase();
      return type === "button" || type === "submit" ? "button" : type === "checkbox" ? "checkbox" : type === "radio" ? "radio" : "textbox";
    }
    if (/^h[1-6]$/.test(tag)) return "heading";
    if (tag === "img") return "img";
    return "";
  }
  function matches(el, target, budget, depth) {
    if (!active || budget.left-- <= 0 || depth > 4 || !el || el.nodeType !== 1) return false;
    try {
      if (el.matches("html, body") || !el.matches(target.css)) return false;
    } catch (_) {
      return false;
    }
    if (target.anyOf && target.anyOf.length) {
      for (var a = 0; a < target.anyOf.length; a++) {
        if (matches(el, target.anyOf[a], budget, depth + 1)) return true;
      }
      return false;
    }
    if (target.ariaLabel && !valueMatches(el.getAttribute("aria-label"), target.ariaLabel, true)) return false;
    if (target.role && ((el.getAttribute("role") || implicitRole(el)).split(/\s+/)[0]) !== target.role) return false;
    if (target.href) {
      var href = el.getAttribute("href");
      if (href === null) return false;
      try { href = new URL(href, location.href).pathname; } catch (_) { return false; }
      if (!valueMatches(href, target.href, false)) return false;
    }
    if (target.text) {
      var text = typeof el.innerText === "string" ? el.innerText : el.textContent || "";
      if (!valueMatches(text.slice(0, 512), target.text, true)) return false;
    }
    if (target.has && !within(el, target.has, budget, depth + 1)) return false;
    return true;
  }
  function within(parent, target, budget, depth) {
    var walker = document.createTreeWalker(parent, NodeFilter.SHOW_ELEMENT);
    var visited = 0;
    var node;
    while ((node = walker.nextNode()) && visited++ < maxNodesPerScope && budget.left > 0) {
      if (matches(node, target, budget, depth)) return true;
    }
    return false;
  }
  function targetElement(candidate, target, budget) {
    if (!target.closest) return candidate;
    var ancestor = candidate;
    var visited = 0;
    try {
      while (ancestor && visited++ < maxNodesPerScope && budget.left-- > 0) {
        if (ancestor.matches(target.closest))
          return ancestor.matches("html, body") ? null : ancestor;
        ancestor = ancestor.parentElement;
      }
    } catch (_) {
      return null;
    }
    return null;
  }
  function wordTokens(value) {
    var text = String(value || "");
    try {
      if (typeof text.normalize === "function") text = text.normalize("NFKC");
      return text.toLowerCase().match(wordPattern) || [];
    } catch (_) {
      return [];
    }
  }
  function muteWordsMatch(el, index, budget) {
    var phrases = muteTokens[index];
    if (!phrases || !phrases.length) return true;
    var text = typeof el.innerText === "string" ? el.innerText : el.textContent || "";
    var words = wordTokens(text.slice(0, 512));
    budget.left -= words.length * phrases.length;
    if (budget.left < 0) return false;
    for (var p = 0; p < phrases.length; p++) {
      var phrase = phrases[p];
      for (var i = 0; i <= words.length - phrase.length; i++) {
        var found = true;
        for (var j = 0; j < phrase.length; j++) {
          if (words[i + j] !== phrase[j]) {
            found = false;
            break;
          }
        }
        if (found) return true;
      }
    }
    return false;
  }
  // The element that holds an account's key: the item itself, or the one its key selector finds.
  function keySource(el, spec, budget) {
    if (!spec.css) return el;
    budget.left--;
    try {
      return el.querySelector(spec.css);
    } catch (_) {
      return null;
    }
  }
  // A stable key for the account an item belongs to, read from a same-site link path or a data
  // attribute. Null when the item has no key; the key is what a block list stores.
  function keyOf(el, spec, budget) {
    var source = keySource(el, spec, budget);
    if (!source) return null;
    var value;
    if (spec.attr === "href") {
      var href = source.getAttribute("href");
      if (href === null) return null;
      var url;
      try {
        url = new URL(href, location.href);
      } catch (_) {
        return null;
      }
      if (url.origin !== location.origin) return null;
      var parts = url.pathname.split("/").filter(Boolean);
      var count = spec.segments || 1;
      if (parts.length < count) return null;
      value = "/" + parts.slice(0, count).join("/");
    } else {
      value = source.getAttribute(spec.attr);
      if (value === null) return null;
      value = value.replace(/\s+/g, " ").trim();
    }
    return value && value.length <= maxKeyChars ? value : null;
  }
  // What the picker shows for an account: its visible name, or the key when none is read.
  function labelOf(el, spec, key) {
    if (!spec.css) return key;
    var source;
    try {
      source = el.querySelector(spec.css);
    } catch (_) {
      return key;
    }
    var text = source ? (typeof source.innerText === "string" ? source.innerText : source.textContent || "") : "";
    text = text.replace(/\s+/g, " ").trim().slice(0, maxLabelChars);
    return text || key;
  }
  function blockMatch(el, index, budget) {
    var block = blocks[index];
    if (!block) return true;
    var key = keyOf(el, block.key, budget);
    if (key === null || block.allowed.has(key)) return false;
    return block.blocked.has(key);
  }
  // The account the element belongs to, for a picker action: the first block rule whose item
  // is the element or one of its ancestors and has a key, with how many items on the page share it.
  function accountOf(el) {
    if (!active || !el || el.nodeType !== 1) return null;
    var budget = { left: maxWork };
    var node = el;
    for (var depth = 0; node && depth < maxNodesPerScope && budget.left > 0; depth++) {
      for (var r = 0; r < rules.length; r++) {
        var block = blocks[r];
        if (!block || !matches(node, rules[r].target, budget, 0)) continue;
        var key = keyOf(node, block.key, budget);
        if (key === null) continue;
        return {
          recipe: block.recipe,
          rule: block.rule,
          key: key,
          label: labelOf(node, block.key, key),
          matches: countKey(r, key)
        };
      }
      node = node.parentElement;
    }
    return null;
  }
  function countKey(index, key) {
    var budget = { left: maxWork };
    var nodes;
    try {
      nodes = document.querySelectorAll(rules[index].target.css);
    } catch (_) {
      return 0;
    }
    var found = 0;
    for (var i = 0; i < nodes.length && budget.left > 0; i++) {
      if (matches(nodes[i], rules[index].target, budget, 0) && keyOf(nodes[i], blocks[index].key, budget) === key) found++;
    }
    return found;
  }
  function visit(root, budget) {
    if (!active || !root) return;
    for (var r = 0; r < rules.length && budget.left > 0; r++) {
      var rule = rules[r];
      var walker = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT);
      var node = root.nodeType === 1 ? root : null;
      var visited = 0;
      while (node && visited++ < maxNodesPerScope && budget.left > 0 && counters[r] < maxMatches) {
        if (matches(node, rule.target, budget, 0) && muteWordsMatch(node, r, budget) && blockMatch(node, r, budget)) {
          var output = targetElement(node, rule.target, budget);
          if (output) mark(output, r);
        }
        node = walker.nextNode();
      }
    }
  }
  function mark(el, index) {
    var before = el.getAttribute(attr);
    var value = before ? before.split(/\s+/).filter(Boolean) : [];
    if (value.indexOf(String(index)) !== -1) return;
    if (!recorded.has(el)) {
      marked.push([el, before]);
      recorded.add(el);
    }
    value.push(String(index));
    el.setAttribute(attr, value.join(" "));
    counters[index]++;
  }
  function enqueue(node) {
    if (node && queued.size < maxQueuedNodes) queued.add(node);
  }
  function schedule() {
    if (scheduled || !active) return;
    scheduled = true;
    requestAnimationFrame(flush);
  }
  function flush() {
    scheduled = false;
    if (!active) return;
    var batch = Array.from(queued);
    queued.clear();
    var budget = { left: maxWork };
    for (var i = 0; i < batch.length && budget.left > 0; i++) visit(batch[i], budget);
    if (queued.size) schedule();
  }
  var observer = new MutationObserver(function (records) {
    for (var i = 0; i < records.length && i < maxQueuedNodes && queued.size < maxQueuedNodes; i++) {
      var record = records[i];
      if (record.type === "childList") {
        for (var n = 0; n < record.addedNodes.length && queued.size < maxQueuedNodes; n++) {
          var node = record.addedNodes[n];
          if (node.nodeType === 1) enqueue(node);
        }
      } else if (record.type === "characterData" && record.target.parentElement) {
        enqueue(record.target.parentElement);
      } else if (record.type === "attributes" && record.target.nodeType === 1 && record.attributeName !== attr) {
        enqueue(record.target);
      }
    }
    if (queued.size) schedule();
  });
  function stop() {
    if (!active) return;
    active = false;
    observer.disconnect();
    if (style.parentNode) style.parentNode.removeChild(style);
    marked.forEach(function (entry) {
      if (entry[1] === null) entry[0].removeAttribute(attr);
      else entry[0].setAttribute(attr, entry[1]);
    });
    marked.length = 0;
    queued.clear();
    if (window[stateKey] === state) delete window[stateKey];
  }
  var state = { stop: stop, account: accountOf };
  window[stateKey] = state;
  observer.observe(document.documentElement || document, {
    attributes: true,
    characterData: true,
    childList: true,
    subtree: true
  });
  if (document.documentElement) visit(document.documentElement, { left: maxWork });
})
