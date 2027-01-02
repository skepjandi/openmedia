(function () {
  var KEY = Symbol.for('openmedia.picker');
  var RUNTIME = Symbol.for('openmedia.targetRuntime');
  var previous = window[KEY];
  if (previous && previous.stop) previous.stop();

  var MAX_VALUE = 80;
  var MAX_TEXT = 80;
  var MAX_ANCESTORS = 4;
  var ATTRS = ['aria-label', 'role', 'name', 'itemprop', 'alt', 'title', 'type'];
  var DATA_FIRST = ['data-testid', 'data-test', 'data-qa', 'data-cy', 'data-component', 'data-section'];
  var DATA_SKIP = /^data-(react|reactid|v-|emotion|styled|radix|state|rbd|sentry|reactroot|ssr|hydrat|lit|a11y)/;
  var FORM = /^(input|textarea|select)$/;
  var SWALLOWED = [
    'pointerdown', 'pointermove', 'pointerup', 'pointercancel', 'pointerover', 'pointerout',
    'pointerenter', 'pointerleave', 'mousedown', 'mousemove', 'mouseup', 'mouseover', 'mouseout',
    'click', 'dblclick', 'auxclick', 'contextmenu', 'touchstart', 'touchmove', 'touchend',
    'touchcancel', 'wheel', 'dragstart', 'selectstart'
  ];
  // Events that scroll or pan when left alone: stopped from the page, never cancelled.
  var UNCANCELLED = /^(pointer|touch|wheel|mousemove|mouseover|mouseout)/;

  // The candidate lives only here. Rust reads it through the evaluation channel and checks it.
  var pick = {
    status: 'waiting',
    selector: null,
    tag: '',
    text: '',
    account: null,
    canWiden: false,
    canNarrow: false,
    href: pageAddress(),
    read: read,
    preview: preview,
    widen: widen,
    narrow: narrow,
    stop: stop
  };
  window[KEY] = pick;

  var chain = [];
  var index = 0;
  var hover = null;
  var frame = 0;
  var previewing = false;

  var layer = document.createElement('div');
  layer.setAttribute('data-openmedia-picker', '');
  layer.style.cssText =
    'position:fixed;top:0;left:0;right:0;bottom:0;margin:0;padding:0;border:0;z-index:2147483647;' +
    'background:transparent;touch-action:pan-x pan-y pinch-zoom;user-select:none;' +
    '-webkit-user-select:none;-webkit-touch-callout:none;-webkit-tap-highlight-color:transparent;';
  var box = document.createElement('div');
  box.style.cssText =
    'position:fixed;display:none;box-sizing:border-box;margin:0;padding:0;pointer-events:none;' +
    'border:2px solid #fff;border-radius:3px;background:rgba(80,140,255,.22);' +
    'box-shadow:0 0 0 1px rgba(0,0,0,.7),0 0 0 9999px rgba(0,0,0,.18);';
  layer.appendChild(box);

  function pageAddress() {
    return location.origin + location.pathname + location.search;
  }

  function inLayer(node) {
    return node === layer || layer.contains(node);
  }

  function rotating(token) {
    if (!token || token.length > 40) return true;
    if (/\d{4,}/.test(token)) return true;
    if (/^(css|sc|jsx|svelte|emotion|styled|chakra|jss|astro)-/i.test(token)) return true;
    if (/^_/.test(token)) return true;
    return token.split(/[-_:.]/).some(function (word) {
      if (word.length >= 6 && /\d/.test(word) && /[a-z]/i.test(word)) return true;
      return word.length >= 5 && /[a-z][A-Z][a-z]*[A-Z]/.test(word) && /\d/.test(word);
    });
  }

  function plain(value) {
    return typeof value === 'string' && value.length > 0 && value.length <= MAX_VALUE &&
      !/[\u0000-\u001f\u007f"'\\{};<>`@]/.test(value) && value.indexOf('/*') < 0;
  }

  function stableValue(value) {
    return plain(value) && !rotating(value.replace(/[\s/.?=&%]+/g, '-'));
  }

  function stableClasses(el) {
    var list = el.classList ? Array.prototype.slice.call(el.classList) : [];
    return list.filter(function (name) {
      return /^[A-Za-z][A-Za-z0-9_-]*$/.test(name) && !rotating(name);
    });
  }

  /** Compound selectors for `el` that rest on stable parts only, most meaningful first. */
  function compounds(el) {
    var tag = el.localName;
    var out = [];
    var id = el.getAttribute('id');
    if (id && /^[A-Za-z][\w-]*$/.test(id) && !rotating(id)) out.push('#' + id);
    DATA_FIRST.forEach(function (name) {
      var value = el.getAttribute(name);
      if (stableValue(value)) out.push(tag + '[' + name + '="' + value + '"]');
    });
    ATTRS.forEach(function (name) {
      var value = el.getAttribute(name);
      if (stableValue(value)) out.push(tag + '[' + name + '="' + value + '"]');
    });
    var href = tag === 'a' ? el.getAttribute('href') : null;
    if (href && /^(\/|https?:\/\/)/.test(href) && stableValue(href)) out.push('a[href="' + href + '"]');
    Array.prototype.slice.call(el.attributes).forEach(function (attribute) {
      var name = attribute.name;
      if (!/^data-[a-z][a-z0-9-]*$/.test(name) || DATA_SKIP.test(name) || DATA_FIRST.indexOf(name) >= 0) return;
      if (rotating(name)) return;
      if (attribute.value === '') out.push(tag + '[' + name + ']');
      else if (stableValue(attribute.value)) out.push(tag + '[' + name + '="' + attribute.value + '"]');
    });
    var classes = stableClasses(el);
    classes.forEach(function (name) { out.push(tag + '.' + name); });
    if (classes.length > 1) out.push(tag + '.' + classes.slice(0, 3).join('.'));
    return out;
  }

  /** How many elements the selector finds when `el` is one of them; 0 when it is not, or is invalid. */
  function hits(selector, el) {
    try {
      var found = document.querySelectorAll(selector);
      return Array.prototype.indexOf.call(found, el) >= 0 ? found.length : 0;
    } catch (e) {
      return 0;
    }
  }

  /** A selector for `el` built from stable parts: unique when it can be, else the narrowest stable one. */
  function selectorFor(el) {
    var own = compounds(el);
    var broad = null;
    var broadCount = Infinity;
    for (var i = 0; i < own.length; i++) {
      var count = hits(own[i], el);
      if (count === 1) return own[i];
      if (count > 1 && count < broadCount) {
        broad = own[i];
        broadCount = count;
      }
    }
    var tag = el.localName;
    var ancestor = el.parentElement;
    for (var up = 0; ancestor && up < MAX_ANCESTORS; up++, ancestor = ancestor.parentElement) {
      if (ancestor === document.body || ancestor === document.documentElement) break;
      var anchors = compounds(ancestor);
      for (var a = 0; a < anchors.length; a++) {
        var joiner = up === 0 ? ' > ' : ' ';
        var tails = own.concat([tag]);
        for (var t = 0; t < tails.length; t++) {
          var candidate = anchors[a] + joiner + tails[t];
          if (hits(candidate, el) === 1) return candidate;
        }
      }
    }
    return broad;
  }

  function excerpt(el) {
    if (FORM.test(el.localName)) return '';
    var text = (el.innerText || el.textContent || '').replace(/\s+/g, ' ').trim();
    return text.length > MAX_TEXT ? text.slice(0, MAX_TEXT - 1) + '\u2026' : text;
  }

  function place(el) {
    if (!el) {
      box.style.display = 'none';
      return;
    }
    var rect = el.getBoundingClientRect();
    box.style.display = '';
    box.style.left = rect.left + 'px';
    box.style.top = rect.top + 'px';
    box.style.width = rect.width + 'px';
    box.style.height = rect.height + 'px';
  }

  function targetAt(x, y) {
    var stack = document.elementsFromPoint ? document.elementsFromPoint(x, y) : [];
    for (var i = 0; i < stack.length; i++) {
      var el = stack[i];
      if (inLayer(el) || el === document.documentElement || el === document.body) continue;
      return el;
    }
    return null;
  }

  function chainOf(el) {
    var list = [];
    for (var n = el; n && n !== document.body && n !== document.documentElement; n = n.parentElement) {
      list.push(n);
    }
    return list;
  }

  function apply() {
    var el = chain[index];
    pick.status = 'selected';
    pick.selector = selectorFor(el);
    pick.tag = el.localName;
    pick.text = excerpt(el);
    pick.account = accountFor(el);
    // With nothing to select this element by, Larger is offered only if an element around it has.
    pick.canWiden = pick.selector === null
      ? chain.slice(index + 1).some(function (around) { return selectorFor(around) !== null; })
      : index < chain.length - 1;
    pick.canNarrow = index > 0;
    place(el);
  }

  /** The account the element belongs to, as the page's target runtime reads it; null when none. */
  function accountFor(el) {
    var runtime = window[RUNTIME];
    if (!runtime || typeof runtime.account !== 'function') return null;
    try {
      return runtime.account(el) || null;
    } catch (_) {
      return null;
    }
  }

  function choose(x, y) {
    var el = targetAt(x, y);
    if (!el) return;
    chain = chainOf(el);
    index = 0;
    apply();
  }

  function widen() {
    if (pick.status !== 'selected' || index >= chain.length - 1) return;
    index += 1;
    apply();
  }

  function narrow() {
    if (pick.status !== 'selected' || index <= 0) return;
    index -= 1;
    apply();
  }

  /** While the hide is previewed the element is gone, so there is nothing to outline. */
  function preview(on) {
    previewing = !!on;
    track();
  }

  function track() {
    if (previewing) place(null);
    else if (pick.status === 'selected') place(chain[index]);
    else place(hover);
  }

  function schedule() {
    if (frame) return;
    frame = requestAnimationFrame(function () {
      frame = 0;
      track();
    });
  }

  /** What the shell reads. A page that moved on since the pick began ends it: nothing carries over. */
  function read() {
    if (pick.status !== 'cancelled' && pick.href !== pageAddress()) stop();
    return {
      status: pick.status,
      selector: pick.selector,
      tag: pick.tag,
      text: pick.text,
      canWiden: pick.canWiden,
      canNarrow: pick.canNarrow,
      account: pick.status === 'selected' ? pick.account : null
    };
  }

  function onEvent(event) {
    if (!inLayer(event.target)) return;
    event.stopImmediatePropagation();
    event.stopPropagation();
    if (event.cancelable && !UNCANCELLED.test(event.type)) event.preventDefault();
    if (event.type === 'click') {
      choose(event.clientX, event.clientY);
    } else if (event.type === 'pointermove' && pick.status === 'waiting' && event.pointerType === 'mouse') {
      hover = targetAt(event.clientX, event.clientY);
      schedule();
    }
  }

  function onKey(event) {
    if (event.key === 'Escape') {
      event.stopImmediatePropagation();
      stop();
    }
  }

  function stop() {
    if (frame) cancelAnimationFrame(frame);
    frame = 0;
    SWALLOWED.forEach(function (type) {
      window.removeEventListener(type, onEvent, true);
    });
    window.removeEventListener('keydown', onKey, true);
    window.removeEventListener('scroll', schedule, true);
    window.removeEventListener('resize', schedule, true);
    window.removeEventListener('popstate', stop, true);
    window.removeEventListener('hashchange', stop, true);
    if (layer.parentNode) layer.parentNode.removeChild(layer);
    pick.status = 'cancelled';
    pick.selector = null;
    pick.account = null;
  }

  SWALLOWED.forEach(function (type) {
    window.addEventListener(type, onEvent, { capture: true, passive: UNCANCELLED.test(type) });
  });
  window.addEventListener('keydown', onKey, true);
  window.addEventListener('scroll', schedule, true);
  window.addEventListener('resize', schedule, true);
  window.addEventListener('popstate', stop, true);
  window.addEventListener('hashchange', stop, true);

  (document.body || document.documentElement).appendChild(layer);
  return 1;
})()
