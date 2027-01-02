import AVFoundation
import BackgroundTasks
import LocalAuthentication
import Network
import SafariServices
import SwiftRs
import Tauri
import UIKit
import UserNotifications
import WebKit
import WidgetKit

private let bridgeHandlerName = "openmedia"
/// A page is shown only once it has painted: until then the backdrop shows, never the blank white
/// or black a new web view draws. The page reports its first frames through this native-only
/// handler (it reaches no Tauri IPC and nothing else); a page that fakes it only shows itself.
private let paintHandlerName = "openmediaPaint"
/// Reports, at the start of every touch, whether it began inside a container scrolled away from its
/// top. A feed of full-screen videos scrolls inside such a container while the page itself stays at
/// its top, so without this a swipe down to the previous item pulls to refresh and reloads the page.
private let scrollHandlerName = "openmediaScroll"
/// Asks for the video in view to be played natively when the engine refuses the page's own
/// `play()`; see `playFeedVideo`.
private let playHandlerName = "openmediaPlay"
/// The page says whether its small player is up (true) or gone (false).
private let miniHandlerName = "openmediaMini"
private let playFeedVideoScript =
  "(function(){var play=document[Symbol.for('openmedia.feedPlayNow')];if(typeof play==='function')play()})()"
/// The same flag the Android and macOS pause scripts set, which the feed player reads.
private let holdMediaScript = "window.__openmediaHold=true"
/// True while a video of the page plays.
private let isPlayingScript =
  "(function(){var v=document.querySelectorAll('video');for(var i=0;i<v.length;i++){if(!v[i].paused&&!v[i].ended)return true}return false})()"
/// True while the page's document has the focus: false once the shell has taken the first responder.
/// `UIView.isFirstResponder` cannot tell: a web view reports false even while its page has the focus.
private let pageFocusedScript = "document.hasFocus()"
/// True while the shell has a field being edited: the first responder must stay with it.
private let shellEditingScript =
  "(function(){var a=document.activeElement;return !!a&&(a.isContentEditable||/^(INPUT|TEXTAREA|SELECT)$/.test(a.tagName))})()"
/// The shell takes the first responder a moment after a touch begins in it (the floating button
/// held down) and again after one ends, so the page is asked whether it has lost the focus every
/// `shellFocusPoll` while a finger is down in the shell, capped at `shellFocusHold`, and for
/// `shellFocusWatch` after each touch ends.
private let shellFocusPoll: TimeInterval = 0.03
/// The shell takes the focus just before a tap's click focuses its field (the command bar's). A page
/// given the focus in between would cost that field its keyboard, so one "no field is being edited"
/// is not enough.
private let shellIdleAnswersNeeded = 2
private let shellFocusWatch: TimeInterval = 1.0
private let shellFocusHold: TimeInterval = 15.0
/// The page is no longer away: the feed player may play again.
private let resumeAwayScript =
  "window.__openmediaAway=false;document.dispatchEvent(new Event('openmedia-resume'))"
private let resumeMediaScript =
  "window.__openmediaHold=false;document.dispatchEvent(new Event('openmedia-resume'))"
/// The script world of the picture-in-picture guard. It shares the page's DOM and nothing else,
/// so the page can neither read the list of sites nor call `__openmediaPipApply`.
private let pictureInPictureWorld = WKContentWorld.world(name: "openmedia.pip")
/// Remembers the text field the reader focused last, in the isolated world `evaluate` runs in, so
/// a snippet can still go into it after the keyboard was closed. The same record as the one
/// `snippets.js` keeps in the page's world, which on iOS that evaluation cannot see.
private let lastFieldScript = """
  (() => {
    const key = Symbol.for("openmedia.lastField");
    const fields = 'textarea,[contenteditable]:not([contenteditable="false"]),input:not([type]),'
      + 'input[type="text" i],input[type="search" i],input[type="tel" i]';
    document.addEventListener("focusin", (event) => {
      const el = event.target;
      if (el && el.nodeType === 1 && el.matches(fields)) {
        document[key] = { el, path: location.pathname, range: null };
      }
    }, true);
    document.addEventListener("focusout", (event) => {
      const last = document[key];
      const selection = window.getSelection();
      if (last && last.el === event.target && selection && selection.rangeCount) {
        const range = selection.getRangeAt(0);
        if (last.el.contains(range.startContainer)) last.range = range.cloneRange();
      }
    }, true);
    window.addEventListener("pagehide", () => { delete document[key]; });
  })();
  """
/// Keeps a video from offering picture-in-picture unless its page's site is on the list in
/// `window.__openmediaPip` (registrable domains). WebKit reads the `disablepictureinpicture`
/// attribute, so every video gets it — also one inside an open shadow root, whose media events
/// never reach the document — and only the ones this script marked lose it again: a page that
/// sets the attribute itself is left alone. A video already in picture-in-picture is not
/// touched, so a window the reader has open is not closed under them. `__openmediaPipApply`
/// re-runs the check when the list changes. The host is the top page's, so a player in a frame
/// follows the page around it.
private let pictureInPictureGuardScript = """
  (function () {
    if (window.__openmediaPipApply) return;
    var marked = new WeakSet();
    function host() {
      try {
        var origins = location.ancestorOrigins;
        if (origins && origins.length) return new URL(origins[origins.length - 1]).hostname;
      } catch (error) {}
      return location.hostname;
    }
    function allowed() {
      var name = host().toLowerCase();
      return window.__openmediaPip.some(function (site) {
        return name === site || name.endsWith('.' + site);
      });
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
    }
    window.__openmediaPipApply = apply;
    apply();
    document.addEventListener('DOMContentLoaded', apply);
    // A video announces itself when it loads or plays; watching every mutation of a busy feed
    // for new ones cost more than it saved.
    document.addEventListener('play', apply, true);
    document.addEventListener('loadstart', apply, true);
    document.addEventListener('loadedmetadata', apply, true);
    document.addEventListener('canplay', apply, true);
    // A quiet video in a shadow root announces nothing the document can hear, so a slow sweep
    // catches the ones the events miss; it rests while the page is hidden.
    setInterval(function () {
      if (!document.hidden) apply();
    }, 2500);
  })();
  """
/// Floats the largest playing video that has sound, as leaving the app would for a player. Answers
/// true only when this call started it, so a window the reader opened themselves is left alone.
/// `evaluateJavaScript` runs with a user gesture, which WebKit requires for this.
private let enterPictureInPictureScript = """
  (function () {
    var best = null, area = 0, videos = document.querySelectorAll('video');
    for (var i = 0; i < videos.length; i++) {
      var video = videos[i];
      if (video.paused || video.ended || video.muted || video.volume === 0 || !video.videoWidth) continue;
      if (video.hasAttribute('disablepictureinpicture')) continue;
      if (typeof video.webkitSetPresentationMode !== 'function') continue;
      var size = video.clientWidth * video.clientHeight;
      if (size > area) { area = size; best = video; }
    }
    if (!best || best.webkitPresentationMode === 'picture-in-picture') return false;
    if (!best.webkitSupportsPresentationMode('picture-in-picture')) return false;
    best.webkitSetPresentationMode('picture-in-picture');
    return true;
  })()
  """
/// Floats the playing video that has sound as a page is left for another, whatever its site: the
/// page's own guard keeps picture-in-picture off videos of sites the reader did not list, and the
/// attribute is lifted for this one video only.
private let floatForNavigationScript = """
  (function () {
    // The small player is the page's own: it stays up as it is, and the app moves the page.
    if (document.querySelector('[data-openmedia-mini]')) return true;
    var best = null, area = 0, videos = document.querySelectorAll('video');
    // A video the reader already floated, from the panel's button, is the one to keep.
    for (var j = 0; j < videos.length; j++) {
      if (videos[j].webkitPresentationMode === 'picture-in-picture') return true;
    }
    for (var i = 0; i < videos.length; i++) {
      var video = videos[i];
      if (video.paused || video.ended || video.muted || video.volume === 0 || !video.videoWidth) continue;
      if (typeof video.webkitSetPresentationMode !== 'function') continue;
      var size = video.clientWidth * video.clientHeight;
      if (size > area) { area = size; best = video; }
    }
    if (!best || best.webkitPresentationMode === 'picture-in-picture') return false;
    best.removeAttribute('disablepictureinpicture');
    if (!best.webkitSupportsPresentationMode('picture-in-picture')) return false;
    best.webkitSetPresentationMode('picture-in-picture');
    return true;
  })()
  """
private let floatCheckEvery: TimeInterval = 2
/// How long a page gets to answer before the next one is shown anyway.
private let floatAnswerWait: TimeInterval = 0.6
/// The corner radius of the small player's window, the same as the page draws its box with.
private let cornerWindowRadius: CGFloat = 12
/// How long a picture-in-picture window asked for on leaving the app gets to appear.
private let floatSettleWait: TimeInterval = 0.8
/// How long a page kept ready for the next float (`SiteViewPlugin.standby`) lives unused.
private let standbyLifetime: TimeInterval = 300
private let exitPictureInPictureScript = """
  (function () {
    var videos = document.querySelectorAll('video');
    for (var i = 0; i < videos.length; i++) {
      if (videos[i].webkitPresentationMode === 'picture-in-picture') {
        videos[i].webkitSetPresentationMode('inline');
      }
    }
  })()
  """
/// True while a video of the page is in native fullscreen (presentation mode or element fullscreen).
private let inFullscreenScript = """
  (function () {
    if (document.webkitFullscreenElement) return true;
    var videos = document.querySelectorAll('video');
    for (var i = 0; i < videos.length; i++) {
      if (videos[i].webkitPresentationMode === 'fullscreen') return true;
    }
    return false;
  })()
  """
/// Closes native fullscreen. Coming back from picture-in-picture can leave the video in a native
/// fullscreen player that covers the app, so nothing in it can be touched.
private let exitFullscreenScript = """
  (function () {
    var videos = document.querySelectorAll('video');
    for (var i = 0; i < videos.length; i++) {
      if (videos[i].webkitPresentationMode === 'fullscreen') videos[i].webkitSetPresentationMode('inline');
      else if (videos[i].webkitDisplayingFullscreen && videos[i].webkitExitFullscreen) videos[i].webkitExitFullscreen();
    }
    if (document.webkitFullscreenElement && document.webkitExitFullscreen) document.webkitExitFullscreen();
  })()
  """
private let inPictureInPictureScript = """
  (function () {
    if (document.querySelector('[data-openmedia-mini]')) return true;
    var videos = document.querySelectorAll('video');
    for (var i = 0; i < videos.length; i++) {
      if (videos[i].webkitPresentationMode === 'picture-in-picture') return true;
    }
    return false;
  })()
  """
/// True only for a real picture-in-picture window. The page's own small player lives inside the
/// app, so it is gone from the screen when the app is left and must not keep the media going.
private let inSystemPictureInPictureScript = """
  (function () {
    var videos = document.querySelectorAll('video');
    for (var i = 0; i < videos.length; i++) {
      if (videos[i].webkitPresentationMode === 'picture-in-picture') return true;
    }
    return false;
  })()
  """
/// Puts the small player's video back in its place in its own page.
private let miniCloseScript =
  "(function(){var f=document[Symbol.for('openmedia.miniClose')];if(typeof f==='function')f()})()"
/// True while the page has its small player up.
private let miniActiveScript = "!!document.querySelector('[data-openmedia-mini]')"
/// Makes the small player fill the whole page (a page that is itself a small window in a corner of
/// the screen), or puts it back as a box over the page.
private func miniWindowScript(_ on: Bool) -> String {
  "(function(){var f=document[Symbol.for('openmedia.miniWindow')];if(typeof f==='function')f(\(on))})()"
}
private let touchScrollScript = """
  (function () {
    window.addEventListener('touchstart', function (event) {
      var node = event.target;
      var scrolled = false;
      while (node && node.nodeType === 1) {
        if (node.scrollTop > 0) { scrolled = true; break; }
        node = node.parentElement;
      }
      if (document[Symbol.for('openmedia.holdRefresh')]) scrolled = true;
      try { window.webkit.messageHandlers.\(scrollHandlerName).postMessage(scrolled ? 1 : 0); } catch (error) {}
    }, { capture: true, passive: true });
  })();
  """
/// Reports the page's first contentful paint, so the page is shown when it has something to show
/// rather than when the document merely exists. A WebKit without paint timing reports after two
/// animation frames instead.
private let firstPaintScript = """
  (function () {
    var sent = false;
    function report() {
      if (sent) return;
      sent = true;
      window.webkit.messageHandlers.\(paintHandlerName).postMessage(0);
    }
    function afterFrames(count) {
      requestAnimationFrame(function () { if (count > 1) afterFrames(count - 1); else report(); });
    }
    try {
      new PerformanceObserver(function (list, observer) {
        if (list.getEntriesByName('first-contentful-paint').length === 0) return;
        observer.disconnect();
        report();
      }).observe({ type: 'paint', buffered: true });
    } catch (error) {
      afterFrames(2);
    }
  })();
  """
/// A page that commits but never reports a first paint (a blank or canvas-only page, one that never
/// finishes loading) is shown this long after it commits. Long enough for a slow body or a page drawn
/// by script, so the themed backdrop is not swapped for an empty web view; short enough that such a
/// page is not hidden for good.
private let paintTimeout: TimeInterval = 10
private let revealDuration: TimeInterval = 0.15
/// A WKWebView's default user agent has no `Safari` token, which Google reads as an embedded
/// browser and refuses to sign in from. Report what Mobile Safari reports (it freezes the OS
/// version in the string and shows the real one after `Version/`).
private let safariUserAgent: String = {
  let major = UIDevice.current.systemVersion.split(separator: ".").first.map(String.init) ?? "18"
  return "Mozilla/5.0 (iPhone; CPU iPhone OS 18_6 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/\(major).0 Mobile/15E148 Safari/604.1"
}()
/// What Safari on a Mac reports, for a site the reader asked for the desktop page of. Mobile
/// Safari sends the same string when "Request Desktop Website" is on.
private let desktopUserAgent: String = {
  let major = UIDevice.current.systemVersion.split(separator: ".").first.map(String.init) ?? "18"
  return "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/\(major).0 Safari/605.1.15"
}()
private let allowedSchemes: Set<String> = ["http", "https"]
/// `evaluate` gives up after this long; a hung page must not hang the caller.
private let evaluateTimeout: TimeInterval = 5
/// `evaluate` refuses a result larger than this many UTF-8 bytes.
private let evaluateMaxBytes = 200_000
/// How often each page is asked whether it is playing sound or video.
private let playingCheckEvery: TimeInterval = 2
/// True while a media element of the page's own document plays with sound the reader can hear.
private let playingScript =
  "(function(){var m=document.querySelectorAll('video,audio');for(var i=0;i<m.length;i++){var e=m[i];if(!e.paused&&!e.ended&&!e.muted&&e.volume>0&&e.readyState>2)return true}return false})()"
/// True while a video of the page's own document plays in view: in full screen, or covering a
/// fair share of the screen. Muted counts (a feed starts muted); a small looping clip does not.
private let watchingScript =
  "(function(){var w=innerWidth*innerHeight,v=document.querySelectorAll('video');for(var i=0;i<v.length;i++){var e=v[i];if(e.paused||e.ended||e.readyState<3)continue;if(e.webkitDisplayingFullscreen||document.fullscreenElement||document.webkitFullscreenElement)return true;var r=e.getBoundingClientRect(),x=Math.min(r.right,innerWidth)-Math.max(r.left,0),y=Math.min(r.bottom,innerHeight)-Math.max(r.top,0);if(x>0&&y>0&&x*y>=0.15*w)return true}return false})()"
/// What the native shield says while a site is covered: its daily limit or a favorite lock.
private let shieldMessage = "This page is hidden."
/// How many closed sessions are remembered. A closed session stays closed, so it cannot be
/// reopened and walked past the limit; the oldest entries are forgotten first.
private let maxRememberedBlocked = 32
/// The shell's own background (`--color-ink` in `index.css`, the splash in `index.html`): light
/// `#f4f7fc`, dark `#070b14`. It follows the view's interface style, which the shell's theme sets.
private let backdropColor = UIColor { traits in
  traits.userInterfaceStyle == .light
    ? UIColor(red: 0xF4 / 255, green: 0xF7 / 255, blue: 0xFC / 255, alpha: 1)
    : UIColor(red: 0x07 / 255, green: 0x0B / 255, blue: 0x14 / 255, alpha: 1)
}

struct RectArgs: Decodable {
  let x: Double
  let y: Double
  let width: Double
  let height: Double

  var cgRect: CGRect { CGRect(x: x, y: y, width: width, height: height) }
}

struct RuleListArgs: Decodable {
  let id: String
  let path: String
}

struct SitePermissionArgs: Decodable {
  let site: String
  let kind: String
  let allowed: Bool
}

struct SetSitePermissionArgs: Decodable {
  let profile: String
  let site: String
  let kind: String
  let allowed: Bool?
}

private struct PageDownloadEvent: Encodable {
  let type = "downloadRequested"
  let session: String
  let url: String
  let pageUrl: String
  let pageTitle: String?
}
private struct SitePermissionDecisionEvent: Encodable {
  let type = "sitePermissionDecision"
  let session: String
  let site: String
  let kind: String
  let allowed: Bool
}

class OpenArgs: Decodable {
  let session: String
  let profile: String
  let store: String?
  let url: String
  let proxy: ProxyArgs?
  let rect: RectArgs?
  let documentStartScript: String?
  let adBlockScriptlet: String?
  let adBlockEnabled: Bool
  /// Drop pop-ups and redirects that are not sign-ins.
  let blockPopups: Bool
  let askBeforeHttp: Bool
  let contentRuleLists: [RuleListArgs]?
  /// False when `contentRuleLists` are the variants without element hiding; see `Session.elementHiding`.
  let elementHiding: Bool?
  let background: Bool
  let sitePermissions: [SitePermissionArgs]?
  let pageZoom: Int
  let onEvent: Channel
}
class ProxyArgs: Decodable {
  let endpoint: String
  let username: String?
  let password: String?
}

class AllowHttpArgs: Decodable {
  let session: String
  let url: String
}

class SetHttpWarningsArgs: Decodable {
  let enabled: Bool
}

class SessionArgs: Decodable {
  let session: String
}

class BackgroundArgs: Decodable {
  let session: String
  let profile: String
  let url: String
  let timeoutMs: Int
}

class BackgroundEvaluateArgs: Decodable {
  let session: String
  let script: String
  let pageWorld: Bool
}

class NotifyArgs: Decodable {
  let session: String
  let title: String
  let body: String
}

class SetRectArgs: Decodable {
  let rect: RectArgs
}

class SetInteractiveRegionsArgs: Decodable {
  let regions: [RectArgs]
}

class SetCoveredArgs: Decodable {
  let covered: Bool
}

class NavigateArgs: Decodable {
  let url: String
}

class SetColorSchemeArgs: Decodable {
  let scheme: String
}

class FetchFaviconArgs: Decodable {
  let url: String
}

class SetContentRuleListsArgs: Decodable {
  let enabled: Bool
  let lists: [RuleListArgs]
  /// The lists without element-hiding rules, for the sessions opened with `elementHiding: false`.
  let variants: [RuleListArgs]?
  let disabledSites: [String]?
}

class SetPageZoomArgs: Decodable {
  let percent: Int
}

class SetDocumentStartScriptArgs: Decodable {
  let script: String
}

class SetBlockedArgs: Decodable {
  let session: String
  let blocked: Bool
}

class SetFocusGateArgs: Decodable {
  let allowedSites: [String]
  let expiresAtUnixMs: Int64
  let active: Bool
}

class SetBackgroundMediaArgs: Decodable {
  let sites: [String]
}

class SetPictureInPictureArgs: Decodable {
  let sites: [String]
}

class SetDesktopSitesArgs: Decodable {
  let sites: [String]
}

class ShareArgs: Decodable {
  let url: String
  let title: String?
}

class CapturePageArgs: Decodable {
  let mode: String
  let path: String
}

class ShareFileArgs: Decodable {
  let path: String
}

enum DataKind: String, Decodable {
  case cache
  case cookies
  case storage
}

class ClearBrowsingDataArgs: Decodable {
  let site: String?
  let kinds: [DataKind]
  let since: Double?
  let stores: [String]?
}

class RemoveProfileArgs: Decodable {
  let profile: String
}
class RemoveStoreArgs: Decodable {
  let profile: String
  let store: String
}

class ForgetProfileDataArgs: Decodable {
  let profile: String
  let keepSites: [String]
  let knownSites: [String]
  let stores: [String]?
}

class AuthenticateArgs: Decodable {
  let reason: String
}

class EvaluateArgs: Decodable {
  let script: String
  let pageWorld: Bool?
}

class SampleColorArgs: Decodable {
  let x: Double
  let y: Double
}

