(function (request) {
  'use strict';
  var MAX_NODES = 600;
  var MAX_DEPTH = 14;
  var SKIP = { script: 1, style: 1, noscript: 1, template: 1, link: 1, meta: 1, head: 1, title: 1, base: 1, br: 1, wbr: 1 };
  var sensitive = /(password|one-time-code|\botp\b|cc-|card|cvc|cvv|payment|credit)/i;
  function visible(el) {
    if (!el || el.hidden) return false;
    var style = getComputedStyle(el);
    return style.display !== 'none' && style.visibility !== 'hidden';
  }
  function indexNodes() {
    var nodes = new Map();
    var root = document.body || document.documentElement;
    var queue = [{ el: root, depth: 0 }];
    var count = 0;
    for (var qi = 0; qi < queue.length && count < MAX_NODES; qi++) {
      var cur = queue[qi];
      nodes.set('om-' + count, cur.el);
      count++;
      if (cur.depth >= MAX_DEPTH || cur.el.localName === 'input' || cur.el.localName === 'textarea' || cur.el.localName === 'select') continue;
      var children = cur.el.children;
      for (var i = 0; i < children.length && count + queue.length - qi - 1 < MAX_NODES; i++) {
        var child = children[i];
        if (!child.localName || SKIP[child.localName] || !visible(child)) continue;
        if (child.localName === 'input' && String(child.type).toLowerCase() === 'password') continue;
        queue.push({ el: child, depth: cur.depth + 1 });
      }
    }
    return nodes;
  }
  function snapshotText(el) {
    var walker = document.createTreeWalker(el, 4, null);
    var out = '';
    var node;
    while ((node = walker.nextNode())) {
      var parent = node.parentNode;
      var tag = parent && parent.localName;
      if (tag === 'script' || tag === 'style' || tag === 'textarea' || tag === 'noscript' || parent && parent.isContentEditable) continue;
      out += ' ' + node.nodeValue;
      if (out.length > 200) return null;
    }
    out = out.replace(/\s+/g, ' ').trim();
    return out && out.length <= 40 ? out : null;
  }
  function sameTarget(el, expected) {
    if (!expected || el.localName !== expected.tag || (el.getAttribute('role') || null) !== expected.role || (el.getAttribute('aria-label') || null) !== expected.label || (el.id || null) !== expected.id || snapshotText(el) !== expected.text || Boolean(el.disabled || el.readOnly) !== expected.disabled || Boolean(el.isContentEditable) !== expected.editable) return false;
    var type = el.localName === 'button' ? String(el.type || 'submit').toLowerCase() : el.localName === 'input' ? String(el.type || 'text').toLowerCase() : ['textarea', 'select'].indexOf(el.localName) >= 0 ? el.localName : null;
    if (type !== expected.inputType || (el.getAttribute('autocomplete') || null) !== expected.autocomplete) return false;
    if (el.matches('a[href],area[href]')) {
      var href = new URL(el.href, location.href);
      var current = href.origin === location.origin ? href.pathname.slice(0, 80) : '//' + href.hostname.slice(0, 80);
      if (current !== expected.href) return false;
    } else if (expected.href !== null) return false;
    return true;
  }
  function result(ok, reason) { return JSON.stringify({ ok: ok, reason: reason || null }); }
  try {
    if (!request || typeof request !== 'object' || location.origin !== request.origin) return result(false, 'stale-page');
    if (request.kind === 'scroll') {
      if (request.direction !== 'up' && request.direction !== 'down') return result(false, 'invalid-action');
      window.scrollBy({ top: (request.direction === 'down' ? 1 : -1) * Math.min(window.innerHeight * 0.8, 600), behavior: 'instant' });
      return result(true);
    }
    if ((request.kind !== 'click' && request.kind !== 'type') || typeof request.selectorRef !== 'string' || !/^om-[0-9]{1,3}$/.test(request.selectorRef)) return result(false, 'invalid-action');
    var el = indexNodes().get(request.selectorRef);
    if (!el || !visible(el) || el.matches(':disabled,[readonly]')) return result(false, 'stale-target');
    if (!sameTarget(el, request.expectedTarget)) return result(false, 'stale-target');
    if (request.kind === 'click') {
      if (el.matches('button[type="submit" i],button:not([type]),input[type="submit" i],input[type="image" i],[role="button"][type="submit" i]')) return result(false, 'submit-refused');
      if (el.matches('a[href],area[href]')) return result(false, 'navigation-refused');
      if (el.getAttribute('formaction') || el.type === 'submit') return result(false, 'submit-refused');
      el.click();
      return result(true);
    }
    var inputType = el.localName === 'input' ? String(el.type || 'text').toLowerCase() : '';
    var hints = [inputType, el.getAttribute('autocomplete') || '', el.getAttribute('name') || '', el.getAttribute('id') || '', el.getAttribute('aria-label') || ''].join(' ');
    var editable = el.localName === 'textarea' || el.localName === 'input' && /^(text|search|email|url|tel)$/.test(inputType) || el.isContentEditable;
    if (!editable || sensitive.test(hints) || typeof request.text !== 'string' || request.text.length > 2000) return result(false, 'sensitive-or-ineligible');
    var setter = Object.getOwnPropertyDescriptor(el, 'value');
    if (setter && setter.set) return result(false, 'ineligible');
    var proto = el.localName === 'textarea' ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
    var nativeSetter = Object.getOwnPropertyDescriptor(proto, 'value');
    if (nativeSetter && nativeSetter.set && !el.isContentEditable) nativeSetter.set.call(el, request.text);
    else if (el.isContentEditable) el.textContent = request.text;
    else return result(false, 'ineligible');
    el.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
    return result(true);
  } catch (_) {
    return result(false, 'action-failed');
  }
})
