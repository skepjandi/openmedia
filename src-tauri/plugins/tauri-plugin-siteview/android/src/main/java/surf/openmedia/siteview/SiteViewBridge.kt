package surf.openmedia.siteview

import android.net.Uri
import android.webkit.WebView
import androidx.webkit.WebMessageCompat
import androidx.webkit.WebViewCompat
import org.json.JSONArray
import org.json.JSONObject

/** The site's sole path for sending data to the native site-view plugin. */
internal class SiteViewBridge(private val send: (origin: String, body: String) -> Unit) {
    fun install(view: WebView) {
        WebViewCompat.addWebMessageListener(
            view,
            BRIDGE_OBJECT,
            setOf("*"),
        ) { _, message: WebMessageCompat, sourceOrigin: Uri, isMainFrame: Boolean, _ ->
            if (!isMainFrame) return@addWebMessageListener
            val body = message.data ?: return@addWebMessageListener
            if (!isJsonContainer(body)) return@addWebMessageListener
            send("${sourceOrigin.scheme}://${sourceOrigin.host}", body)
        }
    }

    private fun isJsonContainer(text: String): Boolean = try {
        val value = org.json.JSONTokener(text).nextValue()
        value is JSONObject || value is JSONArray
    } catch (_: Exception) {
        false
    }

    private companion object {
        const val BRIDGE_OBJECT = "openmedia"
    }
}