struct StateEvent: Encodable {
  let type = "state"
  let session: String
  let url: String?
  let title: String?
  let loading: Bool
  let progress: Double
  let canGoBack: Bool
  let canGoForward: Bool
  let playing: Bool
  let painted: Bool
  let scope: String
}

struct ClosedEvent: Encodable {
  let type = "closed"
  let session: String
}

struct MemoryWarningEvent: Encodable {
  let type = "memoryWarning"
}

/// The shell should look for a note a Siri or Shortcuts intent left in the shared container: one
/// was just written, or the app became active and may have been started to receive one.
struct ShortcutNoteEvent: Encodable {
  let type = "shortcutNote"
}

struct BackgroundRefreshRequestEvent: Encodable {
  let budgetSeconds: Int
}

private struct BackgroundRefreshArgs: Decodable {
  let minutes: Int?
  let dataDir: String
  let onRefresh: Channel
}

private struct FinishBackgroundRefreshArgs: Decodable {
  let success: Bool
}

struct NotificationTappedEvent: Encodable {
  let type = "notificationTapped"
  let session: String
}

struct PopupBlockedEvent: Encodable {
  let type = "popupBlocked"
  let host: String
}

struct HttpRequestEvent: Encodable {
  let type = "httpRequest"
  let session: String
  let url: String
}

struct SystemLinkEvent: Encodable {
  let type = "systemLink"
  let session: String
  let site: String
  let url: String
}

struct ErrorEvent: Encodable {
  let type = "error"
  let message: String
  let session: String?
  let reason: String?
  let url: String?

  init(message: String, session: String?, reason: String? = nil, url: String? = nil) {
    self.message = message
    self.session = session
    self.reason = reason
    self.url = url
  }
}

struct BridgeEvent: Encodable {
  let type = "bridge"
  let origin: String
  let body: String
}

private final class WeakMessageHandler: NSObject, WKScriptMessageHandler {
  weak var target: SiteViewPlugin?

  init(_ target: SiteViewPlugin) {
    self.target = target
  }

  func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
    target?.receiveBridgeMessage(message)
  }
}

private final class WeakPaintHandler: NSObject, WKScriptMessageHandler {
  weak var target: SiteViewPlugin?

  init(_ target: SiteViewPlugin) {
    self.target = target
  }

  func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
    guard message.frameInfo.isMainFrame, let view = message.webView else { return }
    target?.reveal(view)
  }
}

private final class WeakScrollHandler: NSObject, WKScriptMessageHandler {
  weak var target: SiteViewPlugin?

  init(_ target: SiteViewPlugin) {
    self.target = target
  }

  func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
    guard message.frameInfo.isMainFrame, let view = message.webView else { return }
    target?.setInnerScrolled(view, (message.body as? Int) == 1)
  }
}

private final class WeakMiniHandler: NSObject, WKScriptMessageHandler {
  weak var target: SiteViewPlugin?

  init(_ target: SiteViewPlugin) {
    self.target = target
  }

  func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
    guard message.frameInfo.isMainFrame, let view = message.webView else { return }
    if let body = message.body as? [String: Any], body["float"] != nil {
      target?.floatToCorner(view)
      return
    }
    if let body = message.body as? [String: Any], body["expand"] != nil {
      target?.expandFromCorner(view)
      return
    }
    target?.setMiniUp(view, (message.body as? Bool) == true)
  }
}

private final class WeakPlayHandler: NSObject, WKScriptMessageHandler {
  weak var target: SiteViewPlugin?

  init(_ target: SiteViewPlugin) {
    self.target = target
  }

  func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
    guard message.frameInfo.isMainFrame, let view = message.webView else { return }
    target?.playFeedVideo(view)
  }
}

/// One open page: its native view and the domain it is currently pinned to.
private final class Session {
  let id: String
  let view: WKWebView
  let initialURL: URL
  /// The registrable domain the session may show; user-initiated navigation can move it after load.
  var permissionChoices: [String: Bool] = [:]
  var scope: String
  /// Script data is held separately so blocker toggles cannot replace recipe behavior.
  var recipeScript: String?
  var adBlockScriptlet: String?
  var adBlockEnabled: Bool
  /// False for a session opened on the variant lists (its recipe turned element hiding off); it
  /// stays on the variants when the lists are swapped.
  var elementHiding = true
  /// False during the initial load and user-initiated navigation; see `DomainScope.verdict`.
  var settled = false
  /// True once the first load has committed; before that a timeout must not reveal a blank page.
  var committed = false
  /// True once the page has been shown. Until then the shell's splash stays up.
  var painted = false
  /// True while the page plays sound or video the reader can hear, as the last check found.
  var playing = false
  var askBeforeHttp = false
  var pendingInitialHttp = false
  var allowedHttpURL: URL?
  /// The address that has not opened: the one the view was made for until a page commits, and the
  /// one of a load that failed. Reload loads it, since the view has nothing of it to reload.
  var retryURL: URL?
  /// The pull-to-refresh control, detached from the scroll view while a touch began inside a
  /// container that is scrolled away from its top.
  var refreshControl: UIRefreshControl?
  /// A hidden session whose content rule lists changed reloads when it is shown again.
  var needsReload = false
  /// True while the page plays a video in view, as the last check found; keeps the screen awake.
  var watching = false
  /// True while the page was asked for as a desktop page; a change of the site's choice reloads.
  var desktop = false
  /// True while the page has its small player up, as the page last said.
  var miniUp = false
  /// True while the page is shown as a small window in the corner.
  var inCorner = false
  /// Ids of the content rule lists attached to this view, so a late compile attaches each once.
  var ruleListIds: Set<String> = []
  /// The lists themselves and the profile, kept so the page can be replaced by a fresh view.
  var ruleLists: [WKContentRuleList] = []
  var profileId: UUID?
  var storeId: UUID?
  /// True while the app has closed this site. The block lives in the native layer: the page
  /// cannot lift it, and switching to another session does not clear it.
  var blocked = false
  /// True while the page's media is suspended because the page went out of sight.
  var mediaSuspended = false
  /// True while a picture-in-picture window is open because the app was left, not because the
  /// reader opened it; coming back closes it.
  var autoPictureInPicture = false
  /// True when a video was in native fullscreen as the app was left: only a fullscreen that
  /// appeared during the absence (the restore from picture-in-picture) is closed on return.
  var fullscreenBeforeLeaving = false
  /// True when a video of the page was playing as the app was left.
  var playingBeforeLeaving = false
  /// True while a video floats because the page it played on was left for another.
  var floatedForNavigation = false
  /// True while one of the page's videos is in a picture-in-picture window, as last seen when the
  /// app was left: the window has to keep playing while the app is minimized, whatever the site.
  var windowOpen = false
  /// True when the page was replaced in its session: only its picture-in-picture window is left.
  var floatDetached = false
  /// A page made to take the place of one whose video went to the corner: shown at its first
  /// commit, not its first paint, so the screen is not left empty while the site boots.
  var revealOnCommit = false
  /// Counts commits that scheduled a reveal, so only the latest timer may act.
  var revealTicket = 0
  /// The paint timeout ran out while the page was still loading: it is revealed when the load ends.
  var revealDue = false
  /// The native shield over a closed page. It covers the page and takes every touch.
  var shield: UIView?
  var observations: [NSKeyValueObservation] = []

  init(
    id: String,
    view: WKWebView,
    scope: String,
    initialURL: URL,
    recipeScript: String?,
    adBlockScriptlet: String?,
    adBlockEnabled: Bool,
    askBeforeHttp: Bool
  ) {
    self.id = id
    self.view = view
    self.scope = scope
    self.initialURL = initialURL
    self.retryURL = initialURL
    self.recipeScript = recipeScript
    self.adBlockScriptlet = adBlockScriptlet
    self.adBlockEnabled = adBlockEnabled
    self.askBeforeHttp = askBeforeHttp
  }
}

/// Transparent view above both webviews. It never handles touches itself: it decides, per touch,
/// whether the shell (inside an interactive region) or the site view underneath receives it.
final class TouchRouter: UIView {
  weak var shell: WKWebView?
  weak var siteView: WKWebView?
  var regions: [CGRect] = []

  override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? {
    guard let shell, bounds.contains(point) else { return nil }
    let inShell = convert(point, to: shell)
    let shellOwnsTouch = siteView == nil || regions.contains { $0.contains(inShell) }
    let target: UIView = shellOwnsTouch ? shell : (siteView ?? shell)
    return target.hitTest(convert(point, to: target), with: event)
  }

  /// Whether the touch is inside one of the shell's interactive regions.
  func isInShell(_ touch: UITouch) -> Bool {
    guard let shell else { return false }
    let inShell = convert(touch.location(in: self), to: shell)
    return regions.contains { $0.contains(inShell) }
  }
}

/// Tells when a touch begins and ends, without taking part in it: it never recognizes, never delays
/// or cancels a touch and is never held back by another recognizer, so the web views see exactly
/// what they would without it.
final class TouchObserver: UIGestureRecognizer {
  var onBegin: ((UITouch) -> Void)?
  var onEnd: ((UITouch) -> Void)?

  override init(target: Any?, action: Selector?) {
    super.init(target: target, action: action)
    cancelsTouchesInView = false
    delaysTouchesBegan = false
    delaysTouchesEnded = false
  }

  override func canPrevent(_ preventedGestureRecognizer: UIGestureRecognizer) -> Bool { false }
  override func canBePrevented(by preventingGestureRecognizer: UIGestureRecognizer) -> Bool { false }

  override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
    touches.forEach { onBegin?($0) }
  }

  override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent) {
    touches.forEach { onEnd?($0) }
    state = .failed
  }

  override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent) {
    touches.forEach { onEnd?($0) }
    state = .failed
  }
}

private struct WriteWidgetSnapshotArgs: Decodable {
  let json: String
}

private let widgetAppGroup = "group.surf.openmedia.widgets"
private struct PublishShortcutsArgs: Decodable {
  let json: String
}

/// The list the app's own App Shortcuts read, and the note its intents leave for the shell. Both live
/// in the shared container, which no other app can write.
private let shortcutListName = "shortcuts.json"
private let pendingShortcutName = "pending-shortcut.json"
/// A note older than this is a stale tap that never reached the shell, so it is dropped unread.
private let pendingShortcutLifetime: TimeInterval = 60

private struct WidgetStateGetArgs: Decodable {
  let widgetIds: [String]
}

private struct WidgetStateApplyArgs: Decodable {
  let widgetId: String
  let widgetIds: [String]
  let operation: String
  let itemId: String?
  let value: Int?
  let periodKey: String?
}

private let widgetStateName = "widgets-state.json"
private enum WidgetStateStore {
  static func get(container: URL, widgetIds: [String]) throws -> String {
    try update(container: container, widgetIds: widgetIds, action: nil)
  }

  static func apply(container: URL, widgetIds: [String], action: WidgetStateApplyArgs) throws -> String {
    try update(container: container, widgetIds: widgetIds, action: action)
  }

  private static func update(
    container: URL,
    widgetIds: [String],
    action: WidgetStateApplyArgs?
  ) throws -> String {
    let file = container.appendingPathComponent(widgetStateName)
    var result: String?
    var coordinationError: NSError?
    let coordinator = NSFileCoordinator(filePresenter: nil)
    coordinator.coordinate(writingItemAt: file, options: .forReplacing, error: &coordinationError) { url in
      var state = (try? Data(contentsOf: url))
        .flatMap { try? JSONSerialization.jsonObject(with: $0) as? [String: Any] }
        ?? ["schema": 1, "widgets": [String: Any]()]
      guard let schema = state["schema"] as? Int, schema == 1,
            var widgets = state["widgets"] as? [String: [String: Any]] else {
        if let data = try? Data(contentsOf: url) { result = String(data: data, encoding: .utf8) }
        return
      }
      let active = Set(widgetIds)
      widgets = widgets.filter { active.contains($0.key) }
      if let action {
        guard !action.widgetId.isEmpty, action.widgetId.utf8.count <= 160 else { return }
        var widget = widgets[action.widgetId] ?? ["counters": [String: Int](), "checked": [String]()]
        var counters = widget["counters"] as? [String: Int] ?? [:]
        var checked = Set(widget["checked"] as? [String] ?? [])
        if let periodKey = action.periodKey, widget["periodKey"] as? String != periodKey {
          counters.removeAll()
          checked.removeAll()
        }
        switch action.operation {
        case "set":
          guard let id = action.itemId, let value = action.value, (-1_000_000_000...1_000_000_000).contains(value) else { return }
          counters[id] = value
        case "inc":
          guard let id = action.itemId, let amount = action.value, (-1_000_000...1_000_000).contains(amount) else { return }
          counters[id] = max(-1_000_000_000, min(1_000_000_000, (counters[id] ?? 0) + amount))
        case "toggle":
          guard let id = action.itemId else { return }
          if !checked.insert(id).inserted { checked.remove(id) }
        case "reset":
          counters.removeAll()
          checked.removeAll()
        default:
          return
        }
        widget["periodKey"] = action.periodKey
        widget["counters"] = counters
        widget["checked"] = checked.sorted()
      }
      state["widgets"] = widgets
      guard let data = try? JSONSerialization.data(withJSONObject: state, options: [.sortedKeys]),
            let json = String(data: data, encoding: .utf8) else { return }
      do {
        try data.write(to: url, options: .atomic)
        result = json
      } catch {
        return
      }
    }
    if let coordinationError { throw coordinationError }
    guard let result else { throw CocoaError(.fileWriteUnknown) }
    return result
  }
}

/// Hosts native WKWebViews *below* the Tauri shell webview, one per session, only one visible. The
class SiteViewPlugin: Plugin, WKNavigationDelegate, WKUIDelegate, UNUserNotificationCenterDelegate {
  private var shell: WKWebView?
  private var sessions: [String: Session] = [:]
  private var backgroundViews: [String: WKWebView] = [:]
  private var backgroundGuard: BackgroundViewGuard?
  private var activeId: String?
  private var router: TouchRouter?
  private var events: Channel?
  /// Drop windows and redirects a page makes on its own that are no sign-in; set by every `open`.
  private var blockPopups = true
  private var popup: SFSafariViewController?
  /// The window a page opened with `window.open`. It sits above the site view, shares the
  /// profile's data store and keeps `window.opener`, so the page can be told the sign-in is done.
  private var signInWindow: WKWebView?
  /// The session whose page opened the sign-in window.
  private var signInOwner: String?
  /// True when the sign-in window carries a redirect the page made (no `window.opener`): it ends
  /// by handing the address it returns to over to the page's own view.
  private var signInReturnsToSession = false
  /// The session whose page is loading the address the sign-in window handed back.
  private var handoffSession: String?
  private var colorScheme: UIUserInterfaceStyle = .unspecified
  /// The shell's page rectangle, in shell coordinates; every session's view fills it.
  private var pageRect: CGRect?
  /// The shell reports regions once per layout change, possibly before the router exists (the
  /// router is made with the first `open`), so keep them for the router to start with.
  private var interactiveRegions: [CGRect] = []
  /// Full-screen view under every page: the app's own background shows wherever a page has not
  /// painted yet, instead of the window's white or black.
  private var backdrop: UIView?
  private var launchLogo: UIImageView?
  /// Rule lists WebKit is still compiling; a list is compiled once however many pages open.
  private var compilingRuleListIds: Set<String> = []
  /// Bumped when the shell replaces the rule lists, so a late compile cannot undo that.
  private var ruleListGeneration = 0
  /// Sessions the app has closed, oldest first. A closed session stays closed until the app opens
  /// it again, so it cannot be reopened and walked past the limit.
  private var blockedSessions: [String] = []
  /// The sites (registrable domains) whose media keeps playing while hidden or in the background.
  private var backgroundMediaSites: Set<String> = []
  /// The sites (registrable domains) whose videos may open in picture-in-picture.
  private var pictureInPictureSites: Set<String> = []
  /// The sites (registrable domains) whose pages are asked for as a desktop page.
  private var desktopSites: Set<String> = []
  private var focusGate: SetFocusGateArgs?
  /// False from the app entering the background to it coming back.
  private var appForeground = true
  /// True from the screen being locked until the app is active again.
  private var screenLocked = false
  /// True from the app entering the background until it is active again. A lock does not always
  /// raise `protectedDataWillBecomeUnavailable` (no passcode, or an unlock within a moment), so
  /// this, not `screenLocked`, is what says the app was really left.
  private var leftForBackground = false
  /// True while a timer is waiting to ask whether the windows kept open in the background are
  /// still open.
  private var watchingWindows = false
  /// True while the shell covers the page in front with a page of its own (a new tab).
  private var covered = false
  /// True while the keyboard is up, whoever asked for it. The page is not given the focus then: it
  /// would take the keyboard away from the shell's address field.
  private var keyboardUp = false
  private var followsScene = false
  /// How often in a row the shell answered that no field is being edited while the page had no focus.
  private var shellIdleAnswers = 0
  /// Until when the page's focus is watched after a touch in the shell.
  private var focusWatchUntil = Date.distantPast
  /// The touches that began in the shell and have not ended: each one keeps the watch going, and
  /// ends it a second later wherever it finishes.
  private var shellTouches = Set<ObjectIdentifier>()
  /// Pages that were left for another while their video played: the page stays alive, hidden, so
  /// its picture-in-picture window keeps playing, until the window is closed or the page in front
  /// plays a video of its own.
  private var floatingSessions: [Session] = []
  private var watchingFloats = false
  /// At most one page kept ready, out of sight with its media suspended, to take the place of the
  /// page in front when its video goes to the corner, so the float does not wait for a cold load.
  /// It is made when the small player comes up (the drag has begun) and dropped if it goes down
  /// without a float, or kept from a float the reader expanded back. It is dropped after
  /// `standbyLifetime`, on a memory warning, in the background, when another page is shown or its
  /// own closes, and when scripts, rule lists, site choices or site data change under it.
  private var standby: Session?
  /// The address the standby was made for; nil for one kept from a float, which serves any.
  private var standbyTarget: URL?
  private var standbyGeneration = 0

