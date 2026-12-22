package surf.openmedia.siteview

import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.webkit.WebViewFeature
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicReference
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class SiteViewIpcIsolationTest {
    @Test
    fun remotePageCanSendBridgeMessageButCannotInvokeTauriCommands() {
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        assumeTrue(WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER))
        lateinit var webView: WebView
        val bridgeReceived = CountDownLatch(1)
        val received = AtomicReference<Pair<String, String>>()
        val resolvedCommands = AtomicReference<String>()

        instrumentation.runOnMainSync {
            webView = WebView(instrumentation.targetContext)
            webView.settings.javaScriptEnabled = true
            webView.webViewClient = object : WebViewClient() {
                override fun onPageFinished(view: WebView, url: String) {
                    view.evaluateJavascript(PROBE_SCRIPT, null)
                }
            }
            SiteViewBridge { origin, body ->
                received.set(origin to body)
                webView.evaluateJavascript("window.__ipcProbe.resolvedCommands") {
                    resolvedCommands.set(it)
                    bridgeReceived.countDown()
                }
            }.install(webView)
            webView.loadDataWithBaseURL(
                "https://remote.example.test/",
                "<html><body>isolated fixture</body></html>",
                "text/html",
                "UTF-8",
                null,
            )
        }

        try {
            assertTrue("bridge message timed out", bridgeReceived.await(10, TimeUnit.SECONDS))
            val (origin, body) = received.get()
            assertEquals("https://remote.example.test", origin)
            assertEquals("bridgeProbe", JSONObject(body).getString("type"))
            assertEquals(3, JSONObject(body).getInt("attemptedCommands"))
            assertEquals("0", resolvedCommands.get())
        } finally {
            instrumentation.runOnMainSync { webView.destroy() }
        }
    }

    private companion object {
        val PROBE_SCRIPT = """
            (async function () {
              const commands = ["get_state", "plugin:siteview|reload", "plugin:event|listen"];
              let resolvedCommands = 0;
              for (const command of commands) {
                try {
                  await window.__TAURI_INTERNALS__.invoke(command, {});
                  resolvedCommands += 1;
                } catch (_) {}
              }
              window.__ipcProbe = { resolvedCommands };
              window.openmedia.postMessage(JSON.stringify({
                type: "bridgeProbe",
                attemptedCommands: commands.length
              }));
            })();
        """.trimIndent()
    }
}
