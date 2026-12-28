package surf.openmedia.appicon

import android.app.Activity
import android.content.ComponentName
import android.content.pm.PackageManager
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@InvokeArg
class CurrentArgs {
  lateinit var all: Array<String>
}

@InvokeArg
class SetArgs {
  var name: String? = null
  lateinit var all: Array<String>
}

/**
 * The icon is the launcher `activity-alias` that is enabled: `icon.default` is the one the app
 * ships with, `icon.<name>` one per alternative (see AndroidManifest.xml). Exactly one is enabled.
 */
@TauriPlugin
class AppIconPlugin(private val activity: Activity) : Plugin(activity) {
  private val packageManager: PackageManager = activity.packageManager

  private fun alias(name: String): ComponentName {
    val namespace = activity.javaClass.name.substringBeforeLast('.')
    return ComponentName(activity.packageName, "$namespace.icon.$name")
  }

  private fun enabled(name: String): Boolean =
    packageManager.getComponentEnabledSetting(alias(name)) ==
      PackageManager.COMPONENT_ENABLED_STATE_ENABLED

  private fun state(all: Array<String>): JSObject {
    val result = JSObject()
    result.put("supported", true)
    result.put("name", all.firstOrNull { enabled(it) })
    return result
  }

  @Command
  fun currentIcon(invoke: Invoke) {
    val args = try {
      invoke.parseArgs(CurrentArgs::class.java)
    } catch (_: Exception) {
      invoke.reject(MSG_INVALID_ARGS)
      return
    }
    invoke.resolve(state(args.all))
  }

  @Command
  fun setIcon(invoke: Invoke) {
    val args = try {
      invoke.parseArgs(SetArgs::class.java)
    } catch (_: Exception) {
      invoke.reject(MSG_INVALID_ARGS)
      return
    }
    val chosen = args.name ?: DEFAULT
    if (chosen != DEFAULT && chosen !in args.all) {
      invoke.reject(MSG_INVALID_ARGS)
      return
    }
    try {
      // The new one first, so the launcher never finds the app without an entry point.
      setEnabled(chosen, true)
      for (name in args.all + DEFAULT) {
        if (name != chosen) setEnabled(name, false)
      }
      invoke.resolve(state(args.all))
    } catch (_: Exception) {
      invoke.reject(MSG_CHANGE)
    }
  }

  private fun setEnabled(name: String, on: Boolean) {
    val flag = if (on) {
      PackageManager.COMPONENT_ENABLED_STATE_ENABLED
    } else {
      PackageManager.COMPONENT_ENABLED_STATE_DISABLED
    }
    packageManager.setComponentEnabledSetting(alias(name), flag, PackageManager.DONT_KILL_APP)
  }

  private companion object {
    const val DEFAULT = "default"
    const val MSG_INVALID_ARGS = "invalid arguments"
    const val MSG_CHANGE = "could not change the app icon"
  }
}
