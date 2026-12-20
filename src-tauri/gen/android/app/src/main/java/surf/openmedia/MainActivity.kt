package surf.openmedia

import android.content.Intent
import android.content.res.Configuration
import android.os.Bundle
import androidx.activity.enableEdgeToEdge
import app.tauri.plugin.PluginManager

class MainActivity : WryActivity() {
    override val handleBackNavigation: Boolean = false

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        PluginManager.onCreate(this)
    }

    fun getPluginManager(): PluginManager = PluginManager

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        PluginManager.onNewIntent(intent)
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
