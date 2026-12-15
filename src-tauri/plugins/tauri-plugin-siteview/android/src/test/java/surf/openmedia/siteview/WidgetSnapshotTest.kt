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
        assertEquals(7, WidgetSnapshot.parse(fixture.replaceFirst("\"schema\":2", "\"schema\":3")).widgets.size)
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
        assertEquals("\u25BC -0.8%", WidgetFormatting.arrowDelta(delta))
        assertEquals("\u25B2 +3", WidgetFormatting.arrowDelta(org.json.JSONObject("""{"text":"+3","tone":"neutral"}""")))
        assertEquals("0", WidgetFormatting.arrowDelta(org.json.JSONObject("""{"text":"0","tone":"neutral"}""")))
        assertNull(WidgetFormatting.arrowDelta(null))
    }

    @Test
    fun countdownUsesCalendarDaysAcrossDaylightSavingTransitions() {
        val today = java.util.Calendar.getInstance(java.util.TimeZone.getTimeZone("America/Los_Angeles")).apply {
            clear()
            set(2026, java.util.Calendar.MARCH, 8, 23, 0)
        }
        assertEquals("tomorrow", WidgetFormatting.countdown("2026-03-09", today))
        assertEquals("today", WidgetFormatting.countdown("2026-03-08", today))
        assertEquals("2026-02-30", WidgetFormatting.countdown("2026-02-30", today))
    }


    @Test
    fun valueShrinksForLongTextAndOnlyWidgetsWithDataDrawContent() {
        assertEquals(36f, WidgetFormatting.valueSize(36f, "1,410"), 0.01f)
        assertEquals(36f * 0.8f, WidgetFormatting.valueSize(36f, "68,400 LKR"), 0.01f)
        assertEquals(36f * 0.52f, WidgetFormatting.valueSize(36f, "1,234,567.89 LKR"), 0.01f)
        val fixture = requireNotNull(javaClass.classLoader?.getResourceAsStream("widget-snapshot.sample.json"))
            .bufferedReader().use { it.readText() }
        val widgets = WidgetSnapshot.parse(fixture).widgets.associateBy { it.widgetId }
        assertEquals(true, WidgetFormatting.hasData(widgets.getValue("drops")))
        assertEquals(true, WidgetFormatting.hasData(widgets.getValue("avg")))
        assertEquals(false, WidgetFormatting.hasData(widgets.getValue("watch")))
    }
}
