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
import android.graphics.Paint
import android.graphics.Path
import android.os.Build
import android.util.SizeF
import android.view.View
import android.widget.RemoteViews
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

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
)

internal data class WidgetSnapshot(val default: WidgetChoice?, val widgets: List<SnapshotWidget>) {
    fun select(choice: WidgetChoice?): SnapshotWidget? {
        val selected = choice ?: default ?: return null
        return widgets.firstOrNull { it.collectorId == selected.collectorId && it.widgetId == selected.widgetId }
    }

    companion object {
        fun parse(json: String): WidgetSnapshot {
            val root = JSONObject(json)
            require(root.getInt("schema") == 2) { "unsupported widget snapshot schema" }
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

    fun delta(delta: JSONObject?, withContext: Boolean = false): String? {
        val text = delta?.optString("text")?.takeIf(String::isNotBlank) ?: return null
        return if (withContext) "$text vs previous run" else text
    }

    fun preview(widget: SnapshotWidget): String = when {
        widget.headline != null -> value(widget.headline.optString("value"), widget.headline.optString("unit"))
        widget.tiles.isNotEmpty() -> value(widget.tiles.first().optString("label"), widget.tiles.first().optString("value"))
        widget.rows.isNotEmpty() -> value(widget.rows.first().optString("title"), widget.rows.first().optString("value"))
        else -> ""
    }
}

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
        super.onReceive(context, intent)
    }

