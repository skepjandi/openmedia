package surf.openmedia.siteview

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertNotNull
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
}
