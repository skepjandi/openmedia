(function (widgets) {
  if (window.top !== window) return;
  function add(widget, target) {
    const host = document.createElement('span');
    host.setAttribute('data-openmedia-collector-widget', '');
    const root = host.attachShadow({ mode: 'closed' });
    const style = document.createElement('style');
    style.textContent = ':host{all:initial;font:12px/1.4 system-ui,sans-serif;color:#222;background:#fff;border:1px solid #bbb;border-radius:999px;padding:4px 9px;z-index:2147483647} :host([data-corner]){position:fixed;right:12px;bottom:12px;display:block;box-shadow:0 2px 8px #0003} span{all:initial;font:inherit;color:inherit}';
    root.appendChild(style);
    const text = document.createElement('span');
    text.textContent = widget.label + ': ' + widget.value + (widget.unit ? ' ' + widget.unit : '');
    root.appendChild(text);
    if (widget.placement === 'corner') {
      host.setAttribute('data-corner', '');
      (document.documentElement || document).appendChild(host);
    } else if (target) {
      target.insertAdjacentElement('afterend', host);
    } else {
      (document.body || document.documentElement).appendChild(host);
    }
  }
  for (const widget of widgets) {
    if (widget.placement !== 'inline-after') {
      add(widget, null);
      continue;
    }
    let target;
    try { target = document.querySelector(widget.selector); } catch (_) { continue; }
    if (target) {
      add(widget, target);
      continue;
    }
    const root = document.documentElement;
    if (!root) continue;
    const observer = new MutationObserver(function () {
      let found;
      try { found = document.querySelector(widget.selector); } catch (_) { observer.disconnect(); return; }
      if (found) {
        observer.disconnect();
        add(widget, found);
      }
    });
    observer.observe(root, { childList: true, subtree: true });
  }
})(WIDGETS);
