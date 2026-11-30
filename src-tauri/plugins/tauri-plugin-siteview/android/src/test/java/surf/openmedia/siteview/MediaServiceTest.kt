package surf.openmedia.siteview

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class MediaServiceTest {
    @Test
    fun theServiceIsForTheFirstAudiblePageOfAKeepPlayingSiteWhileAway() {
        val pages = listOf(
            MediaServicePage("a", "example.com", playing = false, blocked = false),
            MediaServicePage("b", "youtube.com", playing = true, blocked = false),
            MediaServicePage("c", "youtube.com", playing = true, blocked = false),
        )
        assertEquals("b", mediaServicePage(false, setOf("youtube.com"), pages)?.session)
    }

    @Test
    fun theForegroundNeedsNoService() {
        val pages = listOf(MediaServicePage("a", "youtube.com", playing = true, blocked = false))
        assertNull(mediaServicePage(true, setOf("youtube.com"), pages))
    }

    @Test
    fun anAudiblePageOfASiteThatMustPauseIsNoReasonToRun() {
        val pages = listOf(MediaServicePage("a", "example.com", playing = true, blocked = false))
        assertNull(mediaServicePage(false, setOf("youtube.com"), pages))
    }

    @Test
    fun aSilentKeepPlayingPageIsNoReasonToRun() {
        val pages = listOf(MediaServicePage("a", "youtube.com", playing = false, blocked = false))
        assertNull(mediaServicePage(false, setOf("youtube.com"), pages))
    }

    @Test
    fun aClosedPageIsSkipped() {
        val pages = listOf(
            MediaServicePage("a", "youtube.com", playing = true, blocked = true),
            MediaServicePage("b", "youtube.com", playing = true, blocked = false),
        )
        assertEquals("b", mediaServicePage(false, setOf("youtube.com"), pages)?.session)
    }

    @Test
    fun nothingAtAllMeansNoService() {
        assertNull(mediaServicePage(false, setOf("youtube.com"), emptyList()))
    }

    @Test
    fun aPagePausedByTheControlKeepsTheServiceWhileAway() {
        val pages = listOf(
            MediaServicePage("a", "youtube.com", playing = false, blocked = false, pausedByControl = true),
        )
        assertEquals("a", mediaServicePage(false, setOf("youtube.com"), pages)?.session)
    }

    @Test
    fun thePausedPageIsTheNotificationWhenAnotherPlays() {
        val pages = listOf(
            MediaServicePage("a", "youtube.com", playing = false, blocked = false, pausedByControl = true),
            MediaServicePage("b", "youtube.com", playing = true, blocked = false),
        )
        assertEquals("a", mediaServicePage(false, setOf("youtube.com"), pages)?.session)
    }

    @Test
    fun aPausedPageOfASiteThatLeftTheListIsNoReasonToRun() {
        val pages = listOf(
            MediaServicePage("a", "example.com", playing = false, blocked = false, pausedByControl = true),
        )
        assertNull(mediaServicePage(false, setOf("youtube.com"), pages))
    }

    @Test
    fun aClosedPausedPageIsNoReasonToRun() {
        val pages = listOf(
            MediaServicePage("a", "youtube.com", playing = false, blocked = true, pausedByControl = true),
        )
        assertNull(mediaServicePage(false, setOf("youtube.com"), pages))
    }

    @Test
    fun theForegroundReleasesAPausedPage() {
        val pages = listOf(
            MediaServicePage("a", "youtube.com", playing = false, blocked = false, pausedByControl = true),
        )
        assertNull(mediaServicePage(true, setOf("youtube.com"), pages))
    }
}
