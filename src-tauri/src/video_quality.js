    // Quality of the video the player plays: audio only asks for the lowest level, and the maximum
    // quality setting asks for the highest level no taller than its cap. Both read the quality menus
    // libraryGroups finds, so a player the detectors know is handled the same way either way. Spliced
    // into video_controls.js at its QUALITY marker, inside the page closure.
    //
    // The player is set once per source. After that a change of the reader's own is honoured, and
    // the page gets one correction if the site moves the player away from what we chose; a later
    // change by the site is left alone. Releasing the setting puts back the level the player had.
    var qualityRecords = [];
    var qualityCap;

    // The index of the highest level no taller than `cap`, or of the shortest level when none is
    // that short. Levels that report no height are not chosen. -1 when no level reports a height.
    function pickQualityIndex(levels, cap) {
      var best = -1;
      var shortest = -1;
      levels.forEach(function (level, index) {
        var height = level.height;
        if (!(height > 0)) return;
        if (shortest < 0 || height < levels[shortest].height) shortest = index;
        if (height <= cap && (best < 0 || height > levels[best].height)) best = index;
      });
      return best >= 0 ? best : shortest;
    }

    // The item of a quality menu the player should be on, or -1 when the setting asks for nothing
    // from it. Audio only takes the group's lowest level; otherwise the cap picks one. Menus with no
    // 'Auto' item count their levels from 0, so the level index is converted to the item index.
    function qualityTarget(group) {
      if (wantsAudioOnly) return group.lowest;
      if (!(qualityCap > 0)) return -1;
      var level = pickQualityIndex(group.levels, qualityCap);
      return level < 0 ? -1 : level + group.items.length - group.levels.length;
    }

    function qualityRecord(video) {
      for (var i = 0; i < qualityRecords.length; i++) if (qualityRecords[i].video === video) return qualityRecords[i];
      return null;
    }

    function syncVideoQuality(video) {
      var src = video.currentSrc || video.src || '';
      var groups = libraryGroups(video).filter(function (group) {
        return group.kind === 'quality' && typeof group.select === 'function' && Array.isArray(group.levels);
      });
      if (!groups.length) return;
      var record = qualityRecord(video);
      if (!record) {
        record = { video: video, src: src, slots: [] };
        qualityRecords.push(record);
      }
      if (record.src !== src) {
        record.src = src;
        record.slots.forEach(function (slot) { slot.fixes = 0; });
      }
      groups.forEach(function (group, index) {
        var target = qualityTarget(group);
        if (target < 0) return;
        var current = group.items.findIndex(function (item) { return item.selected; });
        var slot = record.slots[index];
        if (!slot) {
          record.slots[index] = { applied: target, fixes: 0, undo: { group: group, index: current } };
          group.select(target);
          return;
        }
        if (target !== slot.applied) {
          slot.applied = target;
          group.select(target);
        } else if (current !== slot.applied && slot.fixes === 0) {
          slot.fixes++;
          group.select(target);
        }
      });
    }

    function syncQuality() {
      if (!wantsAudioOnly && !(qualityCap > 0)) {
        releaseQuality();
        return;
      }
      qualityRecords = qualityRecords.filter(function (record) { return record.video.isConnected; });
      allVideos().forEach(syncVideoQuality);
    }

    function releaseQuality() {
      qualityRecords.splice(0).forEach(function (record) {
        record.slots.forEach(function (slot) {
          if (slot.undo.index < 0) return;
          try { slot.undo.group.select(slot.undo.index); } catch (_) {}
        });
      });
    }
