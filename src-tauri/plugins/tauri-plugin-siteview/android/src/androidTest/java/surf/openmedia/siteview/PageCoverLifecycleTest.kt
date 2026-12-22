package surf.openmedia.siteview

import android.content.Intent
import android.view.View
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The cover and the page under it, in a real WebView attached to a window: the page must report
 * its first contentful paint while the cover hides it, however it came to be in front, and the
 * cover must come off when it does.
 */
@RunWith(AndroidJUnit4::class)
class PageCoverLifecycleTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private lateinit var host: CoverHostActivity
    private lateinit var frame: FrameLayout
    private lateinit var webView: WebView
    private lateinit var cover: PageCover
    private val loaded = CountDownLatch(1)
    private val painted = CountDownLatch(1)

    @Before
    fun setUp() {
        assumeTrue(WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER))
        assumeTrue(WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT))
        val intent = Intent(instrumentation.context, CoverHostActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        host = instrumentation.startActivitySync(intent) as CoverHostActivity
        instrumentation.runOnMainSync {
            frame = FrameLayout(host)
            webView = WebView(host)
            webView.settings.javaScriptEnabled = true
            webView.webViewClient = object : WebViewClient() {
                override fun onPageFinished(view: WebView, url: String) = loaded.countDown()
            }
            WebViewCompat.addWebMessageListener(
                webView,
                SiteViewPlugin.PAINT_OBJECT,
                setOf("*"),
            ) { _, _, _, isMainFrame, _ -> if (isMainFrame) painted.countDown() }
            WebViewCompat.addDocumentStartJavaScript(
                webView,
                SiteViewPlugin.FIRST_PAINT_SCRIPT,
                setOf("*"),
            )
            cover = PageCover(host, 0xFF070B14.toInt(), frame)
            frame.addView(webView, FrameLayout.LayoutParams(MATCH, MATCH))
            host.root.addView(frame, FrameLayout.LayoutParams(MATCH, MATCH))
            host.root.addView(cover.view, FrameLayout.LayoutParams(MATCH, MATCH))
        }
    }

    @After
    fun tearDown() {
        instrumentation.runOnMainSync {
            if (::webView.isInitialized) webView.destroy()
            if (::host.isInitialized) host.finish()
        }
    }

    @Test
    fun aPageInFrontReportsItsPaintUnderTheCoverAndTheCoverLifts() {
        instrumentation.runOnMainSync {
            cover.place(inFront = true, painted = false)
            assertEquals(View.VISIBLE, cover.view.visibility)
            assertTrue("a covered page takes touch", cover.isHiding)
            assertEquals(View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS, frame.importantForAccessibility)
            load()
        }
        assertTrue("no first contentful paint under the cover", painted.await(PAINT_WAIT_S, TimeUnit.SECONDS))
        instrumentation.runOnMainSync {
            cover.lift(FADE_MS)
            assertFalse("the page stays untouchable after it painted", cover.isHiding)
            assertEquals(View.IMPORTANT_FOR_ACCESSIBILITY_AUTO, frame.importantForAccessibility)
        }
        Thread.sleep(FADE_MS * 4)
        instrumentation.runOnMainSync {
            assertEquals(View.GONE, cover.view.visibility)
            assertEquals(1f, webView.alpha)
        }
    }

    @Test
    fun aPageLoadedOutOfSightReportsItsPaintOnceBroughtToTheFront() {
        instrumentation.runOnMainSync {
            frame.visibility = View.GONE
            cover.place(inFront = false, painted = false)
            assertEquals(View.GONE, cover.view.visibility)
            load()
        }
        assertTrue("the page did not finish loading", loaded.await(PAINT_WAIT_S, TimeUnit.SECONDS))
        instrumentation.runOnMainSync {
            frame.visibility = View.VISIBLE
            cover.place(inFront = true, painted = false)
            assertEquals(View.VISIBLE, cover.view.visibility)
        }
        assertTrue(
            "a page brought to the front never reported its paint",
            painted.await(PAINT_WAIT_S, TimeUnit.SECONDS),
        )
        instrumentation.runOnMainSync { cover.lift(FADE_MS) }
        Thread.sleep(FADE_MS * 4)
        instrumentation.runOnMainSync { assertEquals(View.GONE, cover.view.visibility) }
    }

    @Test
    fun aPageThatPaintedNeedsNoCoverUntilItsRendererRestarts() {
        instrumentation.runOnMainSync {
            cover.place(inFront = true, painted = true)
            assertEquals(View.GONE, cover.view.visibility)
            cover.place(inFront = true, painted = false)
            assertEquals(View.VISIBLE, cover.view.visibility)
            assertEquals(1f, cover.view.alpha)
            assertTrue(cover.isHiding)
            assertEquals(View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS, frame.importantForAccessibility)
        }
    }

    private fun load() {
        webView.loadDataWithBaseURL(
            "https://example.test/",
            "<html><body style=\"background:#fff\"><h1>content</h1></body></html>",
            "text/html",
            "UTF-8",
            null,
        )
    }

    private companion object {
        const val MATCH = FrameLayout.LayoutParams.MATCH_PARENT
        const val PAINT_WAIT_S = 8L
        const val FADE_MS = 100L
    }
}
