(function () {
  var candidates = [];
  function visible(element) {
    var style = getComputedStyle(element);
    var rect = element.getBoundingClientRect();
    return style.display !== "none" && style.visibility !== "hidden" && Number(style.opacity) !== 0 && rect.width > 0 && rect.height > 0;
  }
  function consider(element, kind) {
    if (!visible(element)) return;
    var url = element.currentSrc || element.src || "";
    if (!url && (kind === "video" || kind === "audio")) {
      var source = element.querySelector("source[src]");
      if (source) url = source.src;
    }
    if (!url) return;
    var rect = element.getBoundingClientRect();
    candidates.push({ url: url, kind: kind, label: element.title || element.getAttribute("aria-label") || element.alt || "", playing: !element.paused && !element.ended, area: rect.width * rect.height });
  }
  document.querySelectorAll("video").forEach(function (element) { consider(element, "video"); });
  document.querySelectorAll("audio").forEach(function (element) { consider(element, "audio"); });
  document.querySelectorAll("img").forEach(function (element) { consider(element, "image"); });
  candidates.sort(function (a, b) { return Number(b.playing) - Number(a.playing) || b.area - a.area; });
  return candidates[0] || null;
})()
