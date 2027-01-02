(function (config) {
  'use strict';
  // OpenMedia's controls for the video in view in a full-screen feed (YouTube Shorts, Reels,
  // TikTok, or any page the feed player is told about) and, when the reader asked for it, for the
  // video of a page that is about one video (a watch page), whose own controls are left alone
  // otherwise. They stay hidden; a tap on the video shows a panel in place of the site's own tap:
  // pause, back and forward by the chosen seconds (a double tap on either side of the video does
  // the same), mute and volume, a list of speeds, the site's options, and a seek bar with the time
  // played and left (on a live stream: how far behind live). While the panel is up, keys work it
  // too. The reader can switch the panel off, or move it, for the whole app or for one site; with
  // it off nothing here touches the page's own controls. A tap stays the site's where the panel
  // cannot start the video: one that has not loaded with something of the site's over it, and one
  // that failed to play. Around it: the last speed and sound
  // remembered between videos (on this page, or across pages when asked), looping switched off,
  // and, when asked for, moving on to the next
  // video when one ends. It runs in the top frame, after the feed player, whose idea of "a feed
  // page" and of "the video in view" it shares. It never clicks anything on the page: moving on
  // scrolls.
  var KEY = Symbol.for('openmedia.videoControls');
  var IS_FEED = Symbol.for('openmedia.isFeed');
  var CURRENT = Symbol.for('openmedia.currentVideo');
  var NO_AUTOPLAY = Symbol.for('openmedia.noAutoplay');
  var ASK_AUTOPLAY = Symbol.for('openmedia.askAutoplay');
  var MINI_WINDOW = Symbol.for('openmedia.miniWindow');
  var REFRESH_HOLD = Symbol.for('openmedia.holdRefresh');
  // A recipe's script offers the options of its site's player (quality, captions, audio) with
  // `document[Symbol.for('openmedia.videoOptions')] = function (video) { return [group, ...]; }`.
  var VIDEO_OPTIONS = Symbol.for('openmedia.videoOptions');
  var VIDEO_MENUS = Symbol.for('openmedia.videoMenus');
  var MINI_CLOSE = Symbol.for('openmedia.miniClose');
  var USER_PAUSE = Symbol.for('openmedia.userPause');
  var STORE = 'openmedia.video';
  var RATES = [0.5, 0.75, 1, 1.25, 1.5, 1.75, 2, 3];
  var TICK_MS = 100;
  var TAP_MS = 900; // a volume change this soon after a tap or key is the reader's
  var ADVANCE_GAP_MS = 1500;
  var WRAPPER_MAX = 1.5; // screens, as in the feed player
  var NEXT_GAP = 20; // px below the video in view that counts as the next one
  var DEFAULT_HEIGHT = 16; // px between the panel and the bottom edge, on top of the safe area
  var DEFAULT_SKIP = 10; // seconds, when neither the app nor the site chose
  var DOUBLE_TAP_MS = 300; // a second tap this soon on the same side of the video is a skip
  var RIPPLE_MS = 700; // how long the skip a double tap made stays written on the video
  var SEEK_STEP_MS = 150; // a dragged seek bar asks the video for a new place at most this often
  var LIVE_EDGE = 3; // seconds behind the end of a live stream that still count as live
  var VOLUME_STEP = 0.1;
  var BUTTON = 40; // px a finger can hit on the panel's small buttons; their icons are smaller
  var BUTTON_PAD = 9;
  var WATCH_PATH = /^\/(?:watch|video|videos|embed|clip|clips|movie|movies)(?:\/|$)/i;
  var MIN_VIDEO_SHARE = 0.15; // of the viewport, for the video of a page that is not a feed
  var TAP_SLOP = 10; // px a finger may move and still be a tap
  var TAP_MAX_MS = 500;
  var POP_MS = 1500; // a press on the video keeps small things at its centre out of sight this long
  var POP_SHARE = 0.35; // of the video's width or height: bigger is not a pop-up icon
  var POP_STEP_MS = 60;
  var POP_MIN = 16; // px: smaller is not an icon's badge or picture
  var POP_SCAN = 8000; // elements looked at per step, at most
  var MINI_MAX = 240; // px: widest the small player gets
  var MINI_SHARE = 0.48; // of the screen's width
  var MINI_EDGE = 12; // px from the right edge
  var MINI_RECHECK_MS = 250; // a site's restyling of the lifted video is answered after this
  var MINI_UNDO_MAX = 4; // times a site's pause is undone within the window below
  var MINI_UNDO_WINDOW_MS = 3000;
  var GHOST_MS = 500; // a touch's click comes this late at most, after its release
  var DRAG_SLOP = 10; // px a finger moves before it is a drag, and which way
  var DRAG_REACH = 0.5; // of the screen's height: how far down a drag is all the way to the small player
  var DRAG_COMMIT = 0.2; // of that: letting go past it keeps the small player, short of it puts the video back
  var DRAG_FLICK = 0.5; // px/ms: a flick this fast down keeps it too
  var DRAG_SETTLE_MS = 200;
  var HOLD_RATE_MS = 800; // how long after a drag the speed it started with is kept
  var MINI_FIGHTS = 40; // and this many times, then the site wins
  var MINI_BOTTOM = 96; // px from the bottom edge, clear of the browser's own buttons
  var HIDE_MS = 3500; // the panel goes away this long after the last touch on it
  var SVG = 'http://www.w3.org/2000/svg';
  var INTERACTIVE = 'a,button,input,textarea,select,summary,[role="button"],[role="link"],' +
    '[role="slider"],[role="menuitem"],[role="tab"],[role="switch"],[contenteditable="true"]';
  try {
    var rerun = typeof document[KEY] === 'function';
    if (rerun) document[KEY]();

    // The choices of this site, else the shared ones. Auto-advance needs the video not to loop.
    // `labels` are the panel's names in the reader's language, which the app sends with them.
    var labels;
    var ownChoice;
    var wantsRemember;
    var wantsAdvance;
    var wantsLoopOff;
    var wantsBoost;
    var wantsAudioOnly;
    var wantsGlow;
    function chosen(key) {
      return typeof ownChoice[key] === 'boolean' ? ownChoice[key] : !!config[key];
    }
    function applyChoices() {
      labels = config.labels || {};
      ownChoice = siteChoice();
      wantsRemember = chosen('remember');
      wantsBoost = chosen('boost');
      wantsAudioOnly = chosen('audioOnly');
      wantsGlow = chosen('glow');
      qualityCap = typeof ownChoice.maxQuality === 'number' ? ownChoice.maxQuality : config.maxQuality;
      wantsAdvance = chosen('autoAdvance');
      wantsLoopOff = chosen('loopOff') || wantsAdvance;
    }
    applyChoices();

    // Players built as web components keep their video in a shadow root, which a query on the
    // document does not reach. Roots are noted as the page makes them (the script runs before the
    // page's own), once for the page however often the controls start again.
    var SHADOWS = Symbol.for('openmedia.shadowRoots');
    if (!window[SHADOWS] && window.Element && Element.prototype.attachShadow) {
      var shadowRoots = window[SHADOWS] = new Set();
      var attachShadow = Element.prototype.attachShadow;
      Element.prototype.attachShadow = function () {
        var root = attachShadow.apply(this, arguments);
        try { shadowRoots.add(root); } catch (_) {}
        return root;
      };
    }

    // hls.js and Shaka keep their player in a variable of the site's own, out of reach. The
    // script runs before the page's, so the classes are wrapped as the page defines them and every
    // player made is remembered (a few, the newest), to be found by the video it is attached to.
    var PLAYERS = Symbol.for('openmedia.players');
    if (!window[PLAYERS] && typeof Proxy === 'function') {
      var made = window[PLAYERS] = [];
      var track = function (Class) {
        if (typeof Class !== 'function') return Class;
        try {
          return new Proxy(Class, {
            construct: function (target, args, newTarget) {
              var instance = Reflect.construct(target, args, newTarget);
              made.push(instance);
              if (made.length > 12) made.shift();
              return instance;
            }
          });
        } catch (_) { return Class; }
      };
      var hook = function (name, wrap) {
        try {
          if (window[name]) { window[name] = wrap(window[name]); return; }
          var held;
          Object.defineProperty(window, name, {
            configurable: true,
            enumerable: true,
            get: function () { return held; },
            set: function (value) { try { held = wrap(value); } catch (_) { held = value; } }
          });
        } catch (_) {}
      };
      hook('Hls', track);
      hook('shaka', function (shaka) {
        if (shaka && typeof shaka.Player === 'function') shaka.Player = track(shaka.Player);
        return shaka;
      });
    }

    // Every video on the page, those inside shadow roots too.
    function allVideos() {
      var found = Array.prototype.slice.call(document.querySelectorAll('video'));
      var roots = window[SHADOWS];
      if (roots) {
        roots.forEach(function (root) {
          if (!root.host || !root.host.isConnected) { roots.delete(root); return; }
          root.querySelectorAll('video').forEach(function (video) { found.push(video); });
        });
      }
      return found;
    }

    var failed = new WeakSet(); // videos the panel's Play could not start: the site's again
    var leftToSite = new WeakMap(); // video to when its first tap, before it had loaded, was left to the site
    var fresh = new WeakSet();
    var seen = new WeakSet(); // videos that have had the remembered sound and speed put on
    var settleUntil = new WeakMap(); // video to the time until which the site changing its sound is undone
    var restoringUntil = 0; // until then a sound change is the tap being undone, not the reader's
    var SETTLE_MS = 2000;
    var watched = new WeakSet();
    var observers = [];
    var teardown = [];
    var lastTap = 0;
    var lastAdvance = 0;
    var dragging = false;
    var ui = null;
    var shown = false;
    var hideTimer = 0;
    var framed = window.top !== window; // in a frame of the page: a player the page embeds
    var parentMini = false; // in a frame: the page has made this frame its small player
    var mini = null; // the small player, while one is up
    var ghostUntil = 0; // clicks before this are the tail of a press on a button that has gone since
    var miniWindowed = false; // the page is itself the small window, in the corner of the screen
    var lastVideo = null;
    var touchFrom = null;
    var touchTarget = null;
    var pointerFrom = null;
    var popStop = null;
    var awaitTapEnd = false;
    var awaitTapClick = false;
    var mutedAtDown = null;
    var panelSound = null; // what the reader last chose with the panel's mute button, until the page closes
    var panelRate = null; // the speed the reader last picked in the panel, until the page closes
    var showTotal = false; // the time at the end of the seek bar: the length, not the time left

    // The volume bar: on Android the device's media volume (a site's player resets the volume of
    // its own video there, so the app answers for the device through a message port); elsewhere
    // the video's own volume. Where a page cannot set a video's volume (iOS reads it as always 1)
    // there is no bar, only the mute button.
    var volumeBridge = null;
    var deviceVolume = null; // 0 to 1 as last heard from the device
    var volumeAskedAt = 0;
    var volumeSetAt = 0;
    var volumeSettable = null; // whether a video's own volume takes a value here, once probed
    try {
      if (window.openmediaVolume && typeof window.openmediaVolume.postMessage === 'function') {
        volumeBridge = 'android';
        window.openmediaVolume.onmessage = function (event) { heardVolume(event.data); };
      }
    } catch (_) {}

    function heardVolume(text) {
      var value = parseFloat(text);
      // The device is slow to report what was just set: until it has, the answer is not news.
      if (value >= 0 && value <= 1 && Date.now() - volumeSetAt > 800) deviceVolume = value;
    }

    function askDevice(text) {
      try { window.openmediaVolume.postMessage(text); } catch (_) {}
    }

    /** Asks the device for its volume, at most twice a second. */
    function readVolume() {
      var now = Date.now();
      if (now - volumeAskedAt < 500) return;
      volumeAskedAt = now;
      askDevice('get');
    }

    /** Whether the bar can work: the device's volume on Android, else a video that takes a volume. */
    function volumeControllable() {
      if (volumeBridge) return true;
      if (volumeSettable === null) {
        try {
          var nav = window.navigator || {};
          var ua = nav.userAgent || '';
          var onIos = /iPhone|iPad|iPod/.test(ua) || (nav.platform === 'MacIntel' && nav.maxTouchPoints > 1);
          var probe = document.createElement('video');
          probe.volume = 0.5;
          volumeSettable = !onIos && probe.volume === 0.5;
        } catch (_) {
          volumeSettable = false;
        }
      }
      return volumeSettable;
    }

    /** What the volume control shows: the device's, or the video's (0 while it is muted). */
    function shownVolume(video) {
      if (volumeBridge) return deviceVolume === null ? 1 : deviceVolume;
      if (video.muted) return 0;
      var level = boostLevel(video);
      return level === null ? video.volume : level;
    }

    function setVolume(video, ratio) {
      if (volumeBridge) {
        deviceVolume = ratio;
        volumeSetAt = Date.now();
        askDevice('set:' + ratio.toFixed(3));
      } else if (boostLevel(video) !== null) {
        boostState(video).level = ratio;
        video.muted = ratio === 0;
        boostApply(video, boostState(video));
      } else {
        try { video.volume = ratio; } catch (_) {}
        video.muted = ratio === 0;
      }
    }

    function read() {
      try { return JSON.parse(localStorage.getItem(STORE) || '{}') || {}; } catch (_) { return {}; }
    }

    function write(patch) {
      try { localStorage.setItem(STORE, JSON.stringify(Object.assign(read(), patch))); } catch (_) {}
    }

    function onFeedPage() {
      if (framed) return false;
      var isFeed = document[IS_FEED];
      return typeof isFeed === 'function' && isFeed();
    }

    function active() {
      return onFeedPage() && !document.hidden && !window.__openmediaHold;
    }

    // A page that is about one video: it says so (og:type video.*), its path does, or it is a page
    // with a video taking a good part of the screen, whatever the site (a player of its own, a file).
    function watchPage() {
      try {
        var meta = document.querySelector && document.querySelector('meta[property="og:type"]');
        var type = meta && meta.getAttribute && meta.getAttribute('content');
        if (type && /^video/i.test(type)) return true;
      } catch (_) {}
      if (window.location && WATCH_PATH.test(window.location.pathname || '')) return true;
      return !onFeedPage() && (!!focus() || !!playerFrame());
    }

    // Where the panel may show: a feed, or a page about one video.
    function panelPage() {
      if (framed && (parentMini || !frameBig())) return false;
      return !document.hidden && !window.__openmediaHold && (onFeedPage() || (fullVideosOn() && watchPage()));
    }

    // The video the panel works on: the feed player's in a feed, else the biggest one on screen.
    function focus() {
      if (onFeedPage()) return current();
      var height = window.innerHeight || document.documentElement.clientHeight;
      var width = window.innerWidth || document.documentElement.clientWidth;
      var best = null;
      var bestArea = 0;
      allVideos().forEach(function (video) {
        if (!video.isConnected || (mini && video === mini.video)) return;
        var box = video.getBoundingClientRect();
        var seen = Math.max(0, Math.min(box.bottom, height) - Math.max(box.top, 0)) *
          Math.max(0, Math.min(box.right, width) - Math.max(box.left, 0));
        if (seen > bestArea && seen >= MIN_VIDEO_SHARE * width * height) {
          best = video;
          bestArea = seen;
        }
      });
      return best;
    }

    function current() {
      var video = document[CURRENT];
      return video && video.isConnected ? video : null;
    }

    // A video the site parks off screen while it is not playing is placed by its wrapper.
    function boxOf(video) {
      var height = window.innerHeight || document.documentElement.clientHeight;
      var box = video.getBoundingClientRect();
      if (box.bottom > 0 && box.top < height) return box;
      var wrapper = video.parentElement;
      if (!wrapper) return box;
      var outer = wrapper.getBoundingClientRect();
      return outer.height <= height * WRAPPER_MAX ? outer : box;
    }

    // What the reader chose last, put on a new video, only where these controls are in charge: a
    // watch page that keeps its own player (and its own idea of speed) is left as it is.
    function prefer(video) {
      if (!panelPage()) return;
      var saved = read();
      // The panel's speed and mute change the video, not the site's own idea of them, so the next
      // video would start at the site's again: the choice is carried over for as long as the page
      // lives, and across pages when asked for.
      var rate = wantsRemember ? saved.rate : panelRate;
      if (panelOn() && typeof rate === 'number') {
        try {
          video.defaultPlaybackRate = rate;
          video.playbackRate = rate;
        } catch (_) {}
      }
      var sound = panelSound || (wantsRemember ? saved : null);
      if (sound && typeof sound.muted === 'boolean') {
        try {
          video.muted = sound.muted;
          if (typeof sound.volume === 'number') video.volume = sound.volume;
        } catch (_) {}
      }
    }

    function keepLooping(video) {
      if (!wantsLoopOff || watched.has(video)) return;
      watched.add(video);
      var observer = new MutationObserver(function () { if (video.loop) video.loop = false; });
      observer.observe(video, { attributes: true, attributeFilter: ['loop'] });
      observers.push(observer);
    }

    function prepare(video) {
      if (wantsLoopOff) {
        video.loop = false;
        keepLooping(video);
      }
    }

    function scrollParent(node) {
      for (var parent = node.parentElement; parent; parent = parent.parentElement) {
        var overflow = getComputedStyle(parent).overflowY;
        if ((overflow === 'auto' || overflow === 'scroll' || overflow === 'overlay') &&
            parent.scrollHeight > parent.clientHeight + 1) return parent;
      }
      return null;
    }

    // Moves on by scrolling, as a swipe would: to the next video below this one, or one screen
    // down inside the feed's own scroller.
    function advance(video) {
      var now = Date.now();
      if (now - lastAdvance < ADVANCE_GAP_MS) return;
      lastAdvance = now;
      var top = boxOf(video).top;
      var next = null;
      var nextTop = Infinity;
      allVideos().forEach(function (candidate) {
        if (candidate === video || !candidate.isConnected) return;
        var candidateTop = boxOf(candidate).top;
        if (candidateTop > top + NEXT_GAP && candidateTop < nextTop) {
          next = candidate;
          nextTop = candidateTop;
        }
      });
      if (next) {
        next.scrollIntoView({ behavior: 'smooth', block: 'center' });
        return;
      }
      var scroller = scrollParent(video);
      var by = { top: window.innerHeight, behavior: 'smooth' };
      if (scroller) scroller.scrollBy(by);
      else window.scrollBy(by);
    }

    function clock(seconds) {
      var whole = Math.max(0, Math.round(seconds));
      var hours = Math.floor(whole / 3600);
      var minutes = Math.floor(whole / 60) % 60;
      var rest = whole % 60;
      var tail = (rest < 10 ? '0' : '') + rest;
      return hours ? hours + ':' + (minutes < 10 ? '0' : '') + minutes + ':' + tail : minutes + ':' + tail;
    }

    // The stretch of time the seek bar spans: the whole video, or on a live stream (no length of
    // its own) the part the browser can still seek in, whose end is live. Nothing while unknown.
    function rangeOf(video) {
      if (isFinite(video.duration) && video.duration > 0) return { start: 0, end: video.duration, live: false };
      // WebKit stalls a video that is still loading (`preload=none`) when asked this before metadata.
      if (video.readyState === 0) return null;
      try {
        var seekable = video.seekable;
        if (seekable && seekable.length) {
          var start = seekable.start(0);
          var end = seekable.end(seekable.length - 1);
          if (end > start) return { start: start, end: end, live: true };
        }
      } catch (_) {}
      return null;
    }

    function ratioIn(range, time) {
      return Math.min(1, Math.max(0, (time - range.start) / (range.end - range.start)));
    }

    // How far past the playing point the browser has loaded, as a point of the range.
    function loadedRatio(video, range) {
      try {
        var buffered = video.buffered;
        for (var i = 0; buffered && i < buffered.length; i++) {
          if (buffered.start(i) <= video.currentTime + 0.5 && buffered.end(i) >= video.currentTime) {
            return ratioIn(range, buffered.end(i));
          }
        }
      } catch (_) {}
      return 0;
    }

    // To a point of the range. A video stops just short of its end, which would fire `ended` and
    // move a feed on; a live stream may go up to live. While a finger drags the bar, a quick seek
    // to the nearest key frame where the browser has one, so the stream is not asked for every pixel.
    function seekTo(video, range, ratio, quick) {
      var time = range.start + ratio * (range.end - range.start);
      if (!range.live) time = Math.min(time, Math.max(0, range.end - 0.25));
      try {
        if (quick && typeof video.fastSeek === 'function') video.fastSeek(time);
        else video.currentTime = time;
      } catch (_) {}
    }

    function skip(video, seconds) {
      var range = rangeOf(video);
      var start = range ? range.start : 0;
      var end = range ? range.end : Infinity;
      video.currentTime = Math.min(end, Math.max(start, video.currentTime + seconds));
    }

    // A second behind the live end: the very end has nothing loaded yet to play.
    function goLive(video, range) {
      try { video.currentTime = Math.max(range.start, range.end - 1); } catch (_) {}
    }

    // What the reader chose for this site, if anything: the entry for the longest registrable
    // domain the page's host belongs to.
    function siteChoice() {
      var host = ((window.location && window.location.hostname) || '').toLowerCase();
      var sites = config.sites || {};
      var best = null;
      var length = -1;
      Object.keys(sites).forEach(function (key) {
        var inside = host === key || host.slice(-key.length - 1) === '.' + key;
        if (inside && key.length > length) { best = sites[key]; length = key.length; }
      });
      return best || {};
    }

    function panelOn() {
      var site = siteChoice();
      return typeof site.panel === 'boolean' ? site.panel : !!config.panel;
    }

    // Dragging the video down on a watch page into the small player: only when asked, its own switch, whatever the panel is.
    function dragOn() {
      var site = siteChoice();
      return typeof site.dragToMini === 'boolean' ? site.dragToMini : config.dragToMini === true;
    }

    // The panel on a watch page too, in place of the site's own player controls: only when asked.
    function fullVideosOn() {
      var site = siteChoice();
      return typeof site.fullVideos === 'boolean' ? site.fullVideos : !!config.fullVideos;
    }

    function panelHeight() {
      var site = siteChoice();
      var height = typeof site.height === 'number' ? site.height : config.height;
      return typeof height === 'number' ? height : DEFAULT_HEIGHT;
    }

    // Seconds the back and forward buttons, a double tap on a side and the arrow keys skip.
    function skipSeconds() {
      var site = siteChoice();
      var seconds = typeof site.skip === 'number' ? site.skip : config.skip;
      return typeof seconds === 'number' && seconds > 0 ? seconds : DEFAULT_SKIP;
    }

    function make(tag, css) {
      var element = document.createElement(tag);
      element.style.cssText = css;
      return element;
    }

    // Writes only what changed: `paint` runs ten times a second, and a screen reader hears writes.
    function attr(element, name, value) {
      var set = element.__attr || (element.__attr = {});
      var text = String(value);
      if (set[name] === text) return;
      set[name] = text;
      element.setAttribute(name, text);
    }

    // No name rather than an English one until the app has sent the reader's.
    function name(element, text) {
      if (text) attr(element, 'aria-label', text);
    }

    var formats = {}; // numbers already written into names, per language
    function formatted(value, options) {
      var key = labels.lang + options.style + value;
      if (formats[key] === undefined) {
        try { formats[key] = new Intl.NumberFormat(labels.lang, options).format(value); } catch (_) { formats[key] = String(value); }
      }
      return formats[key];
    }

    function skipName(text) {
      return text && text.replace('{time}',
        formatted(skipSeconds(), { style: 'unit', unit: 'second', unitDisplay: 'long' }));
    }

    // Makes an element a control a screen reader and the keyboard find. `press(assisted)` is what
    // it does; `assisted` is true when no finger or mouse made the press.
    function control(element, press) {
      element.__press = press;
      attr(element, 'role', 'button');
      attr(element, 'tabindex', '0');
      element.addEventListener('pointerdown', stop);
      element.addEventListener('pointerup', function (event) {
        stop(event);
        ghostUntil = Date.now() + GHOST_MS;
        activate(element, false);
      });
    }

    function activate(element, assisted) {
      lastTap = Date.now();
      element.__press(assisted);
    }

    // The control of the panel or small player an event landed on, if any.
    function controlOf(node) {
      if (!inPanel(node)) return null;
      for (; node; node = node.parentNode) {
        if (node.__press || node.__keys) return node;
      }
      return null;
    }

    function icon(paths, extra) {
      var svg = document.createElementNS(SVG, 'svg');
      svg.setAttribute('viewBox', '0 0 24 24');
      svg.setAttribute('width', '100%');
      svg.setAttribute('height', '100%');
      svg.setAttribute('fill', 'currentColor');
      svg.setAttribute('aria-hidden', 'true');
      paths.forEach(function (definition) {
        var path = document.createElementNS(SVG, 'path');
        path.setAttribute('d', definition);
        svg.appendChild(path);
      });
      if (extra) svg.appendChild(extra);
      return svg;
    }

    function digit(text) {
      var label = document.createElementNS(SVG, 'text');
      label.setAttribute('x', '12');
      label.setAttribute('y', '15.2');
      label.setAttribute('text-anchor', 'middle');
      label.setAttribute('font-size', text.length > 1 ? '6.4' : '7');
      label.setAttribute('font-weight', '700');
      label.textContent = text;
      return label;
    }

    var ICONS = {
      play: ['M8 5v14l11-7z'],
      pause: ['M6 5h4v14H6z', 'M14 5h4v14h-4z'],
      back: ['M12 5V1L7 6l5 5V7a6 6 0 1 1-6 6H4a8 8 0 1 0 8-8z'],
      forward: ['M12 5V1l5 5-5 5V7a6 6 0 1 0 6 6h2a8 8 0 1 1-8-8z'],
      sound: ['M3 9v6h4l5 5V4L7 9H3z', 'M14 8.5a4.5 4.5 0 0 1 0 7z'],
      expand: ['M9 5v2H6.4l4.3 4.3-1.4 1.4L5 8.4V11H3V5h6zm6 14v-2h2.6l-4.3-4.3 1.4-1.4 4.3 4.3V13h2v6h-6z'],
      close: ['M19 6.4L17.6 5 12 10.6 6.4 5 5 6.4 10.6 12 5 17.6 6.4 19 12 13.4 17.6 19 19 17.6 13.4 12z'],
      pip: ['M19 7h-8v6h8V7z', 'M21 3H3c-1.1 0-2 .9-2 2v14c0 1.1.9 1.98 2 1.98h18c1.1 0 2-.88 2-1.98V5c0-1.1-.9-2-2-2zm0 16.01H3V4.98h18v14.03z'],
      fullscreen: ['M7 14H5v5h5v-2H7v-3zm-2-4h2V7h3V5H5v5zm12 7h-3v2h5v-5h-2v3zM14 5v2h3v3h2V5h-5z'],
      cc: ['M19 4H5c-1.11 0-2 .9-2 2v12c0 1.1.89 2 2 2h14c1.1 0 2-.9 2-2V6c0-1.1-.9-2-2-2zm-8 7H9.5v-.5h-2v3h2V13H11v1c0 .55-.45 1-1 1H7c-.55 0-1-.45-1-1v-4c0-.55.45-1 1-1h3c.55 0 1 .45 1 1v1zm7 0h-1.5v-.5h-2v3h2V13H18v1c0 .55-.45 1-1 1h-3c-.55 0-1-.45-1-1v-4c0-.55.45-1 1-1h3c.55 0 1 .45 1 1v1z'],
      audio: ['M12 3a9 9 0 0 0-9 9v7a2 2 0 0 0 2 2h3v-8H5v-1a7 7 0 0 1 14 0v1h-3v8h3a2 2 0 0 0 2-2v-7a9 9 0 0 0-9-9z'],
      gear: ['M19.14 12.94c.04-.3.06-.61.06-.94 0-.32-.02-.64-.07-.94l2.03-1.58a.49.49 0 0 0 .12-.61l-1.92-3.32a.488.488 0 0 0-.59-.22l-2.39.96c-.5-.38-1.03-.7-1.62-.94l-.36-2.54a.484.484 0 0 0-.48-.41h-3.84c-.24 0-.43.17-.47.41l-.36 2.54c-.59.24-1.13.57-1.62.94l-2.39-.96c-.22-.08-.47 0-.59.22L2.74 8.87c-.12.21-.08.47.12.61l2.03 1.58c-.05.3-.09.63-.09.94s.02.64.07.94l-2.03 1.58a.49.49 0 0 0-.12.61l1.92 3.32c.12.22.37.29.59.22l2.39-.96c.5.38 1.03.7 1.62.94l.36 2.54c.05.24.24.41.48.41h3.84c.24 0 .44-.17.47-.41l.36-2.54c.59-.24 1.13-.56 1.62-.94l2.39.96c.22.08.47 0 .59-.22l1.92-3.32c.12-.22.07-.47-.12-.61l-2.01-1.58zM12 15.6c-1.98 0-3.6-1.62-3.6-3.6s1.62-3.6 3.6-3.6 3.6 1.62 3.6 3.6-1.62 3.6-3.6 3.6z'],
      muted: ['M3 9v6h4l5 5V4L7 9H3z', 'M14.5 9.4l1.4-1.4 2.1 2.1 2.1-2.1 1.4 1.4-2.1 2.1 2.1 2.1-1.4 1.4-2.1-2.1-2.1 2.1-1.4-1.4 2.1-2.1z'],
      rewind: ['M11 18V6l-8.5 6 8.5 6zm.5-6l8.5 6V6l-8.5 6z'],
      fastForward: ['M4 18l8.5-6L4 6v12zm9-12v12l8.5-6L13 6z']
    };

    // The skip buttons carry the seconds they skip, which a site's own choice can change.
    function setIcon(button, name) {
      var label = name === 'back' || name === 'forward' ? String(skipSeconds()) : '';
      if (button.__icon === name && button.__label === label) return;
      button.__icon = name;
      button.__label = label;
      button.textContent = '';
      button.appendChild(icon(ICONS[name], label ? digit(label) : null));
    }

    // The video full screen, or back. A phone's own player takes a video (iOS: webkitEnterFullscreen),
    // otherwise the browser's full screen.
    function toggleFullscreen(video) {
      try {
        // A site's own styles can crop a video that fills the screen; the whole picture is shown.
        if (!document.getElementById('openmedia-fullscreen')) {
          var sheet = make('style', '');
          sheet.id = 'openmedia-fullscreen';
          sheet.textContent = 'video:fullscreen,video:-webkit-full-screen{object-fit:contain!important;' +
            'width:100%!important;height:100%!important;background:#000!important}';
          (document.head || document.documentElement).appendChild(sheet);
        }
        if (video.webkitDisplayingFullscreen && video.webkitExitFullscreen) { video.webkitExitFullscreen(); return; }
        var shown = document.fullscreenElement || document.webkitFullscreenElement;
        if (shown) { (document.exitFullscreen || document.webkitExitFullscreen).call(document); return; }
        if (video.webkitEnterFullscreen) video.webkitEnterFullscreen();
        else if (video.requestFullscreen) video.requestFullscreen();
        else if (video.webkitRequestFullscreen) video.webkitRequestFullscreen();
      } catch (_) {}
    }

    // What the browser itself knows of a video's options, whatever the site: its subtitle and
    // caption tracks, and (Safari) its audio tracks. A site that draws its own captions or picks its
    // own quality keeps them to itself: nothing here can read those.
    function textTracksOf(video) {
      var found = [];
      var list = video.textTracks;
      for (var i = 0; list && i < list.length; i++) {
        if (list[i].kind === 'subtitles' || list[i].kind === 'captions') found.push(list[i]);
      }
      return found;
    }

    function audioTracksOf(video) {
      var found = [];
      var list = video.audioTracks;
      for (var i = 0; list && i < list.length; i++) found.push(list[i]);
      return found.length > 1 ? found : [];
    }

    // Off, then each track in turn, then off again.
    function cycleCaptions(video) {
      var tracks = textTracksOf(video);
      if (!tracks.length) return;
      var on = -1;
      tracks.forEach(function (track, index) { if (track.mode === 'showing') on = index; });
      var next = on + 1;
      tracks.forEach(function (track, index) {
        if (index === next) track.mode = 'showing';
        else if (track.mode === 'showing') track.mode = 'disabled';
      });
    }

    // The options a recipe's script offers for its site's player. Each group is
    // { kind: 'quality' | 'captions' | 'audio' | 'other', label, items: [{ label, selected }],
    //   select(index) }. What the script returns is the site's, so it is cut to size and to text.
    var optionGroups = { at: 0, groups: [], signature: '' };

    function normalizeGroups(groups) {
      return groups.slice(0, 4).map(function (group) {
        var items = Array.isArray(group && group.items) ? group.items.slice(0, 40) : [];
        return {
          kind: /^(quality|captions|audio)$/.test(String(group.kind)) ? String(group.kind) : 'other',
          label: String(group.label == null ? '' : group.label).slice(0, 24),
          items: items.map(function (item) {
            return { label: String(item && item.label != null ? item.label : '').slice(0, 60), selected: !!(item && item.selected) };
          }),
          select: typeof group.select === 'function' ? group.select : null
        };
      }).filter(function (group) { return group.items.length && group.select; });
    }

    /*@DETECTORS@*/

    /*@BOOST@*/

    /*@AUDIO_ONLY@*/

    /*@AMBIENT_GLOW@*/

    /*@QUALITY@*/
    /*@SUBTITLES@*/

    function readOptions(video) {
      var groups = [];
      var provider = document[VIDEO_OPTIONS];
      if (typeof provider === 'function') {
        try {
          var offered = provider(video);
          if (Array.isArray(offered)) groups = normalizeGroups(offered);
        } catch (_) {}
      }
      // The `videoMenu` rules of a recipe (`video_menu.js`) are offered the same way.
      var menus = document[VIDEO_MENUS];
      if (typeof menus === 'function') {
        try {
          var offeredByRules = menus(video);
          if (Array.isArray(offeredByRules)) groups = groups.concat(normalizeGroups(offeredByRules));
        } catch (_) {}
      }
      // A library's groups fill in the kinds the recipe left out.
      normalizeGroups(libraryGroups(video)).forEach(function (group) {
        if (!groups.some(function (own) { return own.kind === group.kind; })) groups.push(group);
      });
      return groups;
    }

    function closeMenu() {
      if (!ui || !ui.menu) return;
      ui.menu.style.display = 'none';
      ui.menu.textContent = '';
      ui.menu.__group = -1;
      if (ui.menu.__opener) attr(ui.menu.__opener, 'aria-expanded', false);
      ui.menu.__opener = null;
    }

    // Closes the list and, for a reader at the keyboard, goes back to the button that opened it.
    function leaveMenu(assisted) {
      var opener = ui && ui.menu.__opener;
      closeMenu();
      if (assisted && opener && opener.focus) opener.focus();
    }

    // The list a button opens above the panel: a row per choice, the chosen one ticked. The same
    // button again closes it.
    function openList(key, opener, assisted, items, pick) {
      if (!ui) return;
      if (ui.menu.style.display === 'block' && ui.menu.__group === key) { closeMenu(); return; }
      closeMenu();
      ui.menu.__group = key;
      ui.menu.__opener = opener;
      attr(opener, 'aria-expanded', true);
      name(ui.menu, opener.__attr['aria-label']);
      var chosenRow = null;
      items.forEach(function (item, at) {
        var row = make('div', 'padding:11px 16px;white-space:nowrap;cursor:pointer;touch-action:manipulation;' +
          (item.selected ? 'font-weight:700' : 'font-weight:500;opacity:.85'));
        row.textContent = (item.selected ? '\u2713 ' : '\u2003') + item.label;
        control(row, function (byKey) {
          try { pick(at); } catch (_) {}
          leaveMenu(byKey);
          keepAlive();
          paint(focus());
        });
        attr(row, 'role', 'menuitemradio');
        attr(row, 'aria-checked', !!item.selected);
        name(row, item.label);
        if (item.selected || !chosenRow) chosenRow = row;
        ui.menu.appendChild(row);
      });
      ui.menu.style.display = 'block';
      if (assisted && chosenRow && chosenRow.focus) chosenRow.focus();
    }

    function openMenu(index, assisted) {
      var group = optionGroups.groups[index];
      if (!group) return;
      openList(index, ui.extras.children[index], assisted, group.items, function (at) {
        optionGroups.at = 0;
        group.select(at);
      });
    }

    function rateLabel(rate) {
      return (Math.round(rate * 100) / 100) + '\u00d7';
    }

    function openRates(video, assisted) {
      var now = video.playbackRate || 1;
      openList('rate', ui.pill, assisted, RATES.map(function (rate) {
        return { label: rateLabel(rate), selected: Math.abs(rate - now) < 0.001 };
      }), function (at) { setRate(RATES[at]); });
    }

    // The speed picked carries over to the next video on this page, and to other pages when the
    // reader asked to remember it.
    function setRate(rate) {
      panelRate = rate;
      if (wantsRemember) write({ rate: rate });
      var target = focus();
      if (!target) return;
      try {
        target.defaultPlaybackRate = rate;
        target.playbackRate = rate;
      } catch (_) {}
    }

    // Buttons for the groups, made again only when the groups change.
    function syncOptions(video) {
      var now = Date.now();
      if (now - optionGroups.at < 700) return;
      optionGroups.at = now;
      var groups = readOptions(video);
      var signature = JSON.stringify(groups.map(function (group) {
        return [group.kind, group.label, group.items];
      }));
      if (signature === optionGroups.signature) return;
      optionGroups.signature = signature;
      optionGroups.groups = groups;
      ui.extras.textContent = '';
      closeMenu();
      groups.forEach(function (group, index) {
        var icon = group.kind === 'captions' ? 'cc' : group.kind === 'audio' ? 'audio' : 'gear';
        // Read again first: a list the player changed since would open stale, then close at once.
        var opener = button(BUTTON, icon, function (target, assisted) {
          optionGroups.at = 0;
          syncOptions(target);
          openMenu(index, assisted);
        }, BUTTON_PAD);
        if (group.label) opener.title = group.label;
        attr(opener, 'aria-haspopup', 'menu');
        attr(opener, 'aria-expanded', false);
        var kind = group.kind === 'captions' ? labels.captions : group.kind === 'audio' ? labels.audioTrack :
          group.kind === 'quality' ? labels.quality : labels.settings;
        name(opener, group.label || kind);
        ui.extras.appendChild(opener);
      });
    }

    function cycleAudio(video) {
      var tracks = audioTracksOf(video);
      if (!tracks.length) return;
      var on = 0;
      tracks.forEach(function (track, index) { if (track.enabled) on = index; });
      var next = (on + 1) % tracks.length;
      tracks.forEach(function (track, index) { track.enabled = index === next; });
    }

    // A round button: `size` is what a finger can hit, `pad` keeps the icon inside it smaller.
    function button(size, icon, action, pad) {
      var element = make('div',
        'pointer-events:auto;display:flex;align-items:center;justify-content:center;box-sizing:border-box;' +
        'flex:none;width:' + size + 'px;height:' + size + 'px;padding:' + (pad || 0) + 'px;color:#fff;' +
        'border-radius:50%;touch-action:manipulation;cursor:pointer');
      setIcon(element, icon);
      control(element, function (assisted) {
        var video = focus();
        if (video) action(video, assisted);
        keepAlive();
        paint(focus());
      });
      return element;
    }

    // A thin bar the reader drags along: `onRatio(ratio, phase)` gets where on it the finger is, 0
    // to 1, as the press goes 'down', 'move's and lets go ('up'). The bar thickens and the knob
    // grows while it is held; given `describe`, a bubble over the knob says what the point means.
    function slider(height, onRatio, describe) {
      var track = make('div',
        'pointer-events:auto;position:relative;height:' + height + 'px;display:flex;align-items:center;' +
        'touch-action:none;cursor:pointer');
      var line = make('div',
        'position:relative;width:100%;height:4px;border-radius:2px;background:rgba(255,255,255,.28);' +
        'transition:height .12s ease-out');
      var fill = make('div',
        'position:absolute;z-index:2;left:0;top:0;bottom:0;width:0;border-radius:2px;background:#fff');
      var knob = make('div',
        'position:absolute;z-index:3;top:50%;left:0;width:14px;height:14px;margin:-7px 0 0 -7px;' +
        'border-radius:50%;background:#fff;box-shadow:0 1px 4px rgba(0,0,0,.45);transition:transform .12s ease-out');
      var loaded = make('div',
        'position:absolute;z-index:1;left:0;top:0;bottom:0;width:0;border-radius:2px;background:rgba(255,255,255,.4)');
      var bubble = make('div',
        'position:absolute;z-index:4;bottom:18px;left:0;display:none;transform:translateX(-50%);padding:5px 8px;' +
        'border-radius:8px;background:rgba(0,0,0,.85);font-size:12px;white-space:nowrap;pointer-events:none');
      line.appendChild(fill);
      line.appendChild(knob);
      line.appendChild(loaded);
      line.appendChild(bubble);
      track.appendChild(line);
      attr(track, 'role', 'slider');
      attr(track, 'tabindex', '0');
      attr(track, 'aria-valuemin', 0);
      var drag = false;
      var last = 0;
      function show(ratio) {
        fill.style.width = ratio * 100 + '%';
        knob.style.left = ratio * 100 + '%';
      }
      function held(on) {
        line.style.height = on ? '6px' : '4px';
        knob.style.transform = on ? 'scale(1.3)' : '';
        if (!on) bubble.style.display = 'none';
      }
      function at(event, phase) {
        var box = line.getBoundingClientRect();
        last = Math.min(1, Math.max(0, (event.clientX - box.left) / (box.width || 1)));
        // The knob follows the finger; `paint` leaves it alone while a drag is on.
        show(last);
        if (describe) {
          bubble.textContent = describe(last);
          bubble.style.left = last * 100 + '%';
          bubble.style.display = bubble.textContent ? 'block' : 'none';
        }
        onRatio(last, phase);
      }
      track.addEventListener('pointerdown', function (event) {
        stop(event);
        drag = true;
        dragging = true;
        held(true);
        try { track.setPointerCapture(event.pointerId); } catch (_) {}
        at(event, 'down');
        keepAlive();
      });
      track.addEventListener('pointermove', function (event) {
        if (!drag) return;
        stop(event);
        at(event, 'move');
        keepAlive();
      });
      var release = function (event) {
        if (!drag) return;
        stop(event);
        drag = false;
        dragging = false;
        held(false);
        onRatio(last, 'up');
      };
      track.addEventListener('pointerup', release);
      track.addEventListener('pointercancel', release);
      track.addEventListener('lostpointercapture', release);
      return {
        track: track,
        set: show,
        setLoaded: function (ratio) { loaded.style.width = ratio * 100 + '%'; }
      };
    }

    // The small player: the video is lifted out of the page into a box in the bottom right corner
    // that stays above everything, with its own close and play buttons, and goes back where it
    // was when the reader closes it. The page's own player is left empty meanwhile. It ends with
    // the video, or when the site loads another into the same player.
    var MINI_VIDEO_CSS = 'position:absolute!important;left:0!important;top:0!important;' +
      'width:100%!important;height:100%!important;max-width:none!important;max-height:none!important;' +
      'margin:0!important;padding:0!important;transform:none!important;object-fit:contain!important;' +
      'background:#000!important;opacity:1!important;visibility:visible!important;display:block!important';

    function miniButton(icon, size, place, action) {
      var element = make('div',
        'position:absolute;display:flex;align-items:center;justify-content:center;box-sizing:border-box;' +
        'width:' + size + 'px;height:' + size + 'px;padding:6px;border-radius:50%;background:rgba(0,0,0,.6);' +
        'color:#fff;touch-action:manipulation;cursor:pointer;' + place);
      setIcon(element, icon);
      control(element, action);
      return element;
    }

    function showPaused(toggle, paused) {
      setIcon(toggle, paused ? 'play' : 'pause');
      name(toggle, paused ? labels.play : labels.pause);
    }

    // The app moves this page to the corner as it is and opens the page again in its place.
    // Without an app to do that, the player stays over this page.
    function askAppToFloat() {
      try { window.webkit.messageHandlers.openmediaMini.postMessage({ float: true }); } catch (_) {}
    }

    // Tells the app whether the small player is up, so it can keep the page when a link is tapped.
    function tellApp(up) {
      try { window.webkit.messageHandlers.openmediaMini.postMessage(up); } catch (_) {}
    }


    // ---- Players the page embeds in a frame ----
    // A frame cannot be reached from the page (another site's), and its touches do not reach the
    // page. So the controls run in the frame too, on the video there, and ask the page by message
    // for what only the page can do: the frame is moved to the corner as it is (moving it in the
    // document would load it again), and the app is told, from the page only.

    function frameBig() {
      var area = (window.innerWidth || 0) * (window.innerHeight || 0);
      var screenArea = ((window.screen && window.screen.width) || 400) * ((window.screen && window.screen.height) || 800);
      return area >= MIN_VIDEO_SHARE * screenArea;
    }

    function toPage(message) {
      try { window.parent.postMessage(message, '*'); } catch (_) {}
    }

    // The page's frames, those inside shadow roots too.
    function allFrames() {
      var found = Array.prototype.slice.call(document.querySelectorAll('iframe'));
      var roots = window[SHADOWS];
      if (roots) {
        roots.forEach(function (root) {
          if (!root.host || !root.host.isConnected) return;
          root.querySelectorAll('iframe').forEach(function (frame) { found.push(frame); });
        });
      }
      return found;
    }

    // The frame that is the page's player: the biggest on screen, over the share a video needs.
    function playerFrame() {
      if (framed) return null;
      var height = window.innerHeight || document.documentElement.clientHeight;
      var width = window.innerWidth || document.documentElement.clientWidth;
      var best = null;
      var bestArea = 0;
      allFrames().forEach(function (frame) {
        if (!frame.isConnected || (mini && mini.frame === frame)) return;
        var box = frame.getBoundingClientRect();
        var seen = Math.max(0, Math.min(box.bottom, height) - Math.max(box.top, 0)) *
          Math.max(0, Math.min(box.right, width) - Math.max(box.left, 0));
        if (seen > bestArea && seen >= MIN_VIDEO_SHARE * width * height) {
          best = frame;
          bestArea = seen;
        }
      });
      return best;
    }

    function frameOf(source) {
      var found = null;
      allFrames().forEach(function (frame) { if (frame.contentWindow === source) found = frame; });
      return found;
    }

    function tellFrame(frame, message) {
      try { frame.contentWindow.postMessage(message, '*'); } catch (_) {}
    }

    /** Hands the choices to the frames of this page, which hand them on to theirs. */
    function passConfig() {
      allFrames().forEach(function (frame) { tellFrame(frame, { om: 'config', config: config }); });
    }

    var FRAME_CSS_PROPS = ['position', 'right', 'bottom', 'left', 'top', 'width', 'height', 'z-index',
      'border-radius', 'margin', 'max-width', 'max-height', 'transform', 'background'];

    // The frame follows the box the small player's buttons are in.
    function syncFrame(state) {
      if (!state || !state.frame) return;
      var box = state.root.style;
      var frame = state.frame.style;
      frame.setProperty('right', box.right, 'important');
      frame.setProperty('bottom', box.bottom, 'important');
      frame.setProperty('width', box.width, 'important');
      frame.setProperty('height', box.height, 'important');
      frame.setProperty('border-radius', box.borderRadius, 'important');
      frame.setProperty('transition', box.transition || 'none', 'important');
      frame.setProperty('visibility', 'visible', 'important');
    }

    function viewport() {
      return {
        width: window.innerWidth || document.documentElement.clientWidth || 400,
        height: window.innerHeight || document.documentElement.clientHeight || 800
      };
    }

    function miniSize(ratio, screen) {
      var width = Math.round(Math.min(MINI_MAX, screen.width * MINI_SHARE));
      return { width: width, height: Math.round(Math.min(screen.height * 0.32, Math.max(90, width / ratio))) };
    }

    // A turned phone or a resized window: the small player takes its size for the new screen and
    // stays inside it, near where the reader left it. A drag or a settle under way paints it itself.
    function fitMini() {
      var state = mini;
      if (!state || miniWindowed || state.root.style.transition || (drag && drag.engaged) || frameDrag) return;
      var screen = viewport();
      var size = miniSize(state.ratio, screen);
      state.width = size.width;
      state.height = size.height;
      state.right = Math.max(0, Math.min(screen.width - size.width, state.right));
      state.bottom = Math.max(0, Math.min(screen.height - size.height, state.bottom));
      ['right', 'bottom', 'width', 'height'].forEach(function (name) {
        state.root.style[name] = state[name] + 'px';
      });
      syncFrame(state);
    }

    function miniOnFrame(frame, from) {
      if (mini || !frame.isConnected || !frame.parentNode) return;
      var screen = viewport();
      var screenWidth = screen.width;
      var screenHeight = screen.height;
      var here = frame.getBoundingClientRect();
      var ratio = here.width > 0 && here.height > 0 ? here.width / here.height : 16 / 9;
      var size = miniSize(ratio, screen);
      var width = size.width;
      var height = size.height;
      var start = {
        right: screenWidth - here.right, bottom: screenHeight - here.bottom,
        width: here.width, height: here.height
      };
      var root = make('div',
        'position:fixed;right:' + (from ? start.right : MINI_EDGE) + 'px;bottom:' + (from ? start.bottom : MINI_BOTTOM) +
        'px;width:' + (from ? start.width : width) + 'px;height:' + (from ? start.height : height) +
        'px;z-index:2147483647;pointer-events:none;border-radius:' + (from ? 0 : 12) + 'px;touch-action:none');
      root.setAttribute('data-openmedia-mini', '');
      var state = {
        frame: frame, video: null, root: root,
        marker: document.createElement('div'),
        style: frame.getAttribute('style'),
        right: MINI_EDGE, bottom: MINI_BOTTOM, width: width, height: height, ratio: ratio,
        start: from ? start : null, stops: []
      };
      // Its place in the page stays as it was, so the page does not move under the reader.
      state.marker.setAttribute('style', 'width:' + here.width + 'px;height:' + here.height + 'px;display:block;' +
        'flex:none;visibility:hidden');
      var close = miniButton('close', 28, 'top:6px;right:6px', function () { miniOff(); });
      var expand = miniButton('expand', 28, 'top:6px;left:6px', function () {
        try { window.webkit.messageHandlers.openmediaMini.postMessage({ expand: true }); } catch (_) { miniOff(); }
      });
      var toggle = miniButton('pause', 34, 'left:6px;bottom:6px', function () { tellFrame(frame, { om: 'toggle' }); });
      state.toggle = toggle;
      name(close, labels.close);
      name(expand, labels.expand);
      name(toggle, labels.pause);
      [close, expand, toggle].forEach(function (button) { button.style.pointerEvents = 'auto'; root.appendChild(button); });
      frame.parentNode.insertBefore(state.marker, frame);
      frame.style.setProperty('position', 'fixed', 'important');
      frame.style.setProperty('z-index', '2147483646', 'important');
      frame.style.setProperty('margin', '0', 'important');
      frame.style.setProperty('max-width', 'none', 'important');
      frame.style.setProperty('max-height', 'none', 'important');
      frame.style.setProperty('transform', 'none', 'important');
      frame.style.setProperty('overflow', 'hidden', 'important');
      frame.style.setProperty('-webkit-mask-image', '-webkit-radial-gradient(white, black)', 'important');
      frame.style.setProperty('left', 'auto', 'important');
      frame.style.setProperty('top', 'auto', 'important');
      frame.style.setProperty('box-shadow', '0 6px 24px rgba(0,0,0,.5)', 'important');
      (document.documentElement || document.body).appendChild(root);
      mini = state;
      syncFrame(state);
      var watchdog = setInterval(function () { if (!frame.isConnected) miniOff(); }, 500);
      state.stops.push(function () { clearInterval(watchdog); });
      tellApp(true);
      tellFrame(frame, { om: 'mini', on: true });
    }

    var frameDrag = null; // in the page: a drag that began in a frame

    // What a frame says to the page.
    function onFrameMessage(event) {
      var data = event.data;
      if (!data || typeof data.om !== 'string') return;
      if (!framed) {
        var frame = frameOf(event.source);
        if (!frame) return;
        if (data.om === 'drag-start') {
          var top = window.scrollY || (document.scrollingElement && document.scrollingElement.scrollTop) || 0;
          var ok = !mini && dragOn() && !onFeedPage() && !document.hidden && !window.__openmediaHold &&
            top <= 1 && frame === playerFrame();
          frameDrag = ok ? { frame: frame, rect: frame.getBoundingClientRect() } : null;
          tellFrame(frame, { om: 'drag-ok', ok: ok });
        } else if (data.om === 'drag-move' && frameDrag && frameDrag.frame === frame) {
          if (!mini) {
            var rect = frameDrag.rect;
            miniOnFrame(frame, { left: rect.left, right: rect.right, top: rect.top, bottom: rect.bottom });
          }
          var reach = (window.innerHeight || document.documentElement.clientHeight || 800) * DRAG_REACH;
          frameDrag.progress = Math.min(1, Math.max(0, data.dy / reach));
          miniDrag(frameDrag.progress);
        } else if (data.om === 'drag-end' && frameDrag && frameDrag.frame === frame) {
          var held = frameDrag;
          frameDrag = null;
          if (!mini || mini.frame !== frame) return;
          ghostUntil = Date.now() + GHOST_MS;
          var keep = !data.cancelled && ((held.progress || 0) >= DRAG_COMMIT ||
            (data.speed > DRAG_FLICK && (held.progress || 0) > 0.08));
          if (keep) settleMini(function () { miniDrag(1); }, askAppToFloat);
          else settleMini(function () { miniDrag(0); }, miniOff);
        } else if (data.om === 'float') {
          miniOnFrame(frame);
          askAppToFloat();
        } else if (data.om === 'unfloat') {
          miniOff();
        } else if (data.om === 'paused' && mini && mini.frame === frame && mini.toggle) {
          showPaused(mini.toggle, data.paused);
        }
        return;
      }
      if (event.source !== window.parent) return;
      if (data.om === 'drag-ok') {
        if (drag) drag.ok = !!data.ok;
      } else if (data.om === 'mini') {
        parentMini = !!data.on;
        if (parentMini) hide();
      } else if (data.om === 'toggle') {
        var video = focus();
        if (!video) return;
        if (video.paused) { try { video.play().catch(function () {}); } catch (_) {} } else video.pause();
        toPage({ om: 'paused', paused: video.paused });
      } else if (data.om === 'config' && data.config && typeof data.config === 'object') {
        // A frame is not reached by the page's new script until it loads again, so the page that
        // took new choices passes them on: the panel in a frame then follows a switch at once.
        config = data.config;
        applyChoices();
        passConfig();
        tick();
      }
    }

    function miniOn(video, from) {
      if (mini || !video.parentNode) return;
      var screen = viewport();
      var ratio = video.videoWidth > 0 && video.videoHeight > 0 ? video.videoWidth / video.videoHeight : 16 / 9;
      var size = miniSize(ratio, screen);
      var width = size.width;
      var height = size.height;
      // Started by a drag, it begins where the video was, full size, and the finger shrinks it.
      var start = from ? {
        right: screen.width - from.right, bottom: screen.height - from.bottom,
        width: from.right - from.left, height: from.bottom - from.top
      } : null;
      var root = make('div',
        'position:fixed;right:' + (start ? start.right : MINI_EDGE) + 'px;bottom:' + (start ? start.bottom : MINI_BOTTOM) +
        'px;width:' + (start ? start.width : width) + 'px;height:' + (start ? start.height : height) +
        'px;z-index:2147483647;background:#000;border-radius:' + (start ? 0 : 12) + 'px;overflow:hidden;' +
        'box-shadow:0 6px 24px rgba(0,0,0,.5);touch-action:none;-webkit-user-select:none;user-select:none;' +
        // WebKit draws a video layer over its container's rounded corners unless the container is masked.
        '-webkit-mask-image:-webkit-radial-gradient(white,black)');
      root.setAttribute('data-openmedia-mini', '');
      var state = {
        video: video,
        root: root,
        marker: document.createComment('openmedia-mini'),
        style: video.getAttribute('style'),
        src: video.currentSrc,
        playing: !video.paused,
        right: MINI_EDGE,
        bottom: MINI_BOTTOM,
        width: width,
        height: height,
        ratio: ratio,
        start: start,
        stops: []
      };
      var close = miniButton('close', 28, 'top:6px;right:6px', function () { miniOff(); });
      // Back to the page as it was: the app puts the page in front again (the page it opened in its
      // place is closed) and the video back in it. Without an app, the video goes back to its place.
      var expand = miniButton('expand', 28, 'top:6px;left:6px', function () {
        try { window.webkit.messageHandlers.openmediaMini.postMessage({ expand: true }); } catch (_) { miniOff(); }
      });
      // The player plays until the reader pauses it: a site's own pausing (a feed pausing what it
      // thinks is out of view, Instagram's Reels) is refused, and a pause that gets past that is
      // undone a few times. Only this button pauses it.
      state.wantsPlay = !video.paused;
      state.allowPause = false;
      state.undone = [];
      var nativePause = video.pause;
      video.pause = function () {
        if (state.allowPause || window.__openmediaHold) return nativePause.apply(video, arguments);
      };
      state.stops.push(function () { delete video.pause; });
      var toggle = miniButton(video.paused ? 'play' : 'pause', 34, 'left:6px;bottom:6px', function () {
        if (video.paused) {
          state.wantsPlay = true;
          try { video.play().catch(function () {}); } catch (_) {}
        } else {
          state.wantsPlay = false;
          state.allowPause = true;
          try { nativePause.call(video); } finally { state.allowPause = false; }
        }
      });
      var sync = function () { showPaused(toggle, video.paused); };
      name(close, labels.close);
      name(expand, labels.expand);
      sync();
      var listen = function (name, handler) {
        video.addEventListener(name, handler);
        state.stops.push(function () { video.removeEventListener(name, handler); });
      };
      listen('play', sync);
      listen('pause', sync);
      listen('pause', function () {
        var now = Date.now();
        state.undone = state.undone.filter(function (at) { return now - at < MINI_UNDO_WINDOW_MS; });
        if (window.__openmediaHold || !state.wantsPlay || video.ended || state.undone.length >= MINI_UNDO_MAX) return;
        state.undone.push(now);
        setTimeout(function () {
          if (mini === state && state.wantsPlay && !window.__openmediaHold && video.paused && !video.ended) {
            try { video.play().catch(function () {}); } catch (_) {}
          }
        }, 50);
      });
      listen('ended', function () { miniOff(); });
      // A site that reuses its player for the next video loads it into this one.
      listen('loadstart', function () { if (video.currentSrc !== state.src) miniOff(); });
      // Dragged by any part that is not a button.
      var from = null;
      root.addEventListener('pointerdown', function (event) {
        stop(event);
        if (miniWindowed) return;
        from = { x: event.clientX, y: event.clientY, right: state.right, bottom: state.bottom };
        try { root.setPointerCapture(event.pointerId); } catch (_) {}
      });
      root.addEventListener('pointermove', function (event) {
        if (!from) return;
        stop(event);
        var screen = viewport();
        state.right = Math.max(0, Math.min(screen.width - state.width, from.right - (event.clientX - from.x)));
        state.bottom = Math.max(0, Math.min(screen.height - state.height, from.bottom - (event.clientY - from.y)));
        root.style.right = state.right + 'px';
        root.style.bottom = state.bottom + 'px';
      });
      var release = function (event) {
        if (!from) return;
        stop(event);
        from = null;
      };
      root.addEventListener('pointerup', release);
      root.addEventListener('pointercancel', release);

      video.parentNode.insertBefore(state.marker, video);
      root.appendChild(video);
      video.style.cssText = MINI_VIDEO_CSS;
      root.appendChild(close);
      root.appendChild(expand);
      root.appendChild(toggle);
      (document.documentElement || document.body).appendChild(root);
      // The site's player keeps styling its video: the box's styles are put back when it does, at
      // most a few times a second and a limited number of times. Putting them back on every
      // change would make this and a player that restyles on every change feed each other
      // without end, which hangs the page.
      var checking = 0;
      var fights = 0;
      var kept = function () {
        var style = video.style;
        return typeof style.getPropertyPriority !== 'function' ||
          (style.getPropertyPriority('position') === 'important' &&
            style.getPropertyPriority('width') === 'important' &&
            style.getPropertyPriority('height') === 'important');
      };
      var watch = new MutationObserver(function () {
        if (checking || fights >= MINI_FIGHTS) return;
        checking = setTimeout(function () {
          checking = 0;
          if (kept()) return;
          fights += 1;
          video.style.cssText = MINI_VIDEO_CSS;
        }, MINI_RECHECK_MS);
      });
      watch.observe(video, { attributes: true, attributeFilter: ['style'] });
      state.stops.push(function () { watch.disconnect(); clearTimeout(checking); });
      // A site that disposes its player (YouTube, navigating inside the page) takes the video out of
      // the player's box: a box without its video is closed, not left black and silent.
      var watchdog = setInterval(function () {
        if (!video.isConnected || video.parentNode !== root) miniOff();
      }, 500);
      state.stops.push(function () { clearInterval(watchdog); });
      mini = state;
      tellApp(true);
      if (state.playing && video.paused) { try { video.play().catch(function () {}); } catch (_) {} }
    }

    // Dragging the player down on a watch page, from the top of the page, shrinks it into the small
    // player as the finger goes, as the YouTube app does; let go far enough (or flick) and it
    // stays, short of that it goes back. Not in a feed, where a swipe down is the way to the
    // previous video, and not sideways (a seek) or up (a scroll).
    var drag = null;

    // The app's own pull to refresh would take a drag down from the top of the page, and decides
    // before the page can say anything about a touch that has just begun. So the page says so in
    // advance: while a watch page is at its top with its video on screen, it counts as scrolled.
    var refreshHeld = false;
    function syncRefreshHold() {
      if (framed) return;
      var top = window.scrollY || (document.scrollingElement && document.scrollingElement.scrollTop) || 0;
      var want = !mini && !document.hidden && dragOn() && !onFeedPage() && watchPage() && top <= 1 && !!(focus() || playerFrame());
      if (want === refreshHeld) return;
      refreshHeld = want;
      document[REFRESH_HOLD] = want;
      try { window.openmediaScroll.postMessage(want ? '1' : '0'); } catch (_) {}
      try { window.webkit.messageHandlers.openmediaScroll.postMessage(want ? 1 : 0); } catch (_) {}
    }

    function miniDrag(progress) {
      if (!mini || !mini.start) return;
      var a = mini.start;
      var mix = function (from, to) { return Math.round(from + (to - from) * progress); };
      mini.root.style.right = mix(a.right, mini.right) + 'px';
      mini.root.style.bottom = mix(a.bottom, mini.bottom) + 'px';
      mini.root.style.width = mix(a.width, mini.width) + 'px';
      mini.root.style.height = mix(a.height, mini.height) + 'px';
      mini.root.style.borderRadius = Math.round(12 * progress) + 'px';
      syncFrame(mini);
    }

    function settleMini(to, then) {
      var state = mini;
      if (!state) return;
      state.root.style.transition = 'right,bottom,width,height,border-radius'.split(',').map(function (name) {
        return name + ' ' + DRAG_SETTLE_MS + 'ms ease-out';
      }).join(',');
      syncFrame(state);
      to();
      setTimeout(function () {
        if (mini !== state) return;
        state.root.style.transition = '';
        syncFrame(state);
        then();
      }, DRAG_SETTLE_MS + 20);
    }

    // Where a touch is. In a frame that the page then moves under the finger, the position in the
    // frame stands still while the finger goes on; the position on the screen does not.
    function touchX(touch) { return framed && typeof touch.screenX === 'number' ? touch.screenX : touch.clientX; }
    function touchY(touch) { return framed && typeof touch.screenY === 'number' ? touch.screenY : touch.clientY; }

    // A site's press and hold for double speed (YouTube's) starts with the touch, and since the page
    // keeps the rest of a drag from the site, the touch never ends for it: the speed would stay
    // doubled. The speed the video had is kept while the drag lasts, and a little after.
    function holdRate(video, rate) {
      var back = function () { if (video.playbackRate !== rate) video.playbackRate = rate; };
      video.addEventListener('ratechange', back);
      back();
      return function (after) {
        setTimeout(function () {
          video.removeEventListener('ratechange', back);
          back();
        }, after);
      };
    }

    // The same press never ends for the site either, so its hold-for-double-speed indicator (the
    // "2x" badge) would stay on the video after the small player is dismissed. Tell the page the
    // touch is over, as a cancel on the element it began on.
    function cancelSiteTouch(target) {
      if (!target || !target.isConnected) return;
      var names = ['pointercancel', 'touchcancel'];
      names.forEach(function (name) {
        try {
          var cancel = name === 'touchcancel' && typeof TouchEvent === 'function' ?
            new TouchEvent(name, { bubbles: true, cancelable: false, touches: [], targetTouches: [], changedTouches: [] }) :
            typeof PointerEvent === 'function' ? new PointerEvent(name, { bubbles: true, cancelable: false, pointerType: 'touch' }) : null;
          if (cancel) target.dispatchEvent(cancel);
        } catch (_) {}
      });
    }

    function dragStart(event) {
      drag = null;
      if (mini || !event.touches || event.touches.length !== 1 || document.hidden || window.__openmediaHold) return;
      if (framed && (parentMini || !frameBig())) return;
      if (!dragOn() || onFeedPage() || !watchPage() || inPanel(event.target)) return;
      var top = window.scrollY || (document.scrollingElement && document.scrollingElement.scrollTop) || 0;
      if (top > 1) return;
      // The page's own video, or its frame: a touch on a frame goes to the frame's own copy of the
      // controls, but one that lands on something laid over it (an ad's catcher) comes here.
      var video = focus();
      var frame = video ? null : playerFrame();
      if (!video && !frame) return;
      var touch = event.touches[0];
      var box = video ? boxOf(video) : frame.getBoundingClientRect();
      if (!(touch.clientX >= box.left && touch.clientX <= box.right && touch.clientY >= box.top && touch.clientY <= box.bottom)) return;
      if (video && onSiteButton(event.target, video)) return;
      drag = {
        video: video, frame: frame, rate: video ? video.playbackRate : 1, x: touchX(touch), y: touchY(touch), engaged: false,
        box: { left: box.left, right: box.right, top: box.top, bottom: box.bottom }, target: event.target,
        last: { y: touchY(touch), at: Date.now() }, speed: 0, ok: false
      };
      // In a frame only the page knows whether it is at its top and this is its player.
      if (framed) toPage({ om: 'drag-start' });
    }

    function dragMove(event) {
      if (!drag || !event.touches || !event.touches.length) return;
      var touch = event.touches[0];
      var dx = touchX(touch) - drag.x;
      var dy = touchY(touch) - drag.y;
      if (!drag.engaged) {
        if (Math.abs(dx) > DRAG_SLOP && Math.abs(dx) >= Math.abs(dy)) { drag = null; return; }
        if (dy < -DRAG_SLOP) { drag = null; return; }
        if (dy < DRAG_SLOP || dy < Math.abs(dx) * 1.4) return;
        if (framed) {
          if (!drag.ok) return;
          hide();
        } else {
          hide();
          if (drag.frame) miniOnFrame(drag.frame, drag.box); else miniOn(drag.video, drag.box);
          if (!mini) { drag = null; return; }
        }
        drag.engaged = true;
        if (drag.video) drag.release = holdRate(drag.video, drag.rate);
      }
      event.stopImmediatePropagation();
      if (event.cancelable) event.preventDefault();
      var now = Date.now();
      if (now > drag.last.at) drag.speed = (touchY(touch) - drag.last.y) / (now - drag.last.at);
      drag.last = { y: touchY(touch), at: now };
      if (framed) {
        toPage({ om: 'drag-move', dy: dy });
        return;
      }
      var reach = (window.innerHeight || document.documentElement.clientHeight || 800) * DRAG_REACH;
      drag.progress = Math.min(1, Math.max(0, dy / reach));
      miniDrag(drag.progress);
    }

    function dragEnd(event, cancelled) {
      var held = drag;
      drag = null;
      if (held && held.release) held.release(HOLD_RATE_MS);
      if (held && held.engaged && !framed) cancelSiteTouch(held.target);
      if (!held || !held.engaged || (!framed && !mini)) return;
      event.stopImmediatePropagation();
      if (event.cancelable) event.preventDefault();
      ghostUntil = Date.now() + GHOST_MS;
      if (framed) {
        toPage({ om: 'drag-end', speed: held.speed, cancelled: !!cancelled });
        return;
      }
      var keep = !cancelled && (held.progress >= DRAG_COMMIT || (held.speed > DRAG_FLICK && held.progress > 0.08));
      if (keep) {
        settleMini(function () { miniDrag(1); }, askAppToFloat);
      } else {
        settleMini(function () { miniDrag(0); }, miniOff);
      }
    }

    // The app moved this page into a small window of its own in the corner: the player fills it.
    var MINI_WINDOW_STYLE = 'html,body{background:transparent!important}body{visibility:hidden!important}';
    function miniWindow(on) {
      miniWindowed = !!on;
      if (!on) document.documentElement.style.visibility = '';
      var sheet = document.getElementById('openmedia-mini-window');
      if (on && !sheet) {
        sheet = make('style', '');
        sheet.id = 'openmedia-mini-window';
        sheet.textContent = MINI_WINDOW_STYLE;
        (document.head || document.documentElement).appendChild(sheet);
      } else if (!on && sheet && sheet.parentNode) {
        sheet.parentNode.removeChild(sheet);
      }
      if (!mini) return;
      var css = on ?
        'right:0;bottom:0;width:100%;height:100%;border-radius:12px;box-shadow:none' :
        'right:' + mini.right + 'px;bottom:' + mini.bottom + 'px;width:' + mini.width + 'px;height:' + mini.height + 'px;border-radius:12px;box-shadow:0 6px 24px rgba(0,0,0,.5)';
      var parts = css.split(';');
      parts.forEach(function (part) {
        var pair = part.split(/:(.+)/);
        mini.root.style.setProperty(pair[0], pair[1]);
      });
      syncFrame(mini);
    }

    function miniOff() {
      var state = mini;
      if (!state) return;
      mini = null;
      tellApp(false);
      state.stops.forEach(function (step) { try { step(); } catch (_) {} });
      if (state.frame) {
        if (state.style === null) state.frame.removeAttribute('style'); else state.frame.setAttribute('style', state.style);
        if (state.marker.parentNode) state.marker.parentNode.removeChild(state.marker);
        if (state.root.parentNode) state.root.parentNode.removeChild(state.root);
        tellFrame(state.frame, { om: 'mini', on: false });
        if (miniWindowed) document.documentElement.style.visibility = 'hidden';
        return;
      }
      var video = state.video;
      // A marker whose container the site has removed is not a way home.
      var home = state.marker.isConnected ? state.marker.parentNode : null;
      if (state.style === null) video.removeAttribute('style'); else video.setAttribute('style', state.style);
      if (home) {
        home.insertBefore(video, state.marker);
        home.removeChild(state.marker);
      } else {
        video.pause();
      }
      if (state.root.parentNode) state.root.parentNode.removeChild(state.root);
      if (miniWindowed) document.documentElement.style.visibility = 'hidden';
      if (home && state.wantsPlay && video.paused && !video.ended) {
        try { video.play().catch(function () {}); } catch (_) {}
      }
    }

    // The panel: the small player and full screen in its top corners, back, play and forward in
    // the middle, a row (mute and volume, the site's options, speed) and the seek bar between the
    // time played and the time left, fixed above the bottom edge. Everything is made here as plain
    // elements and nothing is read back from the site.
    // Where the panel lives: the page's body, or the element the page has made full screen (all
    // else is hidden under it). A site that swaps its body out takes the panel with it, so it is
    // put back rather than left showing nowhere.
    function mount() {
      if (!ui) return;
      var full = document.fullscreenElement || document.webkitFullscreenElement;
      var parent = full && full.tagName !== 'VIDEO' && full.tagName !== 'IFRAME' ? full :
        (document.body || document.documentElement);
      if (parent && ui.root.parentNode !== parent) parent.appendChild(ui.root);
    }

    // A video the reader cannot start from here is the site's again: the panel goes, and taps
    // reach the site's own controls until the video loads something.
    function giveUp(video) {
      failed.add(video);
      if (focus() === video) hide();
    }

    function broken(video) {
      return failed.has(video) || !!video.error || video.networkState === 3;
    }

    // A video that has never loaded may have nothing of its own to play yet: what the site laid
    // over it (a play button, a poster), or its own handler on a video with no source at all, is
    // what starts it. That tap is the site's, with the rest of its events.
    function siteTurn(video, hit) {
      var at = leftToSite.get(video);
      if (at !== undefined && Date.now() - at < GHOST_MS) return true;
      return video.readyState === 0 && video.currentTime === 0 && (hit !== video || video.networkState === 0);
    }

    function togglePlay(target) {
      var feed = document[USER_PAUSE];
      if (target.paused) {
        if (typeof feed === 'function') feed(target, false);
        try {
          var played = target.play();
          // An aborted play was overtaken by a pause or by the site loading another source.
          if (played) played.catch(function (error) { if (!error || error.name !== 'AbortError') giveUp(target); });
        } catch (_) { giveUp(target); }
      } else {
        if (typeof feed === 'function') feed(target, true);
        target.pause();
      }
    }

    /** The reader's sound for the videos that follow: kept for the page, and across pages with Remember. */
    function choose(sound) {
      panelSound = sound;
      if (wantsRemember) write(sound);
    }

    function toggleMute(target) {
      target.muted = !target.muted;
      if (!target.muted && shownVolume(target) === 0) setVolume(target, 1);
      choose({ muted: target.muted, volume: target.volume });
    }

    // Dragging the bar up, or a key, unmutes the video.
    function changeVolume(target, ratio) {
      setVolume(target, ratio);
      if (ratio > 0 && target.muted) target.muted = false;
      choose({ muted: target.muted, volume: target.volume });
    }

    function toggleFloat(target) {
      if (framed) {
        toPage({ om: parentMini ? 'unfloat' : 'float' });
      } else if (mini) {
        miniOff();
      } else {
        miniOn(target);
        askAppToFloat();
      }
      hide();
    }

    // What a point of the seek bar is: a time of the video, or how far behind live.
    function describeSeek(ratio) {
      var target = focus();
      var range = target && rangeOf(target);
      if (!range) return '';
      var span = range.end - range.start;
      return range.live ? '-' + clock((1 - ratio) * span) : clock(ratio * span);
    }

    function build(video) {
      if (ui) { mount(); return ui; }
      var parent = document.body || document.documentElement;
      if (!parent) return null;
      var root = make('div',
        'position:fixed;left:0;right:0;z-index:2147483646;display:none;pointer-events:none;' +
        'font:600 13px/1 -apple-system,system-ui,sans-serif;color:#fff;font-variant-numeric:tabular-nums;' +
        '-webkit-user-select:none;user-select:none;transition:opacity .16s ease-out');
      root.setAttribute('data-openmedia-controls', '');
      attr(root, 'role', 'group');
      // At most a comfortable width, centred, on a tablet, a turned phone or a desktop window.
      var card = make('div',
        'position:relative;pointer-events:auto;box-sizing:border-box;width:calc(100% - 24px);max-width:560px;' +
        'margin:0 auto;padding:8px 10px 2px;border-radius:20px;background:rgba(18,18,18,.66);' +
        'border:1px solid rgba(255,255,255,.08);box-shadow:0 8px 28px rgba(0,0,0,.35);' +
        '-webkit-backdrop-filter:blur(14px) saturate(1.4);backdrop-filter:blur(14px) saturate(1.4)');
      var transport = make('div',
        'display:flex;align-items:center;justify-content:center;gap:28px;padding:2px 0 4px');
      var back = button(48, 'back', function (target) { skip(target, -skipSeconds()); }, 10);
      var toggle = button(60, 'pause', togglePlay, 15);
      toggle.style.background = 'rgba(255,255,255,.18)';
      var forward = button(48, 'forward', function (target) { skip(target, skipSeconds()); }, 10);
      transport.appendChild(back);
      transport.appendChild(toggle);
      transport.appendChild(forward);
      var row = make('div', 'display:flex;align-items:center;gap:2px;min-height:' + BUTTON + 'px');
      var mute = button(BUTTON, 'sound', toggleMute, BUTTON_PAD);
      // The volume of the device on Android, where a site's player resets its own; the video's own
      // volume elsewhere, and no bar where that cannot be set.
      var volume = slider(BUTTON, function (ratio, phase) {
        var target = focus();
        if (!target || phase === 'up') return;
        changeVolume(target, ratio);
        paint(target);
        // A site that puts the volume back (or a platform that ignores it) only leaves the ends:
        // when a middle value does not hold, the bar is no use on this page and goes.
        if (!volumeBridge && ratio > 0.05 && ratio < 0.95) {
          setTimeout(function () {
            if (Math.abs(target.volume - ratio) > 0.05) {
              volumeSettable = false;
              paint(target);
            }
          }, 400);
        }
      });
      volume.track.style.cssText += ';flex:0 1 96px;min-width:56px;margin-right:6px';
      var floatButton = button(BUTTON, 'pip', toggleFloat, 10);
      var fullButton = button(BUTTON, 'fullscreen', toggleFullscreen, 10);
      var spacer = make('span', 'flex:1 1 0');
      var pill = make('span',
        'pointer-events:auto;flex:none;margin-left:4px;padding:8px 12px;border-radius:999px;' +
        'background:rgba(255,255,255,.18);touch-action:manipulation;cursor:pointer');
      control(pill, function (assisted) {
        var target = focus();
        if (target) openRates(target, assisted);
        keepAlive();
      });
      attr(pill, 'aria-haspopup', 'menu');
      attr(pill, 'aria-expanded', false);
      var boost = make('span',
        'pointer-events:auto;flex:none;padding:8px 6px;font-size:12px;color:#fff;' +
        'touch-action:manipulation;cursor:pointer');
      control(boost, function () {
        var target = focus();
        if (target) {
          if (boostOffersRestore(target)) boostRestore(target); else boostCycle(target);
        }
        keepAlive();
        paint(focus());
      });
      var extras = make('span', 'display:flex;align-items:center;gap:2px');
      var cc = button(BUTTON, 'cc', cycleCaptions, BUTTON_PAD);
      var audio = button(BUTTON, 'audio', cycleAudio, BUTTON_PAD);
      var note = make('span',
        'font-size:12px;opacity:.85;max-width:96px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap');
      cc.style.display = 'none';
      audio.style.display = 'none';
      row.appendChild(mute);
      row.appendChild(volume.track);
      row.appendChild(boost);
      row.appendChild(spacer);
      row.appendChild(cc);
      row.appendChild(audio);
      row.appendChild(note);
      row.appendChild(extras);
      row.appendChild(pill);
      // The seek bar between the time played and the time left. A finger on it seeks a few times a
      // second as it moves, and to the exact point when it lets go.
      var times = make('div', 'display:flex;align-items:center;gap:10px;font-size:12px');
      var played = make('span', 'flex:none;min-width:34px;opacity:.9');
      // The seek bar's value says both times.
      attr(played, 'aria-hidden', true);
      var left = make('span',
        'pointer-events:auto;flex:none;min-width:34px;text-align:right;opacity:.9;padding:8px 0;' +
        'touch-action:manipulation;cursor:pointer');
      var seekAt = 0;
      var seek = slider(30, function (ratio, phase) {
        var target = focus();
        var range = target && rangeOf(target);
        if (!range) return;
        var now = Date.now();
        if (phase === 'move' && now - seekAt < SEEK_STEP_MS) return;
        seekAt = now;
        seekTo(target, range, ratio, phase === 'move');
        paint(target);
      }, describeSeek);
      seek.track.style.cssText += ';flex:1 1 auto';
      seek.track.__keys = function (key) {
        var target = focus();
        var range = target && rangeOf(target);
        if (!range) return;
        if (key === 'home') seekTo(target, range, 0);
        else if (key === 'end') seekTo(target, range, 1);
        else skip(target, (key === 'arrowleft' || key === 'arrowdown' ? -1 : 1) * skipSeconds());
      };
      volume.track.__keys = function (key) {
        var target = focus();
        if (!target) return;
        var step = key === 'arrowleft' || key === 'arrowdown' ? -VOLUME_STEP : VOLUME_STEP;
        var level = key === 'home' ? 0 : key === 'end' ? 1 : shownVolume(target) + step;
        changeVolume(target, Math.min(1, Math.max(0, level)));
      };
      // The time left, or the length; on a live stream, a tap goes back to live.
      control(left, function () {
        var target = focus();
        var range = target && rangeOf(target);
        if (range && range.live) goLive(target, range);
        else showTotal = !showTotal;
        keepAlive();
        paint(target);
      });
      times.appendChild(played);
      times.appendChild(seek.track);
      times.appendChild(left);
      floatButton.style.cssText += ';position:absolute;top:6px;left:6px';
      fullButton.style.cssText += ';position:absolute;top:6px;right:6px';
      card.appendChild(floatButton);
      card.appendChild(fullButton);
      // The list a group's button or the speed opens, above the panel.
      var menu = make('div',
        'display:none;position:absolute;right:8px;bottom:calc(100% + 8px);max-height:40vh;overflow-y:auto;' +
        'border-radius:14px;background:rgba(18,18,18,.9);color:#fff;pointer-events:auto;' +
        'box-shadow:0 8px 28px rgba(0,0,0,.4);-webkit-backdrop-filter:blur(14px);backdrop-filter:blur(14px)');
      menu.__group = -1;
      attr(menu, 'role', 'menu');
      card.appendChild(menu);
      card.appendChild(transport);
      card.appendChild(row);
      card.appendChild(times);
      root.appendChild(card);
      // What a double tap on a side of the video skipped, written over that side for a moment.
      var ripple = make('div',
        'position:fixed;display:none;flex-direction:column;align-items:center;justify-content:center;gap:2px;' +
        'width:84px;height:84px;margin:-42px 0 0 -42px;border-radius:50%;background:rgba(0,0,0,.45);' +
        'pointer-events:none;font-size:13px');
      var rippleIcon = make('span', 'display:block;width:26px;height:26px');
      var rippleText = make('span', '');
      ripple.appendChild(rippleIcon);
      ripple.appendChild(rippleText);
      attr(ripple, 'aria-hidden', true);
      root.appendChild(ripple);
      ['click', 'touchstart', 'touchmove', 'touchend'].forEach(function (name) {
        root.addEventListener(name, function (event) { event.stopPropagation(); });
      });
      parent.appendChild(root);
      ui = {
        float: floatButton, full: fullButton,
        root: root, back: back, toggle: toggle, forward: forward, mute: mute, volume: volume, cc: cc, audio: audio,
        note: note, extras: extras, menu: menu, played: played, left: left, pill: pill, seek: seek, boost: boost,
        ripple: ripple, rippleIcon: rippleIcon, rippleText: rippleText
      };
      return ui;
    }

    function stop(event) {
      event.stopPropagation();
      if (event.cancelable) event.preventDefault();
    }

    // The times by the seek bar: played and left (or the length), or on a live stream a dot, red
    // at live and with how far behind it otherwise.
    function paintTimes(video, range) {
      ui.left.style.visibility = range ? '' : 'hidden';
      if (!range) {
        ui.played.textContent = '';
        ui.left.textContent = '';
        return;
      }
      if (range.live) {
        var behind = range.end - video.currentTime;
        var atLive = behind <= LIVE_EDGE;
        ui.played.textContent = '';
        ui.left.textContent = atLive ? '\u25cf' : '\u25cf -' + clock(behind);
        ui.left.style.color = atLive ? '#ff4e45' : '';
        return;
      }
      ui.left.style.color = '';
      ui.played.textContent = clock(video.currentTime);
      ui.left.textContent = showTotal ? clock(range.end) : '-' + clock(range.end - video.currentTime);
    }

    // The names and states a screen reader hears.
    function describe(video, range, showing) {
      name(ui.root, labels.panel);
      name(ui.toggle, video.paused ? labels.play : labels.pause);
      name(ui.back, skipName(labels.back));
      name(ui.forward, skipName(labels.forward));
      name(ui.mute, labels.mute);
      attr(ui.mute, 'aria-pressed', video.muted || shownVolume(video) === 0);
      name(ui.float, labels.miniPlayer);
      attr(ui.float, 'aria-pressed', !!(mini || parentMini));
      name(ui.full, labels.fullScreen);
      attr(ui.full, 'aria-pressed',
        !!(video.webkitDisplayingFullscreen || document.fullscreenElement || document.webkitFullscreenElement));
      name(ui.cc, labels.captions);
      attr(ui.cc, 'aria-pressed', !!showing);
      name(ui.audio, labels.audioTrack);
      name(ui.pill, labels.speed && labels.speed + ' ' + ui.pill.textContent);
      name(ui.boost, labels.boost && labels.boost + ' ' + ui.boost.textContent);

      var volume = ui.volume.track;
      name(volume, labels.volume);
      attr(volume, 'aria-valuemax', 100);
      var percent = Math.round(shownVolume(video) * 100);
      attr(volume, 'aria-valuenow', percent);
      attr(volume, 'aria-valuetext', formatted(percent / 100, { style: 'percent' }));

      var seek = ui.seek.track;
      name(seek, labels.seek);
      attr(seek, 'aria-disabled', !range);
      var span = range ? range.end - range.start : 0;
      var at = range ? Math.min(span, Math.max(0, video.currentTime - range.start)) : 0;
      attr(seek, 'aria-valuemax', Math.round(span));
      attr(seek, 'aria-valuenow', Math.round(at));
      attr(seek, 'aria-valuetext', !range ? '' : range.live ? '-' + clock(span - at) :
        clock(at) + ' / ' + clock(span));

      if (!range) return;
      var live = range.live && labels.goLive;
      var time = showTotal ? clock(range.end) : clock(range.end - video.currentTime);
      var kind = showTotal ? labels.duration : labels.timeLeft;
      name(ui.left, range.live ? live : kind && kind + ': ' + time);
    }

    function paint(video) {
      if (!ui || !video) return;
      var range = rangeOf(video);
      if (!dragging) ui.seek.set(range ? ratioIn(range, video.currentTime) : 0);
      ui.seek.setLoaded(range ? loadedRatio(video, range) : 0);
      ui.seek.track.style.opacity = range ? '1' : '.4';
      paintTimes(video, range);
      ui.pill.textContent = rateLabel(video.playbackRate || 1);
      setIcon(ui.back, 'back');
      setIcon(ui.forward, 'forward');
      setIcon(ui.toggle, video.paused ? 'play' : 'pause');
      setIcon(ui.mute, video.muted || shownVolume(video) === 0 ? 'muted' : 'sound');
      ui.volume.track.style.display = volumeControllable() ? 'flex' : 'none';
      if (!wantsBoost) boostSet(video, 1);
      ui.boost.style.display = wantsBoost && !volumeBridge && volumeControllable() ? 'flex' : 'none';
      ui.boost.textContent = boostLabel(video);
      ui.boost.style.opacity = boostState(video).failed || boostState(video).off ? '.4' : '1';
      if (!dragging) ui.volume.set(shownVolume(video));
      if (volumeBridge) readVolume();
      var texts = textTracksOf(video);
      var showing = texts.filter(function (track) { return track.mode === 'showing'; })[0];
      syncOptions(video);
      var kinds = optionGroups.groups.map(function (group) { return group.kind; });
      ui.cc.style.display = texts.length && kinds.indexOf('captions') < 0 ? 'flex' : 'none';
      ui.cc.style.opacity = showing ? '1' : '.45';
      var audios = audioTracksOf(video);
      var heard = audios.filter(function (track) { return track.enabled; })[0];
      ui.audio.style.display = audios.length && kinds.indexOf('audio') < 0 ? 'flex' : 'none';
      ui.note.textContent = boostHearingNote() || (showing && showing.label) || (heard && heard.label) || '';
      describe(video, range, showing);
    }

    // The skip a double tap made, over the side it was made on; taps that follow add to it.
    var rippleState = { side: 0, seconds: 0, timer: 0 };
    function showRipple(video, side) {
      if (!ui) return;
      var box = boxOf(video);
      var screen = viewport();
      rippleState.seconds = (rippleState.side === side ? rippleState.seconds : 0) + skipSeconds();
      rippleState.side = side;
      ui.ripple.style.left = (box.left + (box.right - box.left) * (side < 0 ? 0.2 : 0.8)) + 'px';
      ui.ripple.style.top = (Math.max(box.top, 0) + Math.min(box.bottom, screen.height)) / 2 + 'px';
      setIcon(ui.rippleIcon, side < 0 ? 'rewind' : 'fastForward');
      ui.rippleText.textContent = (side < 0 ? '\u2212' : '+') + rippleState.seconds;
      ui.ripple.style.display = 'flex';
      clearTimeout(rippleState.timer);
      rippleState.timer = setTimeout(function () {
        rippleState.side = 0;
        if (ui) ui.ripple.style.display = 'none';
      }, RIPPLE_MS);
    }

    function hide() {
      shown = false;
      dragging = false;
      closeMenu();
      clearTimeout(hideTimer);
      if (ui) {
        ui.root.style.display = 'none';
      }
    }

    // The panel goes away a few seconds after the last touch on it, but not off a paused video:
    // there it is the way to start it again.
    function keepAlive() {
      clearTimeout(hideTimer);
      hideTimer = setTimeout(function () {
        var video = focus();
        var focused = document.activeElement;
        // Nor from under a reader who is moving through it with the keyboard.
        if ((video && video.paused) || (focused && inPanel(focused))) keepAlive();
        else hide();
      }, HIDE_MS);
    }

    // The glow is for the video the panel works on, where the page is in charge and the device is
    // a desktop or a tablet. Off, the glow is taken away whatever the page.
    function syncGlow() {
      var finePointer = !!window.matchMedia && window.matchMedia('(pointer: fine)').matches;
      var shortSide = Math.min(window.innerWidth || 0, window.innerHeight || 0);
      var on = glowActive(wantsGlow, shortSide, finePointer) && !document.hidden && !window.__openmediaHold && !mini;
      glow.sync(on ? focus() : null);
    }

    function tick() {
      syncRefreshHold();
      syncAudioOnly();
      syncGlow();
      if (active()) {
        allVideos().forEach(prepare);
      }
      var video = shown && panelPage() && panelOn() ? focus() : null;
      if (video !== lastVideo) {
        lastVideo = video;
        if (shown) hide();
      }
      if (!video || !shown) {
        if (ui) ui.root.style.display = 'none';
        return;
      }
      var parts = build(video);
      if (!parts) return;
      parts.root.style.bottom = 'calc(env(safe-area-inset-bottom,0px) + ' + panelHeight() + 'px)';
      // Fades in: the opacity starts from nothing once the panel is laid out again.
      if (parts.root.style.display !== 'block') {
        parts.root.style.opacity = '0';
        parts.root.style.display = 'block';
        void parts.root.offsetWidth;
        parts.root.style.opacity = '1';
      }
      paint(video);
    }

    // A tap on the video, anywhere the site has not put a button of its own, shows or hides the
    // panel and is kept from the site, whose own tap (pause, mute) the panel replaces. A swipe is
    // not a tap and reaches the site untouched. Some players end a touch themselves and cancel the
    // click that follows it, so a tap is found from the touch, and the click it would have made
    // is swallowed.
    // Whether the tap landed on a button of the site's own. A player that puts one transparent
    // button over the whole video to catch taps (Instagram does) is not one: the element has to be
    // small next to the video.
    function onSiteButton(hit, video) {
      var button = hit && hit.closest && hit.closest(INTERACTIVE);
      if (!button) return false;
      if (!button.getBoundingClientRect) return true;
      var own = button.getBoundingClientRect();
      var box = boxOf(video);
      var wide = Math.min(own.right, box.right) - Math.max(own.left, box.left);
      var tall = Math.min(own.bottom, box.bottom) - Math.max(own.top, box.top);
      var area = (box.right - box.left) * (box.bottom - box.top);
      return !(area > 0 && wide > 0 && tall > 0 && (wide * tall) / area >= 0.5);
    }

    // What was really hit: inside an open shadow root an event at the window names only its host.
    function targetOf(event, hit) {
      return (event.composedPath && event.composedPath()[0]) || hit;
    }

    // The video a press at this point is on, when the panel is in charge of it: not on the panel,
    // not on a button of the site's own, inside the video.
    function videoAt(x, y, hit) {
      if (!panelPage() || !panelOn()) return null;
      if (inPanel(hit)) return null;
      var video = focus();
      if (!video) return null;
      if (onSiteButton(hit, video)) return null;
      if (broken(video)) return null;
      var box = boxOf(video);
      if (!(x >= box.left && x <= box.right && y >= box.top && y <= box.bottom)) return null;
      return video;
    }

    // Which third of the video a point is in: -1 the left, 1 the right, 0 the middle.
    function sideOf(video, x) {
      var box = boxOf(video);
      var third = (box.right - box.left) / 3;
      if (x < box.left + third) return -1;
      if (x > box.right - third) return 1;
      return 0;
    }

    // A tap shows or hides the panel. A second tap soon after on the same side of the video (not
    // the middle) skips back or forward instead, as a player's double tap does, and each one more
    // skips again; the panel stays up to show where the video is.
    var lastPanelTap = null;
    var skippedAt = 0;
    function tapAt(x, y, hit, event) {
      var video = videoAt(x, y, hit);
      if (!video) return false;
      // A site's press and hold for double speed (YouTube's) changes the speed while the finger is
      // down. That press is a hold, not a tap: the site keeps it whole, so it also sees the release
      // that ends the boost, and no panel is shown.
      var down = mutedAtDown;
      if (down && down.video === video && video.playbackRate !== down.rate) return false;
      if (siteTurn(video, targetOf(event, hit))) {
        if (video.readyState === 0) leftToSite.set(video, Date.now());
        return false;
      }
      event.stopImmediatePropagation();
      if (event.cancelable) event.preventDefault();
      restoreMute();
      var now = Date.now();
      var side = sideOf(video, x);
      var previous = lastPanelTap;
      lastPanelTap = { at: now, side: side, video: video };
      if (side && previous && previous.side === side && previous.video === video && now - previous.at < DOUBLE_TAP_MS) {
        skippedAt = now;
        skip(video, side * skipSeconds());
        lastVideo = video;
        shown = true;
        keepAlive();
        tick();
        showRipple(video, side);
        return true;
      }
      if (shown) {
        hide();
        return true;
      }
      lastVideo = video;
      shown = true;
      keepAlive();
      tick();
      return true;
    }

    // While the panel is up, keys work it as they do a player's: space or K plays and pauses, the
    // arrows (or J and L) skip and set the volume, M mutes, F goes full screen, Escape puts the
    // panel away. With the panel down, or while typing in a field, every key is the site's.
    var KEYS = {
      ' ': 'play', k: 'play', arrowleft: 'back', j: 'back', arrowright: 'forward', l: 'forward',
      arrowup: 'louder', arrowdown: 'quieter', m: 'mute', f: 'full', escape: 'hide'
    };
    var KEY_ACTIONS = {
      play: togglePlay,
      back: function (video) { skip(video, -skipSeconds()); },
      forward: function (video) { skip(video, skipSeconds()); },
      louder: function (video) { if (volumeControllable()) changeVolume(video, Math.min(1, shownVolume(video) + VOLUME_STEP)); },
      quieter: function (video) { if (volumeControllable()) changeVolume(video, Math.max(0, shownVolume(video) - VOLUME_STEP)); },
      mute: toggleMute,
      full: toggleFullscreen
    };
    // A key on a control of the panel or small player itself: Enter or Space press a button, the
    // arrows, Home and End move a slider or go through an open list, Escape closes the list.
    function onControlKey(event, key) {
      var element = controlOf(event.target);
      if (!element) return false;
      if (element.__press && (key === 'enter' || key === ' ')) {
        if (!event.repeat) activate(element, true);
      } else if (element.__keys && /^(arrow(left|right|up|down)|home|end)$/.test(key)) {
        lastTap = Date.now();
        element.__keys(key);
        keepAlive();
        paint(focus());
      } else if (ui && element.parentNode === ui.menu && (key === 'arrowup' || key === 'arrowdown')) {
        var rows = ui.menu.children;
        var at = Array.prototype.indexOf.call(rows, element) + (key === 'arrowup' ? -1 : 1);
        var row = rows[(at + rows.length) % rows.length];
        if (row.focus) row.focus();
        keepAlive();
      } else if (ui && key === 'escape' && ui.menu.__opener) {
        leaveMenu(true);
      } else {
        return false;
      }
      event.stopImmediatePropagation();
      if (event.cancelable) event.preventDefault();
      return true;
    }

    // Keys that a focused control of the site's own uses are left to it.
    function siteKey(target, key, video) {
      if (inPanel(target)) return false;
      if (key === ' ') return onSiteButton(target, video);
      return /^arrow/.test(key) && !!(target && target.closest && target.closest(
        '[role="slider"],[role="menu"],[role="menuitem"],[role="tab"],[role="listbox"],[role="radiogroup"]'));
    }

    function onKey(event) {
      if (event.metaKey || event.ctrlKey || event.altKey) return;
      var key = String(event.key || '').toLowerCase();
      if (onControlKey(event, key) || !shown || !ui) return;
      var target = event.target;
      if (target && (target.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName || ''))) return;
      var action = KEYS[key];
      var video = action && panelPage() && panelOn() ? focus() : null;
      if (!video || siteKey(target, key, video)) return;
      event.stopImmediatePropagation();
      if (event.cancelable) event.preventDefault();
      lastTap = Date.now();
      if (action === 'hide') {
        hide();
        return;
      }
      KEY_ACTIONS[action](video);
      keepAlive();
      paint(video);
    }

    // A tap on the video is the panel's and never mutes or unmutes: players that do so on the
    // press (Instagram's Reels) have it undone, now and once more after they have acted.
    function noteMute(fresh) {
      var now = Date.now();
      if (!fresh && mutedAtDown && now - mutedAtDown.at < 300) return;
      var video = panelPage() && panelOn() ? focus() : null;
      mutedAtDown = video ? { video: video, muted: video.muted, rate: video.playbackRate, at: now } : null;
    }

    function restoreMute() {
      var kept = mutedAtDown;
      if (!kept) return;
      restoringUntil = Date.now() + 500;
      var undo = function () {
        try { if (kept.video.muted !== kept.muted) kept.video.muted = kept.muted; } catch (_) {}
      };
      undo();
      setTimeout(undo, 80);
      setTimeout(undo, 400);
    }

    function inPanel(hit) {
      return !!(hit && hit.closest && hit.closest('[data-openmedia-controls],[data-openmedia-mini]'));
    }

    // A touch on the panel is the panel's alone: the site's own handlers, which may work out what
    // was tapped from where the finger is, never see it. The panel's buttons listen to pointer
    // events, which this leaves alone.
    function keepFromSite(event) {
      if (!inPanel(event.target)) return false;
      event.stopImmediatePropagation();
      if (event.type !== 'touchstart' && event.type !== 'touchmove' && event.cancelable) {
        event.preventDefault();
      }
      return true;
    }

    // The site saw the touch begin and is not allowed to see it end, so it is told it was
    // cancelled: a player waits on that to drop its hold timer, or a press that stays down opens
    // its long-press menu (a sheet on Shorts, hold for 2x on a watch page) under the panel.
    function cancelForSite(event) {
      try {
        var at = touchTarget;
        if (typeof TouchEvent !== 'function' || !at || !at.dispatchEvent) return;
        at.dispatchEvent(new TouchEvent('touchcancel', {
          bubbles: true,
          touches: [],
          targetTouches: [],
          changedTouches: Array.prototype.slice.call(event.changedTouches || [])
        }));
      } catch (_) {}
    }

    // Players that act on the pointer (Instagram mutes on the pointer's release) see it before the
    // touch ends, so a tap is also found from the pointer, which is cancelled for the site the
    // same way, and the touch and click that follow are then only swallowed.
    // A tap is also found from the pointer, which players that act on its release see before the
    // touch ends. The press itself is always the site's: a drag, a hold or a swipe needs it whole,
    // and a player that does something on it (toggles the sound) is undone by `restoreMute`.
    // A press on the video makes some players flash an icon at its centre (Instagram's sound badge
    // on every tap). The press is theirs, so the icon is hidden instead: whatever small, visible
    // thing sits near the video's centre for the next moment gets no opacity, then its own back.
    // (It cannot be found by what it is made of or by where it is hit: it is a plain badge that
    // takes no pointer.)
    function quietPop(video) {
      var hidden = [];
      var until = Date.now() + POP_MS;
      var stopped = false;
      var restore = function () {
        hidden.forEach(function (entry) {
          try {
            if (entry.value) entry.el.style.setProperty('opacity', entry.value, entry.priority);
            else entry.el.style.removeProperty('opacity');
            if (entry.seen) entry.el.style.setProperty('visibility', entry.seen, entry.seenPriority);
            else entry.el.style.removeProperty('visibility');
          } catch (_) {}
        });
        hidden = [];
      };
      var step = function () {
        if (stopped) return;
        try {
          var box = boxOf(video);
          var width = box.right - box.left;
          var height = box.bottom - box.top;
          var cx = (Math.max(box.left, 0) + Math.min(box.right, window.innerWidth || box.right)) / 2;
          var cy = (Math.max(box.top, 0) + Math.min(box.bottom, window.innerHeight || box.bottom)) / 2;
          var all = document.querySelectorAll('body *');
          for (var i = 0; i < all.length && i < POP_SCAN; i++) {
            var el = all[i];
            if (el === video || (el.contains && el.contains(video))) continue;
            var rect = el.getBoundingClientRect();
            if (rect.width < POP_MIN || rect.width > width * POP_SHARE || rect.height > height * POP_SHARE) continue;
            if (Math.abs((rect.left + rect.right) / 2 - cx) > width * 0.2) continue;
            if (Math.abs((rect.top + rect.bottom) / 2 - cy) > height * 0.2) continue;
            if (inPanel(el)) continue;
            if (hidden.some(function (entry) { return entry.el === el; })) continue;
            var look = getComputedStyle(el);
            if (Number(look.opacity) < 0.02 || look.visibility === 'hidden') continue;
            hidden.push({
              el: el,
              value: el.style.getPropertyValue('opacity'),
              priority: el.style.getPropertyPriority('opacity'),
              seen: el.style.getPropertyValue('visibility'),
              seenPriority: el.style.getPropertyPriority('visibility')
            });
            el.style.setProperty('opacity', '0', 'important');
            el.style.setProperty('visibility', 'hidden', 'important');
          }
        } catch (_) {}
        if (Date.now() < until) {
          setTimeout(step, POP_STEP_MS);
          return;
        }
        restore();
      };
      step();
      // A press that turns into a swipe stops it at once: nothing is left hidden, nothing scanned.
      return function () {
        stopped = true;
        restore();
      };
    }

    function onPointerDown(event) {
      pointerFrom = null;
      awaitTapEnd = false;
      awaitTapClick = false;
      if (event.isPrimary === false || inPanel(event.target)) return;
      noteMute(true);
      var pressed = videoAt(event.clientX, event.clientY, event.target);
      if (popStop) popStop();
      popStop = pressed && !siteTurn(pressed, targetOf(event, event.target)) ? quietPop(pressed) : null;
      pointerFrom = { x: event.clientX, y: event.clientY, time: Date.now(), target: event.target };
    }

    function onPointerMove(event) {
      var from = pointerFrom;
      if (!from || !popStop) return;
      if (Math.hypot(event.clientX - from.x, event.clientY - from.y) > TAP_SLOP) {
        popStop();
        popStop = null;
      }
    }

    function onPointerCancel(event) {
      // Not the one this script sends to the site after a tap.
      if (event.isTrusted === false) return;
      if (popStop) popStop();
      popStop = null;
    }

    function onPointerUp(event) {
      var from = pointerFrom;
      pointerFrom = null;
      if (!from || inPanel(event.target) || Date.now() - from.time > TAP_MAX_MS) return;
      if (Math.hypot(event.clientX - from.x, event.clientY - from.y) > TAP_SLOP) return;
      if (!tapAt(event.clientX, event.clientY, event.target, event)) return;
      awaitTapEnd = true;
      awaitTapClick = true;
      try {
        if (typeof PointerEvent === 'function' && from.target && from.target.dispatchEvent) {
          from.target.dispatchEvent(new PointerEvent('pointercancel', {
            bubbles: true,
            pointerId: event.pointerId,
            pointerType: event.pointerType,
            isPrimary: true
          }));
        }
      } catch (_) {}
    }

    function onTouchStart(event) {
      touchFrom = null;
      touchTarget = null;
      awaitTapEnd = false;
      awaitTapClick = false;
      if (keepFromSite(event)) return;
      touchTarget = event.target;
      noteMute(false);
      var first = event.touches && event.touches.length === 1 ? event.touches[0] : null;
      touchFrom = first ? { x: first.clientX, y: first.clientY, time: Date.now() } : null;
    }

    function onTouchEnd(event) {
      var from = touchFrom;
      touchFrom = null;
      if (keepFromSite(event)) return;
      // The touch of a tap the pointer already took only gets swallowed, once.
      if (awaitTapEnd) {
        awaitTapEnd = false;
        event.stopImmediatePropagation();
        if (event.cancelable) event.preventDefault();
        cancelForSite(event);
        return;
      }
      var last = event.changedTouches && event.changedTouches[0];
      if (!from || !last || Date.now() - from.time > TAP_MAX_MS) return;
      if (Math.hypot(last.clientX - from.x, last.clientY - from.y) > TAP_SLOP) return;
      if (tapAt(last.clientX, last.clientY, event.target, event)) {
        awaitTapClick = true;
        cancelForSite(event);
      }
    }

    function onClick(event) {
      // A touch ends with a click a moment after the release, at the same spot. A button that took
      // the release and went away (the player closing, the panel hiding) leaves that click to
      // whatever is under the finger now: a link, a thumbnail, the next video.
      if (Date.now() < ghostUntil) {
        event.stopImmediatePropagation();
        if (event.cancelable) event.preventDefault();
        return;
      }
      if (inPanel(event.target)) {
        event.stopImmediatePropagation();
        // A screen reader may make only a click, with no pointer before it.
        var element = controlOf(event.target);
        if (element && element.__press) activate(element, true);
        return;
      }
      // The click a tap the panel took would have made is swallowed, once.
      if (awaitTapClick) {
        awaitTapClick = false;
        event.stopImmediatePropagation();
        if (event.cancelable) event.preventDefault();
        return;
      }
      tapAt(event.clientX, event.clientY, event.target, event);
    }

    function tapped() { lastTap = Date.now(); }

    // Presses a script makes (the menu rules click the site's own controls, a site may too) are not
    // the reader's, and must not show or hide the panel.
    function trusted(handler) {
      return function (event) {
        if (event.isTrusted === false) return;
        return handler.apply(this, arguments);
      };
    }

    function on(target, name, handler, options) {
      target.addEventListener(name, handler, options);
      teardown.push(function () { target.removeEventListener(name, handler, options); });
    }

    on(document, 'touchend', trusted(tapped), { capture: true, passive: true });
    on(document, 'click', trusted(tapped), { capture: true, passive: true });
    on(window, 'pointerdown', trusted(onPointerDown), { capture: true, passive: true });
    on(window, 'pointermove', trusted(onPointerMove), { capture: true, passive: true });
    on(window, 'pointercancel', trusted(onPointerCancel), { capture: true, passive: true });
    on(window, 'pointerup', trusted(onPointerUp), { capture: true });
    on(window, 'message', onFrameMessage, { capture: true, passive: true });
    on(window, 'touchstart', trusted(dragStart), { capture: true, passive: true });
    on(window, 'touchmove', trusted(dragMove), { capture: true, passive: false });
    on(window, 'touchend', trusted(function (event) { dragEnd(event, false); }), { capture: true, passive: false });
    on(window, 'touchcancel', trusted(function (event) { dragEnd(event, true); }), { capture: true, passive: false });
    on(window, 'touchstart', trusted(onTouchStart), { capture: true, passive: true });
    on(window, 'touchmove', trusted(keepFromSite), { capture: true, passive: true });
    on(window, 'touchend', trusted(onTouchEnd), { capture: true });
    on(window, 'click', trusted(onClick), { capture: true });
    on(document, 'keydown', tapped, { capture: true, passive: true });
    on(document, 'keydown', trusted(onKey), { capture: true });
    on(window, 'resize', fitMini, { passive: true });
    // A double click that skipped is not also the site's (a desktop player goes full screen on it).
    on(window, 'dblclick', trusted(function (event) {
      if (Date.now() - skippedAt > TAP_MAX_MS) return;
      event.stopImmediatePropagation();
      if (event.cancelable) event.preventDefault();
    }), { capture: true });
    // A source that fails fires its error on the <source>, and only the last one decides.
    on(document, 'error', function (event) {
      var video = event.target;
      if (video && video.tagName === 'SOURCE') {
        var next = video.nextElementSibling;
        if (next && next.tagName === 'SOURCE') return;
        video = video.parentNode;
      }
      if (video instanceof HTMLVideoElement) giveUp(video);
    }, true);
    var revive = function (event) { failed.delete(event.target); };
    on(document, 'loadstart', revive, true);
    on(document, 'playing', revive, true);
    // A new source is a new video: it gets the remembered speed and sound, once it has started.
    on(document, 'loadstart', function (event) {
      var video = event.target;
      if (!(video instanceof HTMLVideoElement)) return;
      fresh.add(video);
      seen.add(video);
      settleUntil.set(video, Date.now() + SETTLE_MS);
      prefer(video);
      prepare(video);
      syncAudioOnly();
    }, true);
    // A player that made its video before this page script saw it (its loadstart fired on a video
    // not yet in the page) is new at its first start all the same.
    var applyOnStart = function (event) {
      var video = event.target;
      if (!(video instanceof HTMLVideoElement)) return;
      if (!fresh.has(video)) {
        if (seen.has(video)) return;
        seen.add(video);
        fresh.add(video);
      }
      prefer(video);
      if (event.type === 'playing') {
        if (fresh.delete(video)) settleUntil.set(video, Date.now() + SETTLE_MS);
      }
    };
    on(document, 'loadedmetadata', applyOnStart, true);
    on(document, 'play', applyOnStart, true);
    on(document, 'playing', applyOnStart, true);
    on(document, 'volumechange', function (event) {
      var video = event.target;
      if (!(video instanceof HTMLVideoElement) || !panelPage()) return;
      var level = boostHeard(video);
      var now = Date.now();
      if ((settleUntil.get(video) || 0) > now) {
        // A video just starting: a swipe's own touch is no choice, and a site that puts its own
        // sound back as the video starts has the reader's choice put back in turn. The panel's
        // mute and volume have set the choice before this is heard, so they are never undone.
        var wanted = panelSound || (wantsRemember ? read() : null);
        if (wanted && typeof wanted.muted === 'boolean' && video.muted !== wanted.muted) prefer(video);
        return;
      }
      if (now - lastTap > TAP_MS || now < restoringUntil) return;
      // The reader's, from the panel or the site's own button: the next video starts the same.
      choose({ muted: video.muted, volume: level === null ? video.volume : level });
    }, true);
    on(document, 'ended', function (event) {
      var video = event.target;
      if (!wantsAdvance || !(video instanceof HTMLVideoElement)) return;
      if (!active() || (document[NO_AUTOPLAY] || document[ASK_AUTOPLAY]) || video !== current()) return;
      advance(video);
    }, true);

    var glow = createAmbientGlow();
    var timer = setInterval(tick, TICK_MS);
    tick();
    if (rerun && !framed) passConfig();

    Object.defineProperty(document, MINI_CLOSE, {
      configurable: true,
      value: miniOff
    });

    Object.defineProperty(document, MINI_WINDOW, {
      configurable: true,
      value: miniWindow
    });

    Object.defineProperty(document, KEY, {
      configurable: true,
      value: function () {
        clearInterval(timer);
        clearTimeout(hideTimer);
        clearTimeout(rippleState.timer);
        miniOff();
        delete document[MINI_WINDOW];
        delete document[MINI_CLOSE];
        delete document[REFRESH_HOLD];
        observers.forEach(function (observer) { observer.disconnect(); });
        releaseAudioOnly();
        glow.release();
        releaseQuality();
        teardown.forEach(function (step) { try { step(); } catch (_) {} });
        if (ui && ui.root.parentNode) ui.root.parentNode.removeChild(ui.root);
        delete document[KEY];
      }
    });
  } catch (_) {}
})
