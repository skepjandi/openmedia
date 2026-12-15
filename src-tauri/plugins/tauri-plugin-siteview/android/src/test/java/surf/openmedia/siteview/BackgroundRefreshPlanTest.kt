package surf.openmedia.siteview

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class BackgroundRefreshPlanTest {
    @Test
    fun noEligibleCollectorOrAnOffSwitchCancelsTheSchedule() {
        assertEquals(RefreshSchedule.Cancel, BackgroundRefreshPlan.decide(null))
        assertEquals(RefreshSchedule.Cancel, BackgroundRefreshPlan.decide(0))
        assertEquals(RefreshSchedule.Cancel, BackgroundRefreshPlan.decide(-5))
    }

    @Test
    fun theSchedulePeriodIsTheGivenOneButNeverBelowTheOsFloor() {
        assertEquals(RefreshSchedule.Every(15), BackgroundRefreshPlan.decide(5))
        assertEquals(RefreshSchedule.Every(15), BackgroundRefreshPlan.decide(15))
        assertEquals(RefreshSchedule.Every(90), BackgroundRefreshPlan.decide(90))
    }

    @Test
    fun widgetsRedrawOnlyWhenTheSnapshotChanged() {
        assertTrue(BackgroundRefreshPlan.snapshotChanged(null, "{}"))
        assertTrue(BackgroundRefreshPlan.snapshotChanged("{\"a\":1}", "{\"a\":2}"))
        assertFalse(BackgroundRefreshPlan.snapshotChanged("{\"a\":1}", "{\"a\":1}"))
    }

    @Test
    fun theRustReplyYieldsASnapshotOnlyWhenTheRunWorked() {
        assertEquals(
            "{\"schema\":2}",
            BackgroundRefreshPlan.snapshotFrom("""{"ok":true,"summary":{"enabled":true,"snapshot":"{\"schema\":2}"}}"""),
        )
        assertNull(BackgroundRefreshPlan.snapshotFrom("""{"ok":false,"error":"the app has not been opened yet"}"""))
        assertNull(BackgroundRefreshPlan.snapshotFrom("""{"ok":true,"summary":{"enabled":false}}"""))
    }
}
