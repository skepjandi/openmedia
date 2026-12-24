package surf.openmedia.siteview

import android.app.Activity
import android.appwidget.AppWidgetManager
import android.content.Intent
import android.graphics.Typeface
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.BaseAdapter
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ListView
import android.widget.TextView
import java.io.File

class CollectorWidgetConfigActivity : Activity() {
    private val appWidgetId by lazy {
        intent.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, AppWidgetManager.INVALID_APPWIDGET_ID)
    }
    private val entries = mutableListOf<Entry>()
    private var selectedChoice: WidgetChoice? = null
    private lateinit var choiceAdapter: ChoiceAdapter

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setResult(RESULT_CANCELED)
        if (appWidgetId == AppWidgetManager.INVALID_APPWIDGET_ID) {
            finish()
            return
        }

        val preferences = getSharedPreferences(PREFS, MODE_PRIVATE)
        val snapshot = runCatching {
            WidgetSnapshot.parse(File(filesDir, SNAPSHOT_FILE).readText())
        }.getOrNull()
        val widgets = snapshot?.widgets.orEmpty()
        val pendingChoice = preferences.getString("pending.collector", null)?.let { collectorId ->
            preferences.getString("pending.widget", null)?.let { widgetId -> WidgetChoice(collectorId, widgetId) }
        }?.takeIf { choice -> widgets.any { it.collectorId == choice.collectorId && it.widgetId == choice.widgetId } }
        selectedChoice = WidgetChoiceStore.read(preferences, appWidgetId) ?: pendingChoice
        val defaultWidget = snapshot?.default?.let { choice ->
            widgets.firstOrNull { it.collectorId == choice.collectorId && it.widgetId == choice.widgetId }
        }
        val statusOf = { widget: SnapshotWidget -> CollectorWidgetProvider.statusText(widget.status)?.let(::getString) }
        val defaultSubtitle = defaultWidget?.let { describe(it.name, statusOf(it)) }.orEmpty()
        entries += Entry(getString(R.string.widget_default), defaultSubtitle, null)
        var lastCollector: String? = null
        widgets.forEach { widget ->
            if (widget.collectorId != lastCollector) {
                entries += Entry(widget.collectorName, "", null, header = true)
                lastCollector = widget.collectorId
            }
            entries += Entry(
                widget.name,
                describe(statusOf(widget), WidgetFormatting.preview(this, widget)),
                WidgetChoice(widget.collectorId, widget.widgetId),
            )
        }
        if (widgets.isEmpty()) {
            entries += Entry(getString(R.string.widget_open_app), getString(R.string.widget_no_choices), null, header = true)
        }

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(20), dp(18), dp(20), dp(16))
        }
        root.addView(TextView(this).apply {
            text = getString(R.string.widget_choose)
            textSize = 20f
            setTypeface(typeface, Typeface.BOLD)
            setTextColor(resolveColor(android.R.attr.textColorPrimary))
        }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        choiceAdapter = ChoiceAdapter()
        val list = ListView(this).apply {
            adapter = choiceAdapter
            choiceMode = ListView.CHOICE_MODE_NONE
            dividerHeight = dp(1)
            onItemClickListener = android.widget.AdapterView.OnItemClickListener { _, _, position, _ ->
                val entry = entries[position]
                if (!entry.header) {
                    selectedChoice = entry.choice
                    choiceAdapter.notifyDataSetChanged()
                }
            }
        }
        root.addView(list, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        root.addView(Button(this).apply {
            text = getString(android.R.string.ok)
            setOnClickListener { saveSelection() }
        }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        setContentView(root)
    }

    private fun describe(vararg parts: String?): String = parts.filterNot { it.isNullOrBlank() }.joinToString(" · ")

    private fun saveSelection() {
        val preferences = getSharedPreferences(PREFS, MODE_PRIVATE)
        if (selectedChoice == null) WidgetChoiceStore.clear(preferences, appWidgetId)
        else WidgetChoiceStore.save(preferences, appWidgetId, selectedChoice!!)
        preferences.edit().remove("pending.collector").remove("pending.widget").apply()
        setResult(RESULT_OK, Intent().putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, appWidgetId))
        CollectorWidgetProvider.refresh(this)
        finish()
    }

    private fun dp(value: Int): Int = (value * resources.displayMetrics.density).toInt()

    private fun resolveColor(attribute: Int): Int {
        val value = android.util.TypedValue()
        theme.resolveAttribute(attribute, value, true)
        return value.data
    }

    private data class Entry(
        val title: String,
        val subtitle: String,
        val choice: WidgetChoice?,
        val header: Boolean = false,
    )

    private inner class ChoiceAdapter : BaseAdapter() {
        override fun getCount() = entries.size
        override fun getItem(position: Int) = entries[position]
        override fun getItemId(position: Int) = position.toLong()
        override fun isEnabled(position: Int) = !entries[position].header

        override fun getView(position: Int, recycled: View?, parent: ViewGroup): View {
            val entry = getItem(position)
            val row = recycled as? LinearLayout ?: LinearLayout(this@CollectorWidgetConfigActivity).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                setPadding(dp(if (entry.header) 0 else 8), dp(10), 0, dp(10))
            }
            row.removeAllViews()
            row.alpha = if (entry.header) 0.78f else 1f
            // TalkBack says "selected" itself, in the phone's language.
            row.isSelected = !entry.header && entry.choice == selectedChoice
            val labels = LinearLayout(this@CollectorWidgetConfigActivity).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER_VERTICAL
            }
            labels.addView(TextView(this@CollectorWidgetConfigActivity).apply {
                text = entry.title
                textSize = if (entry.header) 12f else 15f
                setTypeface(typeface, if (entry.header) Typeface.BOLD else Typeface.NORMAL)
                setTextColor(resolveColor(android.R.attr.textColorPrimary))
                maxLines = 1
                ellipsize = android.text.TextUtils.TruncateAt.END
            })
            if (entry.subtitle.isNotBlank()) labels.addView(TextView(this@CollectorWidgetConfigActivity).apply {
                text = entry.subtitle
                textSize = 12f
                setTextColor(resolveColor(android.R.attr.textColorSecondary))
                maxLines = 2
                ellipsize = android.text.TextUtils.TruncateAt.END
            })
            row.addView(labels, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
            if (!entry.header) row.addView(TextView(this@CollectorWidgetConfigActivity).apply {
                text = if (entry.choice == selectedChoice) "✓" else ""
                textSize = 18f
                setTextColor(resolveColor(android.R.attr.colorAccent))
                gravity = Gravity.CENTER
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }, LinearLayout.LayoutParams(dp(32), ViewGroup.LayoutParams.WRAP_CONTENT))
            return row
        }
    }

    companion object {
        private const val PREFS = "collector-widgets"
    }
}
