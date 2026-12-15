package surf.openmedia.siteview

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class WidgetSnapshotTest {
    @Test
    fun sampleParsesAndSelectionUsesDefaultOrReportsMissing() {
        val fixture = requireNotNull(javaClass.classLoader?.getResourceAsStream("widget-snapshot.sample.json"))
            .bufferedReader().use { it.readText() }
        val snapshot = WidgetSnapshot.parse(fixture)
        assertEquals(9, snapshot.widgets.size)
        assertEquals("drops", snapshot.select(null)?.widgetId)
        assertNull(snapshot.select(WidgetChoice("missing", "missing")))
        assertNotNull(snapshot.widgets.firstOrNull { it.status == "stale" })
        assertEquals(9, WidgetSnapshot.parse(fixture.replaceFirst("\"schema\":2", "\"schema\":3")).widgets.size)
        assertEquals("Stale", CollectorWidgetProvider.statusText("stale"))
        assertEquals("Off", CollectorWidgetProvider.statusText("off"))
        assertEquals("Error", CollectorWidgetProvider.statusText("error"))
        assertEquals("No data", CollectorWidgetProvider.statusText("empty"))
    }

    @Test
    fun progressAndStatusWidgetsCarryTheirGaugeAndTone() {
        val json = """{"schema":3,"generatedAt":1,"default":null,"widgets":[
          {"collectorId":"c","collectorName":"C","widgetId":"p","name":"P","template":"progress","status":"ok","updatedAt":1,
           "headline":{"label":"Items","value":"6","unit":null,"delta":null},"gauge":{"fraction":0.5,"style":"ring"}},
          {"collectorId":"c","collectorName":"C","widgetId":"s","name":"S","template":"status","status":"ok","updatedAt":1,
           "headline":{"label":"Items","value":"Stocked","unit":null,"delta":null},"tone":"good"},
          {"collectorId":"c","collectorName":"C","widgetId":"x","name":"X","template":"future","status":"ok","updatedAt":1,
           "headline":{"label":"A","value":"1","unit":null,"delta":null}}]}"""
        val snapshot = WidgetSnapshot.parse(json)
        assertEquals(0.5, snapshot.widgets[0].gauge?.getDouble("fraction") ?: -1.0, 1e-9)
        assertEquals("ring", snapshot.widgets[0].gauge?.getString("style"))
        assertEquals("good", snapshot.widgets[1].tone)
        assertNull(snapshot.widgets[1].gauge)
        assertNull(snapshot.widgets[2].gauge)
        assertTrue("an unknown template with a headline still shows it", WidgetFormatting.hasData(snapshot.widgets[2]))
    }

    @Test
    fun aWidgetsLookResolvesNamedAccentsAndFallsBackToTheDefault() {
        assertEquals(WidgetLook.DEFAULT, WidgetLook.from(null))
        val look = WidgetLook.from(org.json.JSONObject("""{"accent":"teal","density":"compact","background":"transparent"}"""))
        assertEquals(WidgetLook("teal", compact = true, transparent = true), look)
        assertEquals(WidgetLook("auto", compact = false, transparent = false), WidgetLook.from(org.json.JSONObject("{}")))
        assertEquals(0xFF2DD4BFL.toInt(), WidgetAccents.color("teal", night = true))
        assertEquals(0xFF0F766EL.toInt(), WidgetAccents.color("teal", night = false))
        assertNull("auto is the platform's own colour", WidgetAccents.color("auto", night = true))
        assertNull("an unknown name draws nothing of its own", WidgetAccents.color("#ff00ff", night = false))
        assertEquals(setOf("blue", "green", "orange", "purple", "pink", "teal"), WidgetAccents.names)
    }

    @Test
    fun theGaugeIsClampedAndNeverNarrowerThanItsCap() {
        assertEquals(0.0, GaugeGeometry.clamp(-2.0), 0.0)
        assertEquals(1.0, GaugeGeometry.clamp(7.0), 0.0)
        assertEquals(0.0, GaugeGeometry.clamp(Double.NaN), 0.0)
        assertEquals(0f, GaugeGeometry.fillWidth(100f, 10f, 0.0), 0f)
        assertEquals(10f, GaugeGeometry.fillWidth(100f, 10f, 0.01), 0f)
        assertEquals(50f, GaugeGeometry.fillWidth(100f, 10f, 0.5), 0f)
        assertEquals(100f, GaugeGeometry.fillWidth(100f, 10f, 4.0), 0f)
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
