package surf.openmedia.siteview

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Shader
import android.icu.text.DisplayContext
import android.icu.text.RelativeDateTimeFormatter
import android.icu.util.ULocale
import android.os.Build
import android.net.Uri
import android.util.SizeF
import android.util.TypedValue
import android.view.View
import android.widget.RemoteViews
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.text.NumberFormat
import kotlin.math.abs

internal data class WidgetChoice(val collectorId: String, val widgetId: String)

internal data class SnapshotWidget(
    val collectorId: String,
    val collectorName: String,
    val widgetId: String,
    val name: String,
    val template: String,
    val status: String,
    val updatedAt: Long?,
    val headline: JSONObject?,
    val spark: List<Double>,
    val tiles: List<JSONObject>,
    val rows: List<JSONObject>,
    val target: String?,
    val showDays: Boolean?,
    val showTime: Boolean?,
    val openTarget: String?,
    /** `progress`: how full the gauge is (`fraction`, 0 to 1) and its `style` (`bar` or `ring`). */
    val gauge: JSONObject? = null,
    /** `status`: the tone of the headline value. */
    val tone: String? = null,
    /** The resolved look (`accent`, `density`, `background`); null in snapshots from before themes. */
    val theme: JSONObject? = null,
    /** Local counters and checklists: buttons on the widget; false is display-only. */
    val interactive: Boolean? = null,
)

internal data class WidgetSnapshot(val default: WidgetChoice?, val widgets: List<SnapshotWidget>) {
    fun select(choice: WidgetChoice?): SnapshotWidget? {
        val selected = choice ?: default ?: return null
        return widgets.firstOrNull { it.collectorId == selected.collectorId && it.widgetId == selected.widgetId }
    }

    companion object {
        fun parse(json: String): WidgetSnapshot {
            val root = JSONObject(json)
            require(root.getInt("schema") in 2..3) { "unsupported widget snapshot schema" }
            val default = root.optJSONObject("default")?.let {
                WidgetChoice(it.getString("collectorId"), it.getString("widgetId"))
            }
            val widgets = root.getJSONArray("widgets").let { array ->
                (0 until array.length()).map { index ->
                    val item = array.getJSONObject(index)
                    SnapshotWidget(
                        collectorId = item.getString("collectorId"),
                        collectorName = item.getString("collectorName"),
                        widgetId = item.getString("widgetId"),
                        name = item.getString("name"),
                        template = item.getString("template"),
                        status = item.getString("status"),
                        updatedAt = item.optLong("updatedAt").takeIf { !item.isNull("updatedAt") },
                        headline = item.optJSONObject("headline"),
                        spark = item.optJSONArray("spark").numberValues(),
                        tiles = item.optJSONArray("tiles").objects(),
                        rows = item.optJSONArray("rows").objects(),
                        target = item.text("target").takeIf { !it.isNullOrBlank() },
                        showDays = item.optBoolean("showDays").takeIf { item.has("showDays") && !item.isNull("showDays") },
                        showTime = item.optBoolean("showTime").takeIf { item.has("showTime") && !item.isNull("showTime") },
                        openTarget = item.text("openTarget").takeIf { !it.isNullOrBlank() },
                        gauge = item.optJSONObject("gauge"),
                        tone = item.text("tone").takeIf { !it.isNullOrBlank() },
                        theme = item.optJSONObject("theme"),
                        interactive = item.optBoolean("interactive").takeIf { item.has("interactive") && !item.isNull("interactive") },
                    )
                }
            }
            return WidgetSnapshot(default, widgets)
        }
    }
}


internal object WidgetFormatting {
    fun value(value: String?, unit: String?): String = listOf(value, unit)
        .filterNotNull().map(String::trim).filter(String::isNotEmpty).joinToString(" ")

    fun delta(delta: JSONObject?): String? =
        delta?.text("text")?.takeIf(String::isNotBlank)

    fun arrowDelta(delta: JSONObject?): String? {
        val text = delta(delta) ?: return null
        val arrow = when (text.trimStart().firstOrNull()) {
            '+' -> "\u25B2 "
            '-', '\u2212' -> "\u25BC "
            else -> ""
        }
        return arrow + text
    }

    fun valueSize(base: Float, text: String): Float = when {
        text.length <= 7 -> base
        text.length <= 10 -> base * 0.8f
        text.length <= 14 -> base * 0.64f
        else -> base * 0.52f
    }

    fun hasData(widget: SnapshotWidget): Boolean {
        if (widget.status != "ok" && widget.status != "stale") return false
        return when (widget.template) {
            "countdown" -> widget.target != null
            "counter" -> widget.tiles.isNotEmpty()
            "checklist" -> widget.rows.isNotEmpty()
            "metrics" -> widget.updatedAt != null && widget.tiles.isNotEmpty()
            "list", "watchlist" -> widget.updatedAt != null && widget.rows.isNotEmpty()
            else -> widget.updatedAt != null && widget.headline != null
        }
    }