    override fun onEnabled(context: Context) = refresh(context)

    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        ids.forEach { render(context, manager, it) }
    }

    override fun onAppWidgetOptionsChanged(context: Context, manager: AppWidgetManager, appWidgetId: Int, newOptions: android.os.Bundle) {
        render(context, manager, appWidgetId)
    }

    override fun onDeleted(context: Context, appWidgetIds: IntArray) {
        val preferences = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        appWidgetIds.forEach { WidgetChoiceStore.clear(preferences, it) }
    }

    companion object {
        private const val PREFS = "collector-widgets"
        private const val ACTION_PINNED = "surf.openmedia.siteview.PIN_WIDGET"

        fun refresh(context: Context) {
            val manager = AppWidgetManager.getInstance(context)
            manager.getAppWidgetIds(ComponentName(context, CollectorWidgetProvider::class.java))
                .forEach { render(context, manager, it) }
        }

        private fun render(context: Context, manager: AppWidgetManager, id: Int) {
            val snapshot = runCatching { WidgetSnapshot.parse(File(context.filesDir, SNAPSHOT_FILE).readText()) }.getOrNull()
            val preferences = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            val widget = snapshot?.select(WidgetChoiceStore.read(preferences, id))
            val clickIntent = context.packageManager.getLaunchIntentForPackage(context.packageName)
                ?.let { PendingIntent.getActivity(context, id, it, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE) }
            val views = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                RemoteViews(
                    mapOf(
                        SizeF(110f, 70f) to createViews(context, widget, clickIntent, LayoutSize.SMALL),
                        SizeF(180f, 110f) to createViews(context, widget, clickIntent, LayoutSize.MEDIUM),
                        SizeF(250f, 180f) to createViews(context, widget, clickIntent, LayoutSize.LARGE),
                    ),
                )
            } else {
                val options = manager.getAppWidgetOptions(id)
                val width = options.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH)
                val height = options.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT)
                val size = if (width >= 250 && height >= 180) LayoutSize.LARGE else if (width >= 180) LayoutSize.MEDIUM else LayoutSize.SMALL
                createViews(context, widget, clickIntent, size)
            }
            manager.updateAppWidget(id, views)
        }

        private enum class LayoutSize(val layout: Int, val rows: Int) {
            SMALL(R.layout.collector_widget, 3),
            MEDIUM(R.layout.collector_widget_medium, 4),
            LARGE(R.layout.collector_widget_large, 5),
        }

        private fun createViews(context: Context, widget: SnapshotWidget?, clickIntent: PendingIntent?, size: LayoutSize): RemoteViews {
            val views = RemoteViews(context.packageName, size.layout)
            clickIntent?.let { views.setOnClickPendingIntent(R.id.widget_root, it) }
            views.setTextViewText(R.id.widget_title, widget?.name ?: context.getString(R.string.widget_title))
            views.setViewVisibility(R.id.widget_status, View.GONE)
            views.setViewVisibility(R.id.widget_headline, View.GONE)
            views.setViewVisibility(R.id.widget_chart, View.GONE)
            views.setViewVisibility(R.id.widget_metrics, View.GONE)
            views.setViewVisibility(R.id.widget_rows, View.GONE)

            if (widget == null) {
                showStatus(views, context.getString(R.string.widget_open_app))
                views.setTextViewText(R.id.widget_updated, "")
                return views
            }

            val statusMessage = when (widget.status) {
                "stale" -> context.getString(R.string.widget_stale)
                "off" -> context.getString(R.string.widget_off_action)
                "error" -> context.getString(R.string.widget_error_action)
                "empty" -> context.getString(R.string.widget_empty_action)
                else -> null
            }
            if (statusMessage != null) {
                views.setTextViewText(R.id.widget_status, statusMessage)
                views.setViewVisibility(R.id.widget_status, View.VISIBLE)
            }
            if (widget.status == "off" || widget.status == "error" || widget.status == "empty") {
                views.setTextViewText(R.id.widget_updated, "")
                return views
            }

            if (widget.updatedAt == null) {
                showStatus(views, context.getString(R.string.widget_open_app))
                return views
            }
            when (widget.template) {
                "metrics" -> showMetrics(views, context, widget.tiles)
                "list", "watchlist" -> showRows(views, context, widget.rows, size.rows)
                else -> showHeadline(views, context, widget)
            }
            val updated = widget.updatedAt?.let { ageText(context, it) }.orEmpty()
            views.setTextViewText(R.id.widget_updated, updated)
            views.setViewVisibility(R.id.widget_updated, if (updated.isEmpty()) View.GONE else View.VISIBLE)
            return views
        }

        private fun showStatus(views: RemoteViews, message: String) {
            views.setTextViewText(R.id.widget_status, message)
            views.setViewVisibility(R.id.widget_status, View.VISIBLE)
            views.setTextViewText(R.id.widget_updated, "")
        }

        private fun showHeadline(views: RemoteViews, context: Context, widget: SnapshotWidget) {
            val headline = widget.headline
            if (headline == null) {
                showStatus(views, context.getString(R.string.widget_open_app))
                return
            }
            views.setTextViewText(R.id.widget_headline_label, headline.optString("label"))
            views.setTextViewText(R.id.widget_headline_value, WidgetFormatting.value(headline.optString("value"), headline.optString("unit")))
            views.setTextColor(R.id.widget_headline_value, context.getColor(R.color.widget_primary))
            views.setViewVisibility(R.id.widget_headline, View.VISIBLE)
            val delta = headline.optJSONObject("delta")
            val deltaText = WidgetFormatting.delta(delta, withContext = true)
            if (deltaText != null) {
                views.setTextViewText(R.id.widget_headline_delta, deltaText)
                views.setTextColor(R.id.widget_headline_delta, toneColor(context, delta))
                views.setViewVisibility(R.id.widget_headline_delta, View.VISIBLE)
            } else views.setViewVisibility(R.id.widget_headline_delta, View.GONE)
            if (widget.template == "spark" && widget.spark.size > 1) {
                views.setImageViewBitmap(R.id.widget_chart, sparkline(context, widget.spark))
                views.setContentDescription(R.id.widget_chart, context.getString(R.string.widget_sparkline_description))
                views.setViewVisibility(R.id.widget_chart, View.VISIBLE)
            }
        }

        private fun showMetrics(views: RemoteViews, context: Context, tiles: List<JSONObject>) {
            if (tiles.isEmpty()) {
                showStatus(views, context.getString(R.string.widget_empty_action))
                return
            }
            val top = RemoteViews(context.packageName, R.layout.collector_widget_metric_row)
            val bottom = RemoteViews(context.packageName, R.layout.collector_widget_metric_row)
            val values = tiles.take(4)
            values.forEachIndexed { index, tile ->
                val row = if (index < 2) top else bottom
                val cell = RemoteViews(context.packageName, R.layout.collector_widget_metric)
                cell.setTextViewText(R.id.widget_metric_label, tile.optString("label"))
                cell.setTextViewText(R.id.widget_metric_value, WidgetFormatting.value(tile.optString("value"), tile.optString("unit")))
                val delta = tile.optJSONObject("delta")
                val deltaText = WidgetFormatting.delta(delta)
                if (deltaText != null) {
                    cell.setTextViewText(R.id.widget_metric_delta, deltaText)
                    cell.setTextColor(R.id.widget_metric_delta, toneColor(context, delta))
                    cell.setViewVisibility(R.id.widget_metric_delta, View.VISIBLE)
                } else cell.setViewVisibility(R.id.widget_metric_delta, View.GONE)
                row.addView(R.id.widget_metric_cells, cell)
            }
            views.addView(R.id.widget_metric_row_top, top)
            views.addView(R.id.widget_metric_row_bottom, bottom)
            views.setViewVisibility(R.id.widget_metrics, View.VISIBLE)
        }

        private fun showRows(views: RemoteViews, context: Context, rows: List<JSONObject>, limit: Int) {
            rows.take(limit).forEach { row ->
                val line = RemoteViews(context.packageName, R.layout.collector_widget_row)
                line.setTextViewText(R.id.widget_row_title, row.optString("title"))
                line.setTextViewText(R.id.widget_row_value, row.optString("value"))
                val delta = row.optJSONObject("delta")
                val deltaText = WidgetFormatting.delta(delta)
                if (deltaText != null) {
                    line.setTextViewText(R.id.widget_row_delta, deltaText)
                    line.setTextColor(R.id.widget_row_delta, toneColor(context, delta))
                    line.setViewVisibility(R.id.widget_row_delta, View.VISIBLE)
                } else line.setViewVisibility(R.id.widget_row_delta, View.GONE)
                views.addView(R.id.widget_rows, line)
            }
            if (rows.isEmpty()) showStatus(views, context.getString(R.string.widget_empty_action))
            else views.setViewVisibility(R.id.widget_rows, View.VISIBLE)
        }

        private fun toneColor(context: Context, delta: JSONObject?): Int = when (delta?.optString("tone")) {
            "good" -> context.getColor(R.color.widget_good)
            "bad" -> context.getColor(R.color.widget_bad)
            else -> context.getColor(R.color.widget_neutral)
        }

        private fun ageText(context: Context, timestamp: Long): String {
            val seconds = (System.currentTimeMillis() / 1000 - timestamp).coerceAtLeast(0)
            return when {
                seconds < 60 -> context.getString(R.string.widget_just_now)
                seconds < 3600 -> context.getString(R.string.widget_age_minutes, seconds / 60)
                seconds < 86400 -> context.getString(R.string.widget_age_hours, seconds / 3600)
                else -> context.getString(R.string.widget_age_days, seconds / 86400)
            }
        }

        private fun sparkline(context: Context, values: List<Double>): Bitmap {
            val bitmap = Bitmap.createBitmap(400, 88, Bitmap.Config.ARGB_8888)
            val low = values.minOrNull() ?: 0.0
            val span = (values.maxOrNull() ?: low) - low
            val path = Path()
            var endX = 0f
            var endY = 0f
            values.forEachIndexed { index, value ->
                val x = index * (bitmap.width - 12f) / (values.size - 1) + 6f
                val y = bitmap.height - 8f - if (span == 0.0) (bitmap.height - 16f) / 2 else ((value - low) / span * (bitmap.height - 16f)).toFloat()
                if (index == 0) path.moveTo(x, y) else path.lineTo(x, y)
                endX = x
                endY = y
            }
            val canvas = Canvas(bitmap)
            val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                color = context.getColor(R.color.widget_accent)
                strokeWidth = 4f
                style = Paint.Style.STROKE
                strokeCap = Paint.Cap.ROUND
                strokeJoin = Paint.Join.ROUND
            }
            canvas.drawPath(path, paint)
            paint.style = Paint.Style.FILL
            canvas.drawCircle(endX, endY, 6f, paint)
            return bitmap
        }

        internal fun statusText(status: String): String = when (status) {
            "ok" -> ""
            "stale" -> "Stale"
            "off" -> "Off"
            "error" -> "Error"
            else -> "No data"
        }
    }
}

private fun JSONArray?.numberValues(): List<Double> = this?.let { array ->
    (0 until array.length()).mapNotNull { index -> array.optDouble(index).takeUnless(Double::isNaN) }
}.orEmpty()

private fun JSONArray?.objects(): List<JSONObject> = this?.let { array ->
    (0 until array.length()).mapNotNull(array::optJSONObject)
}.orEmpty()

internal const val SNAPSHOT_FILE = "collectors-widget.json"
