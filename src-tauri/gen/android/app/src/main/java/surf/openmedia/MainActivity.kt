package surf.openmedia

import android.content.Intent
import android.content.res.Configuration
import android.os.Bundle
import androidx.activity.enableEdgeToEdge
import androidx.core.net.toUri
import app.tauri.plugin.PluginManager
import java.net.URLEncoder

class MainActivity : WryActivity() {
    override val handleBackNavigation: Boolean = false

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        val reopened = savedInstanceState != null ||
            intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0
        if (reopened) forgetLink(intent) else wrapWebLink(intent)
        super.onCreate(savedInstanceState)
        PluginManager.onCreate(this)
    }

    fun getPluginManager(): PluginManager = PluginManager

    override fun onNewIntent(intent: Intent) {
        wrapWebLink(intent)
        super.onNewIntent(intent)
        PluginManager.onNewIntent(intent)
    }

    /** The deep-link plugin drops web addresses, which it only takes for hosts named at build time. */
    private fun wrapWebLink(intent: Intent) {
        if (intent.action != Intent.ACTION_VIEW) return
        intent.data = openLink(intent.dataString)?.toUri() ?: return
    }

    /** Recents starts the app with the intent it first had: that link was opened back then. */
    private fun forgetLink(intent: Intent) {
        if (intent.action == Intent.ACTION_VIEW) intent.data = null
    }

    override fun onRestart() {
        super.onRestart()
        PluginManager.onRestart(this)
    }

    override fun onResume() {
        super.onResume()
        PluginManager.onResume(this)
    }

    override fun onPause() {
        super.onPause()
        PluginManager.onPause(this)
    }

    override fun onStop() {
        super.onStop()
        PluginManager.onStop(this)
    }

    override fun onDestroy() {
        super.onDestroy()
        PluginManager.onDestroy(this)
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        PluginManager.onConfigurationChanged(newConfig)
    }
}

/** The app's own link that carries web address `url` to the shell, or null for any other address. */
internal fun openLink(url: String?): String? {
    val web = url != null && (url.startsWith("http://", true) || url.startsWith("https://", true))
    return if (web) "openmedia://open?url=" + URLEncoder.encode(url, "UTF-8") else null
}
