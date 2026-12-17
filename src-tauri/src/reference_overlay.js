// Reference overlay: a function expression that Rust calls as `(this)(op, config)` through the plugin's
// Rust-only `evaluate`. It draws one picture on a canvas above the page. The canvas takes no pointer
// input, so the page keeps every click and key; the picture is blended with the page by the browser.
//
// ops: "start" (config: { mime, base64, settings }), "update" (config: settings), "read", "stop".
// Answer: { status } with status "idle", "loading", "shown" or "failed".
(function (op, config) {
  var KEY = Symbol.for('openmedia.referenceOverlay');
  var MARK = 'data-openmedia-reference';
  var MAX_SIDE = 4096;

  function here() {
    return location.origin + location.pathname + location.search;
  }

  function remove(state) {
    if (state.bitmap && state.bitmap.close) state.bitmap.close();
    if (state.canvas && state.canvas.parentNode) state.canvas.parentNode.removeChild(state.canvas);
  }

  function stop() {
    var state = window[KEY];
    if (state) {
      remove(state);
      delete window[KEY];
    }
    var stray = document.querySelectorAll('canvas[' + MARK + ']');
    for (var i = 0; i < stray.length; i++) stray[i].parentNode.removeChild(stray[i]);
    return { status: 'idle' };
  }

  function place(state) {
    var settings = state.settings;
    var style = {
      position: 'fixed',
      left: '0',
      top: '0',
      width: 'auto',
      height: 'auto',
      'max-width': '100vw',
      'max-height': '100vh',
      margin: '0',
      padding: '0',
      border: '0',
      transform: 'none',
      display: 'block',
      'pointer-events': 'none',
      'z-index': '2147483646',
      opacity: String(settings.opacity / 100),
      'mix-blend-mode': settings.blend === 'difference' ? 'difference' : 'normal',
    };
    for (var name in style) state.canvas.style.setProperty(name, style[name], 'important');
  }

  function fail(state) {
    if (state.bitmap && state.bitmap.close) state.bitmap.close();
    state.bitmap = null;
    state.status = 'failed';
  }

  function start(config) {
    stop();
    var state = { href: here(), settings: config.settings, status: 'loading', bitmap: null, canvas: null };
    window[KEY] = state;
    var bytes = Uint8Array.from(atob(config.base64), function (ch) {
      return ch.charCodeAt(0);
    });
    createImageBitmap(new Blob([bytes], { type: config.mime })).then(
      function (bitmap) {
        if (window[KEY] !== state) {
          bitmap.close();
          return;
        }
        state.bitmap = bitmap;
        var canvas = document.createElement('canvas');
        var fit = Math.min(1, MAX_SIDE / Math.max(bitmap.width, bitmap.height));
        canvas.width = Math.max(1, Math.round(bitmap.width * fit));
        canvas.height = Math.max(1, Math.round(bitmap.height * fit));
        canvas.setAttribute(MARK, '');
        var context = canvas.getContext('2d');
        if (!context) return fail(state);
        context.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
        state.canvas = canvas;
        state.status = 'shown';
        place(state);
        document.documentElement.appendChild(canvas);
      },
      function () {
        if (window[KEY] === state) fail(state);
      }
    );
    return { status: 'loading' };
  }

  function update(settings) {
    var state = window[KEY];
    if (!state) return { status: 'idle' };
    state.settings = settings;
    if (state.canvas) place(state);
    return { status: state.status };
  }

  function read() {
    var state = window[KEY];
    if (!state) return { status: 'idle' };
    if (state.href !== here()) return stop();
    if (state.canvas && !state.canvas.isConnected) {
      document.documentElement.appendChild(state.canvas);
    }
    return { status: state.status };
  }

  if (op === 'start') return start(config);
  if (op === 'update') return update(config);
  if (op === 'read') return read();
  return stop();
})
