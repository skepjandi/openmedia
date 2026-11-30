// Keeps a video from offering picture-in-picture unless its page's site is on the reader's
// list, which no page or frame ever sees. The top frame is told one boolean for its own site
// (`window.__openmediaPipAllowed`, set by the app) and hands the same answer down to its
// frames; a sub-frame is told by the top alone and believes only the top, so a hostile frame
// can at most lift the guard for its own videos. Until the answer arrives — and after every
// navigation, until it arrives again — the frame is guarded. WebKit reads the
// `disablepictureinpicture` attribute, so every video gets it — also one inside an open
// shadow root, whose media events never reach the document — and only the ones this script
// marked lose it again: a page that sets the attribute itself is left alone. A video already
// in picture-in-picture is not touched, so a window the reader has open is not closed under
// them. `__openmediaPipApply` re-runs the check.
(function () {
  if (window.__openmediaPipApply) return;
  var marked = new WeakSet();
  var own = window === window.top;
  var answer = false;
  var sent = null;
  function allowed() {
    return own ? window.__openmediaPipAllowed === true : answer;
  }
  // A web component keeps its player in an open shadow root, whose media events stay inside
  // it, so the videos of the page are gathered by walking the tree, not only by its events.
  function collect(root, found) {
    var videos = root.querySelectorAll('video');
    for (var i = 0; i < videos.length; i++) found.push(videos[i]);
    var elements = root.querySelectorAll('*');
    for (var j = 0; j < elements.length; j++) {
      if (elements[j].shadowRoot) collect(elements[j].shadowRoot, found);
    }
  }
  function apply() {
    var ok = allowed();
    var found = [];
    collect(document, found);
    for (var i = 0; i < found.length; i++) {
      var video = found[i];
      if (video.webkitPresentationMode === 'picture-in-picture') continue;
      if (video === document.pictureInPictureElement) continue;
      if (ok) {
        if (marked.has(video)) {
          video.removeAttribute('disablepictureinpicture');
          marked.delete(video);
        }
      } else if (!video.hasAttribute('disablepictureinpicture')) {
        video.setAttribute('disablepictureinpicture', '');
        marked.add(video);
      }
    }
    if (own && sent !== ok) {
      sent = ok;
      for (var k = 0; k < window.frames.length; k++) {
        window.frames[k].postMessage({ openmediaPipAnswer: ok }, '*');
      }
    }
    return found.length;
  }
  window.__openmediaPipApply = apply;
  apply();
  window.addEventListener('message', function (event) {
    var data = event.data;
    if (own) {
      // Any frame may ask; the answer is only ever this page's own boolean.
      if (!data || data.openmediaPipAsk !== 1 || !event.source) return;
      event.source.postMessage({ openmediaPipAnswer: allowed() }, '*');
    } else if (
      event.source === window.top &&
      data &&
      typeof data.openmediaPipAnswer === 'boolean'
    ) {
      answer = data.openmediaPipAnswer;
      apply();
    }
  });
  // Asked before the listener existed, an answer would be lost, so the frame listens first.
  if (!own) window.top.postMessage({ openmediaPipAsk: 1 }, '*');
  document.addEventListener('DOMContentLoaded', apply);
  // A video announces itself when it loads or plays; watching every mutation of a busy feed
  // for new ones cost more than it saved.
  document.addEventListener('play', apply, true);
  document.addEventListener('loadstart', apply, true);
  document.addEventListener('loadedmetadata', apply, true);
  document.addEventListener('canplay', apply, true);
  // A quiet video in a shadow root announces nothing the document can hear, so a slow sweep
  // catches the ones the events miss; it rests while the page is hidden, and a frame asks
  // again while it still has a video, so a nested frame is told without being broadcast to.
  setInterval(function () {
    if (document.hidden) return;
    var videos = apply();
    if (!own && videos) window.top.postMessage({ openmediaPipAsk: 1 }, '*');
  }, 2500);
})();
