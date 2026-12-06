package surf.openmedia.siteview

import android.app.Activity
import android.app.AlertDialog
import android.appwidget.AppWidgetManager
import android.content.Intent
import android.os.Bundle
import org.json.JSONObject
import java.io.File

class CollectorWidgetConfigActivity : Activity() {
    private val widgetId: Int by lazy { intent.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, AppWidgetManager.INVALID_APPWIDGET_ID) }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setResult(RESULT_CANCELED)
        if (widgetId == AppWidgetManager.INVALID_APPWIDGET_ID) {
            finish()
            return
        }
        val snapshot = runCatching { JSONObject(File(filesDir, SNAPSHOT_FILE).readText()) }.getOrNull()
        val list = snapshot?.optJSONArray("collectors")
        val collectors = (0 until (list?.length() ?: 0)).mapNotNull { list?.optJSONObject(it) }
            .filter { it.optBoolean("enabled") && it.optBoolean("available", true) && it.optJSONArray("fields")?.length()?.let { count -> count > 0 } == true }
        if (collectors.isEmpty()) {
            AlertDialog.Builder(this).setMessage(R.string.widget_no_collectors).setPositiveButton(android.R.string.ok) { _, _ -> finish() }.show()
            return
        }
        AlertDialog.Builder(this)
            .setTitle(R.string.widget_choose_collector)
            .setItems(collectors.map { it.optString("name") }.toTypedArray()) { _, index -> chooseTemplate(collectors[index]) }
            .setOnCancelListener { finish() }
            .show()
    }

    private fun chooseTemplate(collector: JSONObject) {
        val choices = resources.getStringArray(R.array.widget_templates)
        AlertDialog.Builder(this)
            .setTitle(R.string.widget_choose_template)
            .setItems(choices) { _, index -> chooseFields(collector, arrayOf("value", "sparkline", "list")[index]) }
            .setOnCancelListener { finish() }
            .show()
    }

    private fun chooseFields(collector: JSONObject, template: String) {
        val fields = collector.optJSONArray("fields") ?: run { finish(); return }
        val available = (0 until fields.length()).mapNotNull { fields.optJSONObject(it) }
        val names = available.map { it.optString("name") }
        val labels = available.map { it.optString("label", it.optString("name")) }.toTypedArray()
        if (labels.isEmpty()) {
            finish()
            return
        }
        val selected = BooleanArray(labels.size) { template != "list" && it == 0 }
        val dialog = AlertDialog.Builder(this)
            .setTitle(if (template == "list") R.string.widget_choose_fields else R.string.widget_choose_field)
            .setPositiveButton(android.R.string.ok, null)
            .setNegativeButton(android.R.string.cancel) { _, _ -> finish() }
            .setOnCancelListener { finish() }
        if (template == "list") {
            dialog.setMultiChoiceItems(labels, selected) { _, which, checked -> selected[which] = checked }
        } else {
            dialog.setSingleChoiceItems(labels, 0) { _, which ->
                selected.indices.forEach { selected[it] = it == which }
            }
        }
        dialog.create().apply {
            setOnShowListener {
                getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
                    val chosen = selected.indices.filter { selected[it] }.take(if (template == "list") 4 else 1)
                    if (chosen.isEmpty()) {
                        finish()
                    } else {
                        val prefs = getSharedPreferences("collector-widgets", MODE_PRIVATE)
                        prefs.edit()
                            .putString("$widgetId.collector", collector.getString("id"))
                            .putString("$widgetId.fields", chosen.joinToString(",") { names[it] })
                            .putString("$widgetId.template", template)
                            .apply()
                        val update = Intent(this@CollectorWidgetConfigActivity, CollectorWidgetProvider::class.java).apply {
                            action = AppWidgetManager.ACTION_APPWIDGET_UPDATE
                            putExtra(AppWidgetManager.EXTRA_APPWIDGET_IDS, intArrayOf(widgetId))
                        }
                        sendBroadcast(update)
                        CollectorWidgetProvider.schedule(this@CollectorWidgetConfigActivity)
                        setResult(RESULT_OK, Intent().putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, widgetId))
                        finish()
                    }
                }
            }
            show()
        }
    }
}
