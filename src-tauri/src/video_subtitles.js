(function (config) {
  var KEY = Symbol.for('openmedia.videoSubtitles');
  var previous = window[KEY];
  if (previous && typeof previous.stop === 'function') previous.stop();
  var host = String(window.location && window.location.hostname || '').toLowerCase();
  var sites = config && config.sites || {};
  var site = Object.keys(sites).find(function (domain) { return host === domain || host.endsWith('.' + domain); });
  var enabled = site && typeof sites[site].subtitles === 'boolean' ? sites[site].subtitles : !!(config && config.subtitles);
  var overlays = new Map();
  var state = {
    read: function (video) {
      var tracks = [];
      try {
        for (var i = 0; video.textTracks && i < video.textTracks.length; i += 1) {
          var track = video.textTracks[i];
          if (track.cues) tracks.push(track);
        }
        document.querySelectorAll('track[kind="captions"], track[kind="subtitles"]').forEach(function (node) {
          if (node.track && node.track.cues && tracks.indexOf(node.track) < 0) tracks.push(node.track);
        });
      } catch (_) {
        return [];
      }
      var found = [];
      tracks.forEach(function (track) {
        for (var i = 0; i < track.cues.length; i += 1) {
          var cue = track.cues[i];
          if (typeof cue.text === 'string' && cue.endTime > cue.startTime) {
            found.push({ start: cue.startTime, end: cue.endTime, text: cue.text });
          }
        }
      });
      return found;
    },
    render: function (video, translation) {
      var entry = overlays.get(video);
      if (!entry) {
        var line = document.createElement('div');
        line.setAttribute('data-openmedia-subtitle', '');
        line.setAttribute('aria-live', 'off');
        line.style.cssText = 'position:absolute;z-index:2147483646;left:5%;right:5%;bottom:12%;text-align:center;color:#fff;font:600 1.15em/1.35 sans-serif;text-shadow:0 1px 3px #000,0 2px 6px #000;pointer-events:none;';
        var parent = video.parentElement;
        if (!parent) return;
        entry = { line: line, update: null, translation: translation };
        entry.update = function () {
          var cue = entry.translation(video.currentTime);
          line.textContent = cue || '';
          line.hidden = !cue;
        };
        video.addEventListener('timeupdate', entry.update);
        video.addEventListener('seeked', entry.update);
        overlays.set(video, entry);
        parent.appendChild(line);
      }
      entry.translation = translation;
      entry.update();
    },
    stop: function () {
      overlays.forEach(function (entry, video) {
        video.removeEventListener('timeupdate', entry.update);
        video.removeEventListener('seeked', entry.update);
        entry.line.remove();
      });
      overlays.clear();
      if (window[KEY] === state) delete window[KEY];
    },
  };
  if (enabled) window[KEY] = state;
  else if (previous && typeof previous.stop === 'function') previous.stop();
})(/*@CONFIG@*/);
