(function (config) {
  var KEY = Symbol.for('openmedia.videoSubtitles');
  var previous = window[KEY];
  if (previous && typeof previous.stop === 'function') previous.stop();
  var host = String(window.location && window.location.hostname || '').toLowerCase();
  var sites = config && config.sites || {};
  var site = Object.keys(sites).find(function (domain) { return host === domain || host.endsWith('.' + domain); });
  var enabled = site && typeof sites[site].subtitles === 'boolean' ? sites[site].subtitles : !!(config && config.subtitles);
  var overlays = new Map();
  var translations = new Map();
  var observer = null;
  var sessionId = String(Date.now()) + ':' + String(Math.random());
  function key(cue) { return cue.start + ':' + cue.end + ':' + cue.text; }
  function read(video, limit) {
    var tracks = [];
    var max = typeof limit === 'number' ? limit : 2001;
    try {
      for (var i = 0; video.textTracks && i < video.textTracks.length; i += 1) {
        var track = video.textTracks[i];
        if (track && track.cues && (!track.kind || track.kind === 'captions' || track.kind === 'subtitles')) {
          tracks.push(track);
        }
      }
      document.querySelectorAll('track[kind="captions"], track[kind="subtitles"]').forEach(function (node) {
        if (node.track && node.track.cues && tracks.indexOf(node.track) < 0) tracks.push(node.track);
      });
    } catch (_) { return []; }
    var found = [];
    tracks.forEach(function (track) {
      if (found.length >= max) return;
      try {
        for (var i = 0; track.cues && i < track.cues.length && found.length < max; i += 1) {
          var cue = track.cues[i];
          if (typeof cue.text === 'string' && cue.endTime > cue.startTime) {
            found.push({
              start: cue.startTime,
              end: cue.endTime,
              text: cue.text.length > 1001 ? cue.text.slice(0, 1001) : cue.text
            });
          }
        }
      } catch (_) {}
    });
    return found;
  }
  var state = {
    sessionId: sessionId,
    collect: function () {
      var all = [];
      var videos = document.querySelectorAll('video');
      for (var i = 0; i < videos.length && all.length < 2001; i += 1) {
        all = all.concat(read(videos[i], 2001 - all.length));
      }
      return all;
    },
    apply: function (items) {
      if (!enabled || !Array.isArray(items)) return;
      items.forEach(function (item) {
        if (item && Number.isFinite(item.start) && Number.isFinite(item.end) &&
            typeof item.text === 'string' && typeof item.translation === 'string') {
          translations.set(key(item), item.translation);
        }
      });
      document.querySelectorAll('video').forEach(state.render);
      overlays.forEach(function (entry) { entry.update(); });
    },
    render: function (video) {
      var entry = overlays.get(video);
      if (!enabled || entry || !video.parentElement || !read(video).length) return;
      var line = document.createElement('div');
      line.setAttribute('data-openmedia-subtitle', '');
      line.setAttribute('aria-live', 'off');
      line.style.cssText = 'position:fixed;z-index:2147483646;text-align:center;color:#fff;font:600 1.15em/1.35 sans-serif;text-shadow:0 1px 3px #000,0 2px 6px #000;pointer-events:none;';
      entry = { line: line, update: function () {
        var rect = video.getBoundingClientRect();
        line.style.left = Math.max(0, rect.left + rect.width * 0.05) + 'px';
        line.style.width = Math.max(0, rect.width * 0.9) + 'px';
        line.style.bottom = Math.max(0, window.innerHeight - rect.bottom + rect.height * 0.12) + 'px';
        var active = read(video).find(function (cue) {
          return cue.start <= video.currentTime && cue.end > video.currentTime;
        });
        line.textContent = active ? translations.get(key(active)) || '' : '';
        line.hidden = !line.textContent || rect.width <= 0 || rect.height <= 0;
      }};
      video.addEventListener('timeupdate', entry.update);
      video.addEventListener('seeked', entry.update);
      window.addEventListener('scroll', entry.update, true);
      window.addEventListener('resize', entry.update);
      overlays.set(video, entry);
      document.body.appendChild(line);
      entry.update();
    },
    stop: function () {
      if (observer) observer.disconnect();
      overlays.forEach(function (entry, video) {
        video.removeEventListener('timeupdate', entry.update);
        video.removeEventListener('seeked', entry.update);
        window.removeEventListener('scroll', entry.update, true);
        window.removeEventListener('resize', entry.update);
        entry.line.remove();
      });
      overlays.clear();
      translations.clear();
      if (window[KEY] === state) delete window[KEY];
    }
  };
  window[KEY] = state;
  if (enabled) {
    document.querySelectorAll('video').forEach(state.render);
    observer = new MutationObserver(function () {
      overlays.forEach(function (entry, video) {
        if (!video.isConnected) {
          video.removeEventListener('timeupdate', entry.update);
          video.removeEventListener('seeked', entry.update);
          window.removeEventListener('scroll', entry.update, true);
          window.removeEventListener('resize', entry.update);
          entry.line.remove();
          overlays.delete(video);
        }
      });
      document.querySelectorAll('video').forEach(state.render);
    });
    observer.observe(document.documentElement, { childList: true, subtree: true });
  }
})(/*@CONFIG@*/);
