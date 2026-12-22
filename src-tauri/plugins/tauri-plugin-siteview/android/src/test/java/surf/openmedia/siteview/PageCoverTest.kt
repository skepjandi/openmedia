package surf.openmedia.siteview

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PageCoverTest {
    @Test
    fun aPageInFrontHidesBehindTheCoverUntilItHasPainted() {
        assertTrue(PageCover.hides(inFront = true, painted = false))
        assertFalse(PageCover.hides(inFront = true, painted = true))
    }

    @Test
    fun aPageOutOfSightNeedsNoCoverWhateverItsPaintState() {
        assertFalse(PageCover.hides(inFront = false, painted = false))
        assertFalse(PageCover.hides(inFront = false, painted = true))
    }
}
