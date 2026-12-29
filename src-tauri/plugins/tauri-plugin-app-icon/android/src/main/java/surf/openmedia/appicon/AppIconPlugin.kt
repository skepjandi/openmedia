package surf.openmedia.appicon

import android.app.Activity
import android.app.ActivityManager
import android.content.ComponentName
import android.content.pm.PackageManager
import androidx.appcompat.app.AppCompatActivity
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

private class Choice(val name: String, val all: Array<String>)

/**
 * The icon is the launcher `activity-alias` that is enabled: `icon.default` is the one the app
 * ships with, `icon.<name>` one per alternative (see AndroidManifest.xml). Exactly one is enabled.
 *
 * Android finishes an activity whose alias gets disabled, up to several seconds later, and the app
 * was started through the alias being replaced. So a choice waits until the user leaves the app.
 */
@TauriPlugin
class AppIconPlugin(private val activity: Activity) : Plugin(activity) {
  private val packageManager: PackageManager = activity.packageManager

  @Volatile
  private var pending: Choice? = null

  private fun alias(name: String): ComponentName {
    val namespace = activity.javaClass.name.substringBeforeLast('.')
    return ComponentName(activity.packageName, "$namespace.icon.$name")
  }

  private fun enabled(name: String): Boolean =
    packageManager.getComponentEnabledSetting(alias(name)) ==
      PackageManager.COMPONENT_ENABLED_STATE_ENABLED

  private fun state(all: Array<String>): JSObject {
    val chosen = pending?.name ?: all.firstOrNull { enabled(it) }
    val result = JSObject()
    result.put("supported", true)
    result.put("name", chosen.takeIf { it != DEFAULT })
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
      val current = args.all.firstOrNull { enabled(it) } ?: DEFAULT
      pending = if (chosen == current) null else Choice(chosen, args.all)
      invoke.resolve(state(args.all))
    } catch (_: Exception) {
      invoke.reject(MSG_CHANGE)
    }
  }

  override fun onStop(activity: AppCompatActivity) {
    val choice = pending ?: return
    if (activity.isChangingConfigurations || coveredByOwnTask(activity)) return
    pending = null
    switchTo(choice)
    // Closing now keeps Android from closing the app in front of a user who comes straight back.
    if (activity.componentName in choice.all.map(::alias) + alias(DEFAULT)) {
      activity.finishAndRemoveTask()
    }
  }

  /** A file picker or another screen the app opened is on top: the user has not left. */
  private fun coveredByOwnTask(activity: Activity): Boolean =
    activity.getSystemService(ActivityManager::class.java)
      .appTasks.any { (it.taskInfo?.numActivities ?: 0) > 1 }

  private fun switchTo(choice: Choice) {
    // The new one first, so the launcher never finds the app without an entry point.
    setEnabled(choice.name, true)
    for (name in choice.all + DEFAULT) {
      if (name != choice.name) setEnabled(name, false)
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
