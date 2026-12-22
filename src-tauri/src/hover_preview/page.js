// Hover preview: pointing at a picture or a video that the page shows small enlarges it next to the
// pointer, fitted to the window. The config comes from hover_preview/mod.rs as `mode` (the global
// choice: "off", "hover" or "key") and `sites` (one mode per registrable domain); a site's own
// choice wins. In "key" mode the preview shows only while Shift is held. Only the top frame acts.
//
// The preview never takes a click, a wheel turn or a key from the page: it ignores the pointer, and
// leaving the picture, pressing the mouse button, scrolling, Esc or switching window closes it. It
// works from what the page is (an image, a picture's srcset, a link that points at an image, a
// video file), never from where it is, and it only loads addresses on a host the page or the
// hovered picture already uses.
(function (cfg) {
  'use strict';

  var KEY = '__openmediaHoverPreview';
  var HOST_ATTR = 'data-openmedia-hover-preview';
  var HOVER_DELAY_MS = 150;
  var MARGIN = 12;
  var GAP = 18;
  var MIN_SIDE = 16;
  var GROWTH = 1.15;
  var MAX_SOURCES = 5;
  var DATA_ATTRS = ['data-zoom-src', 'data-full', 'data-large', 'data-original', 'data-hires', 'data-src'];
  var IMAGE_EXT = /\.(avif|bmp|gif|jpe?g|png|webp)$/i;
  var VIDEO_EXT = /\.(m4v|mov|mp4|ogv|webm)$/i;
  var SIZE_SUFFIX = /-\d{2,4}x\d{2,4}(\.[a-z0-9]{3,4})$/i;

  if (typeof document[KEY] === 'function') document[KEY]();
  if (window.top !== window) return;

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

  var mode = siteChoice(location.hostname) || cfg.mode;
  if (mode !== 'hover' && mode !== 'key') return;
  if (!window.matchMedia || !window.matchMedia('(hover: hover) and (pointer: fine)').matches) return;

  var host = null;
  var frame = null;
  var label = null;
  var media = null;
  var overCandidate = null;
  var shown = null;
  var timer = 0;
  var frameRequest = 0;
  var session = 0;
  var pointerX = 0;
  var pointerY = 0;
  var shiftHeld = false;

  function baseDomain(hostname) {
    var parts = String(hostname || '').toLowerCase().split('.');
    if (parts.length <= 2) return parts.join('.');
    var second = parts[parts.length - 2];
    var keep = parts[parts.length - 1].length === 2 && second.length <= 3 ? 3 : 2;
    return parts.slice(-keep).join('.');
  }

  function absolute(value) {
    try {
      return new URL(value, document.baseURI);
    } catch (_) {
      return null;
    }
  }

  function allowedHost(url, known) {
    if (url.protocol === 'blob:' || url.protocol === 'data:') return true;
    if (url.protocol !== 'https:' && url.protocol !== 'http:') return false;
    var base = baseDomain(url.hostname);
    return known.some(function (name) {
      return baseDomain(name) === base;
    });
  }

  function parseSrcset(text) {
    var best = null;
    String(text || '')
      .split(',')
      .forEach(function (entry) {
        var parts = entry.trim().split(/\s+/);
        if (!parts[0]) return;
        var descriptor = parts[1] || '1x';
        var weight = parseFloat(descriptor);
        if (!(weight > 0)) return;
        if (descriptor.slice(-1) === 'x') weight *= 1000;
        if (!best || weight > best.weight) best = { url: parts[0], weight: weight };
      });
    return best && best.url;
  }

  function backgroundUrl(element) {
    var value = window.getComputedStyle(element).backgroundImage;
    var match = /url\((["']?)(.*?)\1\)/.exec(value || '');
    return match ? match[2] : null;
  }

  function shownSize(element) {
    var box = element.getBoundingClientRect();
    return { width: box.width, height: box.height };
  }

  function editable(element) {
    return !!(element.closest && element.closest('input, textarea, select, [contenteditable=""], [contenteditable="true"]'));
  }

  // The first picture or video under the point, looking through overlays that carry no text of their own
  // (a stretched link, a play badge); null at the first thing that does, so text over a picture is left alone.
  function mediaBeneath(x, y) {
    var stack = document.elementsFromPoint(x, y).slice(0, 8);
    for (var i = 0; i < stack.length; i += 1) {
      if (stack[i].tagName === 'IMG' || stack[i].tagName === 'VIDEO') return stack[i];
      if (stack[i].textContent.trim() !== '') return null;
    }
    return null;
  }

  // What the pointer is over, as { element, sources, video }; null when it is nothing to enlarge.
  function candidateAt(target, x, y) {
    if (!(target instanceof Element) || editable(target)) return null;
    var element = target.closest('img, video');
    if (!element) {
      var picture = target.closest('picture');
      element = picture && picture.querySelector('img');
    }
    var link = target.closest('a[href]');
    if (!element && link) element = link.querySelector('img, video');
    if (!element) element = mediaBeneath(x, y);
    var asBackground = false;
    if (!element) {
      var layer = [target, target.parentElement].filter(Boolean).filter(function (node) {
        return backgroundUrl(node);
      })[0];
      if (!layer) return null;
      element = layer;
      asBackground = true;
    }
    link = link || element.closest('a[href]');
    var size = shownSize(element);
    if (size.width < MIN_SIDE || size.height < MIN_SIDE) return null;

    var video = element.tagName === 'VIDEO';
    var current = video
      ? element.currentSrc || element.getAttribute('src')
      : asBackground
        ? backgroundUrl(element)
        : element.currentSrc || element.src;
    var own = current && absolute(current);
    var known = [location.hostname];
    if (own && own.hostname) known.push(own.hostname);

    var raw = [];
    if (link) {
      var linked = absolute(link.getAttribute('href'));
      if (linked && (video ? VIDEO_EXT : IMAGE_EXT).test(linked.pathname)) raw.push(linked.href);
    }
    if (!video && !asBackground) {
      DATA_ATTRS.forEach(function (name) {
        var value = element.getAttribute(name);
        if (value) raw.push(value);
      });
      var sets = [element.getAttribute('srcset')];
      var owner = element.parentElement;
      if (owner && owner.tagName === 'PICTURE') {
        Array.prototype.forEach.call(owner.querySelectorAll('source'), function (source) {
          sets.push(source.getAttribute('srcset'));
        });
      }
      sets.forEach(function (set) {
        var best = parseSrcset(set);
        if (best) raw.push(best);
      });
    }
    if (own && SIZE_SUFFIX.test(own.pathname)) raw.push(own.href.replace(SIZE_SUFFIX, '$1'));
    if (current && (!video || !/^blob:/i.test(current))) raw.push(current);

    var seen = {};
    var sources = [];
    raw.forEach(function (value) {
      var url = absolute(value);
      if (!url || seen[url.href] || !allowedHost(url, known)) return;
      seen[url.href] = true;
      sources.push(url.href);
    });
    if (!sources.length) return null;
    return { element: element, sources: sources.slice(0, MAX_SOURCES), video: video };
  }

  function ensureHost() {
    if (host) return;
    host = document.createElement('div');
    host.setAttribute(HOST_ATTR, '');
    host.setAttribute('aria-hidden', 'true');
    host.style.cssText =
      'all:initial;position:fixed;left:0;top:0;width:0;height:0;z-index:2147483647;pointer-events:none;';
    var root = host.attachShadow({ mode: 'open' });
    frame = document.createElement('div');
    frame.style.cssText =
      'position:fixed;left:0;top:0;display:none;box-sizing:border-box;padding:0;border-radius:8px;' +
      'overflow:hidden;background:#111;box-shadow:0 8px 32px rgba(0,0,0,.45);pointer-events:none;';
    label = document.createElement('div');
    label.style.cssText =
      'position:absolute;right:6px;bottom:6px;padding:2px 6px;border-radius:6px;background:rgba(0,0,0,.65);' +
      'color:#fff;font:11px/1.4 system-ui,sans-serif;pointer-events:none;';
    root.appendChild(frame);
    document.documentElement.appendChild(host);
  }

  function discard() {
    if (media) {
      media.onload = media.onerror = media.onloadedmetadata = null;
      if (media.pause) media.pause();
      media.removeAttribute('src');
      if (media.load && media.tagName === 'VIDEO') media.load();
      media = null;
    }
    if (frame) {
      frame.style.display = 'none';
      frame.textContent = '';
    }
  }

  function close() {
    session += 1;
    window.clearTimeout(timer);
    timer = 0;
    shown = null;
    discard();
  }

  function place() {
    frameRequest = 0;
    if (!shown) return;
    var width = shown.width;
    var height = shown.height;
    var room = Math.min((window.innerWidth - 2 * MARGIN) / width, (window.innerHeight - 2 * MARGIN) / height, 1);
    width = Math.floor(width * room);
    height = Math.floor(height * room);
    var left = pointerX + GAP;
    if (left + width > window.innerWidth - MARGIN) left = pointerX - GAP - width;
    left = Math.max(MARGIN, Math.min(left, window.innerWidth - width - MARGIN));
    var top = Math.max(MARGIN, Math.min(pointerY - height / 2, window.innerHeight - height - MARGIN));
    frame.style.width = width + 'px';
    frame.style.height = height + 'px';
    frame.style.left = left + 'px';
    frame.style.top = top + 'px';
    media.style.cssText = 'display:block;width:100%;height:100%;object-fit:contain;';
  }

  function queuePlace() {
    if (!frameRequest) frameRequest = window.requestAnimationFrame(place);
  }

  function reveal(candidate, loaded, naturalWidth, naturalHeight, ticket) {
    if (ticket !== session) return false;
    var size = shownSize(candidate.element);
    if (naturalWidth < size.width * GROWTH && naturalHeight < size.height * GROWTH) return false;
    media = loaded;
    shown = { width: naturalWidth, height: naturalHeight };
    ensureHost();
    frame.textContent = '';
    frame.appendChild(loaded);
    label.textContent = naturalWidth + ' \u00d7 ' + naturalHeight;
    frame.appendChild(label);
    frame.style.display = 'block';
    place();
    return true;
  }

  function tryLoad(candidate, index, ticket) {
    if (ticket !== session || index >= candidate.sources.length) return;
    discard();
    var url = candidate.sources[index];
    var next = function () {
      tryLoad(candidate, index + 1, ticket);
    };
    if (candidate.video) {
      var clip = document.createElement('video');
      clip.muted = true;
      clip.loop = true;
      clip.autoplay = true;
      clip.playsInline = true;
      clip.preload = 'metadata';
      clip.onerror = next;
      clip.onloadedmetadata = function () {
        clip.onloadedmetadata = clip.onerror = null;
        if (!reveal(candidate, clip, clip.videoWidth, clip.videoHeight, ticket)) {
          next();
          return;
        }
        var started = clip.play();
        if (started && started.catch) started.catch(function () {});
      };
      media = clip;
      clip.src = url;
      return;
    }
    var picture = document.createElement('img');
    picture.decoding = 'async';
    picture.onerror = next;
    picture.onload = function () {
      picture.onload = picture.onerror = null;
      if (!reveal(candidate, picture, picture.naturalWidth, picture.naturalHeight, ticket)) next();
    };
    media = picture;
    picture.src = url;
  }

  function start(candidate) {
    close();
    tryLoad(candidate, 0, session);
  }

  function schedule(candidate) {
    window.clearTimeout(timer);
    timer = window.setTimeout(function () {
      timer = 0;
      start(candidate);
    }, mode === 'key' ? 0 : HOVER_DELAY_MS);
  }

  function onOver(event) {
    var candidate = candidateAt(event.target, event.clientX, event.clientY);
    if (candidate && overCandidate && candidate.element === overCandidate.element) return;
    close();
    overCandidate = candidate;
    if (!candidate) return;
    if (mode === 'key' && !shiftHeld) return;
    schedule(candidate);
  }

  function onMove(event) {
    pointerX = event.clientX;
    pointerY = event.clientY;
    if (shown) queuePlace();
  }

  function onOut(event) {
    if (event.relatedTarget) return;
    overCandidate = null;
    close();
  }

  function onKeyDown(event) {
    if (event.key === 'Escape') {
      close();
      return;
    }
    if (mode !== 'key' || event.key !== 'Shift' || event.repeat) return;
    shiftHeld = true;
    if (overCandidate) schedule(overCandidate);
  }

  function onKeyUp(event) {
    if (mode !== 'key' || event.key !== 'Shift') return;
    shiftHeld = false;
    close();
  }

  function onAway() {
    shiftHeld = false;
    close();
  }

  var listeners = [
    ['mouseover', onOver],
    ['mousemove', onMove],
    ['mouseout', onOut],
    ['mousedown', close],
    ['wheel', close],
    ['scroll', close],
    ['keydown', onKeyDown],
    ['keyup', onKeyUp],
    ['blur', onAway],
  ];
  listeners.forEach(function (entry) {
    window.addEventListener(entry[0], entry[1], { capture: true, passive: true });
  });

  Object.defineProperty(document, KEY, {
    configurable: true,
    value: function () {
      listeners.forEach(function (entry) {
        window.removeEventListener(entry[0], entry[1], { capture: true });
      });
      close();
      if (frameRequest) window.cancelAnimationFrame(frameRequest);
      if (host) host.remove();
      overCandidate = null;
      delete document[KEY];
    },
  });
})
