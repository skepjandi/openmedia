package surf.openmedia.siteview

import android.Manifest
import android.app.AlertDialog
import android.appwidget.AppWidgetManager
import android.content.ComponentName
import android.app.Activity
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.ComponentCallbacks2
import android.content.Context
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.BitmapFactory
import android.graphics.Paint
import android.graphics.Typeface
import android.graphics.Rect
import android.graphics.RectF
import android.media.AudioManager
import android.print.PrintAttributes
import android.print.PrintManager
import android.net.Uri
import android.util.Base64
import android.os.Build
import android.os.Message
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.GeolocationPermissions
import android.webkit.PermissionRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.ValueCallback
import android.webkit.WebSettings
import android.webkit.JsPromptResult
import android.webkit.JsResult
import android.webkit.MimeTypeMap
import android.webkit.WebViewClient
import android.widget.FrameLayout
import android.widget.TextView
import androidx.core.content.pm.ShortcutInfoCompat
import androidx.core.content.pm.ShortcutManagerCompat
import androidx.core.graphics.Insets
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricPrompt
import androidx.browser.customtabs.CustomTabsIntent
import androidx.core.app.NotificationCompat
import androidx.core.graphics.drawable.IconCompat
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.fragment.app.FragmentActivity
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
import androidx.swiperefreshlayout.widget.SwipeRefreshLayout
import androidx.webkit.ProfileStore
import androidx.webkit.ScriptHandler
import androidx.webkit.WebMessageCompat
import androidx.webkit.WebStorageCompat
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import app.tauri.annotation.Command
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Channel
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayInputStream
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.util.concurrent.Executors
import kotlin.math.roundToInt

internal data class PinWidgetArgs(val collectorId: String, val widgetId: String)
internal data class BackgroundRefreshArgs(val minutes: Int?, val dataDir: String)

// Tauri reads command payloads with a plain Jackson mapper, which cannot build a Kotlin class that
// has constructor parameters and no empty constructor, or one that meets a field it does not
// know (`onRefresh`). The payloads of these commands are read from the JSON object instead.
private fun JSObject.strings(name: String): List<String> {
    val array = getJSONArray(name)
    return List(array.length()) { array.getString(it) }
}

private fun JSObject.stringOrNull(name: String): String? = if (isNull(name)) null else getString(name)

private fun JSObject.intOrNull(name: String): Int? = if (isNull(name)) null else getInt(name)

internal fun parseWidgetSnapshotJson(args: JSObject): String = args.getString("json")

internal fun parsePinWidgetArgs(args: JSObject): PinWidgetArgs =
    PinWidgetArgs(args.getString("collectorId"), args.getString("widgetId"))

internal fun parseWidgetStateGetIds(args: JSObject): List<String> = args.strings("widgetIds")

internal fun parseBackgroundRefreshArgs(args: JSObject): BackgroundRefreshArgs =
    BackgroundRefreshArgs(args.intOrNull("minutes"), args.getString("dataDir"))

internal fun parseWidgetStateApplyArgs(args: JSObject): WidgetStateApplyArgs = WidgetStateApplyArgs(
    widgetId = args.getString("widgetId"),
    widgetIds = args.strings("widgetIds"),
    operation = args.getString("operation"),
    itemId = args.stringOrNull("itemId"),
    value = args.intOrNull("value"),
    periodKey = args.stringOrNull("periodKey"),
)
internal data class SetFocusGateArgs(
    val allowedSites: List<String>,
    val expiresAtUnixMs: Long,
    val active: Boolean,
)

internal fun parseSetFocusGateArgs(args: JSObject): SetFocusGateArgs {
    val allowedSitesJson = args.getJSONArray("allowedSites")
    val allowedSites = List(allowedSitesJson.length()) { allowedSitesJson.getString(it) }
    return SetFocusGateArgs(
        allowedSites = allowedSites,
        expiresAtUnixMs = args.getLong("expiresAtUnixMs"),
        active = args.getBoolean("active"),
    )
}

internal fun parsePinShortcutJson(args: JSObject): String = args.getString("json")

internal fun pinShortcutIcon(data: JSONObject): String? =
    if (data.isNull("icon")) null else data.getString("icon")

internal fun focusGateAllows(gate: SetFocusGateArgs?, host: String?, nowUnixMs: Long): Boolean =
    gate == null || !gate.active || nowUnixMs >= gate.expiresAtUnixMs ||
        host?.let { candidate -> gate.allowedSites.any { DomainScope.contains(it, candidate) } } == true

private fun SetFocusGateArgs?.allows(url: Uri): Boolean =
    focusGateAllows(this, url.host, System.currentTimeMillis())

private fun SetFocusGateArgs?.allows(url: String): Boolean =
    allows(Uri.parse(url))

internal data class WidgetStateApplyArgs(
    val widgetId: String,
    val widgetIds: List<String>,
    val operation: String,
    val itemId: String?,
    val value: Int?,
    val periodKey: String?,
)

internal object WidgetStateStore {
    private val lock = Any()

    /**
     * Reads the stored state, lets `transform` return the new state (or `null` to refuse), and
     * writes it back, all under the lock the app's own writes take. Returns the new state.
     */
    fun update(context: Context, transform: (JSONObject) -> JSONObject?): JSONObject? = synchronized(lock) {
        val preferences = context.getSharedPreferences("widgets-state", Context.MODE_PRIVATE)
        val state = read(preferences.getString("state", null))
        if (state.optInt("schema", 1) != 1) return@synchronized null
        val next = transform(state) ?: return@synchronized null
        if (!preferences.edit().putString("state", next.toString()).commit()) return@synchronized null
        next
    }

    /** The stored state as it is, for a background run that has no widget list to filter by. */
    fun raw(context: Context): String? = synchronized(lock) {
        context.getSharedPreferences("widgets-state", Context.MODE_PRIVATE).getString("state", null)
    }

    fun get(context: Context, widgetIds: List<String>): String = synchronized(lock) {
        val preferences = context.getSharedPreferences("widgets-state", Context.MODE_PRIVATE)
        val state = read(preferences.getString("state", null))
        val schema = state.optInt("schema", 1)
        if (schema != 1) return@synchronized state.toString()
        val widgets = state.optJSONObject("widgets") ?: JSONObject()
        val active = widgetIds.toSet()
        val iterator = widgets.keys()
        while (iterator.hasNext()) if (iterator.next() !in active) iterator.remove()
        preferences.edit().putString("state", state.toString()).commit()
        state.toString()
    }

    fun apply(context: Context, args: WidgetStateApplyArgs): String = synchronized(lock) {
        require(args.widgetId.isNotBlank() && args.widgetId.length <= 160)
        val preferences = context.getSharedPreferences("widgets-state", Context.MODE_PRIVATE)
        val state = read(preferences.getString("state", null))
        require(state.optInt("schema", 1) == 1) { "unsupported widget state schema" }
        val widgets = state.optJSONObject("widgets") ?: JSONObject()
        val active = args.widgetIds.toSet()
        val iterator = widgets.keys()
        while (iterator.hasNext()) if (iterator.next() !in active) iterator.remove()
        val widget = widgets.optJSONObject(args.widgetId) ?: JSONObject()
        val counters = widget.optJSONObject("counters") ?: JSONObject()
        val checked = widget.optJSONArray("checked") ?: JSONArray()
        if (args.periodKey != null && widget.optString("periodKey") != args.periodKey) {
            counters.keys().asSequence().toList().forEach(counters::remove)
            while (checked.length() > 0) checked.remove(checked.length() - 1)
        }
        when (args.operation) {
            "set" -> {
                val id = requireNotNull(args.itemId)
                val value = requireNotNull(args.value)
                require(id.isNotBlank() && value in -1_000_000_000..1_000_000_000)
                counters.put(id, value)
            }
            "inc" -> {
                val id = requireNotNull(args.itemId)
                val amount = requireNotNull(args.value)
                require(id.isNotBlank() && amount in -1_000_000..1_000_000)
                val current = counters.optLong(id, 0).coerceIn(-1_000_000_000, 1_000_000_000)
                counters.put(id, (current + amount).coerceIn(-1_000_000_000, 1_000_000_000))
            }
            "toggle" -> {
                val id = requireNotNull(args.itemId)
                require(id.isNotBlank())
                val found = (0 until checked.length()).firstOrNull { checked.optString(it) == id }
                if (found == null) checked.put(id) else checked.remove(found)
            }
            "reset" -> {
                counters.keys().asSequence().toList().forEach(counters::remove)
                while (checked.length() > 0) checked.remove(checked.length() - 1)
            }
            else -> error("unsupported widget state operation")
        }
        widget.put("periodKey", args.periodKey)
        widget.put("counters", counters)
        widget.put("checked", checked)
        widgets.put(args.widgetId, widget)
        state.put("widgets", widgets)
        val json = state.toString()
        check(preferences.edit().putString("state", json).commit()) { "could not save widget state" }
        json
    }

    private fun read(json: String?): JSONObject {
        if (json == null) return JSONObject().put("schema", 1).put("widgets", JSONObject())
        return JSONObject(json)
    }
}

internal fun activeAdBlockScriptlet(
    scriptlet: String?,
    enabled: Boolean,
    documentStartSupported: Boolean,
): String? = scriptlet?.takeIf { enabled && documentStartSupported && it.isNotBlank() }

/**
 * Hosts native WebViews *below* the Tauri shell webview, one per session, only one visible.
 *
 * The shell is transparent and draws the app's own controls; the shell owns layout and reports the
 * site rectangle. Site views never receive Tauri IPC, only the write-only `openmedia` bridge.
 *
 * User-initiated links and history navigation stay in this WebView and repin the session after
 * navigation; automatic cross-domain navigations open in the system's browser. Which sessions to
 * keep alive is the shell's decision; this class only opens, shows and closes.
 *
 * This is the Android twin of `ios/Sources/SiteViewPlugin.swift`.
 */
@TauriPlugin(
    permissions = [
        Permission(strings = ["android.permission.POST_NOTIFICATIONS"], alias = "notifications"),
        Permission(strings = ["android.permission.CAMERA"], alias = "camera"),
        Permission(strings = ["android.permission.RECORD_AUDIO"], alias = "microphone"),
        Permission(strings = ["android.permission.ACCESS_FINE_LOCATION"], alias = "location"),
    ],
)
class SiteViewPlugin(private val activity: Activity) : Plugin(activity), ComponentCallbacks2 {
    private class Session(
        val id: String,
        var view: WebView,
        /** Holds the page view and gives it pull-to-refresh; this is what the page layer lays out. */
        val frame: SwipeRefreshLayout,
        val initialUrl: String,
        val pageZoom: Int,
        /** The profile the page lives in; a sign-in window shares it, so the cookies are the same. */
        val profile: String,
        val permissionChoices: MutableMap<String, Boolean>,
        val store: String = profile,
        @Volatile var topUrl: String = initialUrl,
        @Volatile var scope: String,
        @Volatile var blocking: AdBlockSelection = AdBlockSelection(false, emptySet()),
        var settled: Boolean = false,
        // Redirect allowance must not weaken the cross-domain POST guard while unsettled.
        @Volatile var userNavigationPending: Boolean = false,
        @Volatile var askBeforeHttp: Boolean = false,
        @Volatile var allowedHttpUrl: String? = null,
        var painted: Boolean = false,
        var pendingInitialHttp: Boolean = false,
        /**
         * The address that has not opened: the one the view was made for until a page commits, and
         * the one of a load that failed. Reload loads it.
         */
        var retryUrl: String? = initialUrl,
        /** The load in flight failed: the error page's commit must not forget its address. */
        var loadFailed: Boolean = false,
        var progress: Double = 0.0,
        /** True while the page plays sound or video the reader can hear, as the last check found. */
        var playing: Boolean = false,
        /** True while the page plays a video in view, as the last check found; keeps the screen on. */
        var watching: Boolean = false,
        /**
         * True while the touch in progress began inside a page container that is scrolled away from
         * its top, as in a feed of full-screen videos. The page itself is then still at its top, so
         * without this a swipe down to the previous item would pull to refresh.
         */
        @Volatile var innerScrolled: Boolean = false,
        var loading: Boolean = false,
        var needsReload: Boolean = false,
        var blocked: Boolean = false,
        /** True while the page's media is paused because the page went out of sight. */
        var mediaPaused: Boolean = false,
        /** True while the view itself is paused because the app is in the background. */
        var viewPaused: Boolean = false,
        var shield: View? = null,
        /** Hides the page until it has painted; see [PageCover]. */
        var cover: PageCover? = null,
        var recipe: String? = null,
        var adBlockScriptlet: String? = null,
        @Volatile var adBlockEnabled: Boolean = false,
        var scriptHandler: ScriptHandler? = null,
        var adBlockScriptHandler: ScriptHandler? = null,
        var paintHandler: ScriptHandler? = null,
        /** True while the page is asked for as a desktop page: a desktop user agent and layout. */
        var desktop: Boolean = false,
        /** True once the session is disposed: no delayed runnable may touch its view after that. */
        var disposed: Boolean = false,
    )

    /** The layer under the shell that holds the page views and the backdrop behind them. */
    private class PageLayer(context: Context) : ViewGroup(context) {
        var pageRect = RectF()

        /** What the camera cutout or a side navigation bar takes at the left and the right. */
        var sides = 0 to 0
        private var backdrop: View? = null

        fun setBackdrop(view: View) {
            backdrop = view
            addView(
                view,
                0,
                LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT),
            )
        }

