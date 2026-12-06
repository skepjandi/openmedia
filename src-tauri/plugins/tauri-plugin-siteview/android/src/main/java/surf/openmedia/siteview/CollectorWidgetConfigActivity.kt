package surf.openmedia.siteview

import android.app.Activity
import android.app.AlertDialog
import android.appwidget.AppWidgetManager
import android.content.Intent
import android.os.Bundle
import java.io.File

class CollectorWidgetConfigActivity : Activity() {
    private val widgetId by lazy { intent.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, AppWidgetManager.INVALID_APPWIDGET_ID) }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setResult(RESULT_CANCELED)
        if (widgetId == AppWidgetManager.INVALID_APPWIDGET_ID) { finish(); return }
        val choices = runCatching { WidgetSnapshot.parse(File(filesDir, SNAPSHOT_FILE).readText()).widgets }.getOrDefault(emptyList())
        val labels = mutableListOf(getString(R.string.widget_default))
        val selection = mutableListOf<SnapshotWidget?>()
        var lastCollector: String? = null
        choices.forEach { item ->
            if (item.collectorId != lastCollector) {
                labels += item.collectorName
                selection += null
                lastCollector = item.collectorId
            }
            labels += "    ${item.name} · ${item.template} · ${CollectorWidgetProvider.statusText(item.status)}"
            selection += item
        }
        AlertDialog.Builder(this).setTitle(R.string.widget_choose_collector)
            .setItems(labels.toTypedArray()) { _, selected ->
                val editor = getSharedPreferences("collector-widgets", MODE_PRIVATE).edit()
                if (selected == 0 || selection[selected] == null) {
                    editor.remove("$widgetId.collector").remove("$widgetId.widget")
                } else {
                    val choice = selection[selected]!!
                    editor.putString("$widgetId.collector", choice.collectorId).putString("$widgetId.widget", choice.widgetId)
                }
                editor.apply()
                setResult(RESULT_OK, Intent().putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, widgetId))
                CollectorWidgetProvider.refresh(this)
                finish()
            }.setOnCancelListener { finish() }.show()
    }
}
