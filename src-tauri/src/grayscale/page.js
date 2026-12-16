// The grayscale look: while it is on, the top page is drawn in greys. The config comes from
// grayscale/mod.rs as `enabled`, `schedule` and `sites` (one "on" or "off" per registrable domain).
// A site's own choice wins over the global switch, and "on" applies at any time of day.
(function (cfg) {
  'use strict';
  if (window.top !== window) return;

  var KEY = '__openmediaGrayscale';
  var USAGE = '__openmediaGrayscaleUsage';
  var STYLE_ID = 'openmedia-grayscale';
  var CSS = 'html{--openmedia-grayscale:grayscale(1)}:where(html){filter:var(--openmedia-grayscale)!important}';

  if (typeof document[KEY] === 'function') document[KEY]();

  var schedule = cfg.schedule || {};
  var sites = cfg.sites || {};
  var undo = [];
  var usage = false;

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

  function minutesOf(text) {
    var parts = String(text).split(':');
    return Number(parts[0]) * 60 + Number(parts[1]);
  }

  function scheduleActive() {
    if (schedule.kind === 'system') {
      return !!(window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches);
    }
    if (schedule.kind !== 'time') return true;
    var from = minutesOf(schedule.from);
    var to = minutesOf(schedule.to);
    if (from === to) return true;
    var now = new Date();
    var at = now.getHours() * 60 + now.getMinutes();
    return from < to ? at >= from && at < to : at >= from || at < to;
  }

  function wanted() {
    var choice = siteChoice(location.hostname);
    if (choice === 'on') return true;
    if (choice === 'off') return false;
    if (usage) return true;
    return !!cfg.enabled && scheduleActive();
  }

  function apply() {
    var style = document.getElementById(STYLE_ID);
    if (!wanted()) {
      if (style) style.remove();
      return;
    }
    if (style) return;
    style = document.createElement('style');
    style.id = STYLE_ID;
    style.textContent = CSS;
    (document.head || document.documentElement).appendChild(style);
  }

  function whenReady(run) {
    if (document.documentElement) return run();
    var wait = new MutationObserver(function () {
      if (!document.documentElement) return;
      wait.disconnect();
      run();
    });
    wait.observe(document, { childList: true });
    undo.push(function () {
      wait.disconnect();
    });
  }

  if (schedule.kind === 'system' && window.matchMedia) {
    var query = window.matchMedia('(prefers-color-scheme: dark)');
    query.addEventListener('change', apply);
    undo.push(function () {
      query.removeEventListener('change', apply);
    });
  }
  if (schedule.kind === 'time') {
    var timer = setInterval(apply, 30000);
    undo.push(function () {
      clearInterval(timer);
    });
  }

  Object.defineProperty(document, KEY, {
    configurable: true,
    value: function () {
      undo.forEach(function (step) {
        step();
      });
      var style = document.getElementById(STYLE_ID);
      if (style) style.remove();
      delete document[USAGE];
      delete document[KEY];
    },
  });
  // The app says only whether this very page is grey because of its usage reminder.
  Object.defineProperty(document, USAGE, {
    configurable: true,
    value: function (on) {
      usage = on === true;
      apply();
    },
  });

  whenReady(apply);
})
