package surf.openmedia.siteview

import android.content.Context
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import androidx.work.workDataOf
import org.json.JSONObject
import java.io.File
import java.util.concurrent.TimeUnit

/** What the schedule should be after the app reports how often collectors are due. */
internal sealed interface RefreshSchedule {
    data object Cancel : RefreshSchedule
    data class Every(val minutes: Long) : RefreshSchedule
}

internal object BackgroundRefreshPlan {
    /** WorkManager does not run periodic work more often than this. */
    const val MIN_PERIOD_MINUTES = 15L

    /** `null` (background refresh off, or nothing eligible) cancels; anything else is floored. */
    fun decide(minutes: Int?): RefreshSchedule =
        if (minutes == null || minutes <= 0) RefreshSchedule.Cancel
        else RefreshSchedule.Every(maxOf(minutes.toLong(), MIN_PERIOD_MINUTES))

    /** Widgets are redrawn only when the snapshot they read actually changed. */
    fun snapshotChanged(previous: String?, next: String): Boolean = previous != next

    /** What the worker does with the Rust reply: the new snapshot, or nothing (off, or an error). */
    fun snapshotFrom(reply: String): String? {
        val root = JSONObject(reply)
        if (!root.optBoolean("ok")) return null
        val summary = root.optJSONObject("summary") ?: return null
        return summary.optString("snapshot").takeIf { it.isNotEmpty() }
    }
}

internal object BackgroundRefresh {
    const val WORK_NAME = "collector-background-refresh"
    const val KEY_DATA_DIR = "dataDir"

    /** Time the OS gives a background worker; the Rust run stops cleanly within it. */
    const val BUDGET_SECONDS = 240

    fun apply(context: Context, minutes: Int?, dataDir: String) {
        val work = WorkManager.getInstance(context)
        when (val schedule = BackgroundRefreshPlan.decide(minutes)) {
            RefreshSchedule.Cancel -> work.cancelUniqueWork(WORK_NAME)
            is RefreshSchedule.Every -> {
                val request = PeriodicWorkRequestBuilder<BackgroundRefreshWorker>(schedule.minutes, TimeUnit.MINUTES)
                    .setConstraints(
                        Constraints.Builder()
                            .setRequiredNetworkType(NetworkType.CONNECTED)
                            .setRequiresBatteryNotLow(true)
                            .build(),
                    )
                    .setInputData(workDataOf(KEY_DATA_DIR to dataDir))
                    .build()
                work.enqueueUniquePeriodicWork(WORK_NAME, ExistingPeriodicWorkPolicy.UPDATE, request)
            }
        }
    }

    /** Implemented in the app's Rust library (`background::run_due`); answers one JSON string. */
    @JvmStatic
    external fun nativeRunDue(dataDir: String, budgetSeconds: Int, widgetState: String?): String
}

/**
 * Refreshes collector data while the app is closed. The Rust side reads only what the user opted
 * in to, skips collectors that need the app open, and never touches sinks or their credentials.
 */
class BackgroundRefreshWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result {
        val dataDir = inputData.getString(BackgroundRefresh.KEY_DATA_DIR) ?: return Result.failure()
        return runCatching {
            System.loadLibrary("openmedia_lib")
            val reply = BackgroundRefresh.nativeRunDue(
                dataDir,
                BackgroundRefresh.BUDGET_SECONDS,
                WidgetStateStore.raw(applicationContext),
            )
            val next = BackgroundRefreshPlan.snapshotFrom(reply)
            if (next != null) publish(next)
            Result.success()
        }.getOrElse { Result.retry() }
    }

    private fun publish(next: String) {
        val file = File(applicationContext.filesDir, SNAPSHOT_FILE)
        val previous = runCatching { file.readText() }.getOrNull()
        if (!BackgroundRefreshPlan.snapshotChanged(previous, next)) return
        WidgetSnapshot.parse(next)
        val temporary = File(applicationContext.filesDir, "$SNAPSHOT_FILE.tmp")
        temporary.writeText(next)
        check(temporary.renameTo(file))
        CollectorWidgetProvider.refresh(applicationContext)
    }
}