    /** Calendar days from today to `target`, negative for a past day; null when it is not a date. */
    fun daysUntil(target: String, today: java.util.Calendar = java.util.Calendar.getInstance()): Int? {
        val utc = java.util.TimeZone.getTimeZone("UTC")
        val date = runCatching {
            java.text.SimpleDateFormat("yyyy-MM-dd", java.util.Locale.ROOT).apply {
                isLenient = false
                timeZone = utc
            }.parse(target.take(10))
        }.getOrNull() ?: return null
        val targetDay = java.util.Calendar.getInstance(utc).apply { time = date }
        val todayDay = java.util.Calendar.getInstance(utc).apply {
            clear()
            set(today.get(java.util.Calendar.YEAR), today.get(java.util.Calendar.MONTH), today.get(java.util.Calendar.DAY_OF_MONTH))
        }
        return ((targetDay.timeInMillis - todayDay.timeInMillis) / 86_400_000L).toInt()
    }

    fun preview(context: Context, widget: SnapshotWidget): String = when {
        widget.target != null -> WidgetText.countdown(widget.target)
        widget.headline != null -> value(widget.headline.text("value"), widget.headline.text("unit"))
        widget.tiles.isNotEmpty() -> value(widget.tiles.first().text("label"), widget.tiles.first().text("value"))
        widget.rows.isNotEmpty() -> value(widget.rows.first().text("title"), WidgetText.rowValue(context, widget.rows.first()))
        else -> ""
    }
}

/** What a widget says in the phone's language. The system's own formatter knows every plural. */
internal object WidgetText {
    fun countdown(target: String): String {
        val days = WidgetFormatting.daysUntil(target) ?: return target
        val formatter = RelativeDateTimeFormatter.getInstance()
        val direction = if (days < 0) RelativeDateTimeFormatter.Direction.LAST else RelativeDateTimeFormatter.Direction.NEXT
        return when (abs(days)) {
            0 -> formatter.format(RelativeDateTimeFormatter.Direction.THIS, RelativeDateTimeFormatter.AbsoluteUnit.DAY)
            1 -> formatter.format(direction, RelativeDateTimeFormatter.AbsoluteUnit.DAY)
            else -> formatter.format(abs(days).toDouble(), direction, RelativeDateTimeFormatter.RelativeUnit.DAYS)
        }
    }

    fun age(timestamp: Long): String {
        val seconds = (System.currentTimeMillis() / 1000 - timestamp).coerceAtLeast(0)
        val formatter = RelativeDateTimeFormatter.getInstance(
            ULocale.getDefault(), null, RelativeDateTimeFormatter.Style.NARROW, DisplayContext.CAPITALIZATION_NONE,
        )
        val ago = { amount: Long, unit: RelativeDateTimeFormatter.RelativeUnit ->
            formatter.format(amount.toDouble(), RelativeDateTimeFormatter.Direction.LAST, unit)
        }
        return when {
            seconds < 60 -> formatter.format(RelativeDateTimeFormatter.Direction.PLAIN, RelativeDateTimeFormatter.AbsoluteUnit.NOW)
            seconds < 3600 -> ago(seconds / 60, RelativeDateTimeFormatter.RelativeUnit.MINUTES)
            seconds < 86400 -> ago(seconds / 3600, RelativeDateTimeFormatter.RelativeUnit.HOURS)
            else -> ago(seconds / 86400, RelativeDateTimeFormatter.RelativeUnit.DAYS)
        }
    }

    fun gauge(context: Context, fraction: Double): String =
        context.getString(R.string.widget_gauge, NumberFormat.getPercentInstance().format(GaugeGeometry.clamp(fraction)))

    /** A checklist row says done or not from `checked`: the stored `value` is always English. */
    fun rowValue(context: Context, row: JSONObject): String = when {
        row.isNull("checked") -> row.text("value")
        row.optBoolean("checked") -> context.getString(R.string.widget_done)
        else -> context.getString(R.string.widget_open)
    }
}

/** Android's `optString` answers the word "null" for a JSON null, which a widget must not show. */
private fun JSONObject.text(name: String): String = if (isNull(name)) "" else optString(name)

internal object WidgetChoiceStore {
    fun key(widgetId: Int) = "$widgetId.selection"

    fun encode(choice: WidgetChoice): String = JSONObject()
        .put("collectorId", choice.collectorId)
        .put("widgetId", choice.widgetId)
        .toString()

    fun decode(value: String?): WidgetChoice? = value?.let {
        runCatching { JSONObject(it).let { json -> WidgetChoice(json.getString("collectorId"), json.getString("widgetId")) } }
            .getOrNull()
    }

    fun read(preferences: SharedPreferences, appWidgetId: Int): WidgetChoice? =
        decode(preferences.getString(key(appWidgetId), null))

    fun save(preferences: SharedPreferences, appWidgetId: Int, choice: WidgetChoice) {
        preferences.edit().putString(key(appWidgetId), encode(choice)).apply()
    }

