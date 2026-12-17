package surf.openmedia.siteview

import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.core.content.pm.ShortcutInfoCompat
import androidx.core.content.pm.ShortcutManagerCompat
import androidx.core.graphics.drawable.IconCompat
import org.json.JSONObject

/** The launcher's long-press list: the saved favorites, as many as the launcher shows. */
internal object ShortcutPublisher {
    private val safeId = Regex("^[A-Za-z0-9._~-]{1,128}$")

    fun publish(context: Context, json: String) {
        val favorites = JSONObject(json).getJSONArray("favorites")
        val limit = ShortcutManagerCompat.getMaxShortcutCountPerActivity(context)
        val shortcuts = mutableListOf<ShortcutInfoCompat>()
        for (index in 0 until favorites.length()) {
            if (shortcuts.size >= limit) break
            val item = favorites.getJSONObject(index)
            val id = item.getString("id")
            val name = item.getString("name")
            if (!safeId.matches(id) || name.isBlank()) continue
            shortcuts += ShortcutInfoCompat.Builder(context, "favorite-$id")
                .setShortLabel(name)
                .setLongLabel(name)
                .setIcon(IconCompat.createWithResource(context, context.applicationInfo.icon))
                .setIntent(
                    Intent(Intent.ACTION_VIEW, Uri.parse("openmedia://favorite/$id"))
                        .setPackage(context.packageName)
                )
                .build()
        }
        if (shortcuts.isEmpty()) {
            ShortcutManagerCompat.removeAllDynamicShortcuts(context)
        } else {
            check(ShortcutManagerCompat.setDynamicShortcuts(context, shortcuts)) {
                "the launcher did not accept the shortcuts"
            }
        }
    }
}
