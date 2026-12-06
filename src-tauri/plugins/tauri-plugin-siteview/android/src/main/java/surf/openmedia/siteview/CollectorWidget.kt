package surf.openmedia.siteview

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.view.View
import android.widget.RemoteViews
import org.json.JSONObject
import java.io.File

internal data class WidgetChoice(val collectorId: String, val widgetId: String)
internal data class SnapshotWidget(val collectorId: String, val collectorName: String, val widgetId: String, val name: String, val template: String, val status: String, val updatedAt: Long?, val headline: JSONObject?, val spark: List<Double>, val tiles: List<JSONObject>, val rows: List<JSONObject>)
internal data class WidgetSnapshot(val default: WidgetChoice?, val widgets: List<SnapshotWidget>) {
    fun select(choice: WidgetChoice?): SnapshotWidget? {
        val selected = choice ?: default ?: return null
        return widgets.firstOrNull { it.collectorId == selected.collectorId && it.widgetId == selected.widgetId }
    }
    companion object {
        fun parse(json: String): WidgetSnapshot {
            val root = JSONObject(json)
            require(root.getInt("schema") == 2)
            val defaultJson = root.optJSONObject("default")
            val default = defaultJson?.let { WidgetChoice(it.getString("collectorId"), it.getString("widgetId")) }
            val widgets = root.getJSONArray("widgets").let { array -> (0 until array.length()).map { index ->
                val item = array.getJSONObject(index)
                fun objects(name: String) = item.optJSONArray(name)?.let { values -> (0 until values.length()).mapNotNull(values::optJSONObject) }.orEmpty()
                val spark = item.optJSONArray("spark")?.let { values -> (0 until values.length()).mapNotNull { values.optDouble(it).takeUnless(Double::isNaN) } }.orEmpty()
                SnapshotWidget(item.getString("collectorId"), item.getString("collectorName"), item.getString("widgetId"), item.getString("name"), item.getString("template"), item.getString("status"), item.optLong("updatedAt").takeIf { !item.isNull("updatedAt") }, item.optJSONObject("headline"), spark, objects("tiles"), objects("rows"))
            } }
            return WidgetSnapshot(default, widgets)
        }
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
                prefs.edit().putString("$id.collector", collector).putString("$id.widget", widget)
                    .remove("pending.collector").remove("pending.widget").apply()
                render(context, AppWidgetManager.getInstance(context), id)
            }
            return
        }
        super.onReceive(context, intent)
    }
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) { ids.forEach { render(context, manager, it) } }
    override fun onDeleted(context: Context, appWidgetIds: IntArray) {
        val editor = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit()
        appWidgetIds.forEach { editor.remove("$it.collector").remove("$it.widget") }
        editor.apply()
    }

    companion object {
        private const val PREFS = "collector-widgets"
        private const val ACTION_PINNED = "surf.openmedia.siteview.PIN_WIDGET"
        fun refresh(context: Context) {
            val manager = AppWidgetManager.getInstance(context)
            manager.getAppWidgetIds(ComponentName(context, CollectorWidgetProvider::class.java)).forEach { render(context, manager, it) }
        }
        private fun render(context: Context, manager: AppWidgetManager, id: Int) {
            val options = manager.getAppWidgetOptions(id)
            val width = options.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH)
            val height = options.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT)
            val layout = if (width >= 250 && height >= 180) R.layout.collector_widget_large else if (width >= 180) R.layout.collector_widget_medium else R.layout.collector_widget
            val views = RemoteViews(context.packageName, layout)
            context.packageManager.getLaunchIntentForPackage(context.packageName)?.let { intent ->
                views.setOnClickPendingIntent(R.id.widget_root, PendingIntent.getActivity(context, id, intent, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE))
            }
            val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            val choice = prefs.getString("$id.collector", null)?.let { WidgetChoice(it, prefs.getString("$id.widget", "") ?: "") }
            val snapshot = runCatching { WidgetSnapshot.parse(File(context.filesDir, SNAPSHOT_FILE).readText()) }.getOrNull()
            val widget = snapshot?.select(choice)
            if (widget == null) {
                views.setTextViewText(R.id.widget_title, context.getString(R.string.widget_title))
                views.setTextViewText(R.id.widget_value, context.getString(R.string.widget_open_app))
                views.setTextViewText(R.id.widget_detail, "")
                views.setViewVisibility(R.id.widget_chart, View.GONE)
            } else {
                views.setTextViewText(R.id.widget_title, widget.name)
                val age = widget.updatedAt?.let { age(context, it) }.orEmpty()
                val status = when (widget.status) {
                    "ok" -> ""
                    "stale" -> context.getString(R.string.widget_stale)
                    "off" -> context.getString(R.string.widget_off)
                    "error" -> context.getString(R.string.widget_error)
                    else -> context.getString(R.string.widget_empty)
                }
                views.setTextViewText(R.id.widget_detail, listOf(status, age).filter(String::isNotEmpty).joinToString(" · "))
                when (widget.status) {
                    "empty" -> views.setTextViewText(R.id.widget_value, context.getString(R.string.widget_empty))
                    "off" -> views.setTextViewText(R.id.widget_value, context.getString(R.string.widget_off))
                    "error" -> views.setTextViewText(R.id.widget_value, context.getString(R.string.widget_error))
                    else -> when (widget.template) {
                        "metrics" -> views.setTextViewText(R.id.widget_value, widget.tiles.take(4).joinToString("   ·   ") { "${it.optString("label")}: ${it.optString("value")}${delta(it)}" })
                        "list", "watchlist" -> views.setTextViewText(R.id.widget_value, widget.rows.take(5).joinToString("\n") { "${it.optString("title")}: ${it.optString("value")}${delta(it)}" }.ifEmpty { context.getString(R.string.widget_empty) })
                        else -> {
                            val headline = widget.headline
                            views.setTextViewText(R.id.widget_value, headline?.let { "${it.optString("value")} ${it.optString("unit").takeUnless(String::isBlank).orEmpty()}${delta(it)}" } ?: context.getString(R.string.widget_open_app))
                        }
                    }
                }
                if (widget.template == "spark" && widget.spark.size > 1) {
                    views.setImageViewBitmap(R.id.widget_chart, sparkline(widget.spark))
                    views.setViewVisibility(R.id.widget_chart, View.VISIBLE)
                } else views.setViewVisibility(R.id.widget_chart, View.GONE)
            }
            val tone = widget?.headline?.optJSONObject("delta")?.optString("tone")
                ?: widget?.tiles?.firstOrNull()?.optJSONObject("delta")?.optString("tone")
                ?: widget?.rows?.firstOrNull()?.optJSONObject("delta")?.optString("tone")
            views.setTextColor(R.id.widget_value, when (tone) {
                "good" -> Color.rgb(35, 125, 72)
                "bad" -> Color.rgb(184, 55, 48)
                else -> Color.rgb(70, 100, 130)
            })
            manager.updateAppWidget(id, views)
        }
        private fun delta(json: JSONObject): String = json.optJSONObject("delta")?.optString("text")?.takeIf(String::isNotBlank)?.let { " ($it)" }.orEmpty()
        internal fun statusText(status: String): String = when (status) { "ok" -> ""; "stale" -> "Stale"; "off" -> "Off"; "error" -> "Error"; else -> "No data" }
        private fun age(context: Context, timestamp: Long): String {
            val hours = ((System.currentTimeMillis() / 1000 - timestamp).coerceAtLeast(0) / 3600)
            return if (hours == 0L) context.getString(R.string.widget_just_now) else context.getString(R.string.widget_age_hours, hours)
        }
        private fun sparkline(values: List<Double>): Bitmap {
            val bitmap = Bitmap.createBitmap(300, 70, Bitmap.Config.ARGB_8888)
            val low = values.minOrNull() ?: 0.0
            val span = (values.maxOrNull() ?: low) - low
            val path = Path()
            values.forEachIndexed { index, value ->
                val x = index * 300f / (values.size - 1)
                val y = 64f - if (span == 0.0) 32f else ((value - low) / span * 58).toFloat()
                if (index == 0) path.moveTo(x, y) else path.lineTo(x, y)
            }
            Canvas(bitmap).drawPath(path, Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.rgb(45, 130, 210); strokeWidth = 4f; style = Paint.Style.STROKE })
            return bitmap
        }
    }
}

internal const val SNAPSHOT_FILE = "collectors-widget.json"
