package surf.openmedia.siteview

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Color
import android.widget.RemoteViews
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.Worker
import androidx.work.WorkerParameters
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.TimeUnit

internal data class WidgetBinding(val collectorId: String, val fields: List<String>, val template: String)

class CollectorWidgetProvider : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        ids.forEach { render(context, manager, it) }
        schedule(context)
    }

    override fun onEnabled(context: Context) = schedule(context)
    override fun onDeleted(context: Context, appWidgetIds: IntArray) {
        val preferences = context.getSharedPreferences("collector-widgets", Context.MODE_PRIVATE)
        val editor = preferences.edit()
        appWidgetIds.forEach { id ->
            editor.remove("$id.collector")
            editor.remove("$id.fields")
            editor.remove("$id.template")
        }
        editor.apply()
    }


    override fun onDisabled(context: Context) {
        WorkManager.getInstance(context).cancelUniqueWork(WORK_NAME)
    }

    companion object {
        const val WORK_NAME = "collector-widget-refresh"

        fun schedule(context: Context) {
            val request = PeriodicWorkRequestBuilder<CollectorRefreshWorker>(15, TimeUnit.MINUTES).build()
            WorkManager.getInstance(context).enqueueUniquePeriodicWork(WORK_NAME, ExistingPeriodicWorkPolicy.UPDATE, request)
        }

        fun refresh(context: Context) {
            val manager = AppWidgetManager.getInstance(context)
            val ids = manager.getAppWidgetIds(ComponentName(context, CollectorWidgetProvider::class.java))
            ids.forEach { render(context, manager, it) }
        }

        internal fun binding(context: Context, id: Int): WidgetBinding? {
            val prefs = context.getSharedPreferences("collector-widgets", Context.MODE_PRIVATE)
            val collector = prefs.getString("$id.collector", null) ?: return null
            val fields = prefs.getString("$id.fields", null)?.split(',')?.filter(String::isNotBlank).orEmpty()
            val template = prefs.getString("$id.template", "value") ?: "value"
            return WidgetBinding(collector, fields, template)
        }

        private fun render(context: Context, manager: AppWidgetManager, widgetId: Int) {
            val views = RemoteViews(context.packageName, R.layout.collector_widget)
            val open = context.packageManager.getLaunchIntentForPackage(context.packageName)
            if (open != null) {
                views.setOnClickPendingIntent(R.id.widget_root, PendingIntent.getActivity(context, widgetId, open, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE))
            }
            val binding = binding(context, widgetId)
            val snapshot = runCatching { JSONObject(File(context.filesDir, SNAPSHOT_FILE).readText()) }.getOrNull()
            val collector = binding?.let { findCollector(snapshot, it.collectorId) }
            if (binding == null || collector == null || !collector.optBoolean("enabled") || !collector.optBoolean("available", true)) {
                views.setTextViewText(R.id.widget_title, context.getString(R.string.widget_title))
                views.setTextViewText(R.id.widget_value, context.getString(R.string.widget_open_app))
                views.setTextViewText(R.id.widget_detail, "")
                views.setViewVisibility(R.id.widget_chart, android.view.View.GONE)
                views.setViewVisibility(R.id.widget_value, android.view.View.VISIBLE)
            } else {
                val fields = collector.optJSONArray("fields") ?: JSONArray()
                views.setTextViewText(R.id.widget_title, collector.optString("name"))
                val selected = ArrayList<JSONObject>()
                for (fieldIndex in 0 until fields.length()) {
                    val field = fields.optJSONObject(fieldIndex) ?: continue
                    if (field.optString("name") in binding.fields) selected.add(field)
                }
                if (selected.isEmpty() || selected.any { it.isNull("latest") }) {
                    views.setTextViewText(R.id.widget_value, context.getString(R.string.widget_open_app))
                    views.setTextViewText(R.id.widget_detail, "")
                    views.setViewVisibility(R.id.widget_chart, android.view.View.GONE)
                    views.setViewVisibility(R.id.widget_value, android.view.View.VISIBLE)
                } else if (binding.template == "list") {
                    val rows = selected.joinToString("\n") { "${it.optString("label")}: ${display(it)}" }
                    views.setTextViewText(R.id.widget_value, rows)
                    views.setViewVisibility(R.id.widget_value, android.view.View.VISIBLE)
                    views.setViewVisibility(R.id.widget_chart, android.view.View.GONE)
                    views.setTextViewText(R.id.widget_detail, ageText(context, selected.first().getJSONObject("latest").optLong("at")))
                } else {
                    val field = selected.first()
                    views.setTextViewText(R.id.widget_value, display(field))
                    views.setTextViewText(R.id.widget_detail, ageText(context, field.getJSONObject("latest").optLong("at")))
                    views.setViewVisibility(R.id.widget_value, android.view.View.VISIBLE)
                    if (binding.template == "sparkline") {
                        views.setImageViewBitmap(R.id.widget_chart, sparkline(field.optJSONArray("history") ?: JSONArray()))
                        views.setViewVisibility(R.id.widget_chart, android.view.View.VISIBLE)
                    } else views.setViewVisibility(R.id.widget_chart, android.view.View.GONE)
                }
            }
            manager.updateAppWidget(widgetId, views)
        }

        private fun findCollector(snapshot: JSONObject?, id: String): JSONObject? {
            val list = snapshot?.optJSONArray("collectors") ?: return null
            for (index in 0 until list.length()) {
                val collector = list.optJSONObject(index) ?: continue
                if (collector.optString("id") == id) return collector
            }
            return null
        }

        private fun display(field: JSONObject): String {
            val latest = field.optJSONObject("latest") ?: return ""
            val value = latest.get("value").toString()
            return listOf(value, field.optString("unit").takeIf(String::isNotBlank)).filterNotNull().joinToString(" ")
        }

        private fun ageText(context: Context, at: Long): String {
            val minutes = ((System.currentTimeMillis() / 1000 - at).coerceAtLeast(0) / 60)
            return if (minutes < 1) context.getString(R.string.widget_just_now) else context.getString(R.string.widget_age_minutes, minutes)
        }

        private fun sparkline(history: JSONArray): Bitmap {
            val bitmap = Bitmap.createBitmap(300, 60, Bitmap.Config.ARGB_8888)
            if (history.length() < 2) return bitmap
            val values = (0 until history.length()).mapNotNull { history.optJSONObject(it)?.opt("value") as? Number }.map(Number::toFloat)
            if (values.size < 2) return bitmap
            val low = values.minOrNull() ?: return bitmap
            val span = (values.maxOrNull() ?: low) - low
            val path = Path()
            values.forEachIndexed { index, value ->
                val x = index * 300f / (values.size - 1)
                val y = 55f - if (span == 0f) 25f else (value - low) * 50f / span
                if (index == 0) path.moveTo(x, y) else path.lineTo(x, y)
            }
            Canvas(bitmap).drawPath(path, Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.rgb(45, 130, 210); strokeWidth = 4f; style = Paint.Style.STROKE })
            return bitmap
        }
    }
}

