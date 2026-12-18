    // Boost above 100%: the video's sound goes through a Web Audio gain and a limiter. Only blob
    // sources, same-origin URLs and elements with crossOrigin set are attempted; crossOrigin does
    // not prove the server allowed CORS. A silence check can return the gain to the reader's level,
    // but createMediaElementSource cannot restore the browser's original media output path.
    // Nothing is routed until the reader asks.
    var BOOST_STEPS = [1, 1.5, 2, 3];
    var BOOST_MAX = 3;
    var BOOST_QUIET_MS = 4000;
    var BOOST_CHECK_MS = 1000;
    var BOOST_NOTE_MS = 8000;
    var boostWarned = false;
    var boostNoteUntil = 0;
    var boostStates = new WeakMap();
    var boostWrapped = [];
    var boostContext = null;
    var boostTimer = null;

    function boostGain(level, ratio, muted, off) {
      var safeLevel = Math.max(0, Math.min(1, level));
      var safeRatio = Math.max(1, Math.min(BOOST_MAX, ratio));
      return (muted ? 0 : safeLevel) * (safeRatio > 1 && !off ? safeRatio : 1);
    }

    function boostLimiterParameters() {
      return { threshold: -3, knee: 0, ratio: 20, attack: 0.003, release: 0.25 };
    }

    function boostState(video) {
      var state = boostStates.get(video);
      if (!state) {
        state = { ratio: 1, level: 1, gain: null, analyser: null, samples: null, quietSince: 0, failed: false, off: false };
        boostStates.set(video, state);
      }
      return state;
    }

    // Made from the reader's tap, which is what lets the browser start the audio context.
    function boostStart() {
      if (!boostContext) {
        var Context = window.AudioContext || window.webkitAudioContext;
        if (!Context) return;
        try { boostContext = new Context(); } catch (_) { return; }
      }
      if (boostContext.state === 'suspended' && boostContext.resume) {
        try { boostContext.resume().catch(function () {}); } catch (_) {}
      }
    }

    function boostRoutable(video) {
      var src = video.currentSrc || video.src || '';
      if (src.indexOf('blob:') === 0 || video.crossOrigin != null) return true;
      if (!src) return false;
      try {
        return new URL(src, location.href).origin === location.origin;
      } catch (_) {
        return false;
      }
    }

    // Wraps the video in the graph once; false when the page cannot route it.
    function boostWrap(video, state) {
      if (state.gain) return true;
      if (state.failed) return false;
      var context = boostContext;
      if (!context || !boostRoutable(video)) { state.failed = true; return false; }
      var source;
      var gain;
      var analyser;
      try {
        source = context.createMediaElementSource(video);
        gain = context.createGain();
        var limiter = context.createDynamicsCompressor();
        var parameters = boostLimiterParameters();
        limiter.threshold.value = parameters.threshold;
        limiter.knee.value = parameters.knee;
        limiter.ratio.value = parameters.ratio;
        limiter.attack.value = parameters.attack;
        limiter.release.value = parameters.release;
        analyser = context.createAnalyser();
        source.connect(gain);
        gain.connect(limiter);
        limiter.connect(context.destination);
        source.connect(analyser);
      } catch (_) {
        if (source) {
          try {
            source.disconnect();
            source.connect(context.destination);
          } catch (_) {}
        }
        state.failed = true;
        return false;
      }
      state.level = video.volume;
      try { video.volume = 1; } catch (_) {}
      state.gain = gain;
      state.analyser = analyser;
      state.samples = new Float32Array(analyser.fftSize);
      boostWrapped.push(video);
      if (!boostTimer) boostTimer = setInterval(boostWatch, BOOST_CHECK_MS);
      return true;
    }

    // The sound the element should make: the reader's level (nothing when muted) times the boost.
    function boostApply(video, state) {
      if (!state.gain) return;
      state.gain.gain.value = boostGain(state.level, state.ratio, video.muted, state.off);
    }

    // Sets a video's boost; 1 is off. False when the page cannot be boosted.
    function boostSet(video, ratio) {
      var state = boostState(video);
      ratio = Math.max(1, Math.min(BOOST_MAX, ratio));
      if (ratio > 1 && (state.off || !boostWrap(video, state))) return false;
      state.ratio = ratio;
      boostApply(video, state);
      return true;
    }

    // The reader's level as the panel shows it, for a boosted video.
    function boostLevel(video) {
      var state = boostStates.get(video);
      return state && state.gain ? state.level : null;
    }

    // A volume or mute change on a boosted video. The element is kept at full, so a volume that
    // differs from full is the reader's (or the site's) new level. Returns the level in force, or
    // null when the video is not boosted.
    function boostHeard(video) {
      var state = boostStates.get(video);
      if (!state || !state.gain) return null;
      if (video.volume !== 1) {
        state.level = video.volume;
        try { video.volume = 1; } catch (_) {}
      }
      boostApply(video, state);
      return state.level;
    }

    function boostHearingNote() {
      return Date.now() < boostNoteUntil ? 'Loud sound can hurt your hearing. Turn it down if it is too loud.' : '';
    }

    function boostCycle(video) {
      var state = boostState(video);
      var next = BOOST_STEPS[(BOOST_STEPS.indexOf(state.ratio) + 1) % BOOST_STEPS.length];
      boostStart();
      if (!boostSet(video, next)) return;
      if (next > 1 && !boostWarned) {
        boostWarned = true;
        boostNoteUntil = Date.now() + BOOST_NOTE_MS;
      }
      if (wantsRemember) write({ boost: state.ratio });
    }

    // The boost the reader kept last time, offered as a chip, never applied by itself.
    function boostSaved() {
      if (!wantsRemember) return 1;
      var saved = read().boost;
      return BOOST_STEPS.indexOf(saved) > 0 ? saved : 1;
    }

    function boostRestore(video) {
      boostStart();
      if (boostSet(video, boostSaved())) {
        if (wantsRemember) write({ boost: boostState(video).ratio });
      }
    }

    // Offered as a chip while the video is unboosted and the reader kept a boost last time.
    function boostOffersRestore(video) {
      var state = boostState(video);
      return state.ratio === 1 && !state.failed && !state.off && boostSaved() > 1;
    }

    function boostLabel(video) {
      if (boostOffersRestore(video)) return '\u21ba ' + Math.round(boostSaved() * 100) + '%';
      return Math.round(boostState(video).ratio * 100) + '%';
    }

    // A boosted video that stays silent while it plays is not getting through the graph (the
    // page routed it to nothing): the boost is given up for it, and the reader's level is kept.
    function boostWatch() {
      var now = Date.now();
      boostWrapped.forEach(function (video) {
        var state = boostStates.get(video);
        if (state.off || state.ratio <= 1 || video.paused || video.muted || state.level === 0) {
          state.quietSince = 0;
          return;
        }
        state.analyser.getFloatTimeDomainData(state.samples);
        for (var i = 0; i < state.samples.length; i++) {
          if (Math.abs(state.samples[i]) > 0.0001) {
            state.quietSince = 0;
            return;
          }
        }
        if (!state.quietSince) state.quietSince = now;
        if (now - state.quietSince >= BOOST_QUIET_MS) {
          state.off = true;
          boostApply(video, state);
        }
      });
    }