  override func load(webview: WKWebView) {
    registerBackgroundRefresh()
    shell = webview
    webview.isOpaque = false
    webview.backgroundColor = .clear
    webview.scrollView.backgroundColor = .clear
    // The shell is app chrome: no pinch zoom, whatever the viewport meta says.
    webview.scrollView.minimumZoomScale = 1
    webview.scrollView.maximumZoomScale = 1
    webview.scrollView.pinchGestureRecognizer?.isEnabled = false
    // The app declares no `audio` entry among its UIBackgroundModes, so the playback category
    // only keeps in-app media behaving: media plays with the ringer switch on silent, and WebKit
    // reports picture-in-picture support as it should. A page left for the background is
    // suspended by `refreshMedia`. Only the category is set here: WebKit activates the session
    // when media plays, so other apps' music is not interrupted until then.
    try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .moviePlayback)
    watchPlaying()
    NotificationCenter.default.addObserver(
      forName: UIApplication.didReceiveMemoryWarningNotification, object: nil, queue: .main
    ) { [weak self] _ in
      self?.dropStandby()
      self?.send(MemoryWarningEvent())
    }
    NotificationCenter.default.addObserver(
      forName: Notification.Name("surf.openmedia.shortcut-note"), object: nil, queue: .main
    ) { [weak self] _ in
      self?.send(ShortcutNoteEvent())
    }
    NotificationCenter.default.addObserver(
      forName: UIApplication.didBecomeActiveNotification, object: nil, queue: .main
    ) { [weak self] _ in
      self?.followSceneOrientation()
      self?.send(ShortcutNoteEvent())
    }
    NotificationCenter.default.addObserver(
      forName: UIApplication.didEnterBackgroundNotification, object: nil, queue: .main
    ) { [weak self] _ in
      self?.appForeground = false
      self?.leftForBackground = true
      self?.dropStandby()
      self?.refreshMedia()
    }
    NotificationCenter.default.addObserver(
      forName: UIApplication.willEnterForegroundNotification, object: nil, queue: .main
    ) { [weak self] _ in
      self?.appForeground = true
      self?.sessions.values.forEach { $0.windowOpen = false }
      self?.refreshMedia()
      self?.checkFloats()
      DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) { self?.focusActivePage() }
    }
    NotificationCenter.default.addObserver(
      forName: UIResponder.keyboardWillShowNotification, object: nil, queue: .main
    ) { [weak self] _ in self?.keyboardUp = true }
    NotificationCenter.default.addObserver(
      forName: UIResponder.keyboardDidHideNotification, object: nil, queue: .main
    ) { [weak self] _ in
      self?.keyboardUp = false
      // The keyboard also goes and comes back as the phone turns: the field keeps the focus then.
      self?.watchPageFocus(for: shellFocusWatch)
    }
    NotificationCenter.default.addObserver(
      forName: UIApplication.willResignActiveNotification, object: nil, queue: .main
    ) { [weak self] _ in
      self?.noteWindowOpen()
      self?.noteFullscreen()
      // WebKit decides about automatic picture-in-picture as the app is left, before the page's
      // guard could have swept a video that only now appeared.
      if let id = self?.activeId, let session = self?.sessions[id] {
        self?.reapplyPictureInPictureGuard(session)
      }
      self?.enterPictureInPicture()
      self?.tellPagesAway(true)
    }
    NotificationCenter.default.addObserver(
      forName: UIApplication.didBecomeActiveNotification, object: nil, queue: .main
    ) { [weak self] _ in
      let wasLocked = self?.screenLocked ?? false
      let wasLeft = self?.leftForBackground ?? false
      self?.screenLocked = false
      self?.leftForBackground = false
      self?.tellPagesAway(false)
      self?.recoverAfterAway(afterLock: wasLocked, afterBackground: wasLeft)
    }
    NotificationCenter.default.addObserver(
      forName: UIApplication.protectedDataWillBecomeUnavailableNotification, object: nil, queue: .main
    ) { [weak self] _ in self?.screenWasLocked() }
    UNUserNotificationCenter.current().delegate = self
    DispatchQueue.main.async { self.attachShell() }
  }

  // MARK: Commands

  @objc public func writeWidgetSnapshot(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(WriteWidgetSnapshotArgs.self)
    guard let container = FileManager.default.containerURL(
      forSecurityApplicationGroupIdentifier: widgetAppGroup
    ) else {
      invoke.reject("widget app group is unavailable")
      return
    }
    do {
      try Data(args.json.utf8).write(to: container.appendingPathComponent("collectors-widget.json"), options: .atomic)
      WidgetCenter.shared.reloadAllTimelines()
      invoke.resolve()
    } catch {
      invoke.reject("could not save widget data")
    }
  }

  // MARK: Background refresh (BGAppRefreshTask)
  //
  // iOS decides whether and when this runs; `earliestBeginDate` is a delay, not a timetable. The
  // handler is registered while the app launches, hands a short slice to the Rust shell, and
  // always completes the task (also from the expiration handler). Log lines start with
  // "[OpenMedia] background refresh" and say whether a problem is the scheduler's or the run's.

  private static let refreshIdentifier = "surf.openmedia.collector-refresh"
  private static let refreshMinutesKey = "surf.openmedia.refreshMinutes"
  private static var refreshRegistered = false
  private let refreshGate = BackgroundRefreshGate<BGAppRefreshTask>()
  private var refreshEvents: Channel?

  private func registerBackgroundRefresh() {
    guard !Self.refreshRegistered else { return }
    Self.refreshRegistered = true
    let registered = BGTaskScheduler.shared.register(
      forTaskWithIdentifier: Self.refreshIdentifier, using: nil
    ) { [weak self] task in
      guard let self, let task = task as? BGAppRefreshTask else {
        task.setTaskCompleted(success: false)
        return
      }
      self.runBackgroundRefresh(task)
    }
    if !registered {
      NSLog("[OpenMedia] background refresh scheduler: could not register the handler (is the identifier in BGTaskSchedulerPermittedIdentifiers?)")
    }
  }

  private func runBackgroundRefresh(_ task: BGAppRefreshTask) {
    NSLog("[OpenMedia] background refresh scheduler: the system started a refresh")
    task.expirationHandler = { [weak self] in
      NSLog("[OpenMedia] background refresh scheduler: the system ended the slice before the run finished")
      DispatchQueue.main.async { self?.completeBackgroundRefresh(success: false) }
    }
    submitBackgroundRefresh(minutes: UserDefaults.standard.integer(forKey: Self.refreshMinutesKey))
    DispatchQueue.main.async {
      if let ready = self.refreshGate.arrive(task) { self.requestBackgroundRun(ready) }
    }
  }

  private func requestBackgroundRun(_ task: BGAppRefreshTask) {
    guard let channel = refreshEvents else {
      NSLog("[OpenMedia] background refresh run: the shell has not attached, so the run waits")
      return
    }
    NSLog("[OpenMedia] background refresh run: requested a slice of \(BackgroundRefreshPlan.budgetSeconds) s")
    try? channel.send(BackgroundRefreshRequestEvent(budgetSeconds: BackgroundRefreshPlan.budgetSeconds))
  }

  private func completeBackgroundRefresh(success: Bool) {
    guard let task = refreshGate.finish() else { return }
    NSLog("[OpenMedia] background refresh run: finished, success \(success)")
    task.setTaskCompleted(success: success)
  }

  private func submitBackgroundRefresh(minutes: Int?) {
    switch BackgroundRefreshPlan.decide(minutes: minutes) {
    case .cancel:
      BGTaskScheduler.shared.cancel(taskRequestWithIdentifier: Self.refreshIdentifier)
    case .schedule(let after):
      let request = BGAppRefreshTaskRequest(identifier: Self.refreshIdentifier)
      request.earliestBeginDate = Date(timeIntervalSinceNow: after)
      do {
        try BGTaskScheduler.shared.submit(request)
      } catch {
        NSLog("[OpenMedia] background refresh scheduler: could not submit the request: \(error)")
      }
    }
  }

  @objc public func scheduleBackgroundRefresh(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(BackgroundRefreshArgs.self)
    refreshEvents = args.onRefresh
    UserDefaults.standard.set(args.minutes ?? 0, forKey: Self.refreshMinutesKey)
    submitBackgroundRefresh(minutes: args.minutes)
    if let waiting = refreshGate.becomeReady() { requestBackgroundRun(waiting) }
    invoke.resolve()
  }

  @objc public func finishBackgroundRefresh(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(FinishBackgroundRefreshArgs.self)
    completeBackgroundRefresh(success: args.success)
    invoke.resolve()
  }

  @objc public func backgroundRefreshStatus(_ invoke: Invoke) throws {
    let blocked = UIApplication.shared.backgroundRefreshStatus != .available
    invoke.resolve(["blocked": blocked])
  }

  @objc public func openShortcutsApp(_ invoke: Invoke) throws {
    guard let url = URL(string: "shortcuts://") else {
      invoke.reject("Shortcuts could not be opened")
      return
    }
    UIApplication.shared.open(url) { opened in
      if opened { invoke.resolve() }
      else { invoke.reject("Shortcuts is not available") }
    }
  }

  @objc public func publishShortcuts(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(PublishShortcutsArgs.self)
    guard let container = FileManager.default.containerURL(
      forSecurityApplicationGroupIdentifier: widgetAppGroup
    ) else {
      invoke.reject("shortcut app group is unavailable")
      return
    }
    do {
      try Data(args.json.utf8).write(
        to: container.appendingPathComponent(shortcutListName), options: .atomic)
      invoke.resolve()
    } catch {
      invoke.reject("could not publish shortcuts")
    }
  }

  /// What the last shortcut asked for (`{"kind":..,"id":..}`), once. Empty when nothing is waiting or
  /// the note is older than a minute.
  @objc public func takePendingShortcut(_ invoke: Invoke) throws {
    guard let container = FileManager.default.containerURL(
      forSecurityApplicationGroupIdentifier: widgetAppGroup
    ) else {
      invoke.resolve(["json": ""])
      return
    }
    // Claim the note by renaming it, so two looks that overlap cannot both act on it.
    let claimed = container.appendingPathComponent("pending-shortcut-\(UUID().uuidString).json")
    do {
      try FileManager.default.moveItem(
        at: container.appendingPathComponent(pendingShortcutName), to: claimed)
    } catch {
      invoke.resolve(["json": ""])
      return
    }
    defer { try? FileManager.default.removeItem(at: claimed) }
    let url = claimed
    guard
      let data = try? Data(contentsOf: url),
      let note = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any],
      let kind = note["kind"] as? String,
      let id = note["id"] as? String,
      let at = note["at"] as? Double,
      Date().timeIntervalSince1970 - at >= 0,
      Date().timeIntervalSince1970 - at <= pendingShortcutLifetime,
      let json = try? JSONSerialization.data(withJSONObject: ["kind": kind, "id": id]),
      let text = String(data: json, encoding: .utf8)
    else {
      invoke.resolve(["json": ""])
      return
    }
    invoke.resolve(["json": text])
  }

  @objc public func widgetStateGet(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(WidgetStateGetArgs.self)
    guard let container = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: widgetAppGroup) else {
      invoke.reject("widget app group is unavailable")
      return
    }
    do {
      invoke.resolve(["json": try WidgetStateStore.get(container: container, widgetIds: args.widgetIds)])
    } catch {
      invoke.reject("could not read widget state")
    }
  }

  @objc public func widgetStateApply(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(WidgetStateApplyArgs.self)
    guard let container = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: widgetAppGroup) else {
      invoke.reject("widget app group is unavailable")
      return
    }
    do {
      let json = try WidgetStateStore.apply(container: container, widgetIds: args.widgetIds, action: args)
      WidgetCenter.shared.reloadAllTimelines()
      invoke.resolve(["json": json])
    } catch {
      invoke.reject("could not apply widget state")
    }
  }

  @objc public func pinCollectorWidget(_ invoke: Invoke) throws {
    invoke.reject("unsupported")
  }

  /// Creates the session's view, shows it, and keeps every other session alive but hidden. The
  /// view starts loading at once, even before the shell's own view is in the window (the first page
  /// opens at launch, in parallel with the shell); it is mounted as soon as there is a window.
  @objc public func open(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(OpenArgs.self)
    guard let profileId = UUID(uuidString: args.profile) else {
      invoke.reject("invalid profile id")
      return
    }
    guard let url = webURL(args.url) else {
      invoke.reject("only http and https urls can be opened")
      return
    }
    Task { @MainActor in
      let lists = args.contentRuleLists ?? []
      let (cached, missing) = await self.lookUpRuleLists(lists)
      if !args.background, let previous = self.activeId.flatMap({ self.sessions[$0] }), previous.id != args.session,
        self.appForeground
      {
        _ = await self.floatIfPlaying(previous)
      }
      if let existing = self.sessions[args.session] {
        if self.appForeground, await self.floatIfPlaying(existing) {
          existing.floatDetached = true
          if !existing.miniUp { existing.view.isHidden = true }
          existing.observations.removeAll()
          self.sessions[existing.id] = nil
        } else {
          self.dispose(existing)
        }
      }
      let storeId: UUID
      if let store = args.store {
        guard let id = UUID(uuidString: store) else {
          invoke.reject("invalid store id")
          return
        }
        storeId = id
      } else {
        storeId = profileId
      }
      let dataStore = WKWebsiteDataStore(forIdentifier: storeId)
      guard self.configureProxy(args.proxy, on: dataStore) else {
        invoke.reject("invalid proxy configuration")
        return
      }
      let view = self.makeSessionView(
        dataStore: dataStore,
        recipe: args.documentStartScript,
        adBlockScriptlet: args.adBlockScriptlet,
        adBlockEnabled: args.adBlockEnabled,
        ruleLists: cached)
      view.pageZoom = CGFloat(args.pageZoom) / 100

      if args.background { view.isHidden = true }
      let session = Session(
        id: args.session,
        view: view,
        scope: DomainScope.registrableDomain(of: url.host ?? ""),
        initialURL: url,
        recipeScript: args.documentStartScript,
        adBlockScriptlet: args.adBlockScriptlet,
        adBlockEnabled: args.adBlockEnabled,
        askBeforeHttp: args.askBeforeHttp)
      session.permissionChoices = Dictionary(
        uniqueKeysWithValues: (args.sitePermissions ?? []).map { ("\($0.site):\($0.kind)", $0.allowed) }
      )
      session.pendingInitialHttp = args.askBeforeHttp && url.scheme?.lowercased() == "http"
      session.elementHiding = args.elementHiding ?? true
      session.ruleListIds = Set(cached.map(\.identifier))
      session.ruleLists = cached
      session.profileId = profileId
      session.storeId = storeId
      self.sessions[session.id] = session
      if !args.background { self.activeId = session.id }
      self.events = args.onEvent
      self.blockPopups = args.blockPopups
      self.observe(session)
      self.mount(session)
      if self.isBlocked(args.session) {
        // The site is closed for the day: the page never loads and the shield goes up.
        self.applyBlocked(true, to: session)
      } else if session.pendingInitialHttp {
        if !args.background {
          self.send(HttpRequestEvent(session: session.id, url: url.absoluteString))
          session.pendingInitialHttp = false
        }
      } else {
        view.load(URLRequest(url: url))
      }
      invoke.resolve()
      self.compileInBackground(missing, keeping: lists)
    }
  }

  @objc public func allowHttp(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(AllowHttpArgs.self)
    DispatchQueue.main.async {
      guard let session = self.sessions[args.session],
        let url = self.webURL(args.url), url.scheme?.lowercased() == "http"
      else {
        invoke.reject("invalid HTTP approval")
        return
      }
      session.allowedHttpURL = url
      session.settled = false
      session.pendingInitialHttp = false
      session.view.load(URLRequest(url: url))
      invoke.resolve()
    }
  }

  @objc public func setHttpWarnings(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(SetHttpWarningsArgs.self)
    DispatchQueue.main.async {
      self.sessions.values.forEach { $0.askBeforeHttp = args.enabled }
      invoke.resolve()
    }
  }
  @objc public func activate(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(SessionArgs.self)
    DispatchQueue.main.async {
      guard let session = self.sessions[args.session] else {
        invoke.reject("no such session")
        return
      }
      self.show(session)
      if session.pendingInitialHttp {
        session.pendingInitialHttp = false
        if session.askBeforeHttp {
          self.send(HttpRequestEvent(session: session.id, url: session.initialURL.absoluteString))
        } else {
          session.view.load(URLRequest(url: session.initialURL))
        }
      }
      invoke.resolve()
    }
  }

  @objc public func close(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(SessionArgs.self)
    DispatchQueue.main.async {
      if let session = self.sessions[args.session] { self.dispose(session) }
      if self.standby?.id == args.session { self.dropStandby() }
      invoke.resolve()
    }
  }

  @objc public func setRect(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(SetRectArgs.self)
    DispatchQueue.main.async {
      self.pageRect = args.rect.cgRect
      if let shell = self.shell, let host = shell.superview {
        let frame = shell.convert(args.rect.cgRect, to: host)
        self.sessions.values.forEach { if !($0.floatedForNavigation && $0.miniUp) { $0.view.frame = frame } }
        self.signInWindow?.frame = frame
      }
      invoke.resolve()
    }
  }

  @objc public func setInteractiveRegions(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(SetInteractiveRegionsArgs.self)
    DispatchQueue.main.async {
      self.interactiveRegions = args.regions.map(\.cgRect)
      self.router?.regions = self.interactiveRegions
      self.sessions.values.forEach(self.updateAccessibility)
      invoke.resolve()
    }
  }

  /// A part of the shell that takes every touch (a sheet, Settings, the guide) also takes the page
  /// behind it away from VoiceOver, which would otherwise read on into what nobody can see.
  private func updateAccessibility(of session: Session) {
    guard let screen = shell?.bounds, !screen.isEmpty else { return }
    session.view.accessibilityElementsHidden = interactiveRegions.contains {
      $0.insetBy(dx: -1, dy: -1).contains(screen)
    }
  }

  /// The shell put a page of its own (a new tab) over the page in front, or took it away. The page
  /// underneath is then handled as one left for another: its media is suspended unless its site
  /// plays on in the background.
  @objc public func setCovered(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(SetCoveredArgs.self)
    DispatchQueue.main.async {
      self.covered = args.covered
      self.refreshMedia()
      self.focusActivePage()
      invoke.resolve()
    }
  }

  @objc public func navigate(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(NavigateArgs.self)
    guard let url = webURL(args.url) else {
      invoke.reject("only http and https urls can be opened")
      return
    }
    onActiveSession(invoke) { [weak self] session in
      let request = URLRequest(url: url)
      self?.navigateKeepingVideo(session, to: request) { session.view.load(request) }
    }
  }

  @objc public func goBack(_ invoke: Invoke) {
    onActiveSession(invoke) { [weak self] session in
      guard let self else { return }
      // Back leaves the sign-in window first: the page under it keeps its place.
      if self.signInWindow != nil {
        self.closeSignInWindow()
        return
      }
      guard let item = session.view.backForwardList.backItem else {
        session.view.goBack()
        return
      }
      self.navigateKeepingVideo(session, to: URLRequest(url: item.url)) { session.view.goBack() }
    }
  }

  @objc public func goForward(_ invoke: Invoke) {
    onActiveSession(invoke) { $0.view.goForward() }
  }

  @objc public func reload(_ invoke: Invoke) {
    onActiveSession(invoke) { [weak self] in self?.reload($0) }
  }

  /// Loads the address that did not open when there is one: `WKWebView.reload()` has nothing to
  /// reload before a first commit, and otherwise reloads the last page that did open. It is a new
  /// navigation, so every check on one applies to it.
  private func reload(_ session: Session) {
    guard let url = session.retryURL ?? (session.view.url == nil ? session.initialURL : nil) else {
      session.view.reload()
      return
    }
    session.settled = false
    session.view.load(URLRequest(url: url))
  }

  @objc public func dismissFailure(_ invoke: Invoke) {
    onActiveSession(invoke) { $0.retryURL = nil }
  }

  @objc public func stop(_ invoke: Invoke) {
    onActiveSession(invoke) { $0.view.stopLoading() }
  }

  /// Posts a local notification for a hidden session. The system permission prompt appears the
  /// first time one is due; if it is refused, notifications are silently skipped. A newer
  /// notification for the same session replaces the one still showing.
  @objc public func notify(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(NotifyArgs.self)
    let center = UNUserNotificationCenter.current()
    center.getNotificationSettings { settings in
      switch settings.authorizationStatus {
      case .notDetermined:
        center.requestAuthorization(options: [.alert, .sound]) { granted, _ in
          if granted { self.post(args, to: center) }
          invoke.resolve()
        }
      case .authorized, .provisional, .ephemeral:
        self.post(args, to: center)
        invoke.resolve()
      default:
        invoke.resolve()
      }
    }
  }

  private func post(_ args: NotifyArgs, to center: UNUserNotificationCenter) {
    let content = UNMutableNotificationContent()
    content.title = args.title
    content.body = args.body
    content.sound = .default
    content.userInfo = ["session": args.session]
    center.add(UNNotificationRequest(identifier: "unread-\(args.session)", content: content, trigger: nil))
  }

  /// The app is open and showing another page, which is exactly when these notifications are raised.
  func userNotificationCenter(
    _ center: UNUserNotificationCenter, willPresent notification: UNNotification,
    withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void
  ) {
    completionHandler([.banner, .list, .sound])
  }

  func userNotificationCenter(
    _ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
    withCompletionHandler completionHandler: @escaping () -> Void
  ) {
    if let session = response.notification.request.content.userInfo["session"] as? String {
      DispatchQueue.main.async { self.send(NotificationTappedEvent(session: session)) }
    }
    completionHandler()
  }

  @objc public func setColorScheme(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(SetColorSchemeArgs.self)
    DispatchQueue.main.async {
      switch args.scheme {
      case "light": self.colorScheme = .light
      case "dark": self.colorScheme = .dark
      default: self.colorScheme = .unspecified
      }
      self.backdrop?.overrideUserInterfaceStyle = self.colorScheme
      invoke.resolve()
    }
  }

  @objc public func fetchFavicon(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(FetchFaviconArgs.self)
    guard let page = webURL(args.url) else {
      invoke.reject("only http and https urls can be opened")
      return
    }
    Task {
      let icon = await FaviconFetcher.fetch(for: page)
      invoke.resolve(["dataUrl": icon])
    }
  }

  /// Presents WebKit's document through the system print sheet; its preview spans the full page.
  @objc public func printPage(_ invoke: Invoke) {
    DispatchQueue.main.async {
      guard let id = self.activeId, let session = self.sessions[id], !session.blocked,
        UIPrintInteractionController.isPrintingAvailable
      else {
        invoke.reject("no printable page")
        return
      }
      let controller = UIPrintInteractionController.shared
      let info = UIPrintInfo(dictionary: nil)
      info.outputType = .general
      info.jobName = session.view.title ?? "OpenMedia"
      controller.printInfo = info
      controller.printFormatter = session.view.viewPrintFormatter()
      controller.present(
        from: session.view.bounds,
        in: session.view,
        animated: true
      ) { _, _, error in
        if error != nil {
          invoke.reject("printing failed")
        } else {
          invoke.resolve()
        }
      }
    }
  }

  /// Swaps the rule lists on every open session. The visible page reloads under them now; hidden
  /// ones reload when they are next shown. With no session open there is nothing to change; the
  /// next `open` carries the lists.
  @objc public func setContentRuleLists(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(SetContentRuleListsArgs.self)
    Task { @MainActor in
      guard !self.sessions.isEmpty else {
        invoke.resolve()
        return
      }
      self.ruleListGeneration += 1
      self.dropStandby()
      let (fullLists, failure) = await self.loadRuleLists(args.lists)
      let (variantLists, variantFailure) = await self.loadRuleLists(args.variants ?? [])
      for session in self.sessions.values {
        let enabled = args.enabled && !(args.disabledSites ?? []).contains(session.scope)
        let ruleLists = enabled
          ? (session.elementHiding || variantLists.isEmpty ? fullLists : variantLists)
          : []
        let controller = session.view.configuration.userContentController
        session.adBlockEnabled = enabled
        self.installUserScripts(
          on: controller,
          recipe: session.recipeScript,
          adBlockScriptlet: session.adBlockScriptlet,
          adBlockEnabled: session.adBlockEnabled)
        controller.removeAllContentRuleLists()
        ruleLists.forEach { controller.add($0) }
        session.ruleListIds = Set(ruleLists.map(\.identifier))
        if session.id == self.activeId && !session.blocked {
          self.reload(session)
        } else {
          session.needsReload = true
        }
      }
      if let failure = failure ?? variantFailure { self.send(ErrorEvent(message: failure, session: nil)) }
      invoke.resolve()
    }
  }

  @objc public func setPageZoom(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(SetPageZoomArgs.self)
    guard (50...300).contains(args.percent), args.percent.isMultiple(of: 10) else {
      invoke.reject("page zoom must be from 50% to 300% in 10% steps")
      return
    }
    Task { @MainActor in
      guard let session = self.activeId.flatMap({ self.sessions[$0] }) else {
        invoke.resolve()
        return
      }
      session.view.pageZoom = CGFloat(args.percent) / 100
      invoke.resolve()
    }
  }

  /// Swaps the document-start script on every live session, for the pages each loads next, and
  /// runs it on the page each shows now, so a switch changed in Settings shows at once and the
  /// page keeps its place. Frames inside the page pick the new script up when they next load.
  /// With no session there is nothing to change; the next `open` carries the script.
  @objc public func setDocumentStartScript(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(SetDocumentStartScriptArgs.self)
    let live =
      "document.querySelectorAll('style[data-openmedia]').forEach(function(s){s.remove()});"
      + (args.script ?? "")
    DispatchQueue.main.async {
      self.dropStandby()
      for session in self.sessions.values {
        let controller = session.view.configuration.userContentController
        session.recipeScript = args.script
        self.installUserScripts(
          on: controller,
          recipe: session.recipeScript,
          adBlockScriptlet: session.adBlockScriptlet,
          adBlockEnabled: session.adBlockEnabled)
        session.view.evaluateJavaScript(live)
      }
      invoke.resolve()
    }
  }

  /// Names the sites whose media may keep playing while hidden or in the background. Rust-only:
  /// the plugin registers no command for it, so neither the shell nor a site view can reach it.
  @objc public func setBackgroundMedia(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(SetBackgroundMediaArgs.self)
    DispatchQueue.main.async {
      self.backgroundMediaSites = Set(args.sites)
      self.refreshMedia()
      invoke.resolve()
    }
  }

  /// Names the sites whose videos may open in picture-in-picture. Rust-only: the plugin registers
  /// no command for it, so neither the shell nor a site view can reach it. Pages already open
  /// take the change at once.
  @objc public func setPictureInPicture(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(SetPictureInPictureArgs.self)
    DispatchQueue.main.async {
      self.pictureInPictureSites = Set(args.sites)
      self.dropStandby()
      for session in self.sessions.values {
        self.installUserScripts(
          on: session.view.configuration.userContentController,
          recipe: session.recipeScript,
          adBlockScriptlet: session.adBlockScriptlet,
          adBlockEnabled: session.adBlockEnabled)
        session.view.evaluateJavaScript(
          "\(self.pictureInPictureListScript());window.__openmediaPipApply&&window.__openmediaPipApply()",
          in: nil, in: pictureInPictureWorld, completionHandler: nil)
      }
      invoke.resolve()
    }
  }

  @objc public func setSitePermission(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(SetSitePermissionArgs.self)
    DispatchQueue.main.async {
      let site = DomainScope.registrableDomain(of: args.site)
      let key = "\(site):\(args.kind)"
      for session in self.sessions.values where
        session.profileId?.uuidString.lowercased() == args.profile.lowercased()
      {
        if let allowed = args.allowed {
          session.permissionChoices[key] = allowed
        } else {
          session.permissionChoices.removeValue(forKey: key)
        }
      }
      invoke.resolve()
    }
  }

  /// The statement that hands the page the list of sites that may use picture-in-picture.
  private func pictureInPictureListScript() -> String {
    let list = (try? JSONEncoder().encode(pictureInPictureSites.sorted())) ?? Data("[]".utf8)
    return "window.__openmediaPip=\(String(decoding: list, as: UTF8.self))"
  }

  /// Re-runs the page's picture-in-picture guard: after a float lifted the attribute for the one
  /// video it floated, this is what puts it back. While a window is still up the guard leaves a
  /// video in picture-in-picture alone, so a call made too early does no harm.
  private func reapplyPictureInPictureGuard(_ session: Session) {
    session.view.evaluateJavaScript(
      "window.__openmediaPipApply&&window.__openmediaPipApply()",
      in: nil, in: pictureInPictureWorld, completionHandler: nil)
  }

  /// Names the sites whose pages are asked for as a desktop page. Rust-only: the plugin registers
  /// no command for it, so neither the shell nor a site view can reach it. A page open on a site
  /// whose choice changed reloads (a hidden one when it is shown again).
  @objc public func setDesktopSites(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(SetDesktopSitesArgs.self)
    DispatchQueue.main.async {
      self.desktopSites = Set(args.sites)
      self.dropStandby()
      for session in self.sessions.values
      where session.desktop != self.desktopSites.contains(session.scope) {
        if session.id == self.activeId && !session.blocked {
          self.loadAgain(session)
        } else {
          session.needsReload = true
        }
      }
      invoke.resolve()
    }
  }

  /// Loads the page's address as a new navigation, past the cache, so the site's desktop or mobile
  /// choice applies to it. A `reload()` keeps the content mode and user agent the page was first
  /// loaded with, which left a site on its desktop page after "Mobile site".
  private func loadAgain(_ session: Session) {
    guard session.retryURL == nil, let url = session.view.url else {
      reload(session)
      return
    }
    session.view.load(URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData))
  }

  /// Opens the system share sheet for an address. Rust-only: no webview can raise it.
  @objc public func share(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(ShareArgs.self)
    DispatchQueue.main.async {
      guard let url = self.webURL(args.url), self.presentShareSheet(for: url) else {
        invoke.reject("the share sheet could not be opened")
        return
      }
      invoke.resolve()
    }
  }

  /// Presents the system share sheet for an address or a file. The sheet is presented from a
  /// transparent host view controller we own, not from the webview's own controller: presented from
  /// that one, UIKit sized the iPhone sheet at 164 x 363 pt and pinned it to the bottom right,
  /// clipped (observed on the iOS 27.2 simulator), while the same controller presented from a
  /// plain view controller gets the standard full-width sheet. An iPad gets a popover anchored at
  /// the bottom centre of the window. The host goes away when the sheet is dismissed, picked from or
  /// cancelled. Every share call goes through here.
  @MainActor
  private func presentShareSheet(for item: Any, onCompletion: (() -> Void)? = nil) -> Bool {
    guard let window = shell?.window, let root = window.rootViewController else { return false }
    var top: UIViewController? = root
    while let presented = top?.presentedViewController { top = presented }
    guard let top, top.viewIfLoaded?.window === window else { return false }
    let host = UIViewController()
    host.view.backgroundColor = .clear
    host.modalPresentationStyle = .overFullScreen
    let controller = UIActivityViewController(activityItems: [item], applicationActivities: nil)
    controller.completionWithItemsHandler = { _, _, _, _ in
      host.dismiss(animated: false)
      onCompletion?()
    }
    if window.windowScene?.traitCollection.userInterfaceIdiom == .pad,
      let popover = controller.popoverPresentationController
    {
      popover.sourceView = host.view
      popover.sourceRect = CGRect(
        x: window.bounds.midX, y: window.bounds.maxY, width: 0, height: 0)
      popover.permittedArrowDirections = .any
    }
    top.present(host, animated: false) {
      host.present(controller, animated: true)
    }
    return true
  }

  /// Writes the active page's picture to `path` as a PNG and reports its size in points. Full-page
  /// mode covers the scroll view's whole content height. Rust-only: no webview can call it.
  @objc public func capturePage(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(CapturePageArgs.self)
    DispatchQueue.main.async {
      guard let id = self.activeId, let session = self.sessions[id], !session.blocked else {
        invoke.reject("no capturable page")
        return
      }
      let view = session.view
      let fullPage = args.mode == "fullPage"
      let expected = fullPage ? view.scrollView.contentSize.height : view.bounds.height
      let config = WKSnapshotConfiguration()
      if fullPage {
        config.rect = CGRect(x: 0, y: 0, width: view.bounds.width, height: expected)
      }
      view.takeSnapshot(with: config) { image, _ in
        guard let image, let png = image.pngData() else {
          invoke.reject("the page could not be captured")
          return
        }
        do {
          try png.write(to: URL(fileURLWithPath: args.path))
        } catch {
          invoke.reject("the page image could not be written")
          return
        }
        invoke.resolve([
          "width": Int(image.size.width.rounded()),
          "height": Int(image.size.height.rounded()),
          "expectedHeight": Int(expected.rounded()),
        ])
      }
    }
  }

  /// Opens the system share sheet on a PNG the app wrote into its cache. Rust-only: no webview
  /// can call it.
  @objc public func shareFile(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(ShareFileArgs.self)
    DispatchQueue.main.async {
      guard self.presentShareSheet(
        for: URL(fileURLWithPath: args.path),
        onCompletion: { invoke.resolve() }
      ) else {
        invoke.reject("the share sheet could not be opened")
        return
      }
    }
  }

  /// Erases the chosen kinds of website data from the active page's profile, for one site or
  /// for every site in it, then reloads the page. Rust-only: no webview can call it. Other
  /// profiles are untouched. Cache-only clears keep cookies and storage, so sign-ins survive.
  @objc public func clearBrowsingData(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(ClearBrowsingDataArgs.self)
    let identifiers = args.stores ?? []
    let storeIds = identifiers.compactMap(UUID.init(uuidString:))
    guard storeIds.count == identifiers.count else {
      invoke.reject("invalid store id")
      return
    }
    DispatchQueue.main.async {
      guard let id = self.activeId, let session = self.sessions[id] else {
        invoke.reject("no site view is open")
        return
      }
      self.dropStandby()
      let stores = Set(storeIds).map { WKWebsiteDataStore(forIdentifier: $0) }
      let targets = stores.isEmpty ? [session.view.configuration.websiteDataStore] : stores
      let types = Self.websiteDataTypes(for: args.kinds)
      let group = DispatchGroup()
      for store in targets {
        group.enter()
        let finish = { group.leave() }
        if let site = args.site {
          store.fetchDataRecords(ofTypes: types) { records in
            let matching = records.filter {
              let name = $0.displayName.drop(while: { $0 == "." }).lowercased()
              return DomainScope.contains(scope: site, host: name)
            }
            store.removeData(ofTypes: types, for: matching, completionHandler: finish)
          }
        } else {
          let since = args.since.map { Date(timeIntervalSince1970: $0) } ?? Date.distantPast
          store.removeData(ofTypes: types, modifiedSince: since, completionHandler: finish)
        }
      }
      group.notify(queue: .main) {
        if !session.blocked { self.reload(session) }
        invoke.resolve()
      }
    }
  }

  private static func websiteDataTypes(for kinds: [DataKind]) -> Set<String> {
    var types = Set<String>()
    for kind in kinds {
      switch kind {
      case .cache:
        types.formUnion([WKWebsiteDataTypeDiskCache, WKWebsiteDataTypeMemoryCache])
      case .cookies:
        types.insert(WKWebsiteDataTypeCookies)
      case .storage:
        types.formUnion([
          WKWebsiteDataTypeLocalStorage,
          WKWebsiteDataTypeSessionStorage,
          WKWebsiteDataTypeIndexedDBDatabases,
          WKWebsiteDataTypeWebSQLDatabases,
          WKWebsiteDataTypeServiceWorkerRegistrations,
        ])
      }
    }
    return types
  }

  /// Erases site data in a profile while preserving its keep-list. Rust closes that profile's
  /// sessions first; no webview can call this method.
  @objc public func forgetProfileData(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(ForgetProfileDataArgs.self)
    let identifiers = [args.profile] + (args.stores ?? [])
    let storeIds = identifiers.compactMap(UUID.init(uuidString:))
    guard storeIds.count == identifiers.count else {
      invoke.reject("invalid store id")
      return
    }
    DispatchQueue.main.async {
      let types = WKWebsiteDataStore.allWebsiteDataTypes()
      let group = DispatchGroup()
      for identifier in Set(storeIds) {
        let store = WKWebsiteDataStore(forIdentifier: identifier)
        group.enter()
        store.fetchDataRecords(ofTypes: types) { records in
          let matching = records.filter { record in
            let host = record.displayName.drop(while: { $0 == "." }).lowercased()
            return !args.keepSites.contains { DomainScope.contains(scope: $0, host: host) }
          }
          store.removeData(ofTypes: types, for: matching) {
            group.leave()
          }
        }
      }
      group.notify(queue: .main) {
        invoke.resolve()
      }
    }
  }

  /// Erases a deleted profile's whole data store. Rust-only: no webview can call it. WebKit
  /// refuses while a view of the profile is alive, so Rust tries again at the next launch.
  @objc public func removeProfile(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(RemoveProfileArgs.self)
    guard let profileId = UUID(uuidString: args.profile) else {
      invoke.reject("invalid profile id")
      return
    }
    DispatchQueue.main.async {
      let inUse =
        self.sessions.values.contains { $0.profileId == profileId }
        || self.standby?.profileId == profileId
      if inUse {
        invoke.reject("a page of the profile is still open")
        return
      }
      WKWebsiteDataStore.remove(forIdentifier: profileId) { error in
        if let error {
          invoke.reject(error.localizedDescription)
        } else {
          invoke.resolve()
        }
      }
    }
  }
  @objc public func removeStore(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(RemoveStoreArgs.self)
    guard let profileId = UUID(uuidString: args.profile),
      let storeId = UUID(uuidString: args.store)
    else {
      invoke.reject("invalid store id")
      return
    }
    DispatchQueue.main.async {
      let inUse =
        self.sessions.values.contains { $0.profileId == profileId && $0.storeId == storeId }
        || (self.standby?.profileId == profileId && self.standby?.storeId == storeId)
      if inUse {
        invoke.reject("a page of the favorite store is still open")
        return
      }
      WKWebsiteDataStore.remove(forIdentifier: storeId) { error in
        if let error {
          invoke.reject(error.localizedDescription)
        } else {
          invoke.resolve()
        }
      }
    }
  }

  /// Leaving the app floats the playing video of the page in front, when its site is on the list,
  /// as a player does. Only a window opened here is closed again by `exitAutomaticPictureInPicture`.
  private func enterPictureInPicture() {
    guard let id = activeId, let session = sessions[id], !session.blocked,
      pictureInPictureSites.contains(session.scope)
    else { return }
    session.view.evaluateJavaScript(enterPictureInPictureScript) { [weak session] result, _ in
      if (result as? Bool) == true { session?.autoPictureInPicture = true }
    }
  }

  /// Just before the app is left: is the page in front floating a video in a system window? Read
  /// while the page can still answer, so minimizing never suspends it.
  private func noteWindowOpen() {
    guard let id = activeId, let session = sessions[id], !session.blocked else { return }
    session.view.evaluateJavaScript(inSystemPictureInPictureScript) { [weak session] result, _ in
      session?.windowOpen = (result as? Bool) == true
    }
  }

  private func noteFullscreen() {
    guard let id = activeId, let session = sessions[id], !session.blocked else { return }
    session.view.evaluateJavaScript(inFullscreenScript) { [weak session] result, _ in
      session?.fullscreenBeforeLeaving = (result as? Bool) == true
    }
    session.view.evaluateJavaScript(isPlayingScript) { [weak session] result, _ in
      session?.playingBeforeLeaving = (result as? Bool) == true
    }
  }

  /// WebKit may restore a video from picture-in-picture into native fullscreen, which covers the
  /// app and swallows every touch. Close it, now and again once the transition has settled (after
  /// a lock, the screen takes a while to come back). The page's own script cannot reach a native
  /// player layer, so `closePlayers` also closes every native presentation each time: one call
  /// right after the app is active comes before the screen has restored it.
  private func closeRestoredFullscreen(closePlayers: Bool) {
    guard let id = activeId, let session = sessions[id], !session.fullscreenBeforeLeaving else { return }
    for delay in [0.0, 0.3, 0.8, 1.5, 3.0] {
      DispatchQueue.main.asyncAfter(deadline: .now() + delay) { [weak session] in
        session?.view.evaluateJavaScript(exitFullscreenScript)
        if closePlayers { session?.view.closeAllMediaPresentations {} }
        session?.view.scrollView.setZoomScale(1, animated: false)
      }
    }
  }

  /// Leaving a page for another in its own session (Back, an address) while it plays a video with
  /// sound: the video floats, and the page, which a load in the same view would destroy together
  /// with its window, stays alive in a hidden view of its own while a fresh view takes the session
  /// and loads `request`. Without a playing video it is the ordinary navigation, `inPlace`.
  private func navigateKeepingVideo(
    _ session: Session, to request: URLRequest, inPlace: @escaping () -> Void
  ) {
    guard appForeground, !session.blocked, !session.floatedForNavigation, session.profileId != nil
    else {
      inPlace()
      return
    }
    var answered = false
    let finish = { [weak self, weak session] (floated: Bool) in
      guard !answered else { return }
      answered = true
      guard let self, let session else { return }
      if floated { self.swapForFloatingVideo(session, loading: request) } else { inPlace() }
    }
    session.view.evaluateJavaScript(floatScript(for: session)) { result, _ in
      finish((result as? Bool) == true)
    }
    // A page that never answers must not keep the navigation from happening.
    DispatchQueue.main.asyncAfter(deadline: .now() + floatAnswerWait) { finish(false) }
  }

  /// What leaving a page for another asks of it. A video floats in a picture-in-picture window
  /// only when the reader switched that on for its site; without it the page's video stays in the
  /// page and is paused with the page. The page's own small player is the app's, so it stays up
  /// either way.
  private func floatScript(for session: Session) -> String {
    pictureInPictureSites.contains(session.scope) ? floatForNavigationScript : miniActiveScript
  }

  /// Puts a fresh view in the session, loading `request`, and keeps the old one alive, hidden, for
  /// its picture-in-picture window. The old view has no session any more, so it cannot navigate;
  /// it goes when its window closes. `ready` is a page already made for this (the standby), shown
  /// as it is, without a load.
  private func swapForFloatingVideo(_ old: Session, loading request: URLRequest, ready: Session? = nil) {
    if ready == nil, standby?.id == old.id { dropStandby() }
    guard sessions[old.id] === old,
      let session = ready ?? makeReplacement(for: old, url: request.url ?? old.initialURL)
    else {
      old.view.load(request)
      return
    }

    old.floatedForNavigation = true
    old.floatDetached = true
    old.autoPictureInPicture = true
    old.observations.removeAll()
    // A page with its small player up goes to the corner at once, never hidden on the way: a view
    // hidden and shown again draws its video torn or black.
    if old.miniUp { placeCorner(old) } else { old.view.isHidden = true }
    floatingSessions.append(old)
    watchFloats()
    cornerIfMini(old)

    sessions[session.id] = session
    activeId = session.id
    observe(session)
    // A standby sits under the page it stood in for; it moves up to where pages are shown.
    session.view.removeFromSuperview()
    mount(session)
    if ready == nil { session.view.load(request) }
  }

  /// A view for `old`'s session, with its profile, scripts and rule lists, not loaded yet.
  private func makeReplacement(for old: Session, url: URL) -> Session? {
    guard let profileId = old.profileId, let storeId = old.storeId else { return nil }
    let view = makeSessionView(
      dataStore: old.view.configuration.websiteDataStore,
      recipe: old.recipeScript,
      adBlockScriptlet: old.adBlockScriptlet,
      adBlockEnabled: old.adBlockEnabled,
      ruleLists: old.ruleLists)
    let session = Session(
      id: old.id,
      view: view,
      scope: DomainScope.registrableDomain(of: url.host ?? ""),
      initialURL: url,
      recipeScript: old.recipeScript,
      adBlockScriptlet: old.adBlockScriptlet,
      adBlockEnabled: old.adBlockEnabled,
      askBeforeHttp: old.askBeforeHttp)
    session.ruleListIds = old.ruleListIds
    session.ruleLists = old.ruleLists
    session.profileId = profileId
    session.storeId = storeId
    // The shell already showed this session: it must not put its splash back up.
    session.painted = true
    session.revealOnCommit = true
    return session
  }

  /// Where the reader goes when the page in front sends its video to the corner: the page before
  /// it, else the site's start page.
  private func floatTarget(of session: Session) -> URL {
    let here = session.view.url ?? session.initialURL
    var start = URLComponents(url: here, resolvingAgainstBaseURL: false)
    start?.path = "/"
    start?.query = nil
    start?.fragment = nil
    return session.view.backForwardList.backItem?.url ?? start?.url ?? session.initialURL
  }

  /// The small player came up on the page in front (a drag down has begun, or its button was
  /// pressed): the page it would make way for starts loading now, out of sight under it.
  private func prepareStandby(for session: Session) {
    guard session.id == activeId, appForeground, !session.blocked, !session.floatedForNavigation,
      let host = session.view.superview
    else { return }
    let target = floatTarget(of: session)
    if let standby, standby.id == session.id, standbyTarget == nil || standbyTarget == target { return }
    dropStandby()
    guard let page = makeReplacement(for: session, url: target) else { return }
    page.view.frame = session.view.frame
    host.insertSubview(page.view, belowSubview: session.view)
    setMediaSuspended(true, in: page)
    keepAsStandby(page, target: target)
    page.view.load(URLRequest(url: target))
  }

  /// The page that took the place of a floated one, when the reader expands the float back: kept
  /// out of sight as the standby, so floating again shows it as the reader left it, at once.
  private func setAside(_ page: Session) {
    guard !page.blocked, signInOwner != page.id else {
      dispose(page)
      return
    }
    dropStandby()
    page.observations.removeAll()
    sessions[page.id] = nil
    page.view.isHidden = true
    setMediaSuspended(true, in: page)
    keepAsStandby(page, target: nil)
  }

  private func keepAsStandby(_ page: Session, target: URL?) {
    standby = page
    standbyTarget = target
    standbyGeneration += 1
    let generation = standbyGeneration
    DispatchQueue.main.asyncAfter(deadline: .now() + standbyLifetime) { [weak self] in
      guard let self, self.standbyGeneration == generation else { return }
      self.dropStandby()
    }
  }

  /// The standby, out of standby, when it was made for `session` and fits a float to `target`;
  /// one that does not fit is dropped.
  private func takeStandby(for session: Session, target: URL) -> Session? {
    guard let page = standby, page.id == session.id, standbyTarget == nil || standbyTarget == target
    else {
      dropStandby()
      return nil
    }
    standby = nil
    standbyTarget = nil
    standbyGeneration += 1
    return page
  }

  private func dropStandby() {
    guard let page = standby else { return }
    standby = nil
    standbyTarget = nil
    standbyGeneration += 1
    teardownView(page.view)
  }

  /// Floats the page's playing video, when it has one with sound, and keeps the page out of the
  /// media suspension while the window is up. True when a window opened.
  @MainActor
  private func floatIfPlaying(_ session: Session) async -> Bool {
    guard !session.blocked, !session.floatedForNavigation else { return false }
    let floated: Bool = await withCheckedContinuation { continuation in
      var answered = false
      let answer = { (value: Bool) in
        guard !answered else { return }
        answered = true
        continuation.resume(returning: value)
      }
      session.view.evaluateJavaScript(self.floatScript(for: session)) { result, _ in
        answer((result as? Bool) == true)
      }
      // A page that never answers must not keep the next one from opening.
      DispatchQueue.main.asyncAfter(deadline: .now() + floatAnswerWait) { answer(false) }
    }
    guard floated else { return false }
    session.floatedForNavigation = true
    floatingSessions.append(session)
    watchFloats()
    if session.miniUp { placeCorner(session) }
    cornerIfMini(session)
    return true
  }

  /// Puts a page that has its small player up in the bottom right corner of the screen, as a
  /// small window of its own above the app, so the player outlives the page the reader left. The
  /// page keeps running in it; its player fills it.
  private func placeCorner(_ session: Session) {
    guard !session.inCorner, let host = shell?.superview, session.view.superview != nil else { return }
    session.inCorner = true
    // Above the page in front: its video layers otherwise draw over and tear the corner window.
    session.view.layer.zPosition = 1000
    let width = min(240, host.bounds.width * 0.48)
    let height = (width * 9 / 16).rounded()
    let bottomInset = host.window?.safeAreaInsets.bottom ?? host.safeAreaInsets.bottom
    session.view.frame = CGRect(
      x: host.bounds.width - width - 12,
      y: host.bounds.height - height - 96 - bottomInset,
      width: width,
      height: height)
    // The window's corners are rounded by the page; what is behind them must show through. The
    // view is clipped to the same radius as well: a video layer is drawn over its page's own
    // rounded corners as a plain rectangle, which would leave black points.
    session.view.isOpaque = false
    session.view.backgroundColor = .clear
    session.view.scrollView.backgroundColor = .clear
    session.view.underPageBackgroundColor = .clear
    session.view.layer.cornerRadius = cornerWindowRadius
    session.view.layer.masksToBounds = true
    session.view.isHidden = false
    host.addSubview(session.view)
    session.view.evaluateJavaScript(miniWindowScript(true))
  }

  /// Puts the small player of a page that was moved to the corner back over its own page.
  private func leaveCorner(_ session: Session) {
    session.inCorner = false
    session.view.layer.cornerRadius = 0
    session.view.layer.masksToBounds = false
    session.view.evaluateJavaScript(miniWindowScript(false))
  }

  /// A page left with its small player up goes to the corner; one without stays hidden.
  private func cornerIfMini(_ session: Session) {
    session.view.evaluateJavaScript(miniActiveScript) { [weak self, weak session] result, _ in
      guard let self, let session, (result as? Bool) == true, session.floatedForNavigation else { return }
      self.placeCorner(session)
    }
  }

  private func watchFloats() {
    guard !watchingFloats else { return }
    watchingFloats = true
    DispatchQueue.main.asyncAfter(deadline: .now() + floatCheckEvery) { [weak self] in
      guard let self else { return }
      self.watchingFloats = false
      guard !self.floatingSessions.isEmpty else { return }
      self.checkFloats()
      self.watchFloats()
    }
  }

  /// A floating page ends when its window is closed (a small player that was closed or ended).
  private func checkFloats() {
    for session in floatingSessions {
      session.view.evaluateJavaScript(inPictureInPictureScript) { [weak self, weak session] result, _ in
        guard let self, let session, (result as? Bool) != true else { return }
        self.endFloat(session)
      }
    }
  }

  private func endFloat(_ session: Session) {
    session.floatedForNavigation = false
    session.autoPictureInPicture = false
    leaveCorner(session)
    session.view.evaluateJavaScript(exitPictureInPictureScript)
    if let index = floatingSessions.firstIndex(where: { $0 === session }) {
      floatingSessions.remove(at: index)
    }
    if session.floatDetached {
      teardownView(session.view)
    } else {
      // The float lifted the guard's attribute for the video; the window being closed, the
      // page gets it back.
      reapplyPictureInPictureGuard(session)
      refreshMedia()
    }
  }

  /// Coming back to the app puts a video floated by `enterPictureInPicture` back in the page.
  private func exitAutomaticPictureInPicture() {
    for session in sessions.values where session.autoPictureInPicture {
      session.autoPictureInPicture = false
      session.view.evaluateJavaScript(exitPictureInPictureScript)
    }
  }

  /// The screen was locked: no picture-in-picture window stays up over it and the media of the
  /// page is stopped (unless its site may play in the background), so the lock screen's own pause
  /// button has nothing left to fight a page that restarts its video.
  private func screenWasLocked() {
    screenLocked = true
    for session in sessions.values {
      if session.autoPictureInPicture || session.windowOpen {
        session.autoPictureInPicture = false
        session.windowOpen = false
        session.view.evaluateJavaScript(exitPictureInPictureScript)
      }
      session.view.closeAllMediaPresentations {}
    }
    refreshMedia()
  }

  /// Tells every page whether the app is away (inactive or in the background), so the feed player
  /// neither restarts a video the lock screen's or the system window's pause button stopped, nor
  /// leaves a page that was away stuck. Coming back also wakes the pages' feed players.
  private func tellPagesAway(_ away: Bool) {
    let script = away ? "window.__openmediaAway=true" : resumeAwayScript
    for session in sessions.values { session.view.evaluateJavaScript(script) }
    for session in floatingSessions { session.view.evaluateJavaScript(script) }
  }

  /// The app is active again after a lock or a minimize: undo what a system player left behind.
  /// `afterBackground` is any return from the background, locked or not; the reader had no native
  /// player open that they did not leave open on purpose (`fullscreenBeforeLeaving`), so one that
  /// is up now is WebKit's restore.
  private func recoverAfterAway(afterLock: Bool = false, afterBackground: Bool = false) {
    exitAutomaticPictureInPicture()
    closeRestoredFullscreen(closePlayers: afterLock || afterBackground)
    DispatchQueue.main.async { [weak self] in
      guard let self, let id = self.activeId, let session = self.sessions[id] else { return }
      // After a lock nothing the reader opened is still up: close every native player (fullscreen
      // or picture-in-picture) that WebKit restored over the app.
      if afterLock { session.view.closeAllMediaPresentations {} }
      // A video that was in a native player can leave the page zoomed in.
      session.view.scrollView.setZoomScale(1, animated: false)
      // A video floated for a navigation had the guard's attribute lifted for it; the window
      // may be gone while the app was away.
      self.reapplyPictureInPictureGuard(session)
      self.shell?.superview?.setNeedsLayout()
      self.focusActivePage()
      // A video that played as the screen locked can come back in a half-finished native player
      // layer that stays over the app (not full screen, over the floating button, taking every
      // touch) and that nothing in the page can close. The page is loaded again: its video is
      // gone, and with it the layer.
      if afterLock, session.playingBeforeLeaving, !session.fullscreenBeforeLeaving {
        session.playingBeforeLeaving = false
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) { [weak self, weak session] in
          guard let self, let session, self.appForeground, !session.blocked,
            session.id == self.activeId
          else { return }
          self.reloadPage(session)
        }
      } else {
        self.reloadIfFrozen(session)
      }
    }
  }

  private func reloadPage(_ session: Session) {
    session.mediaSuspended = false
    session.view.setAllMediaPlaybackSuspended(false)
    session.view.alpha = 0
    session.painted = false
    reload(session)
  }

  /// A page whose web process was frozen by the lock keeps its last frame (and its sound), takes no
  /// touch and answers nothing until the app is restarted. One that does not answer a script in
  /// time is reloaded, as one whose process died.
  private func reloadIfFrozen(_ session: Session) {
    var answered = false
    session.view.evaluateJavaScript("1") { _, _ in answered = true }
    DispatchQueue.main.asyncAfter(deadline: .now() + 2.5) { [weak self, weak session] in
      guard !answered, let self, let session, self.appForeground, !session.blocked,
        session.id == self.activeId
      else { return }
      self.reloadPage(session)
    }
  }

  /// Suspends the media of every page that is out of sight, unless its site may play on, and
  /// resumes what was suspended when the page is shown again. A closed page is left to
  /// `applyBlocked`.
  private func refreshMedia() {
    updateIdleTimer()
    for session in sessions.values where !session.blocked && !session.floatedForNavigation {
      let shown = appForeground && !covered && session.id == activeId
      if !appForeground && session.id == activeId {
        // A window the reader opened (the panel's button, or an automatic one) keeps playing while
        // the app is minimized, on any site. Without one the page is suspended as usual. A locked
        // screen is no minimizing: nothing floats over it and its controls could not stop the
        // media, so the page is suspended whatever window was open.
        if screenLocked {
          setMediaSuspended(!backgroundMediaSites.contains(session.scope), in: session)
          continue
        }
        if session.windowOpen {
          watchWindows()
          continue
        }
        suspendUnlessFloating(session)
        continue
      }
      setMediaSuspended(!shown && !backgroundMediaSites.contains(session.scope), in: session)
    }
    // Pages kept alive for a small player (in the corner or hidden) are not in `sessions`: with the
    // app in the background they play on unless a system window shows them.
    for session in floatingSessions where !session.blocked {
      if appForeground {
        setMediaSuspended(false, in: session)
      } else if screenLocked {
        setMediaSuspended(!backgroundMediaSites.contains(session.scope), in: session)
      } else {
        suspendUnlessFloating(session)
      }
    }
  }

  /// A page that is left keeps playing only if its video floats in a system picture-in-picture
  /// window; otherwise it is suspended as any page out of sight is. A page that does not answer
  /// in time is suspended too: a video playing on with no window and no screen cannot be stopped
  /// from the app once it is back. A window asked for a moment ago takes a beat to appear, so a
  /// page that floated automatically is asked once more before it is suspended; suspending it
  /// at once would close the window just opened.
  private func suspendUnlessFloating(_ session: Session, retry: Bool = true) {
    var answered = false
    let settle = { [weak self, weak session] (floating: Bool) in
      guard !answered, let self, let session, !self.appForeground else { return }
      answered = true
      if !floating, retry, session.autoPictureInPicture {
        DispatchQueue.main.asyncAfter(deadline: .now() + floatSettleWait) { [weak self, weak session] in
          guard let self, let session, !self.appForeground else { return }
          self.suspendUnlessFloating(session, retry: false)
        }
        return
      }
      if !floating { session.autoPictureInPicture = false }
      session.windowOpen = floating
      if floating { self.watchWindows() }
      self.setMediaSuspended(
        !floating && !self.backgroundMediaSites.contains(session.scope), in: session)
    }
    session.view.evaluateJavaScript(inSystemPictureInPictureScript) { result, _ in
      settle((result as? Bool) == true)
    }
    DispatchQueue.main.asyncAfter(deadline: .now() + floatAnswerWait) { settle(false) }
  }

  /// While the app is in the background, a window that is kept open is asked after every so often:
  /// when the reader closes it, a site may start its video again behind it, and nothing else would
  /// stop that sound. A window that is gone ends the exemption and the page is suspended.
  private func watchWindows() {
    guard !watchingWindows, !appForeground, sessions.values.contains(where: { $0.windowOpen })
    else { return }
    watchingWindows = true
    DispatchQueue.main.asyncAfter(deadline: .now() + floatCheckEvery) { [weak self] in
      guard let self else { return }
      self.watchingWindows = false
      guard !self.appForeground else { return }
      for session in self.sessions.values where session.windowOpen {
        session.view.evaluateJavaScript(inSystemPictureInPictureScript) {
          [weak self, weak session] result, _ in
          guard let self, let session, !self.appForeground, (result as? Bool) != true else { return }
          session.windowOpen = false
          session.autoPictureInPicture = false
          self.setMediaSuspended(!self.backgroundMediaSites.contains(session.scope), in: session)
        }
      }
      self.watchWindows()
    }
  }

  /// The one place media is suspended or resumed. WebKit counts every suspend and resumes only
  /// once each has been undone, so a second suspend of an already suspended page would leave it
  /// silent for good; `mediaSuspended` keeps the two in step. The page is told as well, so its
  /// feed player neither fights the pause nor waits for a resume that never comes.
  private func setMediaSuspended(_ suspend: Bool, in session: Session) {
    if suspend == session.mediaSuspended { return }
    session.mediaSuspended = suspend
    // Natively stopped as well: a page whose script is stuck or restarts its video cannot answer
    // the pause, and the lock screen's controls would keep a playing page on.
    if suspend { session.view.pauseAllMediaPlayback {} }
    session.view.setAllMediaPlaybackSuspended(suspend)
    session.view.evaluateJavaScript(suspend ? holdMediaScript : resumeMediaScript)
  }

  /// A page's feed player asks, when the engine refuses its `play()`, for the video in view to be
  /// played from here: `evaluateJavaScript` runs with a user gesture, which no page script can
  /// give itself. Only the page in front is served, and the script is fixed: the page sends no
  /// code and no argument, so all it can do is ask for what it could have done with a tap.
  /// The panel's float button: the page in front becomes the small player in the corner, as it is,
  /// and the reader is taken to the page before it (else the site's start page) in a fresh view.
  /// Nothing in the kept page navigates or restyles its player, so a site that disposes its player
  /// when it navigates inside the page (YouTube) cannot take the video away, and the reader can go
  /// anywhere in the fresh view. It is not the same page again: a second player of the same site
  /// starting makes the site pause the first (YouTube does). The fresh view has no history. It is
  /// the standby when one is ready, so it shows at once instead of loading cold.
  func floatToCorner(_ view: WKWebView) {
    guard let session = session(of: view), session.id == activeId, session.miniUp, appForeground,
      !session.blocked, !session.floatedForNavigation, session.profileId != nil
    else { return }
    // One small player at a time: the one up already is closed.
    for other in floatingSessions where other.inCorner { endFloat(other) }
    let target = floatTarget(of: session)
    swapForFloatingVideo(
      session, loading: URLRequest(url: target), ready: takeStandby(for: session, target: target))
  }

  /// The corner player's expand button: the page in the corner is the page in front again, as it
  /// was, with its video back in it, and the page that took its place is set aside as the standby.
  func expandFromCorner(_ view: WKWebView) {
    guard let old = floatingSessions.first(where: { $0.view === view }), old.inCorner,
      let shell, let host = shell.superview
    else {
      // Not a corner window (the player is still over its own page): the video goes back.
      view.evaluateJavaScript(miniCloseScript)
      return
    }
    if let current = sessions[old.id], current !== old { setAside(current) }
    floatingSessions.removeAll { $0 === old }
    old.floatedForNavigation = false
    old.floatDetached = false
    old.autoPictureInPicture = false
    old.miniUp = false
    leaveCorner(old)
    old.view.layer.zPosition = 0
    old.view.evaluateJavaScript(miniCloseScript)
    host.insertSubview(old.view, belowSubview: shell)
    sessions[old.id] = old
    observe(old)
    showNow(old)
  }

  func setMiniUp(_ view: WKWebView, _ up: Bool) {
    guard let session = session(of: view) else { return }
    session.miniUp = up
    if up {
      prepareStandby(for: session)
    } else if standby?.id == session.id, standbyTarget != nil {
      // The drag fell short: the page made for it is not kept.
      dropStandby()
    }
  }

  func playFeedVideo(_ view: WKWebView) {
    guard let session = session(of: view), !session.blocked, !session.mediaSuspended,
      session.id == activeId
    else { return }
    view.evaluateJavaScript(playFeedVideoScript)
  }

  /// Closes one site for the day, or opens it again. Rust-only: the plugin registers no command
  /// for it, so neither the shell nor a site view can reach it. The block is native: a shield
  /// covers the page, the load stops, the media pauses and every navigation is refused, so the
  /// page cannot work around it.
  @objc public func setBlocked(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(SetBlockedArgs.self)
    DispatchQueue.main.async {
      guard let session = self.sessions[args.session] else {
        if args.blocked {
          self.rememberBlocked(args.session)
        } else {
          self.forgetBlocked(args.session)
        }
        invoke.resolve()
        return
      }
      self.applyBlocked(args.blocked, to: session)
      if args.blocked, self.standby?.id == args.session { self.dropStandby() }
      invoke.resolve()
    }
  }

  @objc public func setFocusGate(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(SetFocusGateArgs.self)
    DispatchQueue.main.async {
      self.focusGate = args
      invoke.resolve()
    }
  }

  /// Asks the device owner for Face ID or Touch ID, and the device passcode when the system
  /// offers it as the fallback. Resolves `authenticated: false` when the person cancels or fails
  /// the check, and rejects only when the check cannot run at all (no passcode set, no
  /// biometrics enrolled). Rust-only: the plugin registers no command for it, so neither the
  /// shell nor a site view can raise or answer the prompt.
  @objc public func authenticate(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(AuthenticateArgs.self)
    let context = LAContext()
    var unavailable: NSError?
    guard context.canEvaluatePolicy(.deviceOwnerAuthentication, error: &unavailable) else {
      invoke.reject(
        unavailable?.localizedDescription ?? "this device cannot check who is holding it")
      return
    }
    context.evaluatePolicy(.deviceOwnerAuthentication, localizedReason: args.reason) {
      success, error in
      if success {
        invoke.resolve(["authenticated": true])
        return
      }
      // The check could be evaluated a moment ago, so any other error means the person did not
      // pass it, however the system words a cancelled prompt.
      let cannotRun: [LAError.Code] = [
        .passcodeNotSet, .biometryNotAvailable, .biometryNotEnrolled, .notInteractive,
        .invalidContext,
      ]
      if let error = error as? LAError, cannotRun.contains(error.code) {
        invoke.reject(error.localizedDescription)
        return
      }
      invoke.resolve(["authenticated": false])
    }
  }

  /// Whether this device's biometric is Face ID, so the shell can draw the right icon. Touch ID,
  /// and a device with no biometric, report a fingerprint. Raises no prompt. Rust-only: no Tauri
  /// command or permission exposes it. `biometryType` is only valid after `canEvaluatePolicy`.
  @objc public func biometryKind(_ invoke: Invoke) throws {
    let context = LAContext()
    _ = context.canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: nil)
    invoke.resolve(["kind": context.biometryType == .faceID ? "face" : "fingerprint"])
  }

  /// Runs a Rust-supplied script in the active session's main frame and resolves with its JSON
  /// text. Rust-only: the Rust plugin handle calls this by name; no Tauri command or permission
  /// exposes it, so neither the shell nor a site view can reach it. The script runs in
  /// `WKContentWorld.defaultClient`: it sees the page's DOM but not the page's JS globals, so a
  /// hostile page cannot replace `JSON` or `Element.prototype.querySelectorAll` under it. The
  /// result is page-derived data and the caller must treat it as hostile.
  @objc public func evaluate(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(EvaluateArgs.self)
    DispatchQueue.main.async {
      guard let id = self.activeId, let session = self.sessions[id] else {
        invoke.reject("no site view is open")
        return
      }
      var finished = false
      func finish(_ run: () -> Void) {
        guard !finished else { return }
        finished = true
        run()
      }
      DispatchQueue.main.asyncAfter(deadline: .now() + evaluateTimeout) {
        finish { invoke.reject("the page did not answer in time") }
      }
      let world: WKContentWorld = args.pageWorld == true ? .page : .defaultClient
      session.view.evaluateJavaScript(args.script, in: nil, in: world) { result in
        DispatchQueue.main.async {
          finish {
            switch result {
            case .failure:
              invoke.reject("the script failed in the page")
            case .success(let value):
              guard let json = value as? String else {
                invoke.reject("the script returned no value")
                return
              }
              guard json.utf8.count <= evaluateMaxBytes else {
                invoke.reject("the script result is too large")
                return
              }
              invoke.resolve(["json": json])
            }
          }
        }
      }
    }
  }

  /// The hidden collector view shares the profile's cookies, so it loads only https and opens no
  /// windows. The empty `about:blank` and `about:srcdoc` frames a browser check builds its widget
  /// in are allowed too: refusing them leaves the check unfinished and the page never loads.
  private final class BackgroundViewGuard: NSObject, WKNavigationDelegate, WKUIDelegate {
    func webView(
      _ webView: WKWebView, decidePolicyFor navigationAction: WKNavigationAction,
      decisionHandler: @escaping (WKNavigationActionPolicy) -> Void
    ) {
      let url = navigationAction.request.url
      let https = url?.scheme?.lowercased() == "https"
      let emptyFrame = ["about:blank", "about:srcdoc"].contains(url?.absoluteString.lowercased() ?? "")
      decisionHandler(https || emptyFrame ? .allow : .cancel)
    }

    func webView(
      _ webView: WKWebView, createWebViewWith configuration: WKWebViewConfiguration,
      for navigationAction: WKNavigationAction, windowFeatures: WKWindowFeatures
    ) -> WKWebView? {
      nil
    }
  }

  @objc public func openBackground(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(BackgroundArgs.self)
    guard let profile = UUID(uuidString: args.profile), let url = webURL(args.url), url.scheme == "https",
      (1_000...30_000).contains(args.timeoutMs)
    else {
      invoke.reject("invalid background collector request")
      return
    }
    DispatchQueue.main.async {
      guard self.backgroundViews.isEmpty else {
        invoke.reject("a background collector is already running")
        return
      }
      guard let host = self.shell?.superview else {
        invoke.reject("the site view host is not ready")
        return
      }
      let desktop = url.host.map { self.desktopSites.contains(DomainScope.registrableDomain(of: $0)) } ?? false
      let configuration = WKWebViewConfiguration()
      let dataStore = WKWebsiteDataStore(forIdentifier: profile)
      if #available(iOS 17.0, *) {
        // Collector refreshes are app-generated reads, never routed through the reader's proxy.
        dataStore.proxyConfigurations = []
      }
      configuration.websiteDataStore = dataStore
      configuration.defaultWebpagePreferences.preferredContentMode = desktop ? .desktop : .recommended
      let view = WKWebView(frame: host.bounds, configuration: configuration)
      // A page's challenge scripts run only in a view that is in a window, and a clearance cookie
      // is accepted only with the user agent that earned it: the one the tabs send for this site.
      view.customUserAgent = desktop ? desktopUserAgent : safariUserAgent
      view.alpha = 0
      view.isUserInteractionEnabled = false
      host.insertSubview(view, at: 0)

      let guardian = BackgroundViewGuard()
      view.navigationDelegate = guardian
      view.uiDelegate = guardian
      self.backgroundGuard = guardian
      self.backgroundViews[args.session] = view
      view.load(URLRequest(url: url))
      invoke.resolve()
    }
  }

  @objc public func evaluateIn(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(BackgroundEvaluateArgs.self)
    DispatchQueue.main.async {
      guard let view = self.backgroundViews[args.session] ?? self.sessions[args.session]?.view else {
        invoke.reject("unknown site view")
        return
      }
      view.evaluateJavaScript(args.script, in: nil, in: args.pageWorld ? .page : .defaultClient) { result in
        DispatchQueue.main.async {
          guard case .success(let value) = result, let json = value as? String,
            json.utf8.count <= evaluateMaxBytes
          else {
            invoke.reject("the background page could not be evaluated")
            return
          }
          invoke.resolve(["json": json])
        }
      }
    }
  }

  @objc public func closeBackground(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(SessionArgs.self)
    DispatchQueue.main.async {
      guard let view = self.backgroundViews.removeValue(forKey: args.session) else {
        invoke.resolve()
        return
      }
      view.stopLoading()
      view.removeFromSuperview()
      view.navigationDelegate = nil
      self.backgroundGuard = nil
      invoke.resolve()
    }
  }

  /// Resolves with the color the active session's web view shows at a point of its visible
  /// viewport, as `{"hex": "#rrggbb"}`: a one-pixel snapshot of what WebKit rendered, so images,
  /// video frames, gradients and text read as well as backgrounds do. Web view points equal CSS
  /// pixels at page zoom 1; a pinch-zoomed page is read at the point, unscaled. Rust-only: no Tauri
  /// command or permission exposes it, so neither the shell nor a site view can read the screen.
  @objc public func sampleColor(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(SampleColorArgs.self)
    DispatchQueue.main.async {
      guard let id = self.activeId, let session = self.sessions[id], !session.blocked else {
        invoke.reject("no site view is open")
        return
      }
      let bounds = session.view.bounds
      guard args.x.isFinite, args.y.isFinite, bounds.width >= 1, bounds.height >= 1 else {
        invoke.reject("the point is outside the site view")
        return
      }
      var finished = false
      func finish(_ run: () -> Void) {
        guard !finished else { return }
        finished = true
        run()
      }
      DispatchQueue.main.asyncAfter(deadline: .now() + evaluateTimeout) {
        finish { invoke.reject("the page did not answer in time") }
      }
      let configuration = WKSnapshotConfiguration()
      configuration.rect = CGRect(
        x: min(max(args.x.rounded(.down), 0), bounds.width - 1),
        y: min(max(args.y.rounded(.down), 0), bounds.height - 1),
        width: 1, height: 1)
      configuration.snapshotWidth = 1
      session.view.takeSnapshot(with: configuration) { image, _ in
        DispatchQueue.main.async {
          finish {
            guard let hex = image.flatMap(Self.pixelHex) else {
              invoke.reject("the pixel could not be read")
              return
            }
            invoke.resolve(["hex": hex])
          }
        }
      }
    }
  }

  /// The color of an image's pixel as `#rrggbb`, drawn over white so a see-through pixel reads
  /// as it looks on a page.
  private static func pixelHex(_ image: UIImage) -> String? {
    guard let cgImage = image.cgImage, let space = CGColorSpace(name: CGColorSpace.sRGB) else {
      return nil
    }
    var pixel = [UInt8](repeating: 0, count: 4)
    let drawn = pixel.withUnsafeMutableBytes { buffer -> Bool in
      guard
        let context = CGContext(
          data: buffer.baseAddress, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4,
          space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
      else { return false }
      context.setFillColor(red: 1, green: 1, blue: 1, alpha: 1)
      context.fill(CGRect(x: 0, y: 0, width: 1, height: 1))
      context.interpolationQuality = .none
      context.draw(cgImage, in: CGRect(x: 0, y: 0, width: 1, height: 1))
      return true
    }
    guard drawn else { return nil }
    return String(format: "#%02x%02x%02x", pixel[0], pixel[1], pixel[2])
  }

  // MARK: Bridge

  func receiveBridgeMessage(_ message: WKScriptMessage) {
    guard message.frameInfo.isMainFrame, JSONSerialization.isValidJSONObject(message.body) else { return }
    // A page kept alive only for its picture-in-picture window is not the session's page.
    guard let sender = message.webView, session(of: sender) != nil else { return }
    guard
      let data = try? JSONSerialization.data(withJSONObject: message.body),
      let body = String(data: data, encoding: .utf8)
    else { return }
    let origin = message.frameInfo.securityOrigin
    send(BridgeEvent(origin: "\(origin.protocol)://\(origin.host)", body: body))
  }

  // MARK: WKNavigationDelegate / WKUIDelegate

  private var javaScriptDialogSession: String?

  func webView(
    _ webView: WKWebView,
    runJavaScriptAlertPanelWithMessage message: String,
    initiatedByFrame frame: WKFrameInfo,
    completionHandler: @escaping () -> Void
  ) {
    presentJavaScriptDialog(webView, message: message, kind: .alert) { _ in completionHandler() }
  }

  func webView(
    _ webView: WKWebView,
    runJavaScriptConfirmPanelWithMessage message: String,
    initiatedByFrame frame: WKFrameInfo,
    completionHandler: @escaping (Bool) -> Void
  ) {
    presentJavaScriptDialog(webView, message: message, kind: .confirm, completionHandler: completionHandler)
  }

  func webView(
    _ webView: WKWebView,
    runJavaScriptTextInputPanelWithPrompt prompt: String,
    defaultText: String?,
    initiatedByFrame frame: WKFrameInfo,
    completionHandler: @escaping (String?) -> Void
  ) {
    presentJavaScriptDialog(webView, message: prompt, kind: .prompt(defaultText)) {
      completionHandler($0 ? self.dialogInput : nil)
    }
  }

  private var dialogInput: String?

  /// What a page asked for: an `alert` only tells, so it has nothing to cancel.
  private enum JavaScriptDialog {
    case alert
    case confirm
    case prompt(String?)
  }

  private func presentJavaScriptDialog(
    _ webView: WKWebView,
    message: String,
    kind: JavaScriptDialog,
    completionHandler: @escaping (Bool) -> Void
  ) {
    guard let session = session(of: webView), session.id == activeId,
      !session.blocked, javaScriptDialogSession == nil
    else {
      completionHandler(false)
      return
    }
    guard var top = shell?.window?.rootViewController else {
      completionHandler(false)
      return
    }
    while let presented = top.presentedViewController { top = presented }
    guard top.viewIfLoaded?.window != nil else {
      completionHandler(false)
      return
    }
    javaScriptDialogSession = session.id
    let controller = UIAlertController(
      title: webView.url?.host ?? session.scope,
      message: message,
      preferredStyle: .alert
    )
    if case .prompt(let text) = kind {
      controller.addTextField { $0.text = text }
    }
    if case .alert = kind {} else {
      controller.addAction(UIAlertAction(title: "Cancel", style: .cancel) { [weak self] _ in
        self?.finishJavaScriptDialog(completionHandler, accepted: false)
      })
    }
    controller.addAction(UIAlertAction(title: "OK", style: .default) { [weak self, weak controller] _ in
      self?.dialogInput = controller?.textFields?.first?.text
      self?.finishJavaScriptDialog(completionHandler, accepted: true)
    })
    top.present(controller, animated: true)
  }

  private func finishJavaScriptDialog(
    _ completionHandler: @escaping (Bool) -> Void,
    accepted: Bool
  ) {
    javaScriptDialogSession = nil
    completionHandler(accepted)
    dialogInput = nil
  }

  func webView(
    _ webView: WKWebView,
    requestMediaCapturePermissionFor origin: WKSecurityOrigin,
    initiatedByFrame frame: WKFrameInfo,
    type: WKMediaCaptureType,
    decisionHandler: @escaping @MainActor @Sendable (WKPermissionDecision) -> Void
  ) {
    let kinds: [String]
    switch type {
    case .camera:
      kinds = ["camera"]
    case .microphone:
      kinds = ["microphone"]
    case .cameraAndMicrophone:
      kinds = ["camera", "microphone"]
    @unknown default:
      decisionHandler(.deny)
      return
    }
    guard let session = pageSession(of: webView) else {
      decisionHandler(.deny)
      return
    }
    let host = origin.host
    let site = DomainScope.registrableDomain(of: host)
    requestSitePermissions(session, site: site, host: host, kinds: kinds) { allowed in
      decisionHandler(allowed ? .grant : .deny)
    }
  }

  func webView(
    _ webView: WKWebView,
    requestGeolocationPermissionFor origin: WKSecurityOrigin,
    initiatedByFrame frame: WKFrameInfo,
    decisionHandler: @escaping @MainActor @Sendable (WKPermissionDecision) -> Void
  ) {
    guard let session = pageSession(of: webView) else {
      decisionHandler(.deny)
      return
    }
    let host = origin.host
    let site = DomainScope.registrableDomain(of: host)
    requestSitePermissions(session, site: site, host: host, kinds: ["location"]) { allowed in
      decisionHandler(allowed ? .grant : .deny)
    }
  }

  private func requestSitePermissions(
    _ session: Session,
    site: String,
    host: String,
    kinds: [String],
    at index: Int = 0,
    completion: @escaping (Bool) -> Void
  ) {
    guard session.id == activeId, !session.blocked, javaScriptDialogSession == nil else {
      completion(false)
      return
    }
    guard index < kinds.count else {
      completion(true)
      return
    }
    let kind = kinds[index]
    let key = "\(site):\(kind)"
    if let allowed = session.permissionChoices[key] {
      guard allowed else {
        completion(false)
        return
      }
      requestSitePermissions(session, site: site, host: host, kinds: kinds, at: index + 1, completion: completion)
      return
    }
    presentSitePermissionDialog(session, site: site, host: host, kind: kind) { [weak self, weak session] allowed in
      guard let self, let session else {
        completion(false)
        return
      }
      self.rememberPermission(session, site: site, kind: kind, allowed: allowed)
      if allowed {
        self.requestSitePermissions(session, site: site, host: host, kinds: kinds, at: index + 1, completion: completion)
      } else {
        completion(false)
      }
    }
  }

  private func presentSitePermissionDialog(
    _ session: Session,
    site: String,
    host: String,
    kind: String,
    completion: @escaping (Bool) -> Void
  ) {
    guard var top = shell?.window?.rootViewController else {
      completion(false)
      return
    }
    while let presented = top.presentedViewController { top = presented }
    guard session.id == activeId, !session.blocked, javaScriptDialogSession == nil,
      top.viewIfLoaded?.window != nil
    else {
      completion(false)
      return
    }
    let label = kind == "camera" ? "camera" : kind == "microphone" ? "microphone" : "location"
    javaScriptDialogSession = session.id
    let controller = UIAlertController(
      title: host,
      message: "Allow \(label) access for \(host)?",
      preferredStyle: .alert
    )
    controller.addAction(UIAlertAction(title: "Deny", style: .cancel) { [weak self] _ in
      self?.finishJavaScriptDialog(completion, accepted: false)
    })
    controller.addAction(UIAlertAction(title: "Allow", style: .default) { [weak self] _ in
      self?.finishJavaScriptDialog(completion, accepted: true)
    })
    top.present(controller, animated: true)
  }

  private func rememberPermission(_ session: Session, site: String, kind: String, allowed: Bool) {
    session.permissionChoices["\(site):\(kind)"] = allowed
    send(SitePermissionDecisionEvent(session: session.id, site: site, kind: kind, allowed: allowed))
  }

  /// Asks for the desktop page, or not, for each main-frame navigation by the site's choice, then
  /// decides as `decidePolicyFor:decisionHandler:` does. A custom user agent stays what Mobile
  /// Safari sends (Google refuses a sign-in without a Safari token), or what a Mac sends.
  func webView(
    _ webView: WKWebView,
    decidePolicyFor navigationAction: WKNavigationAction,
    preferences: WKWebpagePreferences,
    decisionHandler: @escaping (WKNavigationActionPolicy, WKWebpagePreferences) -> Void
  ) {
    if navigationAction.targetFrame?.isMainFrame ?? true,
      let session = pageSession(of: webView),
      let host = navigationAction.request.url?.host
    {
      let desktop = desktopSites.contains(DomainScope.registrableDomain(of: host))
      session.desktop = desktop
      preferences.preferredContentMode = desktop ? .desktop : .recommended
      webView.customUserAgent = desktop ? desktopUserAgent : safariUserAgent
    }
    self.webView(webView, decidePolicyFor: navigationAction) { policy in
      decisionHandler(policy, preferences)
    }
  }

  func webView(
    _ webView: WKWebView,
    decidePolicyFor navigationAction: WKNavigationAction,
    decisionHandler: @escaping (WKNavigationActionPolicy) -> Void
  ) {
    if navigationAction.targetFrame?.isMainFrame ?? true,
      let host = navigationAction.request.url?.host,
      let gate = focusGate,
      gate.active,
      Int64(Date().timeIntervalSince1970 * 1000) < gate.expiresAtUnixMs,
      !gate.allowedSites.contains(where: { DomainScope.contains(scope: $0, host: host) })
    {
      decisionHandler(.cancel)
      return
    }
    if webView === signInWindow {
      // The sign-in window follows its own redirects: the identity provider and the site it
      // returns to are different domains. Only web addresses load in it.
      let url = navigationAction.request.url
      let scheme = url?.scheme?.lowercased()
      guard allowedSchemes.contains(scheme ?? "") || scheme == "about" else {
        decisionHandler(.cancel)
        return
      }
      if signInReturnsToSession, navigationAction.targetFrame?.isMainFrame ?? true,
        navigationAction.request.httpMethod?.uppercased() == "GET",
        let url, let host = url.host,
        let owner = signInOwner.flatMap({ sessions[$0] }),
        DomainScope.contains(scope: owner.scope, host: host)
      {
        // The identity provider sent the user back to the site: that page belongs in the page's
        // own view, which shares this window's cookies.
        decisionHandler(.cancel)
        DispatchQueue.main.async { [weak self] in self?.handBack(url, to: owner) }
        return
      }
      decisionHandler(.allow)
      return
    }
    guard let session = pageSession(of: webView) else {
      decisionHandler(.cancel)
      return
    }
    if session.blocked {
      // A closed page does not navigate: the limit is on the site, not on this view.
      decisionHandler(.cancel)
      return
    }
    let url = navigationAction.request.url
    let isMainFrame = navigationAction.targetFrame?.isMainFrame ?? true
    let scheme = url?.scheme?.lowercased()
    let hasHost = url?.host?.isEmpty == false
    if isMainFrame, session.askBeforeHttp, scheme == "http", let url {
      if session.allowedHttpURL == url {
        session.allowedHttpURL = nil
      } else {
        session.settled = true
        decisionHandler(.cancel)
        self.send(HttpRequestEvent(session: session.id, url: url.absoluteString))
        return
      }
    }
    let historyNavigation = navigationAction.navigationType == .backForward
    let historyTargetLeavesScope =
      url?.host.map { !DomainScope.contains(scope: session.scope, host: $0) } ?? false
    let userInitiated = isMainFrame && hasHost &&
      (navigationAction.navigationType == .linkActivated ||
        (historyNavigation && historyTargetLeavesScope)) &&
      (scheme == "http" || scheme == "https")
    if userInitiated { session.settled = false }
    if isMainFrame,
      let host = url?.host,
      let gate = focusGate,
      gate.active,
      Int64(Date().timeIntervalSince1970 * 1000) < gate.expiresAtUnixMs,
      !gate.allowedSites.contains(where: { DomainScope.contains(scope: $0, host: host) })
    {
      decisionHandler(.cancel)
      return
    }
    if navigationAction.shouldPerformDownload, let url {
      // A link marked `download`. A file the page made itself (`blob:`, `data:`) exists only inside
      // the page, so the shell is told of it without its address and can only explain that.
      decisionHandler(.cancel)
      let web = scheme == "http" || scheme == "https"
      if session !== standby, web || scheme == "blob" || scheme == "data" {
        requestDownload(web ? url.absoluteString : "blob:", from: webView, session: session)
      }
      return
    }
    switch DomainScope.verdict(
      scheme: url?.scheme, host: url?.host, scope: session.scope, settled: session.settled,
      isMainFrame: isMainFrame, userInitiated: userInitiated, signIn: !blockPopups || looksLikeSignIn(url))
    {
    case .allow:
      decisionHandler(.allow)
    case .cancel:
      decisionHandler(.cancel)
      if session !== standby {
        notePopupBlocked(url)
        noteSystemLink(
          url, session: session, isMainFrame: isMainFrame,
          userActivated: navigationAction.navigationType == .linkActivated)
      }
    case .popup:
      // A redirect the page made on its own (a sign-in that runs after the tap) has to stay in
      // the app: the system browser shares no cookies with the page. A page out of sight (the
      // standby) opens nothing over the one the reader is looking at.
      decisionHandler(.cancel)
      guard session !== standby else { return }
      if let url, !openRedirectWindow(url, for: session) { presentPopup(url) }
    }
  }

  func webView(
    _ webView: WKWebView,
    didReceive challenge: URLAuthenticationChallenge,
    completionHandler: @escaping (URLSession.AuthChallengeDisposition, URLCredential?) -> Void
  ) {
    completionHandler(.performDefaultHandling, nil)
  }


  /// While the initial load or a user-initiated navigation is unsettled, redirects may change the
  /// scope; it then stays pinned to the destination domain.
  func webView(_ webView: WKWebView, didCommit navigation: WKNavigation!) {
    let page = pageSession(of: webView)
    page?.committed = true
    page?.retryURL = nil
    if page?.revealOnCommit == true { reveal(webView) } else { scheduleReveal(webView) }
    guard let session = page, !session.settled, let host = webView.url?.host else { return }
    session.scope = DomainScope.registrableDomain(of: host)
  }



  private func requestDownload(_ url: String, from webView: WKWebView, session: Session) {
    send(PageDownloadEvent(
      session: session.id, url: url, pageUrl: webView.url?.absoluteString ?? url,
      pageTitle: webView.title
    ))
  }

  /// Confirms main-frame downloads before surfacing HTTP server failures.
  func webView(
    _ webView: WKWebView, decidePolicyFor navigationResponse: WKNavigationResponse,
    decisionHandler: @escaping (WKNavigationResponsePolicy) -> Void
  ) {
    guard navigationResponse.isForMainFrame,
      let page = pageSession(of: webView),
      let response = navigationResponse.response as? HTTPURLResponse,
      let url = response.url,
      url.scheme == "http" || url.scheme == "https"
    else {
      decisionHandler(.allow)
      return
    }
    let attachment = DomainScope.isAttachmentDisposition(
      response.value(forHTTPHeaderField: "Content-Disposition")
    )
    if attachment || !navigationResponse.canShowMIMEType {
      requestDownload(url.absoluteString, from: webView, session: page)
      decisionHandler(.cancel)
      return
    }
    guard response.statusCode >= 500 else {
      decisionHandler(.allow)
      return
    }
    page.settled = true
    page.retryURL = url
    finishHandoff(of: webView)
    send(
      ErrorEvent(
        message: "The server returned HTTP \(response.statusCode)",
        session: page.id,
        reason: "cannotFindServer",
        url: url.absoluteString
      )
    )
    decisionHandler(.cancel)
  }
  func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
    if webView === signInWindow {
      // A return that arrived as a form post cannot be replayed in the page's view; the window
      // finished it (its cookies are the page's), so the page's view loads where it ended up.
      if signInReturnsToSession, let url = webView.url, let host = url.host,
        let owner = signInOwner.flatMap({ sessions[$0] }),
        DomainScope.contains(scope: owner.scope, host: host)
      {
        handBack(url, to: owner)
      }
      return
    }
    let page = pageSession(of: webView)
    page?.settled = true
    if page?.revealDue == true { reveal(webView) }
    finishHandoff(of: webView)
  }

  func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) {
    pageSession(of: webView)?.settled = true
    finishHandoff(of: webView)
    // A page that never committed never paints, so nothing else would take the launch logo down:
    // the blank page stays hidden (it would be white).
    if let id = activeId, sessions[id]?.view === webView { dropLaunchLogo() }
    reportFailure(error, session: pageSession(of: webView))
  }

  func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
    pageSession(of: webView)?.settled = true
    finishHandoff(of: webView)
    // A page that never committed never paints, so nothing else would take the launch logo down:
    // the blank page stays hidden (it would be white).
    if let id = activeId, sessions[id]?.view === webView { dropLaunchLogo() }
    reportFailure(error, session: pageSession(of: webView))
  }


  /// A navigation the app itself cancelled (a redirect handed to another view) is not a failure, and
  /// neither is a load WebKit hands to its media player (204, "Plug-in handled load") or to the
  /// system (102, "Frame load interrupted"): the page is fine, there is nothing to report.
  private func reportFailure(_ error: Error, session: Session?) {
    let nsError = error as NSError
    if nsError.domain == NSURLErrorDomain, nsError.code == NSURLErrorCancelled { return }
    if nsError.domain == "WebKitErrorDomain", nsError.code == 204 || nsError.code == 102 { return }
    let failed = (nsError.userInfo[NSURLErrorFailingURLErrorKey] as? URL)
      .flatMap { webURL($0.absoluteString) }
    if let failed { session?.retryURL = failed }
    send(
      ErrorEvent(
        message: error.localizedDescription,
        session: session?.id,
        reason: failureReason(error),
        url: failed?.absoluteString
      )
    )
  }

  private func failureReason(_ error: Error) -> String {
    let nsError = error as NSError
    guard nsError.domain == NSURLErrorDomain else { return "cannotFindServer" }
    switch nsError.code {
    case NSURLErrorNotConnectedToInternet: return "offline"
    case NSURLErrorCannotFindHost, NSURLErrorDNSLookupFailed: return "cannotFindServer"
    case NSURLErrorTimedOut: return "timedOut"
    case NSURLErrorNetworkConnectionLost, NSURLErrorCannotConnectToHost: return "connectionReset"
    case NSURLErrorSecureConnectionFailed, -1201, -1202, -1203, -1204, -1205, -1206:
      return "secureConnectionFailed"
    default: return "cannotFindServer"
    }
  }

  /// The sign-in window stays over the page until the page has loaded the address it was handed,
  /// so the user sees the sign-in, not a blank page, while the site comes up.
  private func handBack(_ url: URL, to owner: Session) {
    owner.settled = false
    handoffSession = owner.id
    owner.view.load(URLRequest(url: url))
    DispatchQueue.main.asyncAfter(deadline: .now() + 8) { [weak self] in
      if self?.handoffSession == owner.id { self?.closeSignInWindow() }
    }
  }

  private func finishHandoff(of webView: WKWebView) {
    guard let id = handoffSession, session(of: webView)?.id == id else { return }
    closeSignInWindow()
  }

  /// The page closed its sign-in window: the sign-in is done (or gave up). Take the window down.
  func webViewDidClose(_ webView: WKWebView) {
    if webView === signInWindow { closeSignInWindow() }
  }

  /// A dead web content process leaves a blank view. The visible page reloads, with the backdrop
  /// showing until it commits; a hidden one is dropped and the shell is told, so it reopens fresh
  /// when the user comes back to it.
  func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
    if webView === standby?.view {
      dropStandby()
      return
    }
    guard let session = session(of: webView) else { return }
    if session.id == activeId {
      if session.blocked {
        // A closed page is not brought back: it stays closed until the app opens it.
        dispose(session)
        send(ClosedEvent(session: session.id))
        return
      }
      webView.alpha = 0
      session.painted = false
      reload(session)
    } else {
      dispose(session)
      send(ClosedEvent(session: session.id))
    }
  }

  /// User-clicked `target=_blank` links stay in this view; a window the page opens with
  /// `window.open` gets a view of its own, inside the app.
  func webView(
    _ webView: WKWebView,
    createWebViewWith configuration: WKWebViewConfiguration,
    for navigationAction: WKNavigationAction,
    windowFeatures: WKWindowFeatures
  ) -> WKWebView? {
    if webView === signInWindow {
      // A window opened by the sign-in window stays in it; there is only one level of windows.
      webView.load(navigationAction.request)
      return nil
    }
    guard let session = session(of: webView), let url = navigationAction.request.url else { return nil }
    if session.blocked { return nil }
    let scheme = url.scheme?.lowercased()
    let userInitiated = navigationAction.navigationType == .linkActivated &&
      url.host?.isEmpty == false && (scheme == "http" || scheme == "https")
    if userInitiated { session.settled = false }
    switch DomainScope.verdict(
      scheme: url.scheme, host: url.host, scope: session.scope, settled: session.settled,
      isMainFrame: true, userInitiated: userInitiated, signIn: !blockPopups || looksLikeSignIn(url))
    {
    case .allow: webView.load(navigationAction.request)
    case .popup:
      // A sign-in window has to live inside the app: it shares the profile's cookies and keeps
      // `window.opener`, so the sign-in can hand its token back to the page.
      if let window = openSignInWindow(configuration, for: session) { return window }
      presentPopup(url)
    case .cancel: notePopupBlocked(url)  // A window the page opens on its own that is no sign-in.
    }
    return nil
  }

  /// Tells the shell a window or redirect was dropped, so a sign-in refused by mistake can be
  /// switched off. Other refusals (a scheme the app never loads) are not this.
  private func notePopupBlocked(_ url: URL?) {
    guard let url, let host = url.host, !host.isEmpty,
      ["http", "https"].contains(url.scheme?.lowercased() ?? "")
    else { return }
    send(PopupBlockedEvent(host: host))
  }

  /// Hands a mail, phone or text link to the shell, which asks before another app opens it.
  private func noteSystemLink(
    _ url: URL?, session: Session, isMainFrame: Bool, userActivated: Bool
  ) {
    guard let url,
      DomainScope.allowsSystemLink(
        scheme: url.scheme, isMainFrame: isMainFrame, userActivated: userActivated)
    else { return }
    send(SystemLinkEvent(session: session.id, site: session.scope, url: url.absoluteString))
  }

  private func looksLikeSignIn(_ url: URL?) -> Bool {
    guard let url, let parts = URLComponents(url: url, resolvingAgainstBaseURL: false) else { return false }
    return DomainScope.looksLikeSignIn(host: parts.host, path: parts.path, query: parts.query)
  }

  /// The window a page opened with `window.open`: a sign-in window. WebKit hands over the
  /// configuration to use, which carries the opener's data store and the link to the opener, so
  /// the sign-in and the page share one cookie jar and the page can be told the sign-in is done.
  private func openSignInWindow(
    _ configuration: WKWebViewConfiguration, for session: Session
  ) -> WKWebView? {
    guard let host = shell?.superview else { return nil }
    closeSignInWindow()
    let view = WKWebView(frame: session.view.frame, configuration: configuration)
    view.navigationDelegate = self
    view.uiDelegate = self
    view.customUserAgent = safariUserAgent
    host.insertSubview(view, aboveSubview: session.view)
    signInWindow = view
    signInOwner = session.id
    router?.siteView = view
    return view
  }

  /// An address the page navigated to on its own, outside the session's domain: usually a sign-in
  /// redirect. It opens in a window of its own that shares the profile's data store, so the
  /// cookies it sets are the page's cookies; when the sign-in returns to the site, the page's own
  /// view loads that address and the window closes.
  private func openRedirectWindow(_ url: URL, for session: Session) -> Bool {
    guard let host = shell?.superview, webURL(url.absoluteString) != nil else { return false }
    closeSignInWindow()
    let configuration = WKWebViewConfiguration()
    configuration.websiteDataStore = session.view.configuration.websiteDataStore
    configuration.preferences.javaScriptCanOpenWindowsAutomatically = true
    configuration.allowsInlineMediaPlayback = true
    let view = WKWebView(frame: session.view.frame, configuration: configuration)
    view.navigationDelegate = self
    view.uiDelegate = self
    view.customUserAgent = safariUserAgent
    host.insertSubview(view, aboveSubview: session.view)
    signInWindow = view
    signInOwner = session.id
    signInReturnsToSession = true
    router?.siteView = view
    view.load(URLRequest(url: url))
    return true
  }

  /// Takes the sign-in window down and gives the touches back to the page.
  private func closeSignInWindow() {
    guard let view = signInWindow else { return }
    view.stopLoading()
    view.navigationDelegate = nil
    view.uiDelegate = nil
    view.removeFromSuperview()
    signInWindow = nil
    signInOwner = nil
    signInReturnsToSession = false
    handoffSession = nil
    router?.siteView = activeId.flatMap { sessions[$0]?.view }
  }

  // MARK: Helpers

  private func session(of view: WKWebView) -> Session? {
    sessions.values.first { $0.view === view }
  }

  /// The session a view's page runs in, the standby included: what decides where it may go. The
  /// standby is not one of the sessions the shell sees, so it reports nothing to it.
  private func pageSession(of view: WKWebView) -> Session? {
    session(of: view) ?? (standby?.view === view ? standby : nil)
  }

  // MARK: Blocking

  /// Closes or opens one session. Closing is native: the page is covered by a shield, its load
  /// stops, its media pauses and every navigation it asks for is refused. The session itself
  /// lives on, so opening it again brings the page back as it was.
  private func applyBlocked(_ blocked: Bool, to session: Session) {
    if blocked {
      rememberBlocked(session.id)
      session.blocked = true
      session.view.stopLoading()
      setMediaSuspended(true, in: session)
      installShield(on: session)
      reveal(session.view)
    } else {
      forgetBlocked(session.id)
      session.blocked = false
      removeShield(from: session)
      setMediaSuspended(false, in: session)
      refreshMedia()
      if session.view.url == nil { session.needsReload = true }
      if session.id == activeId && session.needsReload { show(session) }
    }
  }

  /// Covers a closed page with a native blur that takes every touch and says why the site is
  /// closed. The shield is a native view: the page cannot see it, so it cannot remove it.
  private func installShield(on session: Session) {
    guard session.shield == nil else { return }
    let shield = makeShield()
    session.shield = shield
    shield.translatesAutoresizingMaskIntoConstraints = false
    session.view.addSubview(shield)
    NSLayoutConstraint.activate([
      shield.topAnchor.constraint(equalTo: session.view.topAnchor),
      shield.bottomAnchor.constraint(equalTo: session.view.bottomAnchor),
      shield.leadingAnchor.constraint(equalTo: session.view.leadingAnchor),
      shield.trailingAnchor.constraint(equalTo: session.view.trailingAnchor),
    ])
  }

  private func removeShield(from session: Session) {
    session.shield?.removeFromSuperview()
    session.shield = nil
  }

  /// The shield's look: a blur over the page with the reason on it.
  private func makeShield() -> UIView {
    let shield = UIView()
    shield.backgroundColor = .clear
    shield.isUserInteractionEnabled = true
    let blur = UIVisualEffectView(effect: UIBlurEffect(style: .systemMaterial))
    blur.translatesAutoresizingMaskIntoConstraints = false
    shield.addSubview(blur)
    let label = UILabel()
    label.translatesAutoresizingMaskIntoConstraints = false
    label.text = shieldMessage
    label.numberOfLines = 0
    label.textAlignment = .center
    label.font = .preferredFont(forTextStyle: .body)
    label.adjustsFontForContentSizeCategory = true
    label.textColor = .label
    shield.addSubview(label)
    NSLayoutConstraint.activate([
      blur.topAnchor.constraint(equalTo: shield.topAnchor),
      blur.bottomAnchor.constraint(equalTo: shield.bottomAnchor),
      blur.leadingAnchor.constraint(equalTo: shield.leadingAnchor),
      blur.trailingAnchor.constraint(equalTo: shield.trailingAnchor),
      label.centerXAnchor.constraint(equalTo: shield.centerXAnchor),
      label.centerYAnchor.constraint(equalTo: shield.centerYAnchor),
      label.widthAnchor.constraint(lessThanOrEqualTo: shield.widthAnchor, multiplier: 0.8),
    ])
    return shield
  }

  private func rememberBlocked(_ id: String) {
    if !blockedSessions.contains(id) { blockedSessions.append(id) }
    if blockedSessions.count > maxRememberedBlocked {
      blockedSessions.removeFirst(blockedSessions.count - maxRememberedBlocked)
    }
  }

  private func forgetBlocked(_ id: String) {
    blockedSessions.removeAll { $0 == id }
  }

  private func isBlocked(_ id: String) -> Bool {
    blockedSessions.contains(id)
  }

  /// Makes `session` the one visible page. The others stay alive underneath, hidden.
  /// Makes `session` the one visible page. A page that is playing a video with sound when another
  /// takes the screen (Back to a favorite, Home, another site) is not suspended: its video floats
  /// in a picture-in-picture window first, as a mini player does.
  private func show(_ session: Session) {
    guard let id = activeId, let previous = sessions[id], previous !== session, appForeground,
      !previous.blocked, !previous.floatedForNavigation
    else {
      showNow(session)
      return
    }
    var shown = false
    let proceed = { [weak self] in
      guard !shown else { return }
      shown = true
      self?.showNow(session)
    }
    previous.view.evaluateJavaScript(floatScript(for: previous)) { [weak self, weak previous] result, _ in
      if (result as? Bool) == true, let self, let previous {
        previous.floatedForNavigation = true
        self.floatingSessions.append(previous)
        self.watchFloats()
        proceed()
        if previous.miniUp { self.placeCorner(previous) }
        self.cornerIfMini(previous)
        return
      }
      proceed()
    }
    // A page that never answers must not keep the next one from showing.
    DispatchQueue.main.asyncAfter(deadline: .now() + floatAnswerWait) { proceed() }
  }

  private func showNow(_ session: Session) {
    // Coming back to a page whose video floats puts the video back in it.
    if session.floatedForNavigation { endFloat(session) }
    if let standby, standby.id != session.id { dropStandby() }
    // A sign-in window belongs to the page that opened it; another page takes the screen.
    if let owner = signInOwner, owner != session.id { closeSignInWindow() }
    for other in sessions.values where other !== session && !(other.floatedForNavigation && other.miniUp) {
      other.view.isHidden = true
    }
    session.view.isHidden = false
    activeId = session.id
    if let host = shell?.superview { session.view.frame = pageFrame(in: host) }
    router?.siteView = session.view
    updateAccessibility(of: session)
    refreshMedia()
    focusActivePage()
    if session.needsReload && !session.blocked {
      session.needsReload = false
      if session.desktop != desktopSites.contains(session.scope) {
        loadAgain(session)
      } else {
        reload(session)
      }
    }
    sendState(session)
  }

  /// Where a page's view goes inside `host`: the shell's reported rectangle, or until the shell
  /// reports one, the screen below the top safe area.
  private func pageFrame(in host: UIView) -> CGRect {
    if let shell, let pageRect { return shell.convert(pageRect, to: host) }
    let top = host.window?.safeAreaInsets.top ?? host.safeAreaInsets.top
    return CGRect(x: 0, y: top, width: host.bounds.width, height: max(0, host.bounds.height - top))
  }

  /// The screen's size, for a view that exists before there is a window to measure.
  private var screenBounds: CGRect {
    UIApplication.shared.connectedScenes
      .compactMap { ($0 as? UIWindowScene)?.screen.bounds }.first ?? .zero
  }

  /// Puts the session's view in the window, under the shell, and shows it if it is the active
  /// one. Without a window yet it does nothing; `attachShell` mounts it later.
  private func mount(_ session: Session) {
    guard session.view.superview == nil, let shell, let host = shell.superview else { return }
    session.view.frame = pageFrame(in: host)
    host.insertSubview(session.view, belowSubview: shell)
    _ = installRouter(in: host)
    if session.id == activeId { show(session) }
    if session.committed { scheduleReveal(session.view) }
  }

  /// The shell's view joins the window shortly after the plugin loads. Waits for it, then puts the
  /// backdrop and any page opened in the meantime in place.
  private func attachShell(attempt: Int = 0) {
    guard shell?.superview != nil else {
      guard attempt < 150 else { return }
      DispatchQueue.main.asyncAfter(deadline: .now() + 0.02) { self.attachShell(attempt: attempt + 1) }
      return
    }
    installBackdrop()
    followSceneOrientation()
    for session in sessions.values { mount(session) }
  }

  /// tao gives its window the view controller before the window joins its scene. Such a controller
  /// never hears that the scene turned, and the window keeps the portrait safe area in landscape:
  /// room at the top, none beside the Dynamic Island. Setting the controller again, once the window
  /// has its scene, puts them in the right order.
  private func followSceneOrientation() {
    guard !followsScene, let window = shell?.window, window.windowScene != nil,
      let controller = window.rootViewController
    else { return }
    followsScene = true
    window.rootViewController = nil
    window.rootViewController = controller
  }

  /// Shows the outside page in the system's in-app browser. One at a time: a page cannot stack
  /// popups on top of each other.
  @MainActor
  private func presentPopup(_ url: URL) {
    guard popup?.presentingViewController == nil, webURL(url.absoluteString) != nil else { return }
    var top = shell?.window?.rootViewController
    while let presented = top?.presentedViewController { top = presented }
    guard let top else { return }
    let controller = SFSafariViewController(url: url)
    controller.dismissButtonStyle = .close
    popup = controller
    top.present(controller, animated: true)
  }

  /// Restores pull to refresh when a touch starts at the top of the page.
  func setInnerScrolled(_ view: WKWebView, _ scrolled: Bool) {
    guard let session = session(of: view), let refresh = session.refreshControl else { return }
    let target: UIRefreshControl? = scrolled ? nil : refresh
    guard view.scrollView.refreshControl !== target else { return }
    // Swapping the control while the page is still moving or pulled past its top shifts the
    // content under the finger: the next touch settles it.
    let scroll = view.scrollView
    if scroll.isDecelerating || scroll.isDragging || scroll.contentOffset.y < 0 { return }
    scroll.refreshControl = target
  }

  private func dropLaunchLogo() {
    launchLogo?.removeFromSuperview()
    launchLogo = nil
  }

  /// Fades a page in and reports it to the shell only when this view is the active session.
  func reveal(_ view: WKWebView) {
    guard view.alpha == 0, view.superview != nil, let session = pageSession(of: view) else { return }
    session.painted = true
    UIView.animate(withDuration: revealDuration, delay: 0, options: [.beginFromCurrentState, .allowUserInteraction]) {
      view.alpha = 1
    }
    guard let active = activeId.flatMap({ sessions[$0] }), active.view === view else { return }
    dropLaunchLogo()
    sendState(session)
    focusActivePage()
  }

  /// Makes the page in front the window's first responder, so its document has the focus. A web
  /// view that has not been touched is not focused, and a site that pauses its video when its page
  /// has lost focus (Instagram's Reels do) then stops every video it starts, leaving a still frame
  /// until the first tap. Nothing is done while the app is away, the shell has a page over this one,
  /// the keyboard is up, or a sign-in window is open. Focus is only a state: it raises no keyboard.
  private func focusActivePage() {
    DispatchQueue.main.async { [weak self] in
      guard let self, self.appForeground, !self.covered, !self.keyboardUp, self.signInWindow == nil,
        let session = self.activeId.flatMap({ self.sessions[$0] }),
        !session.blocked, !session.view.isHidden, session.view.window != nil,
        !session.view.isFirstResponder
      else { return }
      _ = session.view.becomeFirstResponder()
    }
  }

  private func scheduleReveal(_ view: WKWebView) {
    guard let session = pageSession(of: view) else { return }
    session.revealTicket += 1
    session.revealDue = false
    let ticket = session.revealTicket
    DispatchQueue.main.asyncAfter(deadline: .now() + paintTimeout) { [weak self, weak view, weak session] in
      // A later commit (a reload) owns its own timer: this one must not reveal its page early.
      guard let view, let session, session.revealTicket == ticket else { return }
      // A page still arriving has drawn nothing yet: a blank view would be white. Its load ends it.
      if view.isLoading {
        session.revealDue = true
        return
      }
      self?.reveal(view)
    }
  }

  private func installUserScripts(
    on controller: WKUserContentController,
    recipe: String?,
    adBlockScriptlet: String?,
    adBlockEnabled: Bool
  ) {
    controller.removeAllUserScripts()
    controller.addUserScript(
      WKUserScript(source: firstPaintScript, injectionTime: .atDocumentStart, forMainFrameOnly: true))
    controller.addUserScript(
      WKUserScript(source: touchScrollScript, injectionTime: .atDocumentStart, forMainFrameOnly: true))
    controller.addUserScript(
      WKUserScript(
        source: lastFieldScript, injectionTime: .atDocumentStart, forMainFrameOnly: true,
        in: .defaultClient))
    if adBlockEnabled, let adBlockScriptlet, !adBlockScriptlet.isEmpty {
      controller.addUserScript(
        WKUserScript(source: adBlockScriptlet, injectionTime: .atDocumentStart, forMainFrameOnly: true))
    }
    if let recipe, !recipe.isEmpty {
      controller.addUserScript(
        WKUserScript(source: recipe, injectionTime: .atDocumentStart, forMainFrameOnly: false))
    }
    controller.addUserScript(
      WKUserScript(
        source: "\(pictureInPictureListScript());\n\(pictureInPictureGuardScript)",
        injectionTime: .atDocumentStart, forMainFrameOnly: false, in: pictureInPictureWorld))
  }

  private func installBackdrop() {
    guard backdrop == nil, let host = shell?.superview else { return }
    // The web view can leave uncovered safe-area pixels; keep those on the app backdrop too.
    host.backgroundColor = backdropColor
    let view = UIView(frame: host.bounds)
    view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
    view.backgroundColor = backdropColor
    view.overrideUserInterfaceStyle = colorScheme
    host.insertSubview(view, at: 0)
    backdrop = view
    installLaunchLogo(in: view)
  }

  /// The launch screen's logo, kept on screen from the moment the launch screen goes until the
  /// splash in the shell (same logo, same place) has painted, so the first seconds never show an
  /// empty screen. Gone once the first page shows.
  private func installLaunchLogo(in backdrop: UIView) {
    guard let image = UIImage(named: "LaunchLogo") else { return }
    let logo = UIImageView(image: image)
    logo.contentMode = .scaleAspectFit
    logo.translatesAutoresizingMaskIntoConstraints = false
    backdrop.addSubview(logo)
    let proportional = logo.widthAnchor.constraint(equalTo: backdrop.widthAnchor, multiplier: 0.52)
    proportional.priority = .defaultHigh
    NSLayoutConstraint.activate([
      logo.centerXAnchor.constraint(equalTo: backdrop.centerXAnchor),
      logo.centerYAnchor.constraint(equalTo: backdrop.centerYAnchor),
      proportional,
      logo.widthAnchor.constraint(lessThanOrEqualToConstant: 240),
      logo.heightAnchor.constraint(equalTo: logo.widthAnchor),
    ])
    launchLogo = logo
  }

  private func installRouter(in host: UIView) -> TouchRouter {
    if let router { return router }
    let router = TouchRouter(frame: host.bounds)
    router.autoresizingMask = [.flexibleWidth, .flexibleHeight]
    router.backgroundColor = .clear
    router.shell = shell
    router.regions = interactiveRegions
    host.addSubview(router)
    let observer = TouchObserver(target: nil, action: nil)
    observer.onBegin = { [weak self, weak router] touch in
      guard let self, let router, router.isInShell(touch) else { return }
      self.shellTouches.insert(ObjectIdentifier(touch))
      self.watchPageFocus(for: shellFocusHold)
    }
    observer.onEnd = { [weak self] touch in
      guard let self, self.shellTouches.remove(ObjectIdentifier(touch)) != nil else { return }
      self.watchPageFocus(for: self.shellTouches.isEmpty ? shellFocusWatch : shellFocusHold)
    }
    host.addGestureRecognizer(observer)
    self.router = router
    return router
  }

  /// A touch in the shell makes the shell's web view the first responder, so the page loses the
  /// window's focus: a site that pauses its video when its page has lost focus (Instagram's Reels
  /// do) pauses it, and the feed player's retries are paused again within milliseconds for as long
  /// as the shell holds the focus. The page is given the focus back as soon as it is seen to have
  /// lost it, unless a field in the shell is being edited.
  private func watchPageFocus(for duration: TimeInterval) {
    let watching = Date() < focusWatchUntil
    focusWatchUntil = Date().addingTimeInterval(duration)
    if !watching { pollPageFocus() }
  }

  private func pollPageFocus() {
    DispatchQueue.main.asyncAfter(deadline: .now() + shellFocusPoll) { [weak self] in
      guard let self, Date() < self.focusWatchUntil else { return }
      self.pollPageFocus()
      guard let shell = self.shell, let session = self.activeId.flatMap({ self.sessions[$0] })
      else { return }
      session.view.evaluateJavaScript(pageFocusedScript) { [weak self] focused, _ in
        guard (focused as? Bool) == false else {
          self?.shellIdleAnswers = 0
          return
        }
        shell.evaluateJavaScript(shellEditingScript) { [weak self] editing, _ in
          guard let self else { return }
          self.shellIdleAnswers = (editing as? Bool) == false ? self.shellIdleAnswers + 1 : 0
          if self.shellIdleAnswers == shellIdleAnswersNeeded {
            self.shellIdleAnswers = 0
            self.focusActivePage()
          }
        }
      }
    }
  }

  /// Looks each list up in WebKit's persistent store and compiles it from its JSON file only on a
  /// miss, so the slow compile runs once per list version. A list that fails is skipped and
  /// reported: browsing without blocking beats not browsing, but the user must be told.
  @MainActor
  private func loadRuleLists(_ lists: [RuleListArgs]) async -> ([WKContentRuleList], String?) {
    guard !lists.isEmpty else { return ([], nil) }
    let (cached, missing) = await lookUpRuleLists(lists)
    let (compiled, failure) = await compileRuleLists(missing)
    if let store = WKContentRuleListStore.default() {
      await removeStaleRuleLists(keeping: Set(lists.map(\.id)), in: store)
    }
    return (cached + compiled, failure)
  }

  /// The lists WebKit already has compiled, and the ones it does not. Cheap, so a page can open
  /// without waiting for a compile.
  @MainActor
  private func lookUpRuleLists(_ lists: [RuleListArgs]) async -> ([WKContentRuleList], [RuleListArgs]) {
    guard let store = WKContentRuleListStore.default() else { return ([], lists) }
    var found: [WKContentRuleList] = []
    var missing: [RuleListArgs] = []
    for list in lists {
      if let cached = await lookUp(list.id, in: store) {
        found.append(cached)
      } else {
        missing.append(list)
      }
    }
    return (found, missing)
  }

  @MainActor
  private func compileRuleLists(_ lists: [RuleListArgs]) async -> ([WKContentRuleList], String?) {
    guard !lists.isEmpty else { return ([], nil) }
    guard let store = WKContentRuleListStore.default() else {
      return ([], "Ad blocking is off: the content rule store is unavailable.")
    }
    var compiled: [WKContentRuleList] = []
    var failure: String?
    for list in lists {
      do {
        let json = try String(contentsOfFile: list.path, encoding: .utf8)
        if let result = try await store.compileContentRuleList(
          forIdentifier: list.id, encodedContentRuleList: json)
        {
          compiled.append(result)
        }
      } catch {
        failure = "Ad blocking is partly off: a filter list could not be loaded."
      }
    }
    return (compiled, failure)
  }

  /// The first page after an install or a list update must not wait several seconds for WebKit to
  /// compile the lists: it opens now, and the lists attach to every open page when they are ready,
  /// protecting the next navigation. Nothing reloads, so the user's page is never disturbed.
  private func compileInBackground(_ missing: [RuleListArgs], keeping lists: [RuleListArgs]) {
    let fresh = missing.filter { compilingRuleListIds.insert($0.id).inserted }
    guard !fresh.isEmpty else { return }
    let generation = ruleListGeneration
    Task { @MainActor in
      let (compiled, failure) = await self.compileRuleLists(fresh)
      fresh.forEach { self.compilingRuleListIds.remove($0.id) }
      if let store = WKContentRuleListStore.default() {
        await self.removeStaleRuleLists(keeping: Set(lists.map(\.id)), in: store)
      }
      if generation == self.ruleListGeneration {
        for session in self.sessions.values { self.attach(compiled, to: session) }
      }
      if let failure { self.send(ErrorEvent(message: failure, session: nil)) }
    }
  }

  private func attach(_ ruleLists: [WKContentRuleList], to session: Session) {
    let controller = session.view.configuration.userContentController
    for list in ruleLists where session.ruleListIds.insert(list.identifier).inserted {
      controller.add(list)
      session.ruleLists.append(list)
    }
  }

  private func lookUp(_ id: String, in store: WKContentRuleListStore) async -> WKContentRuleList? {
    await withCheckedContinuation { continuation in
      store.lookUpContentRuleList(forIdentifier: id) { list, _ in continuation.resume(returning: list) }
    }
  }

  /// A list named `X-net` is a variant of `X` (the same rules without element hiding, made for a
  /// site that asked for less; `VARIANT_SUFFIX` in the plugin's `models.rs`). The store keeps both
  /// while either is asked for, so opening one site does not delete what another site uses.
  private func ruleListBase(_ id: String) -> String {
    id.hasSuffix("-net") ? String(id.dropLast("-net".count)) : id
  }

  /// Old list versions stay in WebKit's store until removed; each is several megabytes.
  private func removeStaleRuleLists(keeping ids: Set<String>, in store: WKContentRuleListStore) async {
    let stored: [String] = await withCheckedContinuation { continuation in
      store.getAvailableContentRuleListIdentifiers { continuation.resume(returning: $0 ?? []) }
    }
    let bases = Set(ids.map(ruleListBase))
    for id in stored where !bases.contains(ruleListBase(id)) {
      await withCheckedContinuation { (continuation: CheckedContinuation<Void, Never>) in
        store.removeContentRuleList(forIdentifier: id) { _ in continuation.resume() }
      }
    }
  }

  private func makeConfiguration(
    dataStore: WKWebsiteDataStore,
    script: String?,
    adBlockScriptlet: String?,
    adBlockEnabled: Bool,
    ruleLists: [WKContentRuleList]
  ) -> WKWebViewConfiguration {
    let configuration = WKWebViewConfiguration()
    configuration.websiteDataStore = dataStore
    // iPhone defaults to fullscreen-only video, which covers the shell's controls. No playback
    // needs a tap: with `.audio` here, a Reel or Short that starts with sound is refused and sits
    // on a still frame until the reader taps.
    // Sign-in with Google or Apple opens a popup from script that runs after the tap; without
    // this WebKit blocks it and the button does nothing.
    configuration.preferences.javaScriptCanOpenWindowsAutomatically = true
    configuration.allowsInlineMediaPlayback = true
    configuration.mediaTypesRequiringUserActionForPlayback = []
    let controller = WKUserContentController()
    installUserScripts(
      on: controller,
      recipe: script,
      adBlockScriptlet: adBlockScriptlet,
      adBlockEnabled: adBlockEnabled)
    ruleLists.forEach { controller.add($0) }
    controller.add(WeakMessageHandler(self), name: bridgeHandlerName)
    controller.add(WeakPaintHandler(self), name: paintHandlerName)
    controller.add(WeakScrollHandler(self), name: scrollHandlerName)
    controller.add(WeakPlayHandler(self), name: playHandlerName)
    controller.add(WeakMiniHandler(self), name: miniHandlerName)
    configuration.userContentController = controller
    return configuration
  }
  private func configureProxy(_ args: ProxyArgs?, on dataStore: WKWebsiteDataStore) -> Bool {
    guard #available(iOS 17.0, *) else { return args == nil }
    guard let args else {
      dataStore.proxyConfigurations = []
      return true
    }
    guard let components = URLComponents(string: args.endpoint),
      let scheme = components.scheme?.lowercased(),
      let host = components.host,
      let rawPort = components.port,
      let portValue = UInt16(exactly: rawPort),
      portValue > 0,
      let port = NWEndpoint.Port(rawValue: portValue),
      components.user == nil,
      components.password == nil,
      components.percentEncodedPath.isEmpty || components.percentEncodedPath == "/",
      components.query == nil,
      components.fragment == nil
    else { return false }

    let endpoint = NWEndpoint.hostPort(host: .name(host, nil), port: port)
    var proxy: ProxyConfiguration
    switch scheme {
    case "http":
      proxy = ProxyConfiguration(httpCONNECTProxy: endpoint, tlsOptions: nil)
    case "https":
      proxy = ProxyConfiguration(httpCONNECTProxy: endpoint, tlsOptions: NWProtocolTLS.Options())
    case "socks5":
      proxy = ProxyConfiguration(socksv5Proxy: endpoint)
    default:
      return false
    }
    proxy.allowFailover = false
    if let username = args.username, let password = args.password {
      guard !username.isEmpty, !password.isEmpty else { return false }
      proxy.applyCredential(username: username, password: password)
    } else if args.username != nil || args.password != nil {
      return false
    }
    dataStore.proxyConfigurations = [proxy]
    return true
  }

  private func observe(_ session: Session) {
    func watch<Value>(_ keyPath: KeyPath<WKWebView, Value>) -> NSKeyValueObservation {
      session.view.observe(keyPath, options: [.new]) { [weak self, weak session] _, _ in
        if let session { self?.sendState(session) }
      }
    }
    session.observations = [
      watch(\.url), watch(\.title), watch(\.isLoading), watch(\.canGoBack), watch(\.canGoForward),
      watch(\.estimatedProgress),
    ]
  }

  private func sendState(_ session: Session) {
    let view = session.view
    if !view.isLoading { view.scrollView.refreshControl?.endRefreshing() }
    send(
      StateEvent(
        session: session.id,
        url: view.url?.absoluteString,
        title: view.title,
        loading: view.isLoading,
        progress: view.estimatedProgress,
        canGoBack: view.canGoBack,
        canGoForward: view.canGoForward,
        playing: session.playing,
        painted: session.painted,
        scope: session.scope
      )
    )
  }

  private func watchPlaying() {
    DispatchQueue.main.asyncAfter(deadline: .now() + playingCheckEvery) { [weak self] in
      guard let self else { return }
      self.sessions.values.forEach { self.probePlaying($0) }
      if let id = self.activeId, let session = self.sessions[id] { self.probeWatching(session) }
      self.watchPlaying()
    }
  }

  private func probePlaying(_ session: Session) {
    session.view.evaluateJavaScript(playingScript) { [weak self, weak session] result, _ in
      guard let self, let session else { return }
      let playing = (result as? Bool) == true
      guard playing != session.playing else { return }
      session.playing = playing
      self.sendState(session)
    }
  }

  private func probeWatching(_ session: Session) {
    session.view.evaluateJavaScript(watchingScript) { [weak self, weak session] result, _ in
      guard let self, let session else { return }
      session.watching = (result as? Bool) == true
      self.updateIdleTimer()
    }
  }

  /// The screen stays on while the page in front, shown, plays a video in view, as a player's does.
  private func updateIdleTimer() {
    let awake =
      appForeground && !covered && activeId.flatMap { sessions[$0] }.map { !$0.blocked && $0.watching } == true
    if UIApplication.shared.isIdleTimerDisabled != awake {
      UIApplication.shared.isIdleTimerDisabled = awake
    }
  }

  private func send<T: Encodable>(_ event: T) {
    try? events?.send(event)
  }

  private func dispose(_ session: Session) {
    if signInOwner == session.id { closeSignInWindow() }
    session.observations.removeAll()
    removeShield(from: session)
    teardownView(session.view)
    sessions[session.id] = nil
    if activeId == session.id {
      activeId = nil
      router?.siteView = nil
    }
    updateIdleTimer()
  }

  /// A web view for a session: its data store, scripts and rule lists, hidden until it paints.
  @MainActor
  private func makeSessionView(
    dataStore: WKWebsiteDataStore,
    recipe: String?,
    adBlockScriptlet: String?,
    adBlockEnabled: Bool,
    ruleLists: [WKContentRuleList]
  ) -> WKWebView {
    let view = WKWebView(
      frame: .zero,
      configuration: makeConfiguration(
        dataStore: dataStore,
        script: recipe,
        adBlockScriptlet: adBlockScriptlet,
        adBlockEnabled: adBlockEnabled,
        ruleLists: ruleLists))
    view.allowsBackForwardNavigationGestures = true
    view.customUserAgent = safariUserAgent
    view.navigationDelegate = self
    view.uiDelegate = self
    view.alpha = 0
    let refresh = UIRefreshControl()
    refresh.addAction(
      UIAction { [weak self, weak view] _ in
        if let self, let view, let session = self.session(of: view) { self.reload(session) }
      }, for: .valueChanged)
    view.scrollView.refreshControl = refresh
    return view
  }

  /// Takes a web view apart: nothing it loads or posts reaches the app any more.
  private func teardownView(_ view: WKWebView) {
    view.stopLoading()
    view.configuration.userContentController.removeAllUserScripts()
    view.configuration.userContentController.removeScriptMessageHandler(forName: bridgeHandlerName)
    view.configuration.userContentController.removeScriptMessageHandler(forName: paintHandlerName)
    view.configuration.userContentController.removeScriptMessageHandler(forName: scrollHandlerName)
    view.configuration.userContentController.removeScriptMessageHandler(forName: playHandlerName)
    view.configuration.userContentController.removeScriptMessageHandler(forName: miniHandlerName)
    view.navigationDelegate = nil
    view.uiDelegate = nil
    view.removeFromSuperview()
  }

  private func onActiveSession(_ invoke: Invoke, _ action: @escaping (Session) -> Void) {
    DispatchQueue.main.async {
      guard let id = self.activeId, let session = self.sessions[id] else {
        invoke.reject("no site view is open")
        return
      }
      if session.blocked {
        // A closed page is frozen: the request is answered, but the page does not move.
        invoke.resolve()
        return
      }
      action(session)
      invoke.resolve()
    }
  }

  private func webURL(_ string: String) -> URL? {
    guard
      let url = URL(string: string),
      let scheme = url.scheme?.lowercased(),
      allowedSchemes.contains(scheme),
      url.host != nil
    else { return nil }
    return url
  }
}


@_cdecl("init_plugin_siteview")
public func initPlugin() -> Plugin {
  return SiteViewPlugin()
}
