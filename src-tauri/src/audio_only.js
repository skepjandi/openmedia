    // Audio only: the video's picture is hidden, so the sound is what is left. Only while the reader
    // asked for it (per site, or everywhere); a page without a video is never touched. The picture
    // is hidden with `visibility`, so playback, the sound and the site's own controls carry on as
    // they were. The quality the player plays is set by video_quality.js, which this file calls.
    var audioHidden = [];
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

    function releaseAudioOnly() {
      audioHidden.splice(0).forEach(showVideo);
    }

    function syncAudioOnly() {
      if (location.href !== audioHref) {
        audioHref = location.href;
        audioHidden.splice(0).forEach(showVideo);
      }
      if (!wantsAudioOnly) {
        releaseAudioOnly();
      } else {
        audioHidden = audioHidden.filter(function (entry) { return entry.video.isConnected; });
        allVideos().forEach(hideVideo);
      }
      syncQuality();
    }