        override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
            setMeasuredDimension(
                MeasureSpec.getSize(widthMeasureSpec),
                MeasureSpec.getSize(heightMeasureSpec),
            )
        }

        override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
            backdrop?.layout(0, 0, r - l, b - t)
            val left = pageRect.left.toInt().coerceAtLeast(sides.first)
            val right = pageRect.right.toInt().coerceAtMost(r - l - sides.second)
            val width = (right - left).coerceAtLeast(0)
            val height = (pageRect.height()).toInt().coerceAtLeast(0)
            val widthSpec = MeasureSpec.makeMeasureSpec(width, MeasureSpec.EXACTLY)
            val heightSpec = MeasureSpec.makeMeasureSpec(height, MeasureSpec.EXACTLY)
            for (i in 0 until childCount) {
                val child = getChildAt(i)
                if (child === backdrop || child.visibility == View.GONE) continue
                child.measure(widthSpec, heightSpec)
                child.layout(
                    left,
                    pageRect.top.toInt(),
                    left + width,
                    pageRect.bottom.toInt(),
                )
            }
        }
    }

    private var shell: WebView? = null
    private var pageLayer: PageLayer? = null
    private var backdrop: View? = null
    // Read from the WebView's request thread (`sessionOf`), written on the UI thread.
    private val sessions: MutableMap<String, Session> =
        java.util.Collections.synchronizedMap(LinkedHashMap())
    @Volatile private var loadedRulePaths: List<String>? = null
    private var activeId: String? = null
    private var javaScriptDialog: AlertDialog? = null
    private var pendingWebPermissionResult: ((Boolean) -> Unit)? = null
    private var webPermissionLauncher: ActivityResultLauncher<Array<String>>? = null

    private val backgroundViews: MutableMap<String, WebView> = java.util.Collections.synchronizedMap(HashMap())

    /** The sites (registrable domains) whose media keeps playing while hidden or in the background. */
    private var backgroundMediaSites: Set<String> = emptySet()

    /** The session the background media service runs for, or none while it does not run. */
    private var mediaServiceSession: String? = null

    /** True while the service's notification is told its page is paused by the system's control. */
    private var mediaServicePaused = false
    /** The page the reader paused from the system's control while away, or none. */
    private var pausedByControl: String? = null
    /** The sites (registrable domains) whose pages are asked for as a desktop page. */
    private var desktopSites: Set<String> = emptySet()
    @Volatile private var focusGate: SetFocusGateArgs? = null

    /** The file picker a page asked for with `<input type=file>`, until the person answers it. */
    private var fileChooserCallback: ValueCallback<Array<Uri>>? = null
    private var fileChooserLauncher: ActivityResultLauncher<Intent>? = null
    private var shareFileLauncher: ActivityResultLauncher<Intent>? = null
    private var pendingShareFileInvoke: Invoke? = null

    /** False from the activity's pause to its resume. */
    private var appForeground = true

    /** True while the shell covers the page in front with a page of its own (a new tab). */
    private var covered = false
    private var events: Channel? = null

    /** Drop windows and redirects a page makes on its own that are no sign-in; set by every `open`. */
    @Volatile
    private var blockPopups = true
    private var interactiveRegions = emptyList<RectF>()
    private var colorScheme = "system"
    private val blockedSessions = ArrayList<String>()
    private val rules = BlockingRules()
    private var touchTarget: View? = null
    /** The window a page opened with `window.open`: a sign-in window. It sits above the page. */
    private var signInWindow: WebView? = null

    /** The full screen a page's video asked for: the box over the window and what to tell the page. */
    private var fullScreenBox: FrameLayout? = null
    private var fullScreenCallback: WebChromeClient.CustomViewCallback? = null
    /** Back leaves the full screen before anything else gets the press. */
    private var fullScreenBack: OnBackPressedCallback? = null

    private fun showFullScreen(content: View, callback: WebChromeClient.CustomViewCallback) {
        if (fullScreenBox != null) {
            callback.onCustomViewHidden()
            return
        }
        val decor = activity.window.decorView as ViewGroup
        val box = FrameLayout(activity)
        box.setBackgroundColor(Color.BLACK)
        box.addView(
            content,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            ),
        )
        // The page's video has no controls of its own here, so the way out is ours.
        val close = TextView(activity)
        close.text = "\u2715"
        close.setTextColor(Color.WHITE)
        close.textSize = 20f
        close.gravity = Gravity.CENTER
        close.setBackgroundColor(0x99000000.toInt())
        val size = (44 * activity.resources.displayMetrics.density).toInt()
        val margin = (16 * activity.resources.displayMetrics.density).toInt()
        val params = FrameLayout.LayoutParams(size, size, Gravity.TOP or Gravity.END)
        params.setMargins(0, margin, margin, 0)
        close.elevation = 100f * activity.resources.displayMetrics.density
        close.setOnClickListener { hideFullScreen() }
        box.addView(close, params)
        decor.addView(
            box,
            ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT),
        )
        fullScreenBox = box
        fullScreenCallback = callback
        val back = object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() = hideFullScreen()
        }
        (activity as? ComponentActivity)?.onBackPressedDispatcher?.addCallback(back)
        fullScreenBack = back
        WindowCompat.getInsetsController(activity.window, decor).hide(WindowInsetsCompat.Type.systemBars())
    }

    private fun hideFullScreen() {
        val box = fullScreenBox ?: return
        fullScreenBox = null
        fullScreenBack?.remove()
        fullScreenBack = null
        (box.parent as? ViewGroup)?.removeView(box)
        fullScreenCallback?.onCustomViewHidden()
        fullScreenCallback = null
        val decor = activity.window.decorView
        WindowCompat.getInsetsController(activity.window, decor).show(WindowInsetsCompat.Type.systemBars())
    }
    /** The session whose page opened the sign-in window. */
    private var signInOwner: String? = null
    /** The session whose page is loading the address the sign-in window handed back. */
    private var handoffSession: String? = null
    private val worker = Executors.newSingleThreadExecutor()
    private var safeArea: Insets? = null
    private var safeAreaScript: ScriptHandler? = null

    override fun load(webView: WebView) {
        shell = webView
        // The shell is app chrome over the page: it must not paint a background of its own.
        webView.setBackgroundColor(Color.TRANSPARENT)
        webView.overScrollMode = View.OVER_SCROLL_NEVER
        // A view only consults its touch listener when it is clickable.
        webView.isClickable = true
        webView.setOnTouchListener { _, event -> routeTouch(event) }
        trackSafeArea(webView)
        watchPlaying()

        val host = webView.parent as? ViewGroup
        if (host != null) {
            val layer = PageLayer(activity)
            val shade = View(activity)
            shade.setBackgroundColor(backdropColor())
            layer.setBackdrop(shade)
            backdrop = shade
            pageLayer = layer
            host.addView(
                layer,
                0,
                ViewGroup.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT,
                    ViewGroup.LayoutParams.MATCH_PARENT,
                ),
            )
        }

        activity.registerComponentCallbacks(this)
        // The background media service hands its pause and play back to the plugin, so the
        // system's control runs a page's media through the same scripts the hold uses.
        MediaPlaybackService.controlMedia = { id, play -> controlBackgroundMedia(id, play) }
        reportNotificationTap(activity.intent)
    }

    /**
     * Android's WebView reports no safe area for the system bars, so the shell's `--safe-*`
     * would stay 0 and content would sit under the status and navigation bars.
     * The insets are pushed into the shell as CSS pixels, now and on every document loaded later.
     */
    private fun trackSafeArea(webView: WebView) {
        ViewCompat.setOnApplyWindowInsetsListener(webView) { view, insets ->
            publishSafeArea(webView, insets)
            ViewCompat.onApplyWindowInsets(view, insets)
        }
        ViewCompat.requestApplyInsets(webView)
    }

    private fun publishSafeArea(webView: WebView, insets: WindowInsetsCompat) {
        val bars = insets.getInsets(
            WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout(),
        )
        if (bars == safeArea) return
        safeArea = bars
        // Browsers keep a page clear of the camera and of a navigation bar at the side.
        pageLayer?.sides = bars.left to bars.right
        pageLayer?.requestLayout()
        val density = activity.resources.displayMetrics.density
        val script = "(function(){var s=document.documentElement.style;" +
            "s.setProperty('--safe-top','${bars.top / density}px');" +
            "s.setProperty('--safe-bottom','${bars.bottom / density}px');" +
            "s.setProperty('--safe-left','${bars.left / density}px');" +
            "s.setProperty('--safe-right','${bars.right / density}px');" +
            "window.dispatchEvent(new Event('resize'));})();"
        safeAreaScript?.remove()
        safeAreaScript = null
        if (WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) {
            safeAreaScript = WebViewCompat.addDocumentStartJavaScript(webView, script, setOf("*"))
        }
        webView.evaluateJavascript(script, null)
    }

    // MARK: Commands

    /**
     * Creates the session's view. A background view loads without replacing the visible session;
     * every other session stays alive underneath, hidden. The view starts loading at once, even
     * before the shell has reported its rectangle.
     */
    @Command
    fun open(invoke: Invoke) {
        val args = invoke.parseArgs(OpenArgs::class.java)
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)) {
            invoke.reject(OUTDATED_WEBVIEW)
            return
        }
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) {
            invoke.reject(OUTDATED_WEBVIEW)
            return
        }
        val url = webUrl(args.url)
        if (url == null) {
            invoke.reject("only http and https urls can be opened")
            return
        }

        val existing = sessions[args.session]
        if (existing != null) dispose(existing)
        args.rect?.let { setPageRect(rectOf(it)) }

        val view = WebView(activity)
        val store = args.store ?: args.profile
        try {
            ProfileStore.getInstance().getOrCreateProfile(store)
            WebViewCompat.setProfile(view, store)
        } catch (error: Exception) {
            invoke.reject("the site profile could not be opened: ${error.message}")
            view.destroy()
            return
        }
        configure(view)
        view.settings.textZoom = args.pageZoom
        val frame = SwipeRefreshLayout(activity)
        frame.setColorSchemeColors(REFRESH_COLOR)

        val session = Session(
            id = args.session,
            view = view,
            frame = frame,
            pageZoom = args.pageZoom,
            initialUrl = url.toString(),
            profile = args.profile,
            store = store,
            scope = DomainScope.registrableDomain(url.host),
            blocking = AdBlockSelection(args.adBlockGloballyEnabled, args.adBlockDisabledSites.toSet()),
            recipe = args.documentStartScript,
            adBlockScriptlet = args.adBlockScriptlet,
            adBlockEnabled = args.adBlockEnabled,
            permissionChoices = args.sitePermissions.associate {
                "${it.site}:${it.kind}" to it.allowed
            }.toMutableMap(),
            askBeforeHttp = args.askBeforeHttp,
        )
        frame.setOnRefreshListener { reload(session) }
        frame.setOnChildScrollUpCallback { _, child ->
            session.innerScrolled || (child?.canScrollVertically(-1) ?: false)
        }
        sessions[session.id] = session
        if (!args.background) activeId = session.id
        val androidLists = args.androidContentRuleLists?.takeIf { it.isNotEmpty() }
            ?: args.contentRuleLists.orEmpty()
        if (args.adBlockEnabled || androidLists.isNotEmpty()) {
            applyRuleLists(androidLists.map { it.path })
        }
        events = args.onEvent ?: events
        blockPopups = args.blockPopups

        installBridge(session)
        installScripts(session, args.documentStartScript)
        frame.addView(
            view,
            ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            ),
        )
        pageLayer?.addView(frame)
        val cover = PageCover(activity, backdropColor(), frame)
        pageLayer?.addView(cover.view)
        session.cover = cover
        if (args.background) frame.visibility = View.GONE else show(session)

        if (isBlocked(args.session)) {
            // The site is closed for the day: the page never loads and the shield goes up.
            applyBlocked(true, session)
        } else {
            applyDesktop(session, session.scope)
            if (!focusGate.allows(url)) {
                sendPopupBlocked(url)
                invoke.resolve()
                return
            }

            if (args.askBeforeHttp && url.scheme.equals("http", ignoreCase = true)) {
                session.pendingInitialHttp = true
                if (!args.background) {
                    session.pendingInitialHttp = false
                    sendHttpRequest(session.id, url.toString())
                }
            } else {
                view.loadUrl(url.toString())
            }
        }
        invoke.resolve()
    }

    @Command
    fun activate(invoke: Invoke) {
        val args = invoke.parseArgs(SessionArgs::class.java)
        val session = sessions[args.session]
        if (session == null) {
            invoke.reject("no such session")
            return
        }
        show(session)
        if (session.pendingInitialHttp) {
            session.pendingInitialHttp = false
            if (session.askBeforeHttp) {
                sendHttpRequest(session.id, session.initialUrl)
            } else {
                session.view.loadUrl(session.initialUrl)
            }
        }
        invoke.resolve()
    }

    @Command
    fun close(invoke: Invoke) {
        val args = invoke.parseArgs(SessionArgs::class.java)
        sessions[args.session]?.let { dispose(it) }
        invoke.resolve()
    }

    @Command
    fun setRect(invoke: Invoke) {
        val args = invoke.parseArgs(SetRectArgs::class.java)
        setPageRect(rectOf(args.rect))
        invoke.resolve()
    }

    @Command
    fun setInteractiveRegions(invoke: Invoke) {
        val args = invoke.parseArgs(SetInteractiveRegionsArgs::class.java)
        interactiveRegions = args.regions.map { rectOf(it) }
        shell?.let {
            excludeEdgeGestures(it)
            updatePageAccessibility(it)
        }
        invoke.resolve()
    }

    /**
     * A part of the shell that takes every touch (a sheet, Settings, the guide) also takes the pages
     * behind it away from TalkBack, which would otherwise read on into what nobody can see.
     */
    private fun updatePageAccessibility(shellView: View) {
        val covered = interactiveRegions.any {
            it.left <= 1 && it.top <= 1 && it.right >= shellView.width - 1 && it.bottom >= shellView.height - 1
        }
        pageLayer?.importantForAccessibility =
            if (covered) View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
            else View.IMPORTANT_FOR_ACCESSIBILITY_AUTO
    }

    /**
     * The shell put a page of its own (a new tab) over the page in front, or took it away. The page
     * underneath is then handled as one left for another.
     */
    @Command
    fun setCovered(invoke: Invoke) {
        val args = invoke.parseArgs(SetCoveredArgs::class.java)
        covered = args.covered
        refreshMedia()
        invoke.resolve()
    }

    /**
     * The system back gesture starts at a screen edge, where the floating button rests. Regions
     * touching an edge are kept out of it, so dragging the button inward is not taken for "back".
     * The system honours about 200 dp per edge, so large regions (a full-screen sheet) stay out.
     */
    private fun excludeEdgeGestures(shellView: View) {
        val density = activity.resources.displayMetrics.density
        val zone = EDGE_GESTURE_ZONE_DP * density
        val maxHeight = MAX_EXCLUSION_DP * density
        val width = shellView.width
        val rects = interactiveRegions
            .filter { it.height() <= maxHeight && (it.left < zone || it.right > width - zone) }
            .map { Rect(it.left.toInt(), it.top.toInt(), it.right.toInt(), it.bottom.toInt()) }
        ViewCompat.setSystemGestureExclusionRects(shellView, rects)
    }

    @Command
    fun navigate(invoke: Invoke) {
        val args = invoke.parseArgs(NavigateArgs::class.java)
        val url = webUrl(args.url)
        if (url == null) {
            invoke.reject("only http and https urls can be opened")
            return
        }
        onActiveSession(invoke) {
            if (focusGate.allows(url)) it.view.loadUrl(url.toString())
            else sendPopupBlocked(url)
        }
    }

    @Command
    fun allowHttp(invoke: Invoke) {
        val args = invoke.parseArgs(AllowHttpArgs::class.java)
        val session = sessions[args.session]
        val url = webUrl(args.url)
        if (session == null || url == null || !url.scheme.equals("http", ignoreCase = true)) {
            invoke.reject("invalid HTTP approval")
            return
        }
        activity.runOnUiThread {
            session.allowedHttpUrl = url.toString()
            session.settled = false
            session.userNavigationPending = true
            session.view.loadUrl(url.toString())
            invoke.resolve()
        }
    }

    @Command
    fun setHttpWarnings(invoke: Invoke) {
        val args = invoke.parseArgs(SetHttpWarningsArgs::class.java)
        activity.runOnUiThread {
            sessions.values.forEach { it.askBeforeHttp = args.enabled }
            invoke.resolve()
        }
    }

    @Command
    fun goBack(invoke: Invoke) {
        onActiveSession(invoke) {
            // Back leaves the sign-in window first: the page under it keeps its place.
            if (signInWindow != null) {
                closeSignInWindow()
                return@onActiveSession
            }
            if (it.view.canGoBack()) {
                prepareHistoryNavigation(it, -1)
                it.view.goBack()
            }
        }
    }

    @Command
    fun goForward(invoke: Invoke) {
        onActiveSession(invoke) {
            if (it.view.canGoForward()) {
                prepareHistoryNavigation(it, 1)
                it.view.goForward()
            }
        }
    }

    private fun prepareHistoryNavigation(session: Session, offset: Int) {
        val history = session.view.copyBackForwardList()
        val targetIndex = history.currentIndex + offset
        if (targetIndex < 0 || targetIndex >= history.size) return
        val url = history.getItemAtIndex(targetIndex)?.url ?: return
        val host = Uri.parse(url).host ?: return
        if (DomainScope.contains(session.scope, host)) return
        session.userNavigationPending = true
        session.settled = false
    }

    @Command
    fun reload(invoke: Invoke) {
        onActiveSession(invoke) { reload(it) }
    }

    @Command
    fun dismissFailure(invoke: Invoke) {
        onActiveSession(invoke) { it.retryUrl = null }
    }

    /**
     * Loads the address that did not open when there is one: a view that never loaded it has
     * nothing to reload.
     */
    private fun reload(session: Session) {
        val url = session.retryUrl?.let(::webUrl)
        if (url == null) {
            session.view.reload()
            return
        }
        // `loadUrl` does not pass `shouldOverrideUrlLoading`, so its checks are made here.
        if (!focusGate.allows(url)) {
            sendPopupBlocked(url)
            return
        }
        if (
            session.askBeforeHttp &&
            url.scheme.equals("http", ignoreCase = true) &&
            session.allowedHttpUrl != url.toString()
        ) {
            sendHttpRequest(session.id, url.toString())
            return
        }
        session.settled = false
        session.userNavigationPending = true
        session.view.loadUrl(url.toString())
    }

    @Command
    fun stop(invoke: Invoke) {
        onActiveSession(invoke) {
            it.view.stopLoading()
            it.loading = false
            it.settled = true
            it.frame.isRefreshing = false
            sendState(it)
        }
    }

    /**
     * Posts a local notification for a hidden session. The system permission prompt appears the
     * first time one is due; if it is refused, notifications are silently skipped.
     */
    @Command
    fun notify(invoke: Invoke) {
        val args = invoke.parseArgs(NotifyArgs::class.java)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            ContextCompat.checkSelfPermission(activity, POST_NOTIFICATIONS) !=
            PackageManager.PERMISSION_GRANTED
        ) {
            requestPermissionForAlias("notifications", invoke, "notificationPermission")
            return
        }
        postNotification(args.session, args.title, args.body)
        invoke.resolve()
    }

    @PermissionCallback
    fun notificationPermission(invoke: Invoke) {
        val args = invoke.parseArgs(NotifyArgs::class.java)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            ContextCompat.checkSelfPermission(activity, POST_NOTIFICATIONS) !=
            PackageManager.PERMISSION_GRANTED
        ) {
            invoke.resolve()
            return
        }
        postNotification(args.session, args.title, args.body)
        invoke.resolve()
    }

    @Command
    fun setSitePermission(invoke: Invoke) {
        val args = invoke.parseArgs(SetSitePermissionArgs::class.java)
        activity.runOnUiThread {
            val site = DomainScope.registrableDomain(args.site)
            val key = "$site:${args.kind}"
            val allowed = args.allowed
            sessions.values.filter { it.profile == args.profile }.forEach { session ->
                if (allowed == null) session.permissionChoices.remove(key)
                else session.permissionChoices[key] = allowed
            }
            invoke.resolve()
        }
    }

    @Command
    fun setColorScheme(invoke: Invoke) {
        val args = invoke.parseArgs(SetColorSchemeArgs::class.java)
        colorScheme = args.scheme
        applyColorScheme()
        invoke.resolve()
    }

    /** Fetches a small PNG for the site's icon, as a `data:` URL, from the site itself. */
    @Command
    fun fetchFavicon(invoke: Invoke) {
        val args = invoke.parseArgs(FetchFaviconArgs::class.java)
        val url = webUrl(args.url)
        if (url == null) {
            invoke.reject("only http and https urls can be opened")
            return
        }
        worker.execute {
            val icon = FaviconFetcher.fetch(url)
            activity.runOnUiThread {
                val payload = JSObject()
                payload.put("dataUrl", icon ?: JSONObject.NULL)
                invoke.resolve(payload)
            }
        }
    }

    @Command
    fun printPage(invoke: Invoke) {
        activity.runOnUiThread {
            val session = activeSession()
            if (session == null || session.blocked) {
                invoke.reject("no printable page")
                return@runOnUiThread
            }
            val manager = activity.getSystemService(Context.PRINT_SERVICE) as? PrintManager
            if (manager == null) {
                invoke.reject("printing is unavailable")
                return@runOnUiThread
            }
            manager.print(
                session.view.title ?: "OpenMedia",
                session.view.createPrintDocumentAdapter(session.view.title ?: "OpenMedia"),
                PrintAttributes.Builder().build(),
            )
            invoke.resolve()
        }
    }
    /**
     * Swaps the rule lists on every open session. The visible page reloads under them now; hidden
     * ones reload when they are next shown.
     */
    private fun applyRuleLists(paths: List<String>) {
        if (paths == loadedRulePaths) return
        loadedRulePaths = paths
        worker.execute { if (paths.isEmpty()) rules.clear() else rules.load(paths) }
    }

    @Command
    fun setContentRuleLists(invoke: Invoke) {
        val args = invoke.parseArgs(SetContentRuleListsArgs::class.java)
        val paths = args.lists.map { it.path }
        loadedRulePaths = paths
        worker.execute {
            if (paths.isEmpty()) rules.clear() else rules.load(paths)
            activity.runOnUiThread {
                for (session in sessions.values) {
                    session.blocking = AdBlockSelection(args.enabled, args.disabledSites.toSet())
                    session.adBlockEnabled = session.blocking.enabledFor(session.scope)
                    installScripts(session, session.recipe)
                    reloadUnder(session)
                }
                invoke.resolve()
            }
        }
    }

    @Command
    fun setPageZoom(invoke: Invoke) {
        val args = invoke.parseArgs(SetPageZoomArgs::class.java)
        if (args.percent !in 50..300 || args.percent % 10 != 0) {
            invoke.reject("page zoom must be from 50% to 300% in 10% steps")
            return
        }
        activity.runOnUiThread {
            sessions[activeId]?.view?.settings?.textZoom = args.percent
            invoke.resolve()
        }
    }

    /**
     * Swaps the document-start script on every live session, for the pages each loads next, and
     * runs it on the page each shows now, so a switch changed in Settings shows at once and the
     * page keeps its place. Frames inside the page pick the new script up when they next load.
     */
    @Command
    fun setDocumentStartScript(invoke: Invoke) {
        val args = invoke.parseArgs(SetDocumentStartScriptArgs::class.java)
        val live = "document.querySelectorAll('style[data-openmedia]').forEach(function(s){s.remove()});" +
            (args.script ?: "")
        for (session in sessions.values) {
            installScripts(session, args.script)
            session.view.evaluateJavascript(live, null)
        }
        invoke.resolve()
    }

    /**
     * Closes one site for the day, or opens it again. Rust-only: the plugin registers no command
     * for it, so neither the shell nor a site view can reach it. The block is native: a shield
     * covers the page, the load stops, the media pauses and every navigation is refused.
     */
    @Command
    fun setBlocked(invoke: Invoke) {
        val args = invoke.parseArgs(SetBlockedArgs::class.java)
        val session = sessions[args.session]
        if (session == null) {
            if (args.blocked) rememberBlocked(args.session) else forgetBlocked(args.session)
            invoke.resolve()
            return
        }
        applyBlocked(args.blocked, session)
        invoke.resolve()
    }

    @Command
    fun setFocusGate(invoke: Invoke) {
        focusGate = parseSetFocusGateArgs(invoke.getArgs())
        invoke.resolve()
    }

    /**
     * Names the sites whose media may keep playing while hidden or in the background. Rust-only:
     * the plugin registers no command for it, so neither the shell nor a site view can reach it.
     */
    @Command
    fun setBackgroundMedia(invoke: Invoke) {
        val args = invoke.parseArgs(SetBackgroundMediaArgs::class.java)
        backgroundMediaSites = args.sites.toSet()
        // A page the reader paused keeps the service only while its site may still play on.
        val paused = pausedByControl
        if (paused != null && sessions[paused]?.scope !in backgroundMediaSites) pausedByControl = null
        refreshMedia()
        refreshMediaService()
        invoke.resolve()
    }

    /**
     * Names the sites whose videos may open in picture-in-picture. Rust-only, like
     * [setBackgroundMedia]. Android has no picture-in-picture for a page's video yet (the activity
     * would have to enter it), so the list is accepted and not acted on, and the shell does not
     * offer the switch there.
     */
    @Command
    fun setPictureInPicture(invoke: Invoke) {
        invoke.resolve()
    }

    /**
     * Names the sites whose pages are asked for as a desktop page. Rust-only: the plugin registers
     * no command for it, so neither the shell nor a site view can reach it. A page open on a site
     * whose choice changed reloads (a hidden one when it is shown again).
     */
    @Command
    fun setDesktopSites(invoke: Invoke) {
        val args = invoke.parseArgs(SetDesktopSitesArgs::class.java)
        activity.runOnUiThread {
            desktopSites = args.sites.toSet()
            for (session in sessions.values) {
                if (session.desktop != (session.scope in desktopSites)) {
                    applyDesktop(session, session.scope)
                    loadAgain(session)
                }
            }
            invoke.resolve()
        }
    }

    @Command
    fun writeWidgetSnapshot(invoke: Invoke) {
        runCatching {
            val json = parseWidgetSnapshotJson(invoke.getArgs())
            WidgetSnapshot.parse(json)
            val destination = java.io.File(activity.filesDir, SNAPSHOT_FILE)
            val temporary = java.io.File(activity.filesDir, "$SNAPSHOT_FILE.tmp")
            temporary.writeText(json)
            check(temporary.renameTo(destination))
            CollectorWidgetProvider.refresh(activity)
        }.onSuccess { invoke.resolve() }
            .onFailure { invoke.reject(it.message ?: "widget snapshot write failed") }
    }

    @Command
    fun scheduleBackgroundRefresh(invoke: Invoke) {
        runCatching {
            val args = parseBackgroundRefreshArgs(invoke.getArgs())
            BackgroundRefresh.apply(activity.applicationContext, args.minutes, args.dataDir)
        }.onSuccess { invoke.resolve() }
            .onFailure { invoke.reject(it.message ?: "could not schedule the background refresh") }
    }

    @Command
    fun canPinShortcut(invoke: Invoke) {
        invoke.resolve(
            JSObject().put(
                "supported",
                androidx.core.content.pm.ShortcutManagerCompat.isRequestPinShortcutSupported(activity),
            ),
        )
    }

    @Command
    fun pinShortcut(invoke: Invoke) {
        runCatching {
            val data = JSONObject(parsePinShortcutJson(invoke.getArgs()))
            val id = data.getString("id")
            val label = data.getString("label")
            val url = data.getString("url")
            val deepLink = data.getString("deepLink")
            require(Regex("^[A-Za-z0-9._~-]{1,128}$").matches(id))
            require(label.isNotBlank() && label.codePointCount(0, label.length) <= 80)
            require(deepLink == "openmedia://favorite/$id")
            val parsedUrl = Uri.parse(url)
            require(parsedUrl.scheme in listOf("http", "https") && !parsedUrl.host.isNullOrBlank())
            val icon = pinShortcutIcon(data)?.let { encoded ->
                require(encoded.startsWith("data:image/png;base64,"))
                val bytes = Base64.decode(encoded.substringAfter(','), Base64.DEFAULT)
                require(bytes.size <= 256 * 1024)
                val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
                BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
                require(bounds.outWidth in 1..512 && bounds.outHeight in 1..512)
                BitmapFactory.decodeByteArray(bytes, 0, bytes.size)
                    ?: error("could not decode favorite icon")
            } ?: run {
                val bitmap = Bitmap.createBitmap(192, 192, Bitmap.Config.ARGB_8888)
                val canvas = Canvas(bitmap)
                canvas.drawColor(Color.rgb(48, 96, 144))
                val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                    color = Color.WHITE
                    textAlign = Paint.Align.CENTER
                    textSize = 112f
                    typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
                }
                canvas.drawText(data.optString("fallback", label.take(1)).take(1), 96f, 134f, paint)
                bitmap
            }
            val shortcutIntent = Intent(activity, activity.javaClass).apply {
                action = Intent.ACTION_VIEW
                setData(Uri.parse(deepLink))
            }
            val shortcut = ShortcutInfoCompat.Builder(activity, "pin-favorite-$id")
                .setShortLabel(label)
                .setLongLabel(label)
                .setIcon(IconCompat.createWithAdaptiveBitmap(icon))
                .setIntent(shortcutIntent)
                .build()
            check(ShortcutManagerCompat.requestPinShortcut(activity, shortcut, null)) {
                "the launcher did not accept the pin request"
            }
        }.onSuccess { invoke.resolve() }
            .onFailure { invoke.reject(it.message ?: "could not pin favorite") }
    }

    /**
     * Lists the first saved favorites as launcher shortcuts. Each opens `openmedia://favorite/<id>`,
     * which only opens that favorite. Focus modes are not offered here: a launcher shortcut is an
     * intent any app can also send, so it could not be trusted to apply one.
     */
    @Command
    fun publishShortcuts(invoke: Invoke) {
        runCatching {
            ShortcutPublisher.publish(activity, invoke.getArgs().getString("json"))
        }.onSuccess { invoke.resolve() }
            .onFailure { invoke.reject(it.message ?: "could not publish shortcuts") }
    }

    /** Android has no note from a system intent to read; its shortcuts open a plain link. */
    @Command
    fun takePendingShortcut(invoke: Invoke) {
        invoke.resolve(JSObject().put("json", ""))
    }

    @Command
    fun widgetStateGet(invoke: Invoke) {
        runCatching {
            WidgetStateStore.get(activity, parseWidgetStateGetIds(invoke.getArgs()))
        }.onSuccess {
            invoke.resolve(JSObject().put("json", it))
        }.onFailure { invoke.reject(it.message ?: "could not read widget state") }
    }

    @Command
    fun widgetStateApply(invoke: Invoke) {
        runCatching {
            val args = parseWidgetStateApplyArgs(invoke.getArgs())
            WidgetStateStore.apply(activity, args)
        }.onSuccess {
            CollectorWidgetProvider.refresh(activity)
            invoke.resolve(JSObject().put("json", it))
        }.onFailure { invoke.reject(it.message ?: "could not apply widget state") }
    }

    @Command
    fun pinCollectorWidget(invoke: Invoke) {
        runCatching {
            val args = parsePinWidgetArgs(invoke.getArgs())
            val snapshot = WidgetSnapshot.parse(java.io.File(activity.filesDir, SNAPSHOT_FILE).readText())
            require(snapshot.widgets.any { it.collectorId == args.collectorId && it.widgetId == args.widgetId }) { "widget choice not found" }
            check(Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) { "unsupported" }
            val manager = AppWidgetManager.getInstance(activity)
            check(manager.isRequestPinAppWidgetSupported) { "unsupported" }
            activity.getSharedPreferences("collector-widgets", Context.MODE_PRIVATE).edit()
                .putString("pending.collector", args.collectorId).putString("pending.widget", args.widgetId).apply()
            val flags = PendingIntent.FLAG_UPDATE_CURRENT or
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_MUTABLE else PendingIntent.FLAG_IMMUTABLE
            val callback = PendingIntent.getBroadcast(activity, 0, Intent(activity, CollectorWidgetProvider::class.java).setAction("surf.openmedia.siteview.PIN_WIDGET"), flags)
            check(manager.requestPinAppWidget(ComponentName(activity, CollectorWidgetProvider::class.java), null, callback)) { "unsupported" }
        }.onSuccess { invoke.resolve() }
            .onFailure { invoke.reject(it.message ?: "unsupported") }
    }

    /**
     * What a page is asked for: Chrome's user agent without the phone and WebView tokens, and a
     * wide layout viewport. Turning it off puts the WebView's own user agent back.
     */
    private fun updateBlockingScope(session: Session, host: String) {
        val scope = DomainScope.registrableDomain(host)
        session.scope = scope
        val enabled = session.blocking.enabledFor(scope)
        if (session.adBlockEnabled == enabled) return
        session.adBlockEnabled = enabled
        installScripts(session, session.recipe)
    }

    private fun applyDesktop(session: Session, scope: String) {
        val wanted = scope in desktopSites
        if (wanted == session.desktop) return
        session.desktop = wanted
        val settings = session.view.settings
        settings.userAgentString =
            if (wanted) desktopUserAgent(WebSettings.getDefaultUserAgent(activity)) else null
        settings.useWideViewPort = wanted
        settings.loadWithOverviewMode = wanted
    }

    private fun desktopUserAgent(mobile: String): String =
        mobile
            .replace(Regex("\\(Linux; Android [^)]*\\)"), "(X11; Linux x86_64)")
            .replace(" Version/4.0", "")
            .replace(" Mobile", "")

    /** Opens the system share sheet for an address. Rust-only: no webview can raise it. */
    @Command
    fun share(invoke: Invoke) {
        val args = invoke.parseArgs(ShareArgs::class.java)
        if (webUrl(args.url) == null) {
            invoke.reject("only http and https addresses can be shared")
            return
        }
        val send = Intent(Intent.ACTION_SEND).apply {
            type = "text/plain"
            putExtra(Intent.EXTRA_TEXT, args.url)
            args.title?.let { putExtra(Intent.EXTRA_SUBJECT, it) }
        }
        activity.runOnUiThread {
            try {
                activity.startActivity(Intent.createChooser(send, null))
                invoke.resolve()
            } catch (error: Exception) {
                invoke.reject("the share sheet could not be opened")
            }
        }
    }

    /**
     * Writes the active page to `path` as a PNG. Full-page mode scrolls and stitches bounded
     * viewport draws; the page metrics and scrolling stay on the Rust-owned plugin path.
     */
    @Command
    fun capturePage(invoke: Invoke) {
        val args = invoke.parseArgs(CapturePageArgs::class.java)
        activity.runOnUiThread {
            val session = activeSession()
            if (session == null || session.blocked) {
                invoke.reject("no capturable page")
                return@runOnUiThread
            }
            val view = session.view
            if (view.width <= 0 || view.height <= 0) {
                invoke.reject("the page has no size yet")
                return@runOnUiThread
            }
            if (args.mode == "fullPage") {
                captureFullPage(view, args.path, invoke)
            } else {
                captureVisible(view, args.path, invoke)
            }
        }
    }

    private fun captureVisible(view: WebView, path: String, invoke: Invoke) {
        val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
        try {
            view.draw(Canvas(bitmap))
            writeCapture(bitmap, path)
            invoke.resolve(
                JSObject()
                    .put("width", bitmap.width)
                    .put("height", bitmap.height)
                    .put("expectedHeight", bitmap.height),
            )
        } catch (error: Exception) {
            invoke.reject("the page image could not be written")
        } finally {
            bitmap.recycle()
        }
    }

    private fun captureFullPage(view: WebView, path: String, invoke: Invoke) {
        view.evaluateJavascript(
            "({height:Math.max(document.documentElement.scrollHeight,document.body?.scrollHeight||0)," +
                "viewport:window.innerHeight,width:document.documentElement.clientWidth," +
                "dpr:window.devicePixelRatio,scrollY:window.scrollY})",
        ) { raw ->
            var output: Bitmap? = null
            try {
                val metrics = JSONObject(raw ?: error("page metrics are unavailable"))
                val height = metrics.getDouble("height")
                val viewport = metrics.getDouble("viewport")
                val cssWidth = metrics.getDouble("width")
                val dpr = metrics.getDouble("dpr")
                val originalScrollY = metrics.getDouble("scrollY")
                val pixelHeight = kotlin.math.ceil(height * dpr).toInt()
                require(
                    height.isFinite() && viewport.isFinite() && cssWidth.isFinite() &&
                        dpr.isFinite() && height > 0.0 && viewport > 0.0 &&
                        cssWidth > 0.0 && dpr > 0.0 && height <= 16_000.0 &&
                        pixelHeight <= 64_000 && view.width.toLong() * pixelHeight <= 64_000_000L,
                ) { "page-capture-too-large" }
                val target = Bitmap.createBitmap(view.width, pixelHeight, Bitmap.Config.ARGB_8888)
                output = target
                val canvas = Canvas(target)
                val maxScroll = (height - viewport).coerceAtLeast(0.0)
                val offsets = mutableListOf(0.0)
                var next = viewport
                while (next < maxScroll) {
                    offsets.add(next)
                    next += viewport
                }
                if (offsets.last() != maxScroll) offsets.add(maxScroll)
                var index = 0

                fun finish(message: String? = null) {
                    view.evaluateJavascript("window.scrollTo(0,$originalScrollY)") {
                        if (message == null) {
                            try {
                                writeCapture(target, path)
                                invoke.resolve(
                                    JSObject()
                                        .put("width", target.width)
                                        .put("height", target.height)
                                        .put("expectedHeight", target.height),
                                )
                            } catch (error: Exception) {
                                invoke.reject("the page image could not be written")
                            }
                        } else {
                            invoke.reject(message)
                        }
                        target.recycle()
                    }
                }

                fun captureNext() {
                    if (index == offsets.size) {
                        finish()
                        return
                    }
                    val offset = offsets[index++]
                    view.evaluateJavascript(
                        "window.scrollTo({top:$offset,behavior:'instant'});window.scrollY",
                    ) { actual ->
                        val actualScroll = actual?.trim('"')?.toDoubleOrNull()
                        if (actualScroll == null) {
                            finish("the page could not be scrolled for capture")
                            return@evaluateJavascript
                        }
                        view.postDelayed({
                            val strip = Bitmap.createBitmap(
                                view.width,
                                view.height,
                                Bitmap.Config.ARGB_8888,
                            )
                            try {
                                view.draw(Canvas(strip))
                                canvas.drawBitmap(
                                    strip,
                                    0f,
                                    (actualScroll * dpr).toFloat(),
                                    null,
                                )
                            } catch (error: Exception) {
                                finish("the page could not be captured")
                                return@postDelayed
                            } finally {
                                strip.recycle()
                            }
                            captureNext()
                        }, 100)
                    }
                }

                captureNext()
            } catch (error: Exception) {
                val scrollY = runCatching { JSONObject(raw ?: "{}").getDouble("scrollY") }.getOrNull()
                if (scrollY == null) {
                    invoke.reject(error.message ?: "the page could not be captured")
                } else {
                    view.evaluateJavascript("window.scrollTo(0,$scrollY)") {
                        invoke.reject(error.message ?: "the page could not be captured")
                    }
                }
                output?.recycle()
            }
        }
    }

    private fun writeCapture(bitmap: Bitmap, path: String) {
        FileOutputStream(path).use { out ->
            if (!bitmap.compress(Bitmap.CompressFormat.PNG, 100, out)) {
                throw IOException("the page image could not be encoded")
            }
        }
    }

    /** Opens the system share sheet and resolves after it closes so Rust can remove the temp file. */
    @Command
    fun shareFile(invoke: Invoke) {
        val args = invoke.parseArgs(ShareFileArgs::class.java)
        activity.runOnUiThread {
            val owner = activity as? ComponentActivity
            if (owner == null || pendingShareFileInvoke != null) {
                invoke.reject("the share sheet could not be opened")
                return@runOnUiThread
            }
            try {
                val uri = FileProvider.getUriForFile(
                    activity,
                    "${activity.packageName}.fileprovider",
                    File(args.path),
                )
                val send = Intent(Intent.ACTION_SEND).apply {
                    type = MimeTypeMap.getSingleton()
                        .getMimeTypeFromExtension(File(args.path).extension.lowercase())
                        ?: "application/octet-stream"
                    putExtra(Intent.EXTRA_STREAM, uri)
                    clipData = ClipData.newRawUri(null, uri)
                    addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                }
                val launcher = shareFileLauncher ?: owner.activityResultRegistry.register(
                    SHARE_FILE_KEY,
                    ActivityResultContracts.StartActivityForResult(),
                ) {
                    pendingShareFileInvoke?.resolve()
                    pendingShareFileInvoke = null
                }.also { shareFileLauncher = it }
                pendingShareFileInvoke = invoke
                launcher.launch(Intent.createChooser(send, null))
            } catch (error: Exception) {
                pendingShareFileInvoke = null
                invoke.reject("the share sheet could not be opened")
            }
        }
    }

    /**
     * Opens the file at `path` in the app the system picks for its type, through the app's file
     * provider. Rust-only: no Tauri command or permission exposes it. Rejects when no app handles
     * the type, so the caller can say so.
     */
    @Command
    fun openFile(invoke: Invoke) {
        val args = invoke.parseArgs(ShareFileArgs::class.java)
        activity.runOnUiThread {
            try {
                val file = File(args.path)
                val uri = FileProvider.getUriForFile(
                    activity,
                    "${activity.packageName}.fileprovider",
                    file,
                )
                val type = MimeTypeMap.getSingleton()
                    .getMimeTypeFromExtension(file.extension.lowercase())
                    ?: "application/octet-stream"
                val view = Intent(Intent.ACTION_VIEW).apply {
                    setDataAndType(uri, type)
                    addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                }
                activity.startActivity(view)
                invoke.resolve()
            } catch (error: ActivityNotFoundException) {
                invoke.reject("no app can open this file")
            } catch (error: Exception) {
                invoke.reject("the file could not be opened")
            }
        }
    }

    /**
     * Erases one site's cookies (HttpOnly included), storage and network cache from the active
     * page's profile, then reloads the page. Rust-only: no webview can call it. WebView applies the
     * erase to the site's registrable domain and every host under it.
     */
    @Command
    fun clearSiteData(invoke: Invoke) {
        val args = invoke.parseArgs(ClearSiteDataArgs::class.java)
        activity.runOnUiThread {
            val session = activeSession()
            if (session == null) {
                invoke.reject("no site view is open")
                return@runOnUiThread
            }
            if (!WebViewFeature.isFeatureSupported(WebViewFeature.DELETE_BROWSING_DATA)) {
                invoke.reject("site data cannot be erased in this WebView")
                return@runOnUiThread
            }
            val stores = args.stores.ifEmpty { listOf(session.store) }.distinct()
            fun clear(index: Int) {
                if (index == stores.size) {
                    if (!session.blocked) reload(session)
                    invoke.resolve()
                    return
                }
                try {
                    val profile = ProfileStore.getInstance().getProfile(stores[index])
                    if (profile == null) {
                        clear(index + 1)
                        return
                    }
                    WebStorageCompat.deleteBrowsingDataForSite(profile.webStorage, args.site) {
                        clear(index + 1)
                    }
                } catch (_: IllegalArgumentException) {
                    invoke.reject("the site could not be read as a domain")
                } catch (_: Exception) {
                    invoke.reject("site data could not be erased")
                }
            }
            clear(0)
        }
    }

    /**
     * Erases all cookies and WebStorage in one profile. Rust closes that profile's sessions first;
     * no webview can invoke this method.
     */
    @Command
    fun forgetProfileData(invoke: Invoke) {
        val args = invoke.parseArgs(ForgetProfileDataArgs::class.java)
        activity.runOnUiThread {
            if (!WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)) {
                invoke.reject("profile data stores are unavailable")
                return@runOnUiThread
            }
            val storeNames = (listOf(args.profile) + args.stores).distinct()
            fun erase(index: Int) {
                if (index == storeNames.size) {
                    invoke.resolve()
                    return
                }
                try {
                    val name = storeNames[index]
                    val profile = ProfileStore.getInstance().getProfile(name)
                    if (profile == null) {
                        erase(index + 1)
                        return
                    }
                    profile.cookieManager.removeAllCookies {
                        try {
                            profile.cookieManager.flush()
                            profile.webStorage.deleteAllData()
                            val cacheView = WebView(activity)
                            try {
                                WebViewCompat.setProfile(cacheView, name)
                                cacheView.clearCache(true)
                            } finally {
                                cacheView.destroy()
                            }
                            erase(index + 1)
                        } catch (_: Exception) {
                            invoke.reject("profile data could not be erased")
                        }
                    }
                } catch (_: Exception) {
                    invoke.reject("profile data could not be erased")
                }
            }
            erase(0)
        }
    }

    /**
     * Erases a deleted profile's whole data store. Rust-only: no webview can call it. The System
     * WebView refuses while a view of the profile is alive, so Rust tries again at the next launch.
     * A profile that was never made (or a WebView without profiles) has nothing to erase.
     */
    @Command
    fun removeProfile(invoke: Invoke) {
        val args = invoke.parseArgs(RemoveProfileArgs::class.java)
        activity.runOnUiThread {
            if (sessions.values.any { it.profile == args.profile }) {
                invoke.reject("a page of the profile is still open")
                return@runOnUiThread
            }
            if (!WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)) {
                invoke.resolve()
                return@runOnUiThread
            }
            try {
                // Not getProfile first: it loads the profile, and deleteProfile throws for one that is
                // loaded. False only means the profile is already gone.
                ProfileStore.getInstance().deleteProfile(args.profile)
                invoke.resolve()
            } catch (error: Exception) {
                invoke.reject("the profile could not be erased: ${error.message}")
            }
        }
    }
    @Command
    fun removeStore(invoke: Invoke) {
        val args = invoke.parseArgs(RemoveStoreArgs::class.java)
        activity.runOnUiThread {
            if (sessions.values.any { it.profile == args.profile && it.store == args.store }) {
                invoke.reject("a page of the favorite store is still open")
                return@runOnUiThread
            }
            if (!WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)) {
                invoke.resolve()
                return@runOnUiThread
            }
            try {
                // Not getProfile first: it loads the profile, and deleteProfile throws for one that is
                // loaded. False only means the profile is already gone.
                ProfileStore.getInstance().deleteProfile(args.store)
                invoke.resolve()
            } catch (error: Exception) {
                invoke.reject("the favorite store could not be erased: ${error.message}")
            }
        }
    }

    /**
     * Shows the system file picker for a page's `<input type=file>` and hands the answer back.
     * A newer request cancels the one still waiting. Returns false when this activity cannot host
     * the picker, which leaves the input doing nothing, as before.
     */
    private fun showFileChooser(
        callback: ValueCallback<Array<Uri>>,
        params: WebChromeClient.FileChooserParams,
    ): Boolean {
        val owner = activity as? ComponentActivity ?: return false
        fileChooserCallback?.onReceiveValue(null)
        fileChooserCallback = callback
        val launcher = fileChooserLauncher ?: owner.activityResultRegistry.register(
            FILE_CHOOSER_KEY,
            ActivityResultContracts.StartActivityForResult(),
        ) { result ->
            val waiting = fileChooserCallback
            fileChooserCallback = null
            waiting?.onReceiveValue(
                WebChromeClient.FileChooserParams.parseResult(result.resultCode, result.data),
            )
        }.also { fileChooserLauncher = it }
        try {
            launcher.launch(params.createIntent())
        } catch (error: Exception) {
            fileChooserCallback = null
            callback.onReceiveValue(null)
        }
        return true
    }

    /**
     * Pauses the media of every page that is out of sight, unless its site may play on, and resumes
     * what was paused when the page is shown again. A closed page is left to [applyBlocked].
     */
    private fun refreshMedia() {
        updateKeepScreenOn()
        for (session in sessions.values) {
            if (session.blocked) continue
            val shown = appForeground && !covered && session.id == activeId
            val pause = !shown && session.scope !in backgroundMediaSites
            // With the app in the background the view itself is paused as well, for what the
            // script misses. A paused view may not run the script, so the script is dispatched
            // first and the view pause is scheduled apart from it, waiting only for the frames'
            // moment: a page busy enough to drop the script must not leave its iframe media
            // playing in the background. The view is always resumed before the script that
            // plays again.
            val pauseView = pause && !appForeground
            if (!pauseView) setViewPaused(session, false)
            if (pause == session.mediaPaused) {
                if (pauseView) setViewPaused(session, true)
                continue
            }
            session.mediaPaused = pause
            session.view.evaluateJavascript(if (pause) PAUSE_MEDIA_SCRIPT else RESUME_MEDIA_SCRIPT, null)
            if (pauseView) scheduleViewPause(session)
        }
        signInWindow?.let { if (appForeground) it.onResume() else it.onPause() }
    }

    private fun setViewPaused(session: Session, paused: Boolean) {
        if (paused == session.viewPaused) return
        session.viewPaused = paused
        if (paused) session.view.onPause() else session.view.onResume()
    }

    /**
     * Pauses the session's view a moment after the pause script was dispatched, so the frames
     * have had their chance to receive the hold message first. The pause waits for no answer
     * from the page: one busy enough to drop the script must not keep playing in the background.
     */
    private fun scheduleViewPause(session: Session) {
        session.view.postDelayed({
            if (!session.disposed && session.mediaPaused && !appForeground) setViewPaused(session, true)
        }, FRAME_HOLD_SETTLE_MS)
    }

    /**
     * Runs the pause script again on a page out of sight whose media is held. The hold is not a
     * one-shot: media the page starts later (the feed's next video, a playlist, a fresh document
     * after a reload) is paused the same way. The script holds only what is not held yet, so the
     * resume still plays exactly what was held.
     */
    private fun repauseHeldMedia(session: Session) {
        if (!session.mediaPaused || session.blocked || session.disposed) return
        session.view.evaluateJavascript(PAUSE_MEDIA_SCRIPT, null)
    }

    override fun onPause() {
        appForeground = false
        // A page's full screen does not survive the activity going to the background: the video
        // comes back zoomed over the shell with the app unresponsive. Leave it before pausing.
        hideFullScreen()
        refreshMedia()
        tellPagesAway(true)
        // Started here, while the app is still allowed to: Android 12 refuses a foreground
        // service begun from the background.
        refreshMediaService()
        saveCookies()
    }

    /**
     * Chromium writes cookies up to 30 seconds late, and the system may end the app at any moment
     * once it is left: a sign-in made just before would be lost.
     */
    private fun saveCookies() {
        val stores = synchronized(sessions) { sessions.values.map { it.store }.distinct() }
        for (store in stores) {
            ProfileStore.getInstance().getProfile(store)?.cookieManager?.flush()
        }
    }

    override fun onResume() {
        appForeground = true
        refreshMedia()
        tellPagesAway(false)
        releaseControlHold()
        // In the foreground the activity itself keeps the process alive.
        stopMediaService()
    }

    /**
     * Tells every page whether the app is away, the way the iOS plugin does. While it is, a
     * page's feed player must not restart a video the lock screen or a system window paused;
     * coming back clears the word and wakes them. A closed page is frozen and needs none of it.
     */
    private fun tellPagesAway(away: Boolean) {
        val script = if (away) AWAY_SCRIPT else RESUME_AWAY_SCRIPT
        for (session in sessions.values) {
            if (session.blocked) continue
            session.view.evaluateJavascript(script, null)
        }
    }

    /**
     * Keeps the background media service in step with what is audible and with what the reader
     * paused from the system's control. The service is for a page whose site may keep playing,
     * that is audible or paused by that control, while the app is away — but it is started the
     * moment such a page becomes audible, even in the foreground, because Android 12 forbids
     * starting one from the background, so the activity's pause then only has to keep it
     * running. It is stopped when the app is back ([onResume]) and when the last page closes.
     */
    private fun refreshMediaService() {
        val pages = sessions.values.map {
            MediaServicePage(it.id, it.scope, it.playing, it.blocked, it.id == pausedByControl)
        }
        mediaServicePage(appForeground, backgroundMediaSites, pages)?.let {
            startMediaService(it)
            return
        }
        // Nothing the service is for is with the app away; a page that became audible in the
        // foreground still starts it early, for the pause that follows.
        mediaServicePage(false, backgroundMediaSites, pages)?.let { startMediaService(it) }
            ?: stopMediaService()
    }

    private fun startMediaService(page: MediaServicePage) {
        if (page.session == mediaServiceSession && page.pausedByControl == mediaServicePaused) return
        val session = sessions[page.session] ?: return
        mediaServiceSession = page.session
        mediaServicePaused = page.pausedByControl
        val intent = Intent(activity, MediaPlaybackService::class.java)
            .putExtra(MediaPlaybackService.EXTRA_SESSION, page.session)
            .putExtra(MediaPlaybackService.EXTRA_TITLE, session.view.title ?: page.scope)
            .putExtra(MediaPlaybackService.EXTRA_PAUSED, page.pausedByControl)
        try {
            ContextCompat.startForegroundService(activity, intent)
        } catch (error: Exception) {
            // Android 12 refuses a foreground service begun from the background and a vendor
            // may refuse one at all: the page then plays on as it does today.
            mediaServiceSession = null
            mediaServicePaused = false
        }
    }

    private fun stopMediaService() {
        if (mediaServiceSession == null) return
        mediaServiceSession = null
        mediaServicePaused = false
        activity.stopService(Intent(activity, MediaPlaybackService::class.java))
    }

    /**
     * Plays or pauses the media of the page the system's control named, with the same scripts
     * the hold uses. A pause makes the page the service's own — its control turns into Play —
     * until the probe sees the page really playing again; a play then hands the page back.
     */
    private fun controlBackgroundMedia(id: String, play: Boolean) {
        val session = sessions[id] ?: return
        if (session.blocked) return
        pausedByControl = if (play) pausedByControl else id
        session.view.evaluateJavascript(if (play) RESUME_MEDIA_SCRIPT else PAUSE_MEDIA_SCRIPT, null)
        refreshMediaService()
    }

    /**
     * Coming back to the app after the reader paused a page from the system's control: the
     * pause keeps standing, but the hold it made does not, or the feed player and the video
     * controls would stay off for good. The word that the app is back went out first, so the
     * feed player's wake-up ran with the hold still up and did not restart the video.
     */
    private fun releaseControlHold() {
        val id = pausedByControl ?: return
        pausedByControl = null
        sessions[id]?.let {
            if (!it.blocked) it.view.evaluateJavascript(CLEAR_HOLD_SCRIPT, null)
        }
    }

    /**
     * Asks the device owner to prove they are present: a biometric or the device credential.
     * Resolves `authenticated: false` when the person cancels, and rejects only when the check
     * cannot run at all.
     */
    @Command
    fun authenticate(invoke: Invoke) {
        val args = invoke.parseArgs(AuthenticateArgs::class.java)
        val fragment = activity as? FragmentActivity
        if (fragment == null) {
            invoke.reject("this device cannot check who is holding it")
            return
        }
        val authenticators = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            BiometricManager.Authenticators.BIOMETRIC_WEAK or
                BiometricManager.Authenticators.DEVICE_CREDENTIAL
        } else {
            BiometricManager.Authenticators.BIOMETRIC_WEAK
        }
        val prompt = BiometricPrompt(
            fragment,
            ContextCompat.getMainExecutor(activity),
            object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                    resolveAuthenticated(invoke, true)
                }

                override fun onAuthenticationError(errorCode: Int, errString: CharSequence) {
                    // From Android 11 a PIN is enough, so the system's "no fingerprints" misleads.
                    val noScreenLock = Build.VERSION.SDK_INT >= Build.VERSION_CODES.R &&
                        (errorCode == BiometricPrompt.ERROR_NO_BIOMETRICS ||
                            errorCode == BiometricPrompt.ERROR_NO_DEVICE_CREDENTIAL)
                    val unavailable = errorCode == BiometricPrompt.ERROR_NO_BIOMETRICS ||
                        errorCode == BiometricPrompt.ERROR_HW_NOT_PRESENT ||
                        errorCode == BiometricPrompt.ERROR_HW_UNAVAILABLE ||
                        errorCode == BiometricPrompt.ERROR_NO_DEVICE_CREDENTIAL ||
                        errorCode == BiometricPrompt.ERROR_SECURITY_UPDATE_REQUIRED
                    if (noScreenLock) {
                        invoke.reject("no-screen-lock")
                    } else if (unavailable) {
                        invoke.reject(errString.toString())
                    } else {
                        resolveAuthenticated(invoke, false)
                    }
                }
            },
        )
        val builder = BiometricPrompt.PromptInfo.Builder()
            .setTitle(args.reason)
            .setAllowedAuthenticators(authenticators)
        // Without device credentials (before Android 11) the prompt needs a negative button.
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) builder.setNegativeButtonText(activity.getString(android.R.string.cancel))
        val info = builder.build()
        try {
            prompt.authenticate(info)
        } catch (error: Exception) {
            invoke.reject(error.message ?: "this device cannot check who is holding it")
        }
    }

    /**
     * Which biometric this device has, for the shell's icon. Android does not say whether a
     * biometric is a face or a finger, so this is always a fingerprint. Rust-only: no Tauri
     * command or permission exposes it.
     */
    @Command
    fun biometryKind(invoke: Invoke) {
        val payload = JSObject()
        payload.put("kind", "fingerprint")
        invoke.resolve(payload)
    }

    /**
     * Runs a Rust-supplied script in the active session's main frame and resolves with its JSON
     * text. Rust-only: no Tauri command or permission exposes it.
     */
    @Command
    fun evaluate(invoke: Invoke) {
        val args = invoke.parseArgs(EvaluateArgs::class.java)
        val session = activeSession()
        if (session == null || session.blocked) {
            invoke.reject("no site view is open")
            return
        }
        var finished = false
        fun finish(block: () -> Unit) {
            if (finished) return
            finished = true
            block()
        }
        val timeout = Runnable { finish { invoke.reject("the page did not answer in time") } }
        activity.window.decorView.postDelayed(timeout, EVALUATE_TIMEOUT_MS)
        session.view.evaluateJavascript(args.script) { value ->
            activity.runOnUiThread {
                activity.window.decorView.removeCallbacks(timeout)
                finish {
                    if (value == null || value == "null") {
                        invoke.reject("the script returned no value")
                        return@finish
                    }
                    val text = runCatching { JSONArray("[$value]").getString(0) }.getOrNull()
                    if (text == null) {
                        invoke.reject("the script returned no value")
                        return@finish
                    }
                    if (text.toByteArray(Charsets.UTF_8).size > EVALUATE_MAX_BYTES) {
                        invoke.reject("the script result is too large")
                        return@finish
                    }
                    val payload = JSObject()
                    payload.put("json", text)
                    invoke.resolve(payload)
                }
            }
        }
    }


    @Command
    fun openBackground(invoke: Invoke) {
        val args = invoke.parseArgs(BackgroundArgs::class.java)
        val uri = Uri.parse(args.url)
        if (uri.scheme != "https" || args.timeoutMs !in 1_000..30_000) {
            invoke.reject("invalid background collector request")
            return
        }
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)) {
            invoke.reject(OUTDATED_WEBVIEW)
            return
        }
        if (backgroundViews.isNotEmpty()) {
            invoke.reject("a background collector is already running")
            return
        }
        val view = WebView(activity)
        try {
            ProfileStore.getInstance().getOrCreateProfile(args.profile)
            WebViewCompat.setProfile(view, args.profile)
        } catch (_: Exception) {
            view.destroy()
            invoke.reject("the site profile could not be opened")
            return
        }
        view.settings.javaScriptEnabled = true
        view.settings.domStorageEnabled = true
        view.settings.javaScriptCanOpenWindowsAutomatically = false
        view.settings.setSupportMultipleWindows(false)
        if (DomainScope.registrableDomain(uri.host) in desktopSites) {
            view.settings.userAgentString = desktopUserAgent(WebSettings.getDefaultUserAgent(activity))
            view.settings.useWideViewPort = true
            view.settings.loadWithOverviewMode = true
        }
        view.webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(webView: WebView, request: WebResourceRequest): Boolean =
                !request.url.scheme.equals("https", ignoreCase = true)
        }
        view.alpha = 0f
        view.isClickable = false
        backgroundViews[args.session] = view
        (pageLayer ?: activity.window.decorView as? ViewGroup)?.addView(
            view,
            ViewGroup.LayoutParams(1, 1),
        )
        view.loadUrl(args.url)
        invoke.resolve()
    }

    @Command
    fun evaluateIn(invoke: Invoke) {
        val args = invoke.parseArgs(BackgroundEvaluateArgs::class.java)
        val view = backgroundViews[args.session] ?: sessions[args.session]?.view
        if (view == null) {
            invoke.reject("unknown site view")
            return
        }
        view.evaluateJavascript(args.script) { value ->
            val text = runCatching { JSONArray("[$value]").getString(0) }.getOrNull()
            if (text == null || text.toByteArray(Charsets.UTF_8).size > EVALUATE_MAX_BYTES) {
                invoke.reject("the background page could not be evaluated")
            } else {
                val payload = JSObject()
                payload.put("json", text)
                invoke.resolve(payload)
            }
        }
    }

    @Command
    fun closeBackground(invoke: Invoke) {
        val args = invoke.parseArgs(SessionArgs::class.java)
        backgroundViews.remove(args.session)?.let { view ->
            (view.parent as? ViewGroup)?.removeView(view)
            view.stopLoading()
            view.removeAllViews()
            view.destroy()
        }
        invoke.resolve()
    }

    /**
     * Resolves with the color the active session's WebView shows at a point of its viewport, as
     * `{hex}`: the view is drawn into a one-pixel software bitmap shifted to the point (not
     * `PixelCopy`, which needs the window region and a handler round trip), so images, gradients
     * and text read as well as backgrounds do. Rust-only: no Tauri command or permission exposes it.
     */
    @Command
    fun sampleColor(invoke: Invoke) {
        val args = invoke.parseArgs(SampleColorArgs::class.java)
        val session = activeSession()
        if (session == null || session.blocked) {
            invoke.reject("no site view is open")
            return
        }
        val view = session.view
        activity.runOnUiThread {
            if (!args.x.isFinite() || !args.y.isFinite() || view.width < 1 || view.height < 1) {
                invoke.reject("the point is outside the site view")
                return@runOnUiThread
            }
            val density = view.resources.displayMetrics.density
            val px = (args.x * density).toInt().coerceIn(0, view.width - 1)
            val py = (args.y * density).toInt().coerceIn(0, view.height - 1)
            val bitmap = Bitmap.createBitmap(1, 1, Bitmap.Config.ARGB_8888)
            try {
                bitmap.eraseColor(Color.WHITE)
                val canvas = Canvas(bitmap)
                canvas.translate(-px.toFloat(), -py.toFloat())
                view.draw(canvas)
                val payload = JSObject()
                payload.put("hex", String.format("#%06x", bitmap.getPixel(0, 0) and 0xFFFFFF))
                invoke.resolve(payload)
            } catch (e: RuntimeException) {
                invoke.reject("the pixel could not be read")
            } finally {
                bitmap.recycle()
            }
        }
    }

    /**
     * The OS secret store. Rust-only: the plugin registers no command for it, so neither the
     * shell nor a site view can reach a stored key.
     */
    @Command
    fun secretOp(invoke: Invoke) {
        val args = invoke.parseArgs(SecretArgs::class.java)
        try {
            val value = when (args.op) {
                "set" -> {
                    AndroidSecrets.set(activity, args.id, args.value ?: "")
                    null
                }
                "get" -> AndroidSecrets.get(activity, args.id)
                "delete" -> {
                    AndroidSecrets.delete(activity, args.id)
                    null
                }
                else -> {
                    invoke.reject("unknown secret operation")
                    return
                }
            }
            val payload = JSObject()
            payload.put("value", value ?: JSONObject.NULL)
            invoke.resolve(payload)
        } catch (error: Exception) {
            invoke.reject(error.message ?: "the secret store failed")
        }
    }

    // MARK: Sessions

    /** Makes `session` the one visible page. The others stay alive underneath, hidden. */
    private fun show(session: Session) {
        // A sign-in window belongs to the page that opened it; another page takes the screen.
        if (activeId != session.id) javaScriptDialog?.cancel()
        if (signInOwner != null && signInOwner != session.id) closeSignInWindow()
        for (other in sessions.values) {
            if (other === session) continue
            other.frame.visibility = View.GONE
            other.shield?.visibility = View.GONE
            other.cover?.place(inFront = false, painted = other.painted)
        }
        session.frame.visibility = View.VISIBLE
        session.shield?.visibility = View.VISIBLE
        activeId = session.id
        placeCover(session)
        refreshMedia()
        if (session.needsReload && !session.blocked) {
            session.needsReload = false
            reload(session)
        }
        sendState(session)
    }

    private fun dispose(session: Session) {
        session.disposed = true
        if (pausedByControl == session.id) pausedByControl = null
        if (signInOwner == session.id) closeSignInWindow()
        removeShield(session)
        session.cover?.let { pageLayer?.removeView(it.view) }
        session.cover = null
        session.scriptHandler?.remove()
        session.paintHandler?.remove()
        session.scriptHandler = null
        session.paintHandler = null
        session.view.stopLoading()
        session.frame.removeView(session.view)
        pageLayer?.removeView(session.frame)
        session.view.destroy()
        sessions.remove(session.id)
        if (activeId == session.id) activeId = null
        updateKeepScreenOn()
        refreshMediaService()
    }

    private fun activeSession(): Session? = activeId?.let { sessions[it] }

    private fun onActiveSession(invoke: Invoke, action: (Session) -> Unit) {
        val session = activeSession()
        if (session == null) {
            invoke.reject("no site view is open")
            return
        }
        if (session.blocked) {
            // A closed page is frozen: the request is answered, but the page does not move.
            invoke.resolve()
            return
        }
        action(session)
        invoke.resolve()
    }

    /**
     * Loads the page's address as a new navigation, so the site's desktop or mobile choice starts
     * from a fresh layout: a reload keeps the zoom the other layout settled on.
     */
    private fun loadAgain(session: Session) {
        val url = session.view.url
        if (url == null || session.id != activeId || session.blocked) {
            reloadUnder(session)
        } else {
            session.view.loadUrl(url)
        }
    }

    private fun reloadUnder(session: Session) {
        if (session.id == activeId && !session.blocked) {
            reload(session)
        } else {
            session.needsReload = true
        }
    }

    // MARK: Blocking

    private fun applyBlocked(blocked: Boolean, session: Session) {
        if (blocked && pausedByControl == session.id) pausedByControl = null
        if (blocked) {
            rememberBlocked(session.id)
            session.blocked = true
            session.view.stopLoading()
            // The closest Android has to suspending every media playback: the page's timers and
            // animations stop, so nothing plays and nothing loads.
            session.view.onPause()
            session.frame.isRefreshing = false
            session.frame.isEnabled = false
            installShield(session)
            reveal(session)
        } else {
            forgetBlocked(session.id)
            session.blocked = false
            removeShield(session)
            session.view.onResume()
            session.frame.isEnabled = true
            if (session.view.url == null) session.needsReload = true
            if (session.id == activeId && session.needsReload) show(session)
            refreshMedia()
        }
        refreshMediaService()
    }

    /** Covers a closed page with a native shield that takes every touch and says why. */
    private fun installShield(session: Session) {
        if (session.shield != null) return
        val layer = pageLayer ?: return
        val shield = TextView(activity)
        shield.text = SHIELD_MESSAGE
        shield.gravity = Gravity.CENTER
        shield.setTextColor(Color.WHITE)
        shield.setBackgroundColor(Color.parseColor("#E60B1220"))
        shield.setPadding(48, 48, 48, 48)
        shield.isClickable = true
        shield.visibility = if (session.id == activeId) View.VISIBLE else View.GONE
        layer.addView(shield)
        session.shield = shield
    }

    private fun removeShield(session: Session) {
        val shield = session.shield ?: return
        pageLayer?.removeView(shield)
        session.shield = null
    }

    private fun rememberBlocked(id: String) {
        if (!blockedSessions.contains(id)) blockedSessions.add(id)
        while (blockedSessions.size > MAX_REMEMBERED_BLOCKED) blockedSessions.removeAt(0)
    }

    private fun forgetBlocked(id: String) {
        blockedSessions.removeAll { it == id }
    }

    private fun isBlocked(id: String): Boolean = blockedSessions.contains(id)

    // MARK: WebView setup

    private fun configure(view: WebView) {
        view.setDownloadListener { url, _, _, _, _ ->
            val session = sessionOf(view) ?: return@setDownloadListener
            val payload = JSObject()
            payload.put("type", "downloadRequested")
            payload.put("session", session.id)
            // A `blob:` or `data:` address holds the file itself; its scheme says enough.
            val web = url.startsWith("http://", true) || url.startsWith("https://", true)
            payload.put("url", if (web) url else url.substringBefore(':') + ":")
            payload.put("pageUrl", session.topUrl)
            payload.put("pageTitle", view.title ?: JSONObject.NULL)
            events?.send(payload)
        }

        view.settings.javaScriptEnabled = true
        view.settings.domStorageEnabled = true
        view.settings.mediaPlaybackRequiresUserGesture = false
        view.settings.javaScriptCanOpenWindowsAutomatically = true
        // A window the page opens is ours to make; without this the page's `window.open` would
        // navigate the page itself.
        view.settings.setSupportMultipleWindows(true)
        view.setBackgroundColor(Color.TRANSPARENT)
        view.overScrollMode = View.OVER_SCROLL_NEVER
        view.isClickable = true
        view.webChromeClient = object : WebChromeClient() {
            override fun onProgressChanged(view: WebView, newProgress: Int) {
                sessionOf(view)?.let { session ->
                    session.progress = newProgress / 100.0
                    sendState(session)
                }
            }

            override fun onJsAlert(view: WebView, url: String, message: String, result: JsResult): Boolean {
                showJavaScriptDialog(view, message, null, cancelable = false) { accepted ->
                    if (accepted) result.confirm() else result.cancel()
                }
                return true
            }

            override fun onJsConfirm(view: WebView, url: String, message: String, result: JsResult): Boolean {
                showJavaScriptDialog(view, message, null) { accepted ->
                    if (accepted) result.confirm() else result.cancel()
                }
                return true
            }

            override fun onJsPrompt(
                view: WebView,
                url: String,
                message: String,
                defaultValue: String,
                result: JsPromptResult,
            ): Boolean {
                showJavaScriptDialog(view, message, defaultValue) { accepted, value ->
                    if (accepted) result.confirm(value) else result.cancel()
                }
                return true
            }

            override fun onPermissionRequest(request: PermissionRequest) {
                val session = sessionOf(view)
                val host = Uri.parse(request.origin.toString()).host
                val resources = supportedPermissionResources(request.resources)
                val site = host?.let(DomainScope::registrableDomain)
                val kinds = resources.mapNotNull { resource ->
                    when (resource) {
                        PermissionRequest.RESOURCE_VIDEO_CAPTURE -> "camera"
                        PermissionRequest.RESOURCE_AUDIO_CAPTURE -> "microphone"
                        else -> null
                    }
                }.distinct()
                if (session == null || site == null || kinds.isEmpty()) {
                    request.deny()
                    return
                }
                requestSitePermissions(session, site, host, kinds) { allowed ->
                    if (allowed && session.id == activeId && !session.blocked) {
                        request.grant(resources)
                    } else {
                        request.deny()
                    }
                }
            }

            override fun onGeolocationPermissionsShowPrompt(
                origin: String,
                callback: GeolocationPermissions.Callback,
            ) {
                val session = sessionOf(view)
                val host = Uri.parse(origin).host
                val site = host?.let(DomainScope::registrableDomain)
                if (session == null || site == null) {
                    callback.invoke(origin, false, false)
                    return
                }
                requestSitePermissions(session, site, host, listOf("location")) { allowed ->
                    callback.invoke(origin, allowed && session.id == activeId && !session.blocked, false)
                }
            }
            override fun onCreateWindow(
                view: WebView,
                isDialog: Boolean,
                isUserGesture: Boolean,
                resultMsg: Message,
            ): Boolean {
                val session = sessionOf(view) ?: return false
                if (session.blocked) return false
                // A window nobody tapped for is a popunder; a sign-in always follows a tap.
                if (blockPopups && !isUserGesture) return false
                return openSignInWindow(session, resultMsg)
            }

            override fun onCloseWindow(window: WebView) {
                if (window === signInWindow) closeSignInWindow()
            }

            override fun onShowCustomView(content: View, callback: CustomViewCallback) {
                showFullScreen(content, callback)
            }

            override fun onHideCustomView() {
                hideFullScreen()
            }

            override fun onShowFileChooser(
                webView: WebView,
                callback: ValueCallback<Array<Uri>>,
                params: FileChooserParams,
            ): Boolean {
                val session = sessionOf(webView) ?: return false
                if (session.blocked) return false
                return showFileChooser(callback, params)
            }
        }
        view.webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(
                view: WebView,
                request: WebResourceRequest,
            ): Boolean {
                val session = sessionOf(view) ?: return true
                if (session.blocked) return true
                val url = request.url
                if (
                    request.isForMainFrame &&
                    focusGate?.let { gate ->
                        gate.active &&
                            System.currentTimeMillis() < gate.expiresAtUnixMs &&
                            url.host?.let { host ->
                                gate.allowedSites.none { DomainScope.contains(it, host) }
                            } == true
                    } == true
                ) return true
                val userInitiated = request.isForMainFrame && request.hasGesture() &&
                    !url.host.isNullOrEmpty() &&
                    (url.scheme.equals("http", ignoreCase = true) ||
                        url.scheme.equals("https", ignoreCase = true))
                if (userInitiated) {
                    session.userNavigationPending = true
                    session.settled = false
                }
                if (
                    request.isForMainFrame &&
                    session.askBeforeHttp &&
                    request.url.scheme.equals("http", ignoreCase = true)
                ) {
                    if (session.allowedHttpUrl == request.url.toString()) {
                        session.allowedHttpUrl = null
                    } else {
                        session.settled = true
                        session.userNavigationPending = false
                        sendHttpRequest(session.id, request.url.toString())
                        return true
                    }
                }
                return when (
                    DomainScope.verdict(
                        url.scheme,
                        url.host,
                        session.scope,
                        session.settled,
                        request.isForMainFrame,
                        userInitiated,
                        !blockPopups || DomainScope.looksLikeSignIn(url.host, url.path, url.query),
                    )
                ) {
                    DomainScope.Verdict.ALLOW -> {
                        url.host?.takeIf { request.isForMainFrame && it.isNotEmpty() }?.let {
                            updateBlockingScope(session, it)
                            applyDesktop(session, session.scope)
                        }
                        false
                    }
                    DomainScope.Verdict.CANCEL -> {
                        if (
                            DomainScope.allowsSystemLink(url.scheme, request.isForMainFrame, request.hasGesture())
                        ) {
                            sendSystemLink(session, url)
                        }
                        sendPopupBlocked(url)
                        true
                    }
                    DomainScope.Verdict.POPUP -> {
                        // A redirect the page made on its own (a sign-in that runs after the tap)
                        // has to stay in the app: the system browser shares no cookies with it.
                        if (!openRedirectWindow(session, url)) presentPopup(url)
                        true
                    }
                }
            }

            override fun onPageStarted(view: WebView, url: String, favicon: android.graphics.Bitmap?) {
                val session = sessionOf(view) ?: return
                session.topUrl = url
                session.loading = true
                session.loadFailed = false
                session.progress = 0.0
                // Until the new document paints, the backdrop shows instead of a white sheet.
                view.setBackgroundColor(Color.TRANSPARENT)
                // While the initial load or a user-initiated navigation is unsettled, redirects may
                // change the scope; it then stays pinned to the destination domain.
                if (!session.settled) {
                    val host = Uri.parse(url).host
                    if (host != null) updateBlockingScope(session, host)
                }
                injectLate(session, session.recipe)
                sendState(session)
            }

            override fun onPageCommitVisible(view: WebView, url: String) {
                val session = sessionOf(view) ?: return
                // A page that reloads while it is held gets a fresh document with no hold in it; the
                // hold is put back before the page's own scripts can start media again.
                repauseHeldMedia(session)
                if (!session.loadFailed) session.retryUrl = null
                // First paint, not navigation commit, reveals the page.
            }

            override fun onPageFinished(view: WebView, url: String) {
                val session = sessionOf(view) ?: return
                session.loading = false
                session.settled = true
                finishHandoff(session)
                session.userNavigationPending = false
                session.frame.isRefreshing = false
                session.progress = 1.0
                armPaintFallback(session)
                sendState(session)
            }

            override fun doUpdateVisitedHistory(view: WebView, url: String, isReload: Boolean) {
                val session = sessionOf(view) ?: return
                session.topUrl = url
                sendState(session)
            }

            override fun onReceivedError(
                view: WebView,
                request: WebResourceRequest,
                error: android.webkit.WebResourceError,
            ) {
                if (!request.isForMainFrame) return
                val session = sessionOf(view) ?: return
                session.loading = false
                session.settled = true
                finishHandoff(session)
                session.userNavigationPending = false
                session.frame.isRefreshing = false
                session.loadFailed = true
                session.retryUrl = request.url.toString()
                if (error.description?.toString() == LOCAL_NETWORK_ERROR) {
                    askForLocalNetwork(session)
                    return
                }
                sendError(
                    error.description?.toString() ?: "the page could not be loaded",
                    session.id,
                    when (error.errorCode) {
                        WebViewClient.ERROR_HOST_LOOKUP -> "cannotFindServer"
                        WebViewClient.ERROR_CONNECT, WebViewClient.ERROR_IO -> "connectionReset"
                        WebViewClient.ERROR_TIMEOUT -> "timedOut"
                        WebViewClient.ERROR_FAILED_SSL_HANDSHAKE -> "secureConnectionFailed"
                        else -> "cannotFindServer"
                    },
                    request.url.toString(),
                )

            }
            override fun onReceivedHttpError(
                view: WebView,
                request: WebResourceRequest,
                response: android.webkit.WebResourceResponse,
            ) {
                // HTTP error pages are successful WebView navigations, so onReceivedError never
                // reports them. Treat server failures as a failed main-frame navigation; leave
                // ordinary 4xx pages to the site, as browsers do.
                if (!request.isForMainFrame || response.statusCode < 500) return
                val session = sessionOf(view) ?: return
                session.loading = false
                session.settled = true
                finishHandoff(session)
                session.userNavigationPending = false
                session.frame.isRefreshing = false
                sendError(
                    "The server returned HTTP ${response.statusCode}",
                    session.id,
                    "cannotFindServer",
                    request.url.toString(),
                )
                sendState(session)
            }

            override fun onReceivedSslError(
                view: WebView,
                handler: android.webkit.SslErrorHandler,
                error: android.net.http.SslError,
            ) {
                handler.cancel()
                val session = sessionOf(view) ?: return
                if (error.url == view.url || error.url == session.topUrl) {
                    session.loading = false
                    session.settled = true
                    finishHandoff(session)
                    session.userNavigationPending = false
                    session.frame.isRefreshing = false
                    session.loadFailed = true
                    session.retryUrl = error.url
                    sendError(
                        "The server certificate could not be verified.",
                        session.id,
                        "secureConnectionFailed",
                        error.url,
                    )
                }
            }

            override fun shouldInterceptRequest(
                view: WebView,
                request: WebResourceRequest,
            ): WebResourceResponse? {
                val session = sessionOf(view) ?: return null
                if (session.blocked) return blockedResponse()
                if (request.isForMainFrame && !focusGate.allows(request.url)) return blockedResponse()
                if (
                    request.isForMainFrame &&
                    session.askBeforeHttp &&
                    request.method.equals("POST", ignoreCase = true) &&
                    request.url.scheme.equals("http", ignoreCase = true)
                ) {
                    if (session.allowedHttpUrl == request.url.toString()) {
                        session.allowedHttpUrl = null
                    } else {
                        sendHttpRequest(session.id, request.url.toString())
                        return blockedResponse()
                    }
                }
                // `shouldOverrideUrlLoading` is not called for POST navigations, so a page could
                // post a form to another domain inside this logged-in view.
                // A user-initiated navigation does not relax this guard before it settles.
                if (request.isForMainFrame && request.method.equals("POST", ignoreCase = true) &&
                    DomainScope.verdict(
                        request.url.scheme,
                        request.url.host,
                        session.scope,
                        session.settled || session.userNavigationPending,
                        true,
                    ) != DomainScope.Verdict.ALLOW
                ) {
                    return blockedResponse()
                }
                val requestScope = if (request.isForMainFrame) {
                    request.url.host?.let(DomainScope::registrableDomain)
                } else {
                    null
                }
                val blockingEnabled = requestScope?.let(session.blocking::enabledFor)
                    ?: session.adBlockEnabled
                if (!blockingEnabled) return null
                val url = request.url.toString()
                val top = session.topUrl
                if (!rules.blocks(url, request.isForMainFrame, top)) return null
                return blockedResponse()
            }

            /** Replace the dead renderer in-place so the same tab can recover and be retried. */
            override fun onRenderProcessGone(
                view: WebView,
                detail: android.webkit.RenderProcessGoneDetail,
            ): Boolean {
                val session = sessionOf(view) ?: return true
                session.loading = false
                session.settled = true
                session.frame.isRefreshing = false
                session.painted = false
                placeCover(session)
                session.progress = 0.0
                session.userNavigationPending = false
                val url = session.topUrl
                view.stopLoading()
                session.scriptHandler?.remove()
                session.adBlockScriptHandler?.remove()
                session.paintHandler?.remove()
                session.scriptHandler = null
                session.adBlockScriptHandler = null
                session.paintHandler = null
                session.frame.removeView(view)
                view.destroy()
                val replacement = WebView(activity)
                try {
                    WebViewCompat.setProfile(replacement, session.store)
                } catch (_: Exception) {
                    replacement.destroy()
                    sendError("The page renderer stopped unexpectedly", session.id, "cannotFindServer")
                    sendState(session)
                    return true
                }
                replacement.settings.textZoom = session.pageZoom
                if (session.desktop) {
                    replacement.settings.userAgentString =
                        desktopUserAgent(WebSettings.getDefaultUserAgent(activity))
                    replacement.settings.useWideViewPort = true
                    replacement.settings.loadWithOverviewMode = true
                }
                session.view = replacement
                configure(replacement)
                session.frame.setOnRefreshListener { reload(session) }
                session.frame.addView(
                    replacement,
                    ViewGroup.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.MATCH_PARENT,
                    ),
                )
                installBridge(session)
                installScripts(session, session.recipe)
                sendError("The page renderer stopped unexpectedly", session.id, "cannotFindServer")
                sendState(session)
                if (session.blocked) {
                    replacement.onPause()
                    session.needsReload = true
                } else {
                    replacement.loadUrl(url)
                }
                return true
            }
        }
    }

    private fun sessionOf(view: WebView): Session? =
        synchronized(sessions) { sessions.values.firstOrNull { it.view === view } }

    private fun showJavaScriptDialog(
        view: WebView,
        message: String,
        defaultValue: String?,
        cancelable: Boolean = true,
        complete: (Boolean) -> Unit,
    ) = showJavaScriptDialog(view, message, defaultValue, cancelable) { accepted, _ -> complete(accepted) }

    /** An `alert` only tells, so it has nothing to cancel (`cancelable`): it shows OK alone. */
    private fun showJavaScriptDialog(
        view: WebView,
        message: String,
        defaultValue: String?,
        cancelable: Boolean = true,
        complete: (Boolean, String?) -> Unit,
    ) {
        val session = sessionOf(view)
        if (session == null || session.id != activeId || session.blocked || javaScriptDialog != null) {
            complete(false, null)
            return
        }
        activity.runOnUiThread {
            if (session.id != activeId || session.blocked || javaScriptDialog != null) {
                complete(false, null)
                return@runOnUiThread
            }
            val input = defaultValue?.let { android.widget.EditText(activity).apply { setText(it) } }
            val builder = AlertDialog.Builder(activity)
                .setTitle(Uri.parse(session.topUrl).host ?: session.scope)
                .setMessage(message)
                .setPositiveButton(android.R.string.ok) { _, _ ->
                    complete(true, input?.text?.toString())
                }
            if (cancelable) {
                builder.setNegativeButton(android.R.string.cancel) { _, _ -> complete(false, null) }
            }
            if (input != null) builder.setView(input)
            val dialog = builder.create()
            javaScriptDialog = dialog
            dialog.setOnDismissListener {
                if (javaScriptDialog === dialog) javaScriptDialog = null
            }
            dialog.setOnCancelListener { complete(false, null) }
            dialog.show()
        }
    }

    private fun requestSitePermissions(
        session: Session,
        site: String,
        host: String,
        kinds: List<String>,
        complete: (Boolean) -> Unit,
    ) {
        fun requestNext(index: Int) {
            if (index == kinds.size) {
                complete(true)
                return
            }
            val kind = kinds[index]
            val key = "$site:$kind"
            when (session.permissionChoices[key]) {
                false -> complete(false)
                true -> requestRuntimePermission(session, kind) { granted ->
                    if (granted) requestNext(index + 1) else {
                        rememberPermission(session, site, kind, false)
                        complete(false)
                    }
                }
                null -> showSitePermissionDialog(session, host, kind) { accepted ->
                    when (accepted) {
                        // Dismissed without an answer: the next request asks again.
                        null -> complete(false)
                        false -> {
                            rememberPermission(session, site, kind, false)
                            complete(false)
                        }
                        true -> requestRuntimePermission(session, kind) { granted ->
                            rememberPermission(session, site, kind, granted)
                            if (granted) requestNext(index + 1) else complete(false)
                        }
                    }
                }
            }
        }
        if (session.id != activeId || session.blocked || javaScriptDialog != null) {
            complete(false)
        } else {
            requestNext(0)
        }
    }

    /** Answers with the reader's choice, or null when the question closed without one. */
    private fun showSitePermissionDialog(
        session: Session,
        host: String,
        kind: String,
        complete: (Boolean?) -> Unit,
    ) {
        activity.runOnUiThread {
            if (session.id != activeId || session.blocked || javaScriptDialog != null) {
                complete(null)
                return@runOnUiThread
            }
            val group = when (kind) {
                "camera" -> Manifest.permission_group.CAMERA
                "microphone" -> Manifest.permission_group.MICROPHONE
                else -> Manifest.permission_group.LOCATION
            }
            // Android's own name for it, in the phone's language.
            val packages = activity.packageManager
            val label = packages.getPermissionGroupInfo(group, 0).loadLabel(packages)
            // A button's listener runs before its dialog is dismissed, and the answer may ask the
            // next question at once: this dialog must no longer count as the one on screen.
            val answer = { accepted: Boolean? ->
                javaScriptDialog = null
                complete(accepted)
            }
            val dialog = AlertDialog.Builder(activity)
                .setTitle(host)
                .setMessage(activity.getString(R.string.site_permission, host, label))
                .setNegativeButton(android.R.string.cancel) { _, _ -> answer(false) }
                .setPositiveButton(android.R.string.ok) { _, _ -> answer(true) }
                .create()
            javaScriptDialog = dialog
            dialog.setOnDismissListener {
                if (javaScriptDialog === dialog) javaScriptDialog = null
            }
            dialog.setOnCancelListener { answer(null) }
            dialog.show()
        }
    }

    /**
     * Since Android 17 a page on the user's own network (a router, a NAS) loads only after they let
     * the app reach it. Asked when they open such a page, never before.
     */
    private fun askForLocalNetwork(session: Session) {
        val refuse = { sendError(LOCAL_NETWORK_ERROR, session.id, "localNetworkBlocked") }
        val allowed = ContextCompat.checkSelfPermission(activity, Manifest.permission.ACCESS_LOCAL_NETWORK) ==
            PackageManager.PERMISSION_GRANTED
        if (allowed || session.id != activeId || session.blocked) {
            refuse()
            return
        }
        requestRuntimePermission(session, "localNetwork") { granted ->
            if (granted) reload(session) else refuse()
        }
    }

    private fun requestRuntimePermission(session: Session, kind: String, complete: (Boolean) -> Unit) {
        val permission = when (kind) {
            "camera" -> Manifest.permission.CAMERA
            "microphone" -> Manifest.permission.RECORD_AUDIO
            "location" -> Manifest.permission.ACCESS_FINE_LOCATION
            "localNetwork" -> Manifest.permission.ACCESS_LOCAL_NETWORK
            else -> {
                complete(false)
                return
            }
        }
        if (ContextCompat.checkSelfPermission(activity, permission) == PackageManager.PERMISSION_GRANTED) {
            complete(session.id == activeId && !session.blocked)
            return
        }
        val owner = activity as? ComponentActivity
        if (owner == null || pendingWebPermissionResult != null) {
            complete(false)
            return
        }
        val launcher = webPermissionLauncher ?: owner.activityResultRegistry.register(
            WEB_PERMISSION_KEY,
            ActivityResultContracts.RequestMultiplePermissions(),
        ) { results ->
            val granted = results.isNotEmpty() && results.values.all { it }
            // Cleared first: the answer may ask the system for the next permission at once.
            val answered = pendingWebPermissionResult
            pendingWebPermissionResult = null
            answered?.invoke(granted)
        }.also { webPermissionLauncher = it }
        pendingWebPermissionResult = { granted ->
            complete(granted && session.id == activeId && !session.blocked)
        }
        launcher.launch(arrayOf(permission))
    }

    private fun rememberPermission(session: Session, site: String, kind: String, allowed: Boolean) {
        session.permissionChoices["$site:$kind"] = allowed
        val payload = JSObject()
        payload.put("type", "sitePermissionDecision")
        payload.put("session", session.id)
        payload.put("site", site)
        payload.put("kind", kind)
        payload.put("allowed", allowed)
        events?.send(payload)
    }

    private fun blockedResponse(): WebResourceResponse = WebResourceResponse(
        "text/plain",
        "utf-8",
        403,
        "Blocked",
        emptyMap(),
        ByteArrayInputStream(ByteArray(0)),
    )

    // MARK: Bridge and scripts

    /**
     * The page's own way to talk to the app: a write-only message object. It reaches no Tauri
     * IPC, and only the main frame's messages are taken.
     */
    private fun installBridge(session: Session) {
        SiteViewBridge(::sendBridge).install(session.view)
        WebViewCompat.addWebMessageListener(
            session.view,
            PAINT_OBJECT,
            setOf("*"),
        ) { _, _: WebMessageCompat, _: Uri, isMainFrame: Boolean, _ ->
            if (isMainFrame) reveal(session)
        }
        WebViewCompat.addWebMessageListener(
            session.view,
            SCROLL_OBJECT,
            setOf("*"),
        ) { _, message: WebMessageCompat, _: Uri, isMainFrame: Boolean, _ ->
            if (isMainFrame) session.innerScrolled = message.data == "1"
        }
        WebViewCompat.addWebMessageListener(
            session.view,
            VOLUME_OBJECT,
            setOf("*"),
        ) { _, message: WebMessageCompat, _: Uri, _: Boolean, replyProxy ->
            replyProxy.postMessage(handleVolume(message.data ?: ""))
        }
    }

    /**
     * The page's volume control: `get` answers the device's media volume (0 to 1, as text) and
     * `set:<0 to 1>` sets it and answers what is set. A site's player resets the volume of its own
     * video, so the control is the device's, as the volume keys are.
     */
    private fun handleVolume(request: String): String {
        val audio = activity.getSystemService(Context.AUDIO_SERVICE) as AudioManager
        val max = audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC).coerceAtLeast(1)
        if (request.startsWith("set:")) {
            val wanted = request.substring(4).toFloatOrNull()?.coerceIn(0f, 1f)
            if (wanted != null) {
                audio.setStreamVolume(AudioManager.STREAM_MUSIC, Math.round(wanted * max), 0)
            }
        }
        return (audio.getStreamVolume(AudioManager.STREAM_MUSIC).toFloat() / max).toString()
    }


    /**
     * Installs recipe scripts independently from URL-matched adblock scriptlets. Scriptlets only
     * run when enabled and document-start support exists; the late fallback remains recipe-only.
     */
    private fun installScripts(session: Session, recipe: String?) {
        session.scriptHandler?.remove()
        session.adBlockScriptHandler?.remove()
        session.paintHandler?.remove()
        session.scriptHandler = null
        session.adBlockScriptHandler = null
        session.paintHandler = null
        session.recipe = recipe
        val documentStartSupported =
            WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)
        val scriptlet = activeAdBlockScriptlet(
            session.adBlockScriptlet,
            session.adBlockEnabled,
            documentStartSupported,
        )
        if (!documentStartSupported) return
        session.paintHandler = WebViewCompat.addDocumentStartJavaScript(
            session.view,
            PAGE_REPORTER_SCRIPT,
            setOf("*"),
        )
        if (scriptlet != null) {
            session.adBlockScriptHandler = WebViewCompat.addDocumentStartJavaScript(
                session.view,
                scriptlet,
                setOf("*"),
            )
        }
        if (!recipe.isNullOrEmpty()) {
            session.scriptHandler = WebViewCompat.addDocumentStartJavaScript(
                session.view,
                recipe,
                setOf("*"),
            )
        }
    }

    /** The late path: inject the scripts once the page has started. */
    private fun injectLate(session: Session, recipe: String?) {
        if (WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) return
        session.view.evaluateJavascript(PAGE_REPORTER_SCRIPT, null)
        if (!recipe.isNullOrEmpty()) session.view.evaluateJavascript(recipe, null)
    }

    // MARK: Sign-in window

    /**
     * The window a page opened with `window.open`: a sign-in window (Google, Apple). It has to
     * live inside the app and share the page's profile, or the sign-in cannot hand its token
     * back to the page that opened it.
     */
    private fun openSignInWindow(session: Session, resultMsg: Message): Boolean {
        val layer = pageLayer ?: return false
        val transport = resultMsg.obj as? WebView.WebViewTransport ?: return false
        closeSignInWindow()
        val popup = WebView(activity)
        try {
            WebViewCompat.setProfile(popup, session.store)
        } catch (error: Exception) {
            popup.destroy()
            return false
        }
        configureSignInWindow(popup, session)
        installSignInBridge(popup, session)
        layer.addView(
            popup,
            ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            ),
        )
        signInWindow = popup
        signInOwner = session.id
        transport.webView = popup
        resultMsg.sendToTarget()
        return true
    }

    /**
     * An address the page navigated to on its own, outside the session's domain: usually a
     * sign-in redirect. It opens in a window of its own in the session's profile, so the cookies
     * it sets are the page's cookies; when the sign-in returns to the site, the page's own view
     * loads that address and the window closes.
     */
    private fun openRedirectWindow(session: Session, url: Uri): Boolean {
        if (url.scheme?.lowercase() !in setOf("http", "https")) return false
        val layer = pageLayer ?: return false
        closeSignInWindow()
        val popup = WebView(activity)
        try {
            WebViewCompat.setProfile(popup, session.store)
        } catch (error: Exception) {
            popup.destroy()
            return false
        }
        configureSignInWindow(popup, session, returnsToSession = true)
        layer.addView(
            popup,
            ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            ),
        )
        signInWindow = popup
        signInOwner = session.id
        popup.loadUrl(url.toString())
        return true
    }

    /**
     * The sign-in window's own rules: it follows its redirects, because the identity provider
     * and the site it returns to are different domains. The first address decides where the
     * window belongs: a page of the session's own site belongs in the session, everything else
     * is a sign-in window and stays.
     */
    private fun configureSignInWindow(
        popup: WebView,
        session: Session,
        returnsToSession: Boolean = false,
    ) {
        popup.settings.javaScriptEnabled = true
        popup.settings.domStorageEnabled = true
        popup.settings.javaScriptCanOpenWindowsAutomatically = true
        popup.settings.setSupportMultipleWindows(true)
        popup.setBackgroundColor(Color.TRANSPARENT)
        popup.overScrollMode = View.OVER_SCROLL_NEVER
        popup.isClickable = true
        var firstAddress = true
        popup.webViewClient = object : WebViewClient() {
            override fun onPageCommitVisible(view: WebView, url: String) {
                view.setBackgroundColor(Color.WHITE)
            }

            override fun shouldOverrideUrlLoading(
                view: WebView,
                request: WebResourceRequest,
            ): Boolean {
                val url = request.url
                val scheme = url.scheme?.lowercase()
                if (scheme != "http" && scheme != "https") return scheme != "about"
                if (!request.isForMainFrame) return false
                val host = url.host ?: return true
                focusGate?.let { gate ->
                    if (
                        gate.active &&
                        System.currentTimeMillis() < gate.expiresAtUnixMs &&
                        gate.allowedSites.none { DomainScope.contains(it, host) }
                    ) return true
                }
                if (returnsToSession) {
                    if (!DomainScope.contains(session.scope, host)) return false
                    // The identity provider sent the user back to the site: that page belongs in
                    // the session's own view, which shares this window's cookies.
                    handBack(session, url.toString(), popup)
                    return true
                }
                if (!firstAddress) return false
                firstAddress = false
                if (DomainScope.contains(session.scope, host)) {
                    // The window opened a page of the session's own site: that page belongs in
                    // the session, not in a window of its own.
                    session.view.post { session.view.loadUrl(url.toString()) }
                    popup.post { closeSignInWindow(popup) }
                    return true
                }
                if (blockPopups && !DomainScope.looksLikeSignIn(host, url.path, url.query)) {
                    // Not a sign-in and not the site itself: an ad window. It never shows.
                    sendPopupBlocked(url)
                    popup.post { closeSignInWindow(popup) }
                    return true
                }
                return false
            }

            override fun onPageStarted(
                view: WebView,
                url: String,
                favicon: android.graphics.Bitmap?,
            ) {
                if (returnsToSession) return
                // Without document-start scripts the opener comes late, which the page's own
                // scripts may have missed.
                if (!WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) {
                    popup.evaluateJavascript(OPENER_SCRIPT, null)
                }
                if (!url.startsWith("http") || !firstAddress) return
                firstAddress = false
                val host = Uri.parse(url).host ?: return
                if (!DomainScope.contains(session.scope, host)) return
                session.view.post { session.view.loadUrl(url) }
                popup.post { closeSignInWindow(popup) }
            }

            override fun onPageFinished(view: WebView, url: String) {
                if (!returnsToSession || !url.startsWith("http")) return
                // A return that arrived as a form post cannot be replayed in the session's view;
                // the window finished it (its cookies are the page's), so the session's view
                // loads where it ended up.
                val host = Uri.parse(url).host ?: return
                if (!DomainScope.contains(session.scope, host)) return
                handBack(session, url, popup)
            }
        }
        popup.webChromeClient = object : WebChromeClient() {
            override fun onCloseWindow(window: WebView) {
                if (window === signInWindow) closeSignInWindow()
            }
        }
    }

    /**
     * The sign-in window stays over the page until the page has loaded the address it was handed,
     * so the user sees the sign-in, not a blank page, while the site comes up.
     */
    private fun handBack(session: Session, url: String, popup: WebView) {
        handoffSession = session.id
        session.view.post { session.view.loadUrl(url) }
        popup.postDelayed({
            if (handoffSession == session.id) closeSignInWindow(popup)
        }, 8000)
    }

    private fun finishHandoff(session: Session) {
        if (handoffSession == session.id) closeSignInWindow()
    }

    /**
     * The sign-in window's way to talk to the page that opened it. Android's WebView gives a
     * window no `window.opener`, so the window gets one that carries the message over this
     * channel and the app hands it to the page as a message event.
     */
    private fun installSignInBridge(popup: WebView, session: Session) {
        WebViewCompat.addWebMessageListener(
            popup,
            OPENER_OBJECT,
            setOf("*"),
        ) { _, message: WebMessageCompat, sourceOrigin: Uri, isMainFrame: Boolean, _ ->
            if (!isMainFrame) return@addWebMessageListener
            val body = message.data ?: return@addWebMessageListener
            forwardToOpener(session, body, "${sourceOrigin.scheme}://${sourceOrigin.host}")
        }
        if (WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) {
            WebViewCompat.addDocumentStartJavaScript(popup, OPENER_SCRIPT, setOf("*"))
        }
    }

    /** Hands a message from the sign-in window to the page that opened it. */
    private fun forwardToOpener(session: Session, body: String, origin: String) {
        val payload = try {
            JSONObject(body)
        } catch (error: Exception) {
            return
        }
        if (payload.optString("kind") != "message") return
        val script = openerMessageScript(payload.opt("message"), origin) ?: return
        session.view.evaluateJavascript(script, null)
    }

    /** Takes the sign-in window down and gives the touches back to the page. */
    private fun closeSignInWindow(window: WebView? = null) {
        val view = signInWindow ?: return
        if (window != null && window !== view) return
        signInWindow = null
        signInOwner = null
        handoffSession = null
        pageLayer?.removeView(view)
        view.stopLoading()
        view.destroy()
    }

    // MARK: Painting

    /** Shows the page once it has something to show; until then the cover hides it. */
    private fun reveal(session: Session) {
        // The canvas every browser gives a page. A page that sets no background of its own counts on
        // it: over the app's dark backdrop its black text could not be read.
        session.view.setBackgroundColor(Color.WHITE)
        if (session.painted) return
        session.painted = true
        session.cover?.lift(REVEAL_FADE_MS)
        sendState(session)
    }

    private fun placeCover(session: Session) {
        session.cover?.place(inFront = session.id == activeId, painted = session.painted)
    }

    /**
     * A page that never reports a first contentful paint (blank, canvas only) is shown anyway
     * [PAINT_FALLBACK_MS] after its load finished. A page out of sight is marked the same way, so
     * a preloaded favorite that is brought to the front shows at once; a page brought to the front
     * earlier is revealed by its own paint, which a visible page reports within a frame or two.
     */
    private fun armPaintFallback(session: Session) {
        session.view.postDelayed(
            {
                if (!session.disposed && !session.loading) reveal(session)
            },
            PAINT_FALLBACK_MS,
        )
    }

    // MARK: Layout and touch

    private fun setPageRect(rect: RectF) {
        val shellView = shell
        val offsetX = shellView?.left?.toFloat() ?: 0f
        val offsetY = shellView?.top?.toFloat() ?: 0f
        val placed = RectF(
            rect.left + offsetX,
            rect.top + offsetY,
            rect.right + offsetX,
            rect.bottom + offsetY,
        )
        pageLayer?.pageRect = placed
        pageLayer?.requestLayout()
    }

    // Shell DOM rects are CSS pixels; Android view geometry and MotionEvent coordinates are pixels.
    private fun rectOf(args: RectArgs): RectF {
        val density = activity.resources.displayMetrics.density
        return RectF(
            args.x.toFloat() * density,
            args.y.toFloat() * density,
            (args.x.toFloat() + args.width.toFloat()) * density,
            (args.y.toFloat() + args.height.toFloat()) * density,
        )
    }

    /**
     * Decides, per touch, whether the shell or the page underneath receives it. A touch inside a
     * region the shell reported belongs to the shell; every other touch goes to the page.
     */
    private fun routeTouch(event: MotionEvent): Boolean {
        val shellView = shell ?: return false
        if (event.actionMasked == MotionEvent.ACTION_DOWN) {
            touchTarget = null
            val session = activeSession() ?: return false
            if (interactiveRegions.any { it.contains(event.x, event.y) }) return false
            val target = signInWindow ?: session.shield ?: session.frame
            if (target.visibility != View.VISIBLE) return false
            // A page hidden behind its cover is not touched blind.
            if (target === session.frame && session.cover?.isHiding == true) return false
            touchTarget = target
        }
        val target = touchTarget ?: return false
        val origin = IntArray(2)
        val shellOrigin = IntArray(2)
        target.getLocationInWindow(origin)
        shellView.getLocationInWindow(shellOrigin)
        val copy = MotionEvent.obtain(event)
        copy.offsetLocation(
            (shellOrigin[0] - origin[0]).toFloat(),
            (shellOrigin[1] - origin[1]).toFloat(),
        )
        val handled = target.dispatchTouchEvent(copy)
        copy.recycle()
        if (event.actionMasked == MotionEvent.ACTION_UP || event.actionMasked == MotionEvent.ACTION_CANCEL) {
            touchTarget = null
        }
        return handled
    }

    // MARK: Notifications

    private fun postNotification(session: String, title: String, body: String) {
        val manager = activity.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val channel = NotificationChannel(
                NOTIFICATION_CHANNEL,
                "Sites",
                NotificationManager.IMPORTANCE_DEFAULT,
            )
            manager.createNotificationChannel(channel)
        }
        val intent = Intent(activity, activity.javaClass).apply {
            putExtra(NOTIFICATION_SESSION, session)
            flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val pending = PendingIntent.getActivity(
            activity,
            session.hashCode(),
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val notification = NotificationCompat.Builder(activity, NOTIFICATION_CHANNEL)
            .setContentTitle(title)
            .setContentText(body)
            .setSmallIcon(android.R.drawable.ic_dialog_info)
            .setAutoCancel(true)
            .setContentIntent(pending)
            .build()
        manager.notify("unread-$session".hashCode(), notification)
    }

    override fun onNewIntent(intent: Intent) {
        reportNotificationTap(intent)
    }

    private fun reportNotificationTap(intent: Intent?) {
        val session = intent?.getStringExtra(NOTIFICATION_SESSION) ?: return
        if (!session.isEmpty()) sendNotificationTapped(session)
    }

    // MARK: Events

    private fun sendState(session: Session) {
        val payload = JSObject()
        payload.put("type", "state")
        payload.put("session", session.id)
        payload.put("url", session.view.url ?: JSONObject.NULL)
        payload.put("title", session.view.title ?: JSONObject.NULL)
        payload.put("loading", session.loading)
        payload.put("canGoBack", session.view.canGoBack())
        payload.put("canGoForward", session.view.canGoForward())
        payload.put("playing", session.playing)
        payload.put("progress", session.progress)
        payload.put("painted", session.painted)
        payload.put("scope", session.scope)
        events?.send(payload)
    }

    private fun sendClosed(session: String) {
        val payload = JSObject()
        payload.put("type", "closed")
        payload.put("session", session)
        events?.send(payload)
    }

    private fun sendMemoryWarning() {
        val payload = JSObject()
        payload.put("type", "memoryWarning")
        events?.send(payload)
    }

    private fun watchPlaying() {
        shell?.postDelayed({
            sessions.values.toList().forEach { probePlaying(it) }
            activeSession()?.let { probeWatching(it) }
            watchPlaying()
        }, PLAYING_CHECK_MS)
    }

    private fun probePlaying(session: Session) {
        session.view.evaluateJavascript(PLAYING_SCRIPT) { value ->
            val playing = value == "true"
            // A held page that starts media again is paused once more; the hold does the rest.
            if (playing) repauseHeldMedia(session)
            // The page the reader paused from the system's control is really playing again:
            // its pause is spent and the control turns back into Pause.
            if (playing && pausedByControl == session.id) pausedByControl = null
            if (playing == session.playing) return@evaluateJavascript
            session.playing = playing
            sendState(session)
            refreshMediaService()
        }
    }

    private fun probeWatching(session: Session) {
        session.view.evaluateJavascript(WATCHING_SCRIPT) { value ->
            session.watching = value == "true"
            updateKeepScreenOn()
        }
    }

    private var keepingScreenOn = false

    /** The screen stays on while the page in front, shown, plays a video in view, as a player's does. */
    private fun updateKeepScreenOn() {
        val session = activeSession()
        val keep = appForeground && !covered && session != null && !session.blocked && session.watching
        if (keep == keepingScreenOn) return
        keepingScreenOn = keep
        if (keep) {
            activity.window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        } else {
            activity.window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        }
    }

    private fun sendNotificationTapped(session: String) {
        val payload = JSObject()
        payload.put("type", "notificationTapped")
        payload.put("session", session)
        events?.send(payload)
    }

    private fun sendError(message: String, session: String, reason: String, url: String? = null) {
        val payload = JSObject()
        payload.put("type", "error")
        payload.put("message", message)
        payload.put("session", session)
        payload.put("reason", reason)
        payload.put("url", url)
        events?.send(payload)
    }

    private fun sendHttpRequest(session: String, url: String) {
        val payload = JSObject()
        payload.put("type", "httpRequest")
        payload.put("session", session)
        payload.put("url", url)
        events?.send(payload)
    }

    /** Tells the shell a window or redirect was dropped, so a sign-in refused by mistake can be switched off. */
    private fun sendPopupBlocked(url: Uri) {
        val host = url.host
        val scheme = url.scheme?.lowercase()
        if (host.isNullOrEmpty() || (scheme != "http" && scheme != "https")) return
        val payload = JSObject()
        payload.put("type", "popupBlocked")
        payload.put("host", host)
        events?.send(payload)
    }

    /** Hands a mail, phone or text link to the shell, which asks before another app opens it. */
    private fun sendSystemLink(session: Session, url: Uri) {
        val payload = JSObject()
        payload.put("type", "systemLink")
        payload.put("session", session.id)
        payload.put("site", session.scope)
        payload.put("url", url.toString())
        events?.send(payload)
    }

    private fun sendBridge(origin: String, body: String) {
        val payload = JSObject()
        payload.put("type", "bridge")
        payload.put("origin", origin)
        payload.put("body", body)
        events?.send(payload)
    }

    // MARK: System callbacks

    override fun onTrimMemory(level: Int) {
        // Backgrounding reports TRIM_MEMORY_UI_HIDDEN, which is not pressure: closing every hidden
        // session each time the app is left would lose the user's pages.
        val pressure = level in ComponentCallbacks2.TRIM_MEMORY_RUNNING_LOW..
            ComponentCallbacks2.TRIM_MEMORY_RUNNING_CRITICAL ||
            level >= ComponentCallbacks2.TRIM_MEMORY_MODERATE
        if (pressure) sendMemoryWarning()
    }

    override fun onLowMemory() {
        sendMemoryWarning()
    }

    /**
     * The manifest declares every device setting the app can take while it runs, since an activity
     * Android rebuilds comes back with an empty page area. A web view reads the device's text size
     * only when it is made, so the shell is told the new one. With the "system" scheme the app
     * follows the device's.
     */
    override fun onConfigurationChanged(newConfig: Configuration) {
        shell?.let { view ->
            view.settings.textZoom = (newConfig.fontScale * 100).roundToInt()
            // The insets are kept in physical pixels; their size on the page follows the density.
            safeArea = null
            ViewCompat.requestApplyInsets(view)
        }
        if (colorScheme == "system") applyColorScheme()
    }

    // MARK: Helpers

    private fun isDark(): Boolean = when (colorScheme) {
        "dark" -> true
        "light" -> false
        else -> (activity.resources.configuration.uiMode and
            Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES
    }

    private fun applyColorScheme() {
        backdrop?.setBackgroundColor(backdropColor())
        for (session in sessions.values) session.cover?.setColor(backdropColor())
        applyStatusBarIcons()
    }

    private fun backdropColor(): Int =
        if (isDark()) Color.parseColor("#070B14") else Color.parseColor("#F4F7FC")

    /**
     * The shell paints the strip under the status bar in the app's own ink or paper. The system
     * picks the icon colour from the device's theme, not the app's, so an app set to Dark on a
     * light device would get dark icons on a dark strip.
     */
    private fun applyStatusBarIcons() {
        val window = activity.window
        WindowCompat.getInsetsController(window, window.decorView).isAppearanceLightStatusBars =
            !isDark()
    }

    /** Shows the outside page in the system's browser; it shares nothing with the profile. */
    private fun presentPopup(url: Uri) {
        if (url.scheme?.lowercase() !in setOf("http", "https")) return
        runCatching {
            CustomTabsIntent.Builder().build().launchUrl(activity, url)
        }
    }

    private fun webUrl(text: String): Uri? {
        val uri = runCatching { Uri.parse(text) }.getOrNull() ?: return null
        val scheme = uri.scheme?.lowercase() ?: return null
        if (scheme != "http" && scheme != "https") return null
        if (uri.host.isNullOrEmpty()) return null
        return uri
    }

    private fun resolveAuthenticated(invoke: Invoke, authenticated: Boolean) {
        val payload = JSObject()
        payload.put("authenticated", authenticated)
        invoke.resolve(payload)
    }

    companion object {
        private const val FILE_CHOOSER_KEY = "surf.openmedia.siteview.fileChooser"
        private const val SHARE_FILE_KEY = "surf.openmedia.siteview.shareFile"
        private const val WEB_PERMISSION_KEY = "surf.openmedia.siteview.webPermission"
        private const val LOCAL_NETWORK_ERROR = "net::ERR_LOCAL_NETWORK_PERMISSION_MISSING"

        /**
         * Pauses what plays and remembers which elements it paused, so only those resume. A script
         * reaches only its own document, so the frames are told to do the same ([FRAME_HOLD_SCRIPT]).
         */
        private const val PAUSE_MEDIA_SCRIPT =
            "(function(){window.__openmediaHold=true;var held=window.__openmediaPaused=window.__openmediaPaused||[];" +
                "function pause(d){d.querySelectorAll('video,audio').forEach(function(m){" +
                "if(!m.paused&&!m.ended&&held.indexOf(m)<0){held.push(m);m.pause()}});" +
                "d.querySelectorAll('iframe').forEach(function(f){" +
                "try{if(f.contentDocument)pause(f.contentDocument)}catch(e){}" +
                "try{f.contentWindow.postMessage({openmediaHold:true},'*')}catch(e){}})}" +
                "pause(document)})()"
        private const val RESUME_MEDIA_SCRIPT =
            "(function(){window.__openmediaHold=false;var held=window.__openmediaPaused||[];window.__openmediaPaused=[];" +
                "held.forEach(function(m){if(!m.isConnected)return;try{var p=m.play();if(p&&p.catch)p.catch(function(){})}" +
                "catch(e){}});function tell(d){d.querySelectorAll('iframe').forEach(function(f){" +
                "try{if(f.contentDocument)tell(f.contentDocument)}catch(e){}" +
                "try{f.contentWindow.postMessage({openmediaHold:false},'*')}catch(e){}})}" +
                "tell(document);document.dispatchEvent(new Event('openmedia-resume'))})()"

        /** Tells the page the app is away: its feed player then leaves a system pause alone. */
        private const val AWAY_SCRIPT = "window.__openmediaAway=true"
        private const val RESUME_AWAY_SCRIPT =
            "window.__openmediaAway=false;document.dispatchEvent(new Event('openmedia-resume'))"

        /**
         * Clears a hold without playing what it held, so a pause the reader made from the
         * system's control keeps standing once the app is back.
         */
        private const val CLEAR_HOLD_SCRIPT = "window.__openmediaHold=false;window.__openmediaPaused=[]"

        /**
         * In every frame but the top: pauses the frame's media when its parent says so and plays again
         * what it paused when told to resume, and passes the word on to the frames inside it. Only the
         * parent window is listened to.
         */
        private const val FRAME_HOLD_SCRIPT =
            "(function(){if(window.top===window||window.__openmediaFrameHold)return;window.__openmediaFrameHold=1;var held=[];" +
                "function down(on){var f=document.querySelectorAll('iframe');for(var i=0;i<f.length;i++){" +
                "try{f[i].contentWindow.postMessage({openmediaHold:on},'*')}catch(e){}}}" +
                "window.addEventListener('message',function(e){var d=e.data;" +
                "if(!d||typeof d.openmediaHold!=='boolean'||e.source!==window.parent)return;" +
                "var on=d.openmediaHold;window.__openmediaHold=on;" +
                "if(on){document.querySelectorAll('video,audio').forEach(function(m){" +
                "if(!m.paused&&!m.ended&&held.indexOf(m)<0){held.push(m);m.pause()}})}" +
                "else{var h=held;held=[];h.forEach(function(m){if(!m.isConnected)return;try{var p=m.play();" +
                "if(p&&p.catch)p.catch(function(){})}catch(x){}})}" +
                "down(on)})})()"
        internal const val PAINT_OBJECT = "openmediaPaint"
        private const val SCROLL_OBJECT = "openmediaScroll"
        private const val VOLUME_OBJECT = "openmediaVolume"
        private const val OPENER_OBJECT = "openmediaOpener"
        private const val NOTIFICATION_CHANNEL = "openmedia-siteview"
        private const val NOTIFICATION_SESSION = "openmedia.session"
        private const val POST_NOTIFICATIONS = "android.permission.POST_NOTIFICATIONS"
        private const val SHIELD_MESSAGE = "This page is hidden."
        private const val OUTDATED_WEBVIEW =
            "This device's System WebView is too old. Update Android System WebView to open sites."
        private const val MAX_REMEMBERED_BLOCKED = 32
        private const val EDGE_GESTURE_ZONE_DP = 48
        private const val MAX_EXCLUSION_DP = 200
        private const val REFRESH_COLOR = 0xFF06AFF8.toInt()
        private const val EVALUATE_TIMEOUT_MS = 5000L
        /** How long frames get to receive the hold message before the view itself is paused. */
        private const val FRAME_HOLD_SETTLE_MS = 300L
        private const val PAINT_FALLBACK_MS = 10_000L
        private const val REVEAL_FADE_MS = 150L
        private const val PLAYING_CHECK_MS = 2000L

        /** True while a media element of the page's own document plays with sound the reader can hear. */
        private const val PLAYING_SCRIPT =
            "(function(){var m=document.querySelectorAll('video,audio');for(var i=0;i<m.length;i++){var e=m[i];" +
                "if(!e.paused&&!e.ended&&!e.muted&&e.volume>0&&e.readyState>2)return true}return false})()"

        /**
         * True while a video of the page's own document plays in view: in full screen, or covering
         * a fair share of the screen. Muted counts (a feed starts muted); a small looping clip does not.
         */
        private const val WATCHING_SCRIPT =
            "(function(){var w=innerWidth*innerHeight,v=document.querySelectorAll('video');" +
                "for(var i=0;i<v.length;i++){var e=v[i];if(e.paused||e.ended||e.readyState<3)continue;" +
                "if(document.fullscreenElement||document.webkitFullscreenElement)return true;" +
                "var r=e.getBoundingClientRect(),x=Math.min(r.right,innerWidth)-Math.max(r.left,0)," +
                "y=Math.min(r.bottom,innerHeight)-Math.max(r.top,0);" +
                "if(x>0&&y>0&&x*y>=0.15*w)return true}return false})()"

        private const val EVALUATE_MAX_BYTES = 200_000

        /**
         * Reports the page's first contentful paint, so the page is shown when it has something to
         * show rather than when the document merely exists.
         */
        internal val FIRST_PAINT_SCRIPT = """
(function () {
  var sent = false;
  function report() {
    if (sent) return;
    sent = true;
    try { window.$PAINT_OBJECT.postMessage("painted"); } catch (error) {}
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

        /**
         * Tells the app, at the start of every touch, whether the touch began inside a container
         * that is scrolled away from its top. Feeds of full-screen videos scroll inside such a
         * container while the page itself stays at its top, which is all the refresh layer can see.
         */
        private val TOUCH_SCROLL_SCRIPT = """
(function () {
  window.addEventListener('touchstart', function (event) {
    var node = event.target;
    var scrolled = false;
    while (node && node.nodeType === 1) {
      if (node.scrollTop > 0) { scrolled = true; break; }
      node = node.parentElement;
    }
    if (document[Symbol.for('openmedia.holdRefresh')]) scrolled = true;
    try { window.$SCROLL_OBJECT.postMessage(scrolled ? "1" : "0"); } catch (error) {}
  }, { capture: true, passive: true });
})();
"""

        private val PAGE_REPORTER_SCRIPT = FIRST_PAINT_SCRIPT + TOUCH_SCROLL_SCRIPT + "\n;" + FRAME_HOLD_SCRIPT

        /**
         * Android's WebView gives a window no `window.opener`, so a sign-in window cannot report
         * back to the page that opened it. This gives it one: the message goes to the app, which
         * hands it to the page as a message event, the way a real opener would. A window that
         * already has an opener keeps it.
         */
        private val OPENER_SCRIPT = """
(function () {
  if (window.opener) return;
  var send = function (payload) {
    try { window.$OPENER_OBJECT.postMessage(JSON.stringify(payload)); } catch (error) {}
  };
  var proxy = {
    postMessage: function (message, origin) {
      send({ kind: "message", message: message, origin: origin || "" });
    },
    closed: false,
    focus: function () {},
    close: function () { send({ kind: "close" }); },
  };
  var define = function (target) {
    Object.defineProperty(target, "opener", {
      configurable: true,
      get: function () { return proxy; },
    });
  };
  try {
    define(window);
  } catch (error) {
    try { define(Object.getPrototypeOf(window)); } catch (fallbackError) {}
  }
})();
"""
    }
}

/**
 * The script that hands a message from the sign-in window to the page that opened it, the way a
 * real opener's `postMessage` would. The message and the origin are the page's own words, so
 * both are written as JSON text: nothing the page says can end the script early.
 */
internal fun openerMessageScript(message: Any?, origin: String): String? {
    val data = when (message) {
        is JSONObject -> message.toString()
        is JSONArray -> message.toString()
        is String -> JSONObject.quote(message)
        is Boolean -> message.toString()
        is Int, is Long, is Double, is Float -> message.toString()
        else -> return null
    }
    return "window.dispatchEvent(new MessageEvent('message',{data:$data,origin:${JSONObject.quote(origin)}}))"
}
internal fun supportedPermissionResources(resources: Array<String>): Array<String> =
    resources.filter {
        it == PermissionRequest.RESOURCE_VIDEO_CAPTURE ||
            it == PermissionRequest.RESOURCE_AUDIO_CAPTURE
    }.distinct().toTypedArray()
