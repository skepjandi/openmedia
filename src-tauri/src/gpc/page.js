// The Global Privacy Control choice: in "on" mode a page can read
// `navigator.globalPrivacyControl === true`, as the W3C spec describes. The config comes from
// gpc/mod.rs as `mode` (the global choice) and `sites` (one "on" or "off" per registrable domain);
// a site's own choice wins. A frame takes its site from the top page. This script sets only the
// page signal; the `Sec-GPC` request header is added natively where the platform allows
// (`docs/wiki/platform-support.md`).
(function (cfg) {
  'use strict';

  var KEY = '__openmediaGpc';

  if (typeof document[KEY] === 'function') document[KEY]();

  var sites = cfg.sites || {};

  function siteChoice(host) {
    var name = String(host || '').toLowerCase();
    var choice = null;
    var length = -1;
    Object.keys(sites).forEach(function (key) {
      var inside = name === key || name.slice(-key.length - 1) === '.' + key;
      if (inside && key.length > length) {
        choice = sites[key];
        length = key.length;
      }
    });
    return choice;
  }

  function pageHost() {
    try {
      return window.top.location.hostname;
    } catch (_) {}
    try {
      if (document.referrer) return new URL(document.referrer).hostname;
    } catch (_) {}
    return window.location.hostname;
  }

  var mode = siteChoice(pageHost()) || cfg.mode;
  if (mode !== 'on') return;

  var proto = window.Navigator && window.Navigator.prototype;
  if (!proto) return;
  var previous = Object.getOwnPropertyDescriptor(proto, 'globalPrivacyControl');
  Object.defineProperty(proto, 'globalPrivacyControl', {
    configurable: true,
    enumerable: true,
    get: function () {
      return true;
    },
  });

  Object.defineProperty(document, KEY, {
    configurable: true,
    value: function () {
      if (previous) Object.defineProperty(proto, 'globalPrivacyControl', previous);
      else delete proto.globalPrivacyControl;
      delete document[KEY];
    },
  });
})