class CollectorRefreshWorker(context: Context, parameters: WorkerParameters) : Worker(context, parameters) {
    override fun doWork(): Result = runCatching {
        synchronized(SNAPSHOT_LOCK) {
            val file = File(applicationContext.filesDir, SNAPSHOT_FILE)
            val snapshot = JSONObject(file.readText())
            val collectors = snapshot.getJSONArray("collectors")
            val widgetManager = AppWidgetManager.getInstance(applicationContext)
            val widgetIds = widgetManager.getAppWidgetIds(ComponentName(applicationContext, CollectorWidgetProvider::class.java))
            val boundIds = buildSet {
                for (id in widgetIds) CollectorWidgetProvider.binding(applicationContext, id)?.collectorId?.let(::add)
            }
            for (index in 0 until collectors.length()) {
                val collector = collectors.getJSONObject(index)
                if (collector.optString("id") !in boundIds || !collector.optBoolean("enabled")) continue
                val source = collector.optJSONObject("source") ?: continue
                if (source.optString("kind") != "http") continue
                val body = fetch(source.getString("url"))
                val extracts = collector.optJSONArray("extract") ?: continue
                val fields = collector.optJSONArray("fields") ?: continue
                val updates = ArrayList<Pair<String, Any>>()
                for (extractIndex in 0 until extracts.length()) {
                    val extract = extracts.getJSONObject(extractIndex)
                    val value = WidgetExtraction.extract(body, extract.getJSONObject("from"), extract.getJSONObject("parse"))
                    updates.add(extract.getString("name") to value)
                }
                val at = System.currentTimeMillis() / 1000
                for ((name, value) in updates) {
                    var field: JSONObject? = null
                    for (fieldIndex in 0 until fields.length()) {
                        val candidate = fields.optJSONObject(fieldIndex) ?: continue
                        if (candidate.optString("name") == name) {
                            field = candidate
                            break
                        }
                    }
                    val target = field ?: continue
                    val latest = JSONObject().put("field", name).put("at", at).put("value", value)
                    target.put("latest", latest)
                    val history = target.optJSONArray("history") ?: JSONArray()
                    history.put(JSONObject().put("at", at).put("value", value))
                    while (history.length() > 30) history.remove(0)
                    target.put("history", history)
                }
            }
            snapshot.put("generatedAt", System.currentTimeMillis() / 1000)
            val temp = File(file.parentFile, "$SNAPSHOT_FILE.tmp")
            temp.writeText(snapshot.toString())
            check(temp.renameTo(file)) { "snapshot replace failed" }
        }
        CollectorWidgetProvider.refresh(applicationContext)
    }.fold({ Result.success() }, { Result.retry() })

    private fun fetch(initialUrl: String): String {
        var url = URL(initialUrl)
        require(url.protocol == "https")
        repeat(4) { redirects ->
            val connection = (url.openConnection() as HttpURLConnection).apply {
                instanceFollowRedirects = false
                requestMethod = "GET"
                connectTimeout = 15_000
                readTimeout = 15_000
                setRequestProperty("Accept", "application/json, text/plain;q=0.9, */*;q=0.1")
                setRequestProperty("User-Agent", "OpenMedia")
            }
            try {
                val status = connection.responseCode
                if (status in 300..399) {
                    require(redirects < 3) { "too many redirects" }
                    url = URL(url, connection.getHeaderField("Location"))
                    require(url.protocol == "https") { "redirect must remain HTTPS" }
                    return@repeat
                }
                require(status in 200..299) { "HTTP $status" }
                require(connection.contentLengthLong <= 1L shl 20 || connection.contentLengthLong < 0)
                val bytes = connection.inputStream.use { input ->
                    val output = java.io.ByteArrayOutputStream()
                    val buffer = ByteArray(8192)
                    var total = 0
                    while (true) {
                        val count = input.read(buffer)
                        if (count < 0) break
                        total += count
                        require(total <= 1 shl 20) { "response too large" }
                        output.write(buffer, 0, count)
                    }
                    output.toByteArray()
                }
                return bytes.toString(Charsets.UTF_8)
            } finally {
                connection.disconnect()
            }
        }
        error("too many redirects")
    }

    companion object { private val SNAPSHOT_LOCK = Any() }
}

internal const val SNAPSHOT_FILE = "collectors-widget.json"
