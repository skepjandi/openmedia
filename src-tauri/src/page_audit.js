(function () {
  'use strict';
  var MAX_VISIT = 4000;
  var MAX_PROBES = 400;
  var MAX_LAYERS = 12;
  var MAX_SELECTOR = 200;
  var SKIP = { script: 1, style: 1, noscript: 1, template: 1, head: 1, meta: 1, link: 1, title: 1 };
  var MEDIA = { img: 1, video: 1, canvas: 1, svg: 1, picture: 1, iframe: 1, object: 1, embed: 1 };
  var HEADING = { h1: 1, h2: 1, h3: 1, h4: 1, h5: 1, h6: 1 };
  var ROLES = /^(button|link|checkbox|radio|switch|tab|menuitem|option|textbox|combobox|slider|searchbox)$/;
  var IDENT = /^[A-Za-z][A-Za-z0-9_-]{0,39}$/;
  var TEST_ATTRS = ['data-testid', 'data-test', 'data-qa', 'data-cy'];

  function plain(value) {
    if (!value || !IDENT.test(value)) return false;
    if (/\d{4,}/.test(value) || /^(css|sc|jsx|styled|emotion)[-_]/i.test(value)) return false;
    return !(value.length >= 6 && /[A-Za-z]/.test(value) && /\d/.test(value));
  }

  function unique(selector, el) {
    try {
      return document.querySelector(selector) === el ? selector : null;
    } catch (e) {
      return null;
    }
  }

  function selectorFor(el) {
    var direct = null;
    if (plain(el.id)) direct = unique('#' + el.id, el);
    for (var a = 0; !direct && a < TEST_ATTRS.length; a++) {
      var value = el.getAttribute(TEST_ATTRS[a]);
      if (plain(value)) direct = unique('[' + TEST_ATTRS[a] + '="' + value + '"]', el);
    }
    if (direct) return direct;
    var parts = [];
    var anchored = false;
    var node = el;
    while (node && node !== document.documentElement && parts.length < 12) {
      var anchor = plain(node.id) ? unique('#' + node.id, node) : null;
      if (anchor) {
        parts.unshift(anchor);
        anchored = true;
        break;
      }
      var part = node.tagName.toLowerCase();
      if (node.parentElement) {
        var same = 0;
        var index = 0;
        for (var c = node.parentElement.firstElementChild; c; c = c.nextElementSibling) {
          if (c.tagName === node.tagName) {
            same++;
            if (c === node) index = same;
          }
        }
        if (same > 1) part += ':nth-of-type(' + index + ')';
      }
      parts.unshift(part);
      node = node.parentElement;
    }
    if (!parts.length) return null;
    var selector = (anchored ? '' : 'html > ') + parts.join(' > ');
    if (selector.length > MAX_SELECTOR) return null;
    return unique(selector, el);
  }

  function alphaOf(color) {
    var m = /(?:,|\/)\s*([\d.]+)(%?)\s*\)\s*$/.exec(color);
    if (!m) return 1;
    var value = parseFloat(m[1]);
    return m[2] ? value / 100 : value;
  }

  var styles = new Map();

  function styleOf(el) {
    var style = styles.get(el);
    if (!style) {
      style = window.getComputedStyle(el);
      styles.set(el, style);
    }
    return style;
  }

  function layersOf(el) {
    var layers = [];
    var image = false;
    var node = el;
    while (node && node.nodeType === 1 && layers.length < MAX_LAYERS) {
      var style = styleOf(node);
      if (style.backgroundImage && style.backgroundImage !== 'none') image = true;
      var color = style.backgroundColor;
      var alpha = color === 'transparent' ? 0 : alphaOf(color);
      if (alpha > 0) layers.push(color);
      if (alpha >= 1) break;
      node = node.parentElement;
    }
    return { layers: layers, image: image };
  }

  function ownTextChars(el) {
    var count = 0;
    for (var node = el.firstChild; node; node = node.nextSibling) {
      if (node.nodeType === 3) count += node.nodeValue.replace(/\s+/g, '').length;
    }
    return count;
  }

  function isInteractive(el, tag) {
    if (tag === 'a') return el.hasAttribute('href');
    if (tag === 'button' || tag === 'select' || tag === 'textarea' || tag === 'summary') return true;
    if (tag === 'input') return (el.getAttribute('type') || 'text').toLowerCase() !== 'hidden';
    var role = el.getAttribute('role');
    return !!role && ROLES.test(role);
  }

  function isClipped(el, style) {
    if (style.display === 'inline' || (!el.clientWidth && !el.clientHeight)) return false;
    if (style.textOverflow === 'ellipsis') return false;
    var clipX = /hidden|clip/.test(style.overflowX);
    var clipY = /hidden|clip/.test(style.overflowY);
    return (clipX && el.scrollWidth > el.clientWidth + 1) || (clipY && el.scrollHeight > el.clientHeight + 1);
  }

  function round(value) {
    return Math.round(value * 10) / 10;
  }

  var probes = [];
  var visited = 0;
  var truncated = false;
  var visibleChars = 0;
  var media = 0;
  var all = document.body ? document.body.getElementsByTagName('*') : [];

  for (var i = 0; i < all.length; i++) {
    if (visited >= MAX_VISIT) {
      truncated = true;
      break;
    }
    visited++;
    var el = all[i];
    var tag = el.tagName.toLowerCase();
    if (SKIP[tag]) continue;
    var chars = ownTextChars(el);
    var heading = HEADING[tag] ? Number(tag.charAt(1)) : 0;
    var interactive = isInteractive(el, tag);
    var isImage = tag === 'img';
    var isMedia = !!MEDIA[tag];
    if (!chars && !heading && !interactive && !isImage && !isMedia) continue;
    var rect = el.getBoundingClientRect();
    if (!(rect.width > 0 && rect.height > 0)) continue;
    if (isMedia) media++;
    var style = styleOf(el);
    var hidden = style.visibility === 'hidden' || style.visibility === 'collapse' || parseFloat(style.opacity) === 0;
    if (chars && !hidden) visibleChars += chars;
    if (!chars && !heading && !interactive && !isImage) continue;
    if (probes.length >= MAX_PROBES) {
      truncated = true;
      continue;
    }
    var selector = selectorFor(el);
    if (!selector) {
      truncated = true;
      continue;
    }
    var backgrounds = chars && !hidden ? layersOf(el) : { layers: [], image: false };
    probes.push({
      selector: selector,
      textChars: chars,
      color: chars ? style.color : '',
      backgrounds: backgrounds.layers,
      backgroundImage: backgrounds.image,
      fontSize: parseFloat(style.fontSize) || 0,
      fontWeight: style.fontWeight === 'bold' ? 700 : parseFloat(style.fontWeight) || 400,
      width: round(rect.width),
      height: round(rect.height),
      hidden: hidden,
      clipped: chars > 0 && isClipped(el, style),
      interactive: interactive,
      inline: style.display === 'inline',
      level: chars && !hidden ? heading : 0,
      brokenImage: isImage && el.complete && el.naturalWidth === 0 && !!el.getAttribute('src')
    });
  }

  return JSON.stringify({
    scanned: visited,
    truncated: truncated,
    visibleTextChars: visibleChars,
    media: media,
    probes: probes
  });
})()
