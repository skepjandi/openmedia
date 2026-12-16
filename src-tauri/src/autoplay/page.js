// The autoplay choice: in "ask" mode a video or sound that starts without a tap or key press of
// the reader's is paused, in every frame of the page. The config comes from autoplay/mod.rs as
// `mode` (the global choice) and `sites` (one "allow" or "ask" per registrable domain); a site's
// own choice wins. A frame takes its site from the top page, so a player inside an iframe follows
// the page it sits on. The page's own play buttons still work: they run inside the reader's tap.
(function (cfg) {
  'use strict';

  var KEY = '__openmediaAutoplay';
  var ASK = Symbol.for('openmedia.askAutoplay');
  var GESTURE_MS = 5000;
  var GESTURES = ['pointerdown', 'keydown', 'touchend'];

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
  if (mode !== 'ask') return;

  var lastGesture = -Infinity;

  function track() {
    lastGesture = Date.now();
  }

  function gestureActive() {
    var activation = navigator.userActivation;
    return activation ? activation.isActive : Date.now() - lastGesture < GESTURE_MS;
  }

  function onPlay(event) {
    var media = event.target;
    if (media instanceof HTMLMediaElement && !gestureActive()) media.pause();
  }

  GESTURES.forEach(function (name) {
    window.addEventListener(name, track, { capture: true, passive: true });
  });
  document.addEventListener('play', onPlay, true);
  document[ASK] = true;

  Object.defineProperty(document, KEY, {
    configurable: true,
    value: function () {
      document.removeEventListener('play', onPlay, true);
      GESTURES.forEach(function (name) {
        window.removeEventListener(name, track, { capture: true });
      });
      delete document[ASK];
      delete document[KEY];
    },
  });
})
