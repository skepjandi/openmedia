package surf.openmedia.siteview

/**
 * The named widget accents (`shared/widget-theme.json`), as (dark, light) colours. The snapshot
 * carries only a name; nothing here is computed from user text. `auto` is not in the table: it
 * means the platform's own colour (Material You on Android 12+).
 */
internal object WidgetAccents {
    private val colors: Map<String, Pair<Int, Int>> = mapOf(
        "blue" to (0xFF06AFF8L.toInt() to 0xFF0A7FC2L.toInt()),
        "green" to (0xFF4ADE80L.toInt() to 0xFF047857L.toInt()),
        "orange" to (0xFFFB923CL.toInt() to 0xFFB45309L.toInt()),
        "purple" to (0xFFA78BFAL.toInt() to 0xFF6D28D9L.toInt()),
        "pink" to (0xFFF472B6L.toInt() to 0xFFBE185DL.toInt()),
        "teal" to (0xFF2DD4BFL.toInt() to 0xFF0F766EL.toInt()),
    )

    val names: Set<String> get() = colors.keys

    fun color(name: String?, night: Boolean): Int? =
        colors[name]?.let { if (night) it.first else it.second }
}

/** What `theme` in a snapshot entry asks for, with the same defaults the Rust side fills in. */
internal data class WidgetLook(val accent: String, val compact: Boolean, val transparent: Boolean) {
    companion object {
        val DEFAULT = WidgetLook("auto", compact = false, transparent = false)

        fun from(theme: org.json.JSONObject?): WidgetLook = if (theme == null) DEFAULT else WidgetLook(
            accent = theme.optString("accent", "auto"),
            compact = theme.optString("density") == "compact",
            transparent = theme.optString("background") == "transparent",
        )
    }
}