    fun clear(preferences: SharedPreferences, appWidgetId: Int) {
        preferences.edit().remove(key(appWidgetId)).apply()
    }
}

class CollectorWidgetProvider : AppWidgetProvider() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == ACTION_PINNED) {
            val id = intent.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, AppWidgetManager.INVALID_APPWIDGET_ID)
            val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            val collector = prefs.getString("pending.collector", null)
            val widget = prefs.getString("pending.widget", null)
            if (id != AppWidgetManager.INVALID_APPWIDGET_ID && collector != null && widget != null) {
                WidgetChoiceStore.save(prefs, id, WidgetChoice(collector, widget))
                prefs.edit().remove("pending.collector").remove("pending.widget").apply()
                render(context, AppWidgetManager.getInstance(context), id)
            }
            return
        }
        if (intent.action == ACTION_LOCAL_WIDGET) {
            applyLocalAction(context, intent)
            return
        }
        if (intent.action == ACTION_COUNTDOWN_REFRESH || intent.action == Intent.ACTION_TIME_CHANGED ||
            intent.action == Intent.ACTION_TIMEZONE_CHANGED
        ) {
            refresh(context)
            return
        }
        super.onReceive(context, intent)
    }

    override fun onEnabled(context: Context) = refresh(context)

    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        ids.forEach { render(context, manager, it) }
        if (ids.isNotEmpty()) scheduleCountdownRefresh(context)
    }

    override fun onAppWidgetOptionsChanged(context: Context, manager: AppWidgetManager, appWidgetId: Int, newOptions: android.os.Bundle) {
        render(context, manager, appWidgetId)
    }

    override fun onDeleted(context: Context, appWidgetIds: IntArray) {
        val preferences = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        appWidgetIds.forEach { WidgetChoiceStore.clear(preferences, it) }
    }

    override fun onDisabled(context: Context) {
        val intent = Intent(context, CollectorWidgetProvider::class.java).setAction(ACTION_COUNTDOWN_REFRESH)
        val pending = PendingIntent.getBroadcast(context, COUNTDOWN_REQUEST, intent, pendingFlags())
        (context.getSystemService(Context.ALARM_SERVICE) as android.app.AlarmManager).cancel(pending)
    }

    companion object {
        private const val PREFS = "collector-widgets"
        private const val ACTION_PINNED = "surf.openmedia.siteview.PIN_WIDGET"
        private const val ACTION_COUNTDOWN_REFRESH = "surf.openmedia.siteview.COUNTDOWN_REFRESH"
        private const val ACTION_LOCAL_WIDGET = "surf.openmedia.siteview.LOCAL_WIDGET_ACTION"
        private const val COUNTDOWN_REQUEST = 624

        fun refresh(context: Context) {
            val manager = AppWidgetManager.getInstance(context)
            val ids = manager.getAppWidgetIds(ComponentName(context, CollectorWidgetProvider::class.java))
            ids.forEach { render(context, manager, it) }
            if (ids.isNotEmpty()) scheduleCountdownRefresh(context)
        }


        private fun scheduleCountdownRefresh(context: Context) {
            val nextMidnight = java.util.Calendar.getInstance().apply {
                add(java.util.Calendar.DAY_OF_YEAR, 1)
                set(java.util.Calendar.HOUR_OF_DAY, 0)
                set(java.util.Calendar.MINUTE, 0)
                set(java.util.Calendar.SECOND, 0)
                set(java.util.Calendar.MILLISECOND, 0)
            }
            val intent = Intent(context, CollectorWidgetProvider::class.java).setAction(ACTION_COUNTDOWN_REFRESH)
            val pending = PendingIntent.getBroadcast(context, COUNTDOWN_REQUEST, intent, pendingFlags())
            val alarms = context.getSystemService(Context.ALARM_SERVICE) as android.app.AlarmManager
            alarms.setAndAllowWhileIdle(android.app.AlarmManager.RTC, nextMidnight.timeInMillis, pending)
        }

        /** A tap on a local widget's button: save it, patch what the widgets read, redraw. */
        private fun applyLocalAction(context: Context, intent: Intent) {
            val widgetId = intent.getStringExtra("widgetId") ?: return
            val file = File(context.filesDir, SNAPSHOT_FILE)
            val snapshot = runCatching { file.readText() }.getOrNull() ?: return
            val entries = runCatching { JSONObject(snapshot).getJSONArray("widgets") }.getOrNull() ?: return
            val entry = (0 until entries.length()).map(entries::getJSONObject)
                .firstOrNull { it.text("collectorId") == "local" && it.text("widgetId") == widgetId } ?: return
            if (entry.has("interactive") && !entry.optBoolean("interactive", true)) return
            val spec = LocalSpec.fromEntry(entry) ?: return
            val action = when (intent.getStringExtra("kind")) {
                "increment" -> LocalAction.Increment(intent.getStringExtra("itemId") ?: return)
                "decrement" -> LocalAction.Decrement(intent.getStringExtra("itemId") ?: return)
                "toggle" -> LocalAction.Toggle(intent.getStringExtra("itemId") ?: return)
                else -> return
            }
            val now = LocalWidgetReducer.localSeconds(System.currentTimeMillis())
            val saved = WidgetStateStore.update(context) { stored ->
                val next = LocalWidgetReducer.apply(LocalWidgetReducer.parseWidgets(stored.optJSONObject("widgets")), widgetId, spec, action, now)
                next?.let { LocalWidgetReducer.toJson(it, stored) }
            } ?: return
            val patched = LocalWidgetReducer.patchSnapshot(snapshot, widgetId, LocalWidgetReducer.parseWidgets(saved.optJSONObject("widgets")), now)
            val temporary = File(context.filesDir, "$SNAPSHOT_FILE.tmp")
            runCatching {
                temporary.writeText(patched)
                check(temporary.renameTo(file))
            }.onSuccess { refresh(context) }
        }

        private fun localAction(context: Context, requestCode: Int, widgetId: String, kind: String, itemId: String): PendingIntent {
            val intent = Intent(context, CollectorWidgetProvider::class.java)
                .setAction(ACTION_LOCAL_WIDGET)
                .setData(Uri.parse("openmedia-widget://local/$widgetId/$kind/$itemId"))
                .putExtra("widgetId", widgetId)
                .putExtra("kind", kind)
                .putExtra("itemId", itemId)
            return PendingIntent.getBroadcast(context, requestCode, intent, pendingFlags())
        }

        private fun pendingFlags() = PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE

        private fun render(context: Context, manager: AppWidgetManager, id: Int) {
            val snapshot = runCatching { WidgetSnapshot.parse(File(context.filesDir, SNAPSHOT_FILE).readText()) }.getOrNull()
            val preferences = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            val widget = snapshot?.select(WidgetChoiceStore.read(preferences, id))
            val clickIntent = clickIntent(context, id, widget?.openTarget)
            val views = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                RemoteViews(
                    LayoutSize.entries.associate {
                        SizeF(it.minWidth.toFloat(), it.minHeight.toFloat()) to createViews(context, id, widget, clickIntent, it)
                    },
                )
            } else {
                val options = manager.getAppWidgetOptions(id)
                val width = options.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH)
                val height = options.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT)
                val size = LayoutSize.entries.lastOrNull { width >= it.minWidth && height >= it.minHeight } ?: LayoutSize.TINY
                createViews(context, id, widget, clickIntent, size)
            }
            manager.updateAppWidget(id, views)
        }

        /** The layouts by size, smallest first, each with the least space (in dp) its content fits in. */
        private enum class LayoutSize(
            val minWidth: Int,
            val minHeight: Int,
            val layout: Int,
            val metricLayout: Int,
            val rows: Int,
            val valueSp: Float,
            val chartWidthDp: Int,
            val chartHeightDp: Int,
        ) {
            /** One launcher cell high: a single value, without its change or chart. */
            TINY(110, 70, R.layout.collector_widget, R.layout.collector_widget_metric, 2, 26f, 120, 32),
            SMALL(110, 150, R.layout.collector_widget, R.layout.collector_widget_metric, 3, 26f, 120, 32),
            MEDIUM(250, 180, R.layout.collector_widget_medium, R.layout.collector_widget_metric, 4, 36f, 240, 52),
            LARGE(250, 260, R.layout.collector_widget_large, R.layout.collector_widget_metric_large, 5, 48f, 240, 96),
        }

        private fun clickIntent(context: Context, requestCode: Int, target: String?): PendingIntent? {
            val launch = context.packageManager.getLaunchIntentForPackage(context.packageName) ?: return null
            if (!target.isNullOrBlank()) launch.data = Uri.parse(target)
            return PendingIntent.getActivity(
                context,
                requestCode,
                launch,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
        }

        private enum class StateKind { OFF, ERROR, EMPTY, NONE }

        private fun createViews(context: Context, id: Int, widget: SnapshotWidget?, clickIntent: PendingIntent?, size: LayoutSize): RemoteViews {
            val views = RemoteViews(context.packageName, size.layout)
            clickIntent?.let { views.setOnClickPendingIntent(R.id.widget_root, it) }
            views.setViewVisibility(R.id.widget_headline, View.GONE)
            views.setViewVisibility(R.id.widget_metrics, View.GONE)
            views.setViewVisibility(R.id.widget_rows, View.GONE)
            views.setViewVisibility(R.id.widget_state, View.GONE)
            // The launcher draws an update onto the views it already has, so a row that is only
            // added would join those of every update before it.
            views.removeAllViews(R.id.widget_rows)
            views.removeAllViews(R.id.widget_metric_row_top)
            views.removeAllViews(R.id.widget_metric_row_bottom)

            val look = WidgetLook.from(widget?.theme)
            val accent = accentColor(context, look)
            views.setInt(
                R.id.widget_root,
                "setBackgroundResource",
                if (look.transparent) R.drawable.collector_widget_background_clear else R.drawable.collector_widget_background,
            )

            if (widget == null) {
                showHeader(views, context, context.getString(R.string.widget_title), null, accent, false)
                showState(views, context, StateKind.NONE, size)
                return views
            }

            val stale = widget.status == "stale"
            val dot = when (widget.status) {
                "error" -> context.getColor(R.color.widget_bad)
                "stale" -> context.getColor(R.color.widget_warn)
                else -> accent
            }
            showHeader(views, context, widget.name, widget.updatedAt, dot, stale)

            if (!WidgetFormatting.hasData(widget)) {
                val kind = when (widget.status) {
                    "off" -> StateKind.OFF
                    "error" -> StateKind.ERROR
                    else -> StateKind.EMPTY
                }
                showState(views, context, kind, size)
                return views
            }
            when (widget.template) {
                "metrics" -> showMetrics(views, context, widget.tiles, size)
                "counter" ->
                    if (canTap(widget, size)) showCounters(views, context, widget, id, size)
                    else showMetrics(views, context, widget.tiles, size)
                "list", "watchlist", "checklist" ->
                    showRows(views, context, widget.rows, size, id, ranked = widget.template == "list", tapWidget = widget.takeIf { canTap(it, size) && it.template == "checklist" })
                else -> showHeadline(views, context, widget, size, look, accent)
            }
            return views
        }

        private fun showHeader(views: RemoteViews, context: Context, title: String, updatedAt: Long?, dot: Int, stale: Boolean) {
            views.setTextViewText(R.id.widget_title, title)
            views.setInt(R.id.widget_dot, "setColorFilter", dot)
            val age = updatedAt?.let { WidgetText.age(it) }.orEmpty()
            views.setTextViewText(R.id.widget_updated, age)
            views.setTextColor(R.id.widget_updated, context.getColor(if (stale) R.color.widget_warn else R.color.widget_secondary))
            views.setViewVisibility(R.id.widget_updated, if (age.isEmpty()) View.GONE else View.VISIBLE)
        }

        private fun showState(views: RemoteViews, context: Context, kind: StateKind, size: LayoutSize) {
            val (icon, circle, color, title, hint) = when (kind) {
                StateKind.OFF -> StateStyle(R.drawable.collector_widget_ic_off, R.drawable.collector_widget_state_circle, R.color.widget_neutral, R.string.widget_off, R.string.widget_off_hint)
                StateKind.ERROR -> StateStyle(R.drawable.collector_widget_ic_alert, R.drawable.collector_widget_state_circle_bad, R.color.widget_bad, R.string.widget_error, R.string.widget_error_hint)
                StateKind.EMPTY -> StateStyle(R.drawable.collector_widget_ic_empty, R.drawable.collector_widget_state_circle, R.color.widget_neutral, R.string.widget_empty, R.string.widget_empty_hint)
                StateKind.NONE -> StateStyle(R.drawable.collector_widget_ic_empty, R.drawable.collector_widget_state_circle, R.color.widget_neutral, R.string.widget_choose, R.string.widget_open_app)
            }
            views.setImageViewResource(R.id.widget_state_icon, icon)
            views.setInt(R.id.widget_state_icon, "setBackgroundResource", circle)
            views.setInt(R.id.widget_state_icon, "setColorFilter", context.getColor(color))
            views.setTextViewText(R.id.widget_state_title, context.getString(title))
            views.setTextViewText(R.id.widget_state_hint, context.getString(hint))
            views.setViewVisibility(R.id.widget_state_hint, if (size <= LayoutSize.SMALL) View.GONE else View.VISIBLE)
            views.setViewVisibility(R.id.widget_state, View.VISIBLE)
        }

        private data class StateStyle(val icon: Int, val circle: Int, val color: Int, val title: Int, val hint: Int)

        private fun showHeadline(views: RemoteViews, context: Context, widget: SnapshotWidget, size: LayoutSize, look: WidgetLook, accent: Int) {
            val headline = widget.headline ?: return
            val value = widget.target?.let { WidgetText.countdown(it) }
                ?: WidgetFormatting.value(headline.text("value"), headline.text("unit"))
            views.setTextViewText(R.id.widget_headline_label, headline.text("label"))
            views.setTextViewText(R.id.widget_headline_value, value)
            views.setTextViewTextSize(R.id.widget_headline_value, TypedValue.COMPLEX_UNIT_SP, WidgetFormatting.valueSize(size.valueSp * (if (look.compact) COMPACT_SCALE else 1f), value))
            val delta = headline.optJSONObject("delta")
            if (styleDelta(views, context, R.id.widget_headline_delta, delta, pill = true) && size > LayoutSize.TINY) {
                views.setTextViewText(R.id.widget_headline_caption, context.getString(R.string.widget_vs_previous))
                views.setViewVisibility(R.id.widget_headline_caption, if (size <= LayoutSize.SMALL) View.GONE else View.VISIBLE)
                views.setViewVisibility(R.id.widget_headline_delta_row, View.VISIBLE)
            } else views.setViewVisibility(R.id.widget_headline_delta_row, View.GONE)
            val gauge = widget.gauge
            if (gauge != null && size > LayoutSize.TINY) {
                views.setImageViewBitmap(R.id.widget_chart, gaugeBitmap(context, gauge.optDouble("fraction", 0.0), gauge.text("style") == "ring", size, accent))
                views.setContentDescription(R.id.widget_chart, WidgetText.gauge(context, gauge.optDouble("fraction", 0.0)))
                views.setViewVisibility(R.id.widget_chart, View.VISIBLE)
            } else if (widget.template == "spark" && widget.spark.size > 1 && size > LayoutSize.TINY) {
                views.setImageViewBitmap(R.id.widget_chart, sparkline(context, widget.spark, size, accent))
                views.setContentDescription(R.id.widget_chart, context.getString(R.string.widget_sparkline))
                views.setViewVisibility(R.id.widget_chart, View.VISIBLE)
            } else views.setViewVisibility(R.id.widget_chart, View.GONE)
            views.setTextColor(
                R.id.widget_headline_value,
                widget.tone?.let { toneColor(context, JSONObject().put("tone", it)) } ?: context.getColor(R.color.widget_primary),
            )
            views.setViewVisibility(R.id.widget_headline, View.VISIBLE)
        }

        /** Buttons on a local widget need two launcher cells of height; one cell is display-only. */
        private fun canTap(widget: SnapshotWidget, size: LayoutSize): Boolean =
            widget.collectorId == "local" && widget.interactive != false && size > LayoutSize.TINY

        private fun showCounters(views: RemoteViews, context: Context, widget: SnapshotWidget, appWidgetId: Int, size: LayoutSize) {
            val perRow = if (size == LayoutSize.SMALL) 1 else 2
            val visible = widget.tiles.filter { it.text("id").isNotBlank() }.take(if (size == LayoutSize.LARGE) 4 else 2)
            val top = RemoteViews(context.packageName, R.layout.collector_widget_metric_row)
            val bottom = RemoteViews(context.packageName, R.layout.collector_widget_metric_row)
            visible.forEachIndexed { index, tile ->
                val id = tile.text("id")
                val cell = RemoteViews(context.packageName, R.layout.collector_widget_counter)
                cell.setTextViewText(R.id.widget_counter_label, tile.text("label"))
                cell.setTextViewText(R.id.widget_counter_value, WidgetFormatting.value(tile.text("value"), tile.text("unit")))
                cell.setContentDescription(R.id.widget_counter_minus, context.getString(R.string.widget_subtract, tile.text("label")))
                cell.setContentDescription(R.id.widget_counter_plus, context.getString(R.string.widget_add, tile.text("label")))
                cell.setOnClickPendingIntent(R.id.widget_counter_minus, localAction(context, appWidgetId * 1000 + index * 2 + 1, widget.widgetId, "decrement", id))
                cell.setOnClickPendingIntent(R.id.widget_counter_plus, localAction(context, appWidgetId * 1000 + index * 2 + 2, widget.widgetId, "increment", id))
                (if (index < perRow) top else bottom).addView(R.id.widget_metric_cells, cell)
            }
            views.addView(R.id.widget_metric_row_top, top)
            if (visible.size > perRow) views.addView(R.id.widget_metric_row_bottom, bottom)
            views.setViewVisibility(R.id.widget_metric_row_bottom, if (visible.size > perRow) View.VISIBLE else View.GONE)
            views.setViewVisibility(R.id.widget_metrics, View.VISIBLE)
        }

        private fun showMetrics(views: RemoteViews, context: Context, tiles: List<JSONObject>, size: LayoutSize) {
            val perRow = if (size <= LayoutSize.SMALL) 1 else 2
            val visible = tiles.take(if (size == LayoutSize.TINY) 1 else perRow * 2)
            val top = RemoteViews(context.packageName, R.layout.collector_widget_metric_row)
            val bottom = RemoteViews(context.packageName, R.layout.collector_widget_metric_row)
            visible.forEachIndexed { index, tile ->
                val cell = RemoteViews(context.packageName, size.metricLayout)
                cell.setTextViewText(R.id.widget_metric_label, tile.text("label"))
                cell.setTextViewText(R.id.widget_metric_value, WidgetFormatting.value(tile.text("value"), tile.text("unit")))
                styleDelta(cell, context, R.id.widget_metric_delta, tile.optJSONObject("delta"), pill = false)
                (if (index < perRow) top else bottom).addView(R.id.widget_metric_cells, cell)
            }
            views.addView(R.id.widget_metric_row_top, top)
            if (visible.size > perRow) views.addView(R.id.widget_metric_row_bottom, bottom)
            views.setViewVisibility(R.id.widget_metric_row_bottom, if (visible.size > perRow) View.VISIBLE else View.GONE)
            views.setViewVisibility(R.id.widget_metrics, View.VISIBLE)
        }

        private fun showRows(views: RemoteViews, context: Context, rows: List<JSONObject>, size: LayoutSize, widgetId: Int, ranked: Boolean, tapWidget: SnapshotWidget? = null) {
            val small = size <= LayoutSize.SMALL
            // A tick target needs height: an interactive checklist shows fewer rows.
            val limit = if (tapWidget != null) (if (size == LayoutSize.LARGE) 4 else 2) else size.rows
            rows.take(limit).forEachIndexed { index, row ->
                val line = RemoteViews(context.packageName, R.layout.collector_widget_row)
                if (index == 0) line.setViewVisibility(R.id.widget_row_divider, View.GONE)
                if (tapWidget != null && row.text("id").isNotBlank()) {
                    val mark = if (row.optBoolean("checked")) "\u2611 " else "\u2610 "
                    line.setTextViewText(R.id.widget_row_title, mark + row.text("title"))
                    line.setOnClickPendingIntent(R.id.widget_row, localAction(context, widgetId * 1000 + index + 1, tapWidget.widgetId, "toggle", row.text("id")))
                } else line.setTextViewText(R.id.widget_row_title, row.text("title"))
                if (ranked && !small) {
                    line.setTextViewText(R.id.widget_row_rank, (index + 1).toString())
                    line.setViewVisibility(R.id.widget_row_rank, View.VISIBLE)
                }
                val subtitle = row.text("subtitle")
                if (!small && subtitle.isNotBlank()) {
                    line.setTextViewText(R.id.widget_row_subtitle, subtitle)
                    line.setViewVisibility(R.id.widget_row_subtitle, View.VISIBLE)
                }
                val hasDelta = styleDelta(line, context, R.id.widget_row_delta, row.optJSONObject("delta"), pill = true)
                val value = WidgetText.rowValue(context, row)
                if (value.isBlank() || (small && hasDelta)) line.setViewVisibility(R.id.widget_row_value, View.GONE)
                else line.setTextViewText(R.id.widget_row_value, value)
                row.text("openTarget").takeIf { it.isNotBlank() }?.let { target ->
                    clickIntent(context, widgetId * 100 + index + 1, target)?.let {
                        line.setOnClickPendingIntent(R.id.widget_row, it)
                    }
                }
                views.addView(R.id.widget_rows, line)
            }
            views.setViewVisibility(R.id.widget_rows, View.VISIBLE)
        }

        private fun styleDelta(views: RemoteViews, context: Context, id: Int, delta: JSONObject?, pill: Boolean): Boolean {
            val text = WidgetFormatting.arrowDelta(delta)
            if (text == null) {
                views.setViewVisibility(id, View.GONE)
                return false
            }
            views.setTextViewText(id, text)
            views.setTextColor(id, toneColor(context, delta))
            if (pill) views.setInt(id, "setBackgroundResource", pillBackground(delta))
            views.setViewVisibility(id, View.VISIBLE)
            return true
        }

        private fun pillBackground(delta: JSONObject?): Int = when (delta?.text("tone")) {
            "good" -> R.drawable.collector_widget_pill_good
            "bad" -> R.drawable.collector_widget_pill_bad
            else -> R.drawable.collector_widget_pill_neutral
        }

        /** The accent a widget asks for by name, else the platform's (Material You on Android 12+). */
        private fun accentColor(context: Context, look: WidgetLook): Int {
            val night = (context.resources.configuration.uiMode and android.content.res.Configuration.UI_MODE_NIGHT_MASK) ==
                android.content.res.Configuration.UI_MODE_NIGHT_YES
            return WidgetAccents.color(look.accent, night) ?: context.getColor(R.color.widget_accent)
        }

        private const val COMPACT_SCALE = 0.8f

        private fun toneColor(context: Context, delta: JSONObject?): Int = when (delta?.text("tone")) {
            "good" -> context.getColor(R.color.widget_good)
            "bad" -> context.getColor(R.color.widget_bad)
            else -> context.getColor(R.color.widget_neutral)
        }

        private fun sparkline(context: Context, values: List<Double>, size: LayoutSize, accent: Int): Bitmap {
            val density = context.resources.displayMetrics.density
            val bitmap = Bitmap.createBitmap(
                (size.chartWidthDp * density).toInt().coerceAtLeast(2),
                (size.chartHeightDp * density).toInt().coerceAtLeast(2),
                Bitmap.Config.ARGB_8888,
            )
            val inset = 5f * density
            val width = bitmap.width - inset * 2
            val height = bitmap.height - inset * 2
            val low = values.minOrNull() ?: 0.0
            val span = (values.maxOrNull() ?: low) - low
            val line = Path()
            var endX = 0f
            var endY = 0f
            values.forEachIndexed { index, value ->
                val x = inset + index * width / (values.size - 1)
                val y = inset + height - if (span == 0.0) height / 2 else ((value - low) / span * height).toFloat()
                if (index == 0) line.moveTo(x, y) else line.lineTo(x, y)
                endX = x
                endY = y
            }
            val area = Path(line).apply {
                lineTo(endX, bitmap.height.toFloat())
                lineTo(inset, bitmap.height.toFloat())
                close()
            }
            val canvas = Canvas(bitmap)
            val paint = Paint(Paint.ANTI_ALIAS_FLAG)
            paint.shader = LinearGradient(0f, 0f, 0f, bitmap.height.toFloat(), (accent and 0x00FFFFFF) or 0x52000000, accent and 0x00FFFFFF, Shader.TileMode.CLAMP)
            canvas.drawPath(area, paint)
            paint.shader = null
            paint.color = accent
            paint.strokeWidth = 2f * density
            paint.style = Paint.Style.STROKE
            paint.strokeCap = Paint.Cap.ROUND
            paint.strokeJoin = Paint.Join.ROUND
            canvas.drawPath(line, paint)
            paint.style = Paint.Style.FILL
            paint.color = (accent and 0x00FFFFFF) or 0x40000000
            canvas.drawCircle(endX, endY, 5f * density, paint)
            paint.color = accent
            canvas.drawCircle(endX, endY, 3f * density, paint)
            return bitmap
        }

        /** A bar or a ring filled to `fraction` (0 to 1), in the same box the sparkline uses. */
        private fun gaugeBitmap(context: Context, fraction: Double, ring: Boolean, size: LayoutSize, accent: Int): Bitmap {
            val density = context.resources.displayMetrics.density
            val bitmap = Bitmap.createBitmap(
                (size.chartWidthDp * density).toInt().coerceAtLeast(2),
                (size.chartHeightDp * density).toInt().coerceAtLeast(2),
                Bitmap.Config.ARGB_8888,
            )
            val filled = GaugeGeometry.clamp(fraction)
            val track = (accent and 0x00FFFFFF) or 0x33000000
            val canvas = Canvas(bitmap)
            val paint = Paint(Paint.ANTI_ALIAS_FLAG)
            if (ring) {
                val stroke = (bitmap.height * 0.16f).coerceAtLeast(3f * density)
                val diameter = bitmap.height - stroke
                val left = (bitmap.width - diameter) / 2f
                val box = android.graphics.RectF(left, stroke / 2f, left + diameter, stroke / 2f + diameter)
                paint.style = Paint.Style.STROKE
                paint.strokeWidth = stroke
                paint.strokeCap = Paint.Cap.ROUND
                paint.color = track
                canvas.drawArc(box, 0f, 360f, false, paint)
                paint.color = accent
                if (filled > 0.0) canvas.drawArc(box, -90f, (filled * 360.0).toFloat(), false, paint)
            } else {
                val thickness = (bitmap.height * 0.28f).coerceIn(6f * density, 14f * density)
                val top = (bitmap.height - thickness) / 2f
                val radius = thickness / 2f
                paint.style = Paint.Style.FILL
                paint.color = track
                canvas.drawRoundRect(0f, top, bitmap.width.toFloat(), top + thickness, radius, radius, paint)
                paint.color = accent
                val end = GaugeGeometry.fillWidth(bitmap.width.toFloat(), thickness, filled)
                if (end > 0f) canvas.drawRoundRect(0f, top, end, top + thickness, radius, radius, paint)
            }
            return bitmap
        }

        internal fun statusText(status: String): Int? = when (status) {
            "ok" -> null
            "stale" -> R.string.widget_stale
            "off" -> R.string.widget_off
            "error" -> R.string.widget_error
            else -> R.string.widget_empty
        }
    }
}

private fun JSONArray?.numberValues(): List<Double> = this?.let { array ->
    (0 until array.length()).mapNotNull { index -> array.optDouble(index).takeUnless(Double::isNaN) }
}.orEmpty()

private fun JSONArray?.objects(): List<JSONObject> = this?.let { array ->
    (0 until array.length()).mapNotNull(array::optJSONObject)
}.orEmpty()

/** The arithmetic behind the progress gauge, apart from the canvas so it can be tested. */
internal object GaugeGeometry {
    fun clamp(fraction: Double): Double = if (fraction.isNaN()) 0.0 else fraction.coerceIn(0.0, 1.0)

    /** Width of the filled part of a bar: a rounded cap is never narrower than its own height. */
    fun fillWidth(total: Float, thickness: Float, fraction: Double): Float {
        val clamped = clamp(fraction)
        return if (clamped <= 0.0) 0f else maxOf(thickness, (total * clamped).toFloat())
    }
}

internal const val SNAPSHOT_FILE = "collectors-widget.json"
