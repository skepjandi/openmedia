package surf.openmedia.siteview

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

class WidgetSnapshotTest {
    @Test
    fun sampleParsesAndSelectionUsesDefaultOrReportsMissing() {
        val fixture = requireNotNull(javaClass.classLoader?.getResourceAsStream("widget-snapshot.sample.json"))
            .bufferedReader().use { it.readText() }
        val snapshot = WidgetSnapshot.parse(fixture)
        assertEquals(7, snapshot.widgets.size)
        assertEquals("drops", snapshot.select(null)?.widgetId)
        assertNull(snapshot.select(WidgetChoice("missing", "missing")))
        assertNotNull(snapshot.widgets.firstOrNull { it.status == "stale" })
        assertEquals("Stale", CollectorWidgetProvider.statusText("stale"))
        assertEquals("Off", CollectorWidgetProvider.statusText("off"))
        assertEquals("Error", CollectorWidgetProvider.statusText("error"))
        assertEquals("No data", CollectorWidgetProvider.statusText("empty"))
    }

    @Test
    fun choiceEncodingRoundTripsAndIsKeyedPerAppWidget() {
        val choice = WidgetChoice("market.official.nanotek-lk", "summary")
        assertEquals(choice, WidgetChoiceStore.decode(WidgetChoiceStore.encode(choice)))
        assertEquals("42.selection", WidgetChoiceStore.key(42))
        assertNull(WidgetChoiceStore.decode("not-json"))
    }

    @Test
    fun formattingKeepsUnitsAndDeltaSignsForRowsAndHeadline() {
        val delta = org.json.JSONObject("""{"text":"-0.8%","tone":"good"}""")
        assertEquals("LKR 68,400", WidgetFormatting.value("LKR", "68,400"))
        assertEquals("-0.8%", WidgetFormatting.delta(delta))
        assertEquals("-0.8% vs previous run", WidgetFormatting.delta(delta, withContext = true))
    }
}
