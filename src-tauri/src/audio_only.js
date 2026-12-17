    // Audio only: the video's picture is hidden and its player is asked for the lowest quality, so
    // the sound is what is left. Only while the reader asked for it (per site, or everywhere); a
    // page without a video is never touched. The picture is hidden with `visibility`, so playback,
    // the sound and the site's own controls carry on as they were.
    var audioHidden = [];
    var audioQualityUndo = [];
    var audioQualitySrc = null;
    var audioHref = null;

    function audioEntry(video) {
      for (var i = 0; i < audioHidden.length; i++) if (audioHidden[i].video === video) return audioHidden[i];
      return null;
    }

    function hideVideo(video) {
      if (!audioEntry(video)) {
        audioHidden.push({
          video: video,
          value: video.style.getPropertyValue('visibility'),
          priority: video.style.getPropertyPriority('visibility')
        });
      }
      if (video.style.getPropertyValue('visibility') !== 'hidden' || video.style.getPropertyPriority('visibility') !== 'important') {
        video.style.setProperty('visibility', 'hidden', 'important');
      }
    }

    function showVideo(entry) {
      if (entry.value) entry.video.style.setProperty('visibility', entry.value, entry.priority);
      else entry.video.style.removeProperty('visibility');
    }

    // Asks each quality menu the page's player offers for its lowest level, once per source. The
    // level chosen before is remembered so switching audio only off puts it back.
    function applyLowestQuality(video) {
      var src = video.currentSrc || video.src || '';
      if (audioQualitySrc === src) return;
      var applied = false;
      libraryGroups(video).forEach(function (group) {
        if (group.kind !== 'quality' || typeof group.select !== 'function' || !(group.lowest >= 0)) return;
        var current = group.items.findIndex(function (item) { return item.selected; });
        applied = true;
        if (current === group.lowest) return;
        if (!audioQualityUndo.some(function (undo) { return undo.group === group; })) {
          audioQualityUndo.push({ group: group, index: current });
        }
        group.select(group.lowest);
      });
      if (applied) audioQualitySrc = src;
    }

    function releaseAudioOnly() {
      audioHidden.splice(0).forEach(showVideo);
      audioQualityUndo.splice(0).forEach(function (undo) {
        if (undo.index < 0) return;
        try { undo.group.select(undo.index); } catch (_) {}
      });
      audioQualitySrc = null;
    }

    function syncAudioOnly() {
      if (location.href !== audioHref) {
        audioHref = location.href;
        audioHidden.splice(0).forEach(showVideo);
      }
      if (!wantsAudioOnly) {
        releaseAudioOnly();
        return;
      }
      audioHidden = audioHidden.filter(function (entry) { return entry.video.isConnected; });
      allVideos().forEach(function (video) {
        hideVideo(video);
        applyLowestQuality(video);
      });
    }
