    // Boost above 100%: the video's sound goes through a Web Audio gain and a limiter, so a quiet
    // video can be made louder than its own top. Only a video the page can route is wrapped: a
    // blob: source (a player's MSE stream) or one with crossOrigin set, since other media comes out
    // silent through Web Audio. Once wrapped the element stays at full volume, and the reader's
    // level and mute are carried by the gain, because a routed element does not play its own.
    // Nothing is boosted until the reader asks, and a boosted video that stays silent gives the
    // boost up for the rest of the page's life.
    var BOOST_STEPS = [1, 1.5, 2, 3];
    var BOOST_QUIET_MS = 4000;
    var BOOST_CHECK_MS = 1000;
    var BOOST_NOTE_MS = 8000;
    var boostWarned = false;
    var boostNoteUntil = 0;
    var boostStates = new WeakMap();
    var boostWrapped = [];
    var boostContext = null;
    var boostTimer = null;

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
      if (!src || (/^[a-z][a-z0-9+.-]*:/i.test(src) && !/^https?:/i.test(src))) return false;
      var host = /^(?:https?:)?\/\/([^\/?#:]+)/i.exec(src);
      return host ? host[1].toLowerCase() === String(location.hostname).toLowerCase() : src.indexOf('//') !== 0;
    }

    // Wraps the video in the graph once; false when the page cannot route it.
    function boostWrap(video, state) {
      if (state.gain) return true;
      if (state.failed) return false;
      var context = boostContext;
      if (!context || !boostRoutable(video)) { state.failed = true; return false; }
      var gain, analyser;
      try {
        var source = context.createMediaElementSource(video);
        gain = context.createGain();
        var limiter = context.createDynamicsCompressor();
        limiter.threshold.value = -3;
        limiter.knee.value = 0;
        limiter.ratio.value = 20;
        limiter.attack.value = 0.003;
        limiter.release.value = 0.25;
        analyser = context.createAnalyser();
        source.connect(gain);
        gain.connect(limiter);
        limiter.connect(context.destination);
        source.connect(analyser);
      } catch (_) { state.failed = true; return false; }
      state.level = video.volume;
      try { video.volume = 1; } catch (_) {}
      state.gain = gain;
      state.analyser = analyser;
      state.samples = new Float32Array(analyser.fftSize);
      boostWrapped.push(video);
      if (!boostTimer) boostTimer = setInterval(boostWatch, BOOST_CHECK_MS);
      return true;
    }

    // The sound the element should make: the reader's level (nothing when muted) times the boost,
    // which applies only above 100% and while it has not been given up for this video.
    function boostApply(video, state) {
      if (!state.gain) return;
      var level = video.muted ? 0 : state.level;
      var factor = state.ratio > 1 && !state.off ? state.ratio : 1;
      state.gain.gain.value = level * factor;
    }

    // Sets a video's boost; 1 is off. False when the page cannot be boosted.
    function boostSet(video, ratio) {
      var state = boostState(video);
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
