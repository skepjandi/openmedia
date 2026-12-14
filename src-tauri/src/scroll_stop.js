(rules) => {
  const key = Symbol.for('openmedia.scrollStop');
  let state = window[key];
  if (state) {
    state.set(rules);
    return state;
  }
  if (typeof window.IntersectionObserver !== 'function') return null;

  const originalObserver = window.IntersectionObserver;
  const originalPushState = history.pushState;
  const originalReplaceState = history.replaceState;
  const panels = new Map();
  const limits = new Map();
  const disabled = new Set();
  const pending = [];
  const selectorMatches = (element, selector) => {
    try { return element.matches(selector); } catch (_) { return false; }
  };
  const locationMatches = (matchers) => matchers.some((matcher) =>
    (matcher.scheme === '*' || matcher.scheme + ':' === location.protocol) &&
    new RegExp(matcher.host).test(location.hostname) &&
    new RegExp(matcher.path).test(location.pathname));
  const activeRules = () => state.rules.filter((rule) =>
    !disabled.has(rule.id) && locationMatches(rule.matchers));
  const countItems = (rule) => {
    try {
      const container = document.querySelector(rule.container);
      return container ? container.querySelectorAll(rule.items).length : 0;
    } catch (_) { return 0; }
  };
  const removePanel = (id) => {
    const panel = panels.get(id);
    if (panel) {
      panel.attachObserver?.disconnect();
      document.removeEventListener('DOMContentLoaded', panel.attach, false);
      panel.host.remove();
    }
    panels.delete(id);
  };
  const releasePending = (id) => {
    const released = pending.filter((item) => id === undefined || item.ruleId === id);
    for (let index = pending.length - 1; index >= 0; index -= 1) {
      if (id === undefined || pending[index].ruleId === id) pending.splice(index, 1);
    }
    for (const item of released) {
      try { item.callback([item.entry], item.observer); } catch (_) {}
    }
  };
  const update = (rule, count) => {
    const panel = panelFor(rule);
    const limit = limits.get(rule.id) || rule.limit;
    panel.status.textContent = count >= limit
      ? 'Paused after the feed reached ' + count + ' items. Show more to continue.'
      : 'Pauses the next feed-load trigger at ' + limit + ' items. Current count: ' + count +
        '. A load already in progress may add more items.';
    panel.more.hidden = count < limit;
  };
  const panelFor = (rule) => {
    let panel = panels.get(rule.id);
    if (panel) return panel;
    const host = document.createElement('div');
    host.setAttribute('data-openmedia-scroll-stop', rule.id);
    const shadow = host.attachShadow({ mode: 'open' });
    const style = document.createElement('style');
    style.textContent = ':host{all:initial;position:fixed;z-index:2147483647;right:12px;bottom:calc(16px + env(safe-area-inset-bottom));font:14px/1.4 system-ui,sans-serif;color:#111}section{background:#fff;border:1px solid #888;border-radius:10px;box-shadow:0 2px 12px #0005;padding:10px;max-width:min(340px,calc(100vw - 32px));display:grid;gap:8px}p{margin:0}label{display:flex;align-items:center;gap:8px}input{width:5em}button{font:inherit;padding:6px 10px}';
    const section = document.createElement('section');
    section.setAttribute('aria-label', 'Feed loading limit');
    const status = document.createElement('p');
    status.setAttribute('aria-live', 'polite');
    const label = document.createElement('label');
    label.appendChild(document.createTextNode('Pause after'));
    const input = document.createElement('input');
    input.type = 'number';
    input.min = '1';
    input.max = '5000';
    input.value = String(limits.get(rule.id) || rule.limit);
    input.setAttribute('aria-label', 'Items before pausing');
    label.append(input, document.createTextNode('items'));
    const more = document.createElement('button');
    more.type = 'button';
    more.textContent = 'Show more';
    const off = document.createElement('button');
    off.type = 'button';
    off.textContent = 'Turn off';
    section.append(status, label, more, off);
    shadow.append(style, section);
    panel = { host, status, input, more, off, attachObserver: null, attach: null };
    panels.set(rule.id, panel);
    panel.attach = () => {
      if (!document.documentElement) return;
      document.documentElement.appendChild(host);
      panel.attachObserver?.disconnect();
      panel.attachObserver = null;
      document.removeEventListener('DOMContentLoaded', panel.attach, false);
    };
    if (document.documentElement) panel.attach();
    else {
      panel.attachObserver = new MutationObserver(panel.attach);
      panel.attachObserver.observe(document, { childList: true });
      document.addEventListener('DOMContentLoaded', panel.attach, { once: true });
    }
    input.addEventListener('change', () => {
      const value = Number(input.value);
      if (Number.isInteger(value) && value >= 1 && value <= 5000) {
        limits.set(rule.id, value);
        update(rule, countItems(rule));
      } else input.value = String(limits.get(rule.id) || rule.limit);
    });
    more.addEventListener('click', () => {
      const current = limits.get(rule.id) || rule.limit;
      if (current >= 5000) return;
      const next = Math.min(5000, current * 2);
      limits.set(rule.id, next);
      input.value = String(next);
      update(rule, countItems(rule));
      releasePending(rule.id);
    });
    off.addEventListener('click', () => {
      disabled.add(rule.id);
      removePanel(rule.id);
      releasePending(rule.id);
    });
    update(rule, countItems(rule));
    return panel;
  };
  const findRule = (target) => activeRules().find((rule) => {
    if (!selectorMatches(target, rule.sentinel)) return false;
    try {
      const container = document.querySelector(rule.container);
      return !!container && (container === target || container.contains(target));
    } catch (_) { return false; }
  });
  const refresh = () => {
    const active = activeRules();
    const ids = new Set(active.map((rule) => rule.id));
    for (let index = pending.length - 1; index >= 0; index -= 1) {
      if (!ids.has(pending[index].ruleId)) pending.splice(index, 1);
    }
    for (const id of panels.keys()) if (!ids.has(id)) removePanel(id);
    for (const rule of active) panelFor(rule);
  };
  const wrappedObserver = new Proxy(originalObserver, {
    construct(target, args, newTarget) {
      const callback = args[0];
      const wrappedCallback = (entries, observer) => {
        const pass = [];
        for (const entry of entries) {
          const rule = findRule(entry.target);
          if (!rule) {
            pass.push(entry);
            continue;
          }
          const count = countItems(rule);
          const limit = limits.get(rule.id) || rule.limit;
          update(rule, count);
          if (count >= limit) {
            const alreadyPending = pending.some((item) =>
              item.ruleId === rule.id && item.observer === observer && item.entry.target === entry.target);
            if (!alreadyPending && pending.length < 100)
              pending.push({ ruleId: rule.id, callback, entry, observer });
          } else pass.push(entry);
        }
        if (pass.length) callback(pass, observer);
      };
      return Reflect.construct(target, [wrappedCallback, args[1]], newTarget);
    },
  });
  const wrapNavigation = (original) => function () {
    const result = original.apply(this, arguments);
    refresh();
    return result;
  };
  const pushState = wrapNavigation(originalPushState);
  const replaceState = wrapNavigation(originalReplaceState);
  history.pushState = pushState;
  history.replaceState = replaceState;
  window.IntersectionObserver = wrappedObserver;
  window.addEventListener('popstate', refresh);
  window.addEventListener('hashchange', refresh);

  state = {
    rules: [],
    set(next) {
      releasePending();
      this.rules = Array.isArray(next) ? next : [];
      limits.clear();
      disabled.clear();
      for (const panel of panels.values()) panel.host.remove();
      panels.clear();
      refresh();
      if (this.rules.length === 0) {
        if (window.IntersectionObserver === wrappedObserver) window.IntersectionObserver = originalObserver;
        if (history.pushState === pushState) history.pushState = originalPushState;
        if (history.replaceState === replaceState) history.replaceState = originalReplaceState;
        window.removeEventListener('popstate', refresh);
        window.removeEventListener('hashchange', refresh);
        delete window[key];
      }
    },
  };
  window[key] = state;
  state.set(rules);
  return state;
}
