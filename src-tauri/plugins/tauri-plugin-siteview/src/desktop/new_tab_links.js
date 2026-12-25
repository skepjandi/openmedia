// A link meant for a new tab loads in the page's own view when the reader clicks it, as on iOS.
// Without this the web view reports it as a window the page opened, and one to another site is
// refused as a pop-up. Only a real, plain click in the top frame counts, so what a page or an ad
// frame opens by itself still meets the pop-up rule. The link gets its own target back at once.
(function () {
  if (window.top !== window) return;
  window.addEventListener(
    'click',
    function (event) {
      if (!event.isTrusted || event.button !== 0) return;
      if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
      var link = event.composedPath().find(function (node) {
        return node instanceof HTMLAnchorElement || node instanceof HTMLAreaElement;
      });
      if (!link || !/^https?:$/.test(link.protocol) || link.hasAttribute('download')) return;
      var base = document.querySelector('base[target]');
      var target = link.getAttribute('target') || (base ? base.target : '');
      if (!/^_(blank|new)$/i.test(target) || /(^|\s)opener(\s|$)/i.test(link.rel)) return;
      var own = link.getAttribute('target');
      link.setAttribute('target', '_top');
      setTimeout(function () {
        if (own === null) link.removeAttribute('target');
        else link.setAttribute('target', own);
      }, 0);
    },
    true,
  );
})();
