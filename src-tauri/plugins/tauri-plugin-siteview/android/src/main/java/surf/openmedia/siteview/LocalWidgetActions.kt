package surf.openmedia.siteview

import org.json.JSONArray
import org.json.JSONObject

/**
 * Taps on a local counter or checklist, applied to the same `widgets-state.json`-shaped state the
 * app keeps. The operations are the app's (`local_widgets.rs`); `shared/widget-state-vectors.json`
 * holds the cases Rust, Swift and this file must agree on.
 */
internal sealed interface LocalAction {
    data class Increment(val counterId: String) : LocalAction
    data class Decrement(val counterId: String) : LocalAction
    data class Toggle(val itemId: String) : LocalAction
    data object Reset : LocalAction
}

internal data class LocalState(
    val counters: Map<String, Long> = emptyMap(),
    val checked: Set<String> = emptySet(),
    val periodKey: String? = null,
)

/** The part of a local widget the reducer needs, built from its snapshot entry. */
internal data class LocalSpec(
    val kind: Kind,
    val counterSteps: Map<String, Long> = emptyMap(),
    val itemIds: Set<String> = emptySet(),
    val resetEvery: String = "never",
) {
    enum class Kind { COUNTER, CHECKLIST, COUNTDOWN }

    companion object {
        fun fromEntry(entry: JSONObject): LocalSpec? {
            if (entry.optString("collectorId") != "local") return null
            val resetEvery = entry.optString("resetEvery", "never").ifBlank { "never" }
            return when (entry.optString("template")) {
                "counter" -> {
                    val tiles = entry.optJSONArray("tiles") ?: JSONArray()
                    val steps = (0 until tiles.length()).mapNotNull { index ->
                        val tile = tiles.optJSONObject(index) ?: return@mapNotNull null
                        val id = tile.optString("id").takeIf { it.isNotBlank() } ?: return@mapNotNull null
                        id to (if (tile.isNull("step")) 1L else tile.optLong("step", 1L))
                    }.toMap()
                    LocalSpec(Kind.COUNTER, counterSteps = steps, resetEvery = resetEvery)
                }
                "checklist" -> {
                    val rows = entry.optJSONArray("rows") ?: JSONArray()
                    val ids = (0 until rows.length()).mapNotNull {
                        rows.optJSONObject(it)?.optString("id")?.takeIf { id -> id.isNotBlank() }
                    }.toSet()
                    LocalSpec(Kind.CHECKLIST, itemIds = ids, resetEvery = resetEvery)
                }
                else -> null
            }
        }
    }
}

internal object LocalWidgetReducer {
    /** The seconds a clock on the wall shows at `millis`, so a day or week ends at local midnight. */
    fun localSeconds(millis: Long, zone: java.util.TimeZone = java.util.TimeZone.getDefault()): Long =
        Math.floorDiv(millis + zone.getOffset(millis), 1000L)

    /** The key of the period `now` (`localSeconds`) is in, as the app computes it. */
    fun resetKey(resetEvery: String, now: Long): String {
        val day = Math.floorDiv(now, 86_400L)
        return when (resetEvery) {
            "day" -> "day:$day"
            "week" -> "week:${Math.floorDiv(day + 3, 7L)}"
            else -> ""
        }
    }

    /** What the widget shows now: state from an earlier period reads as empty. */
    fun effective(state: LocalState?, spec: LocalSpec, now: Long): LocalState {
        val current = state ?: LocalState()
        return if (spec.resetEvery != "never" && spec.kind != LocalSpec.Kind.COUNTDOWN &&
            current.periodKey != resetKey(spec.resetEvery, now)
        ) LocalState() else current
    }

    /** The state after `action`, or `null` when the widget refuses it. */
    fun apply(
        states: Map<String, LocalState>,
        widgetId: String,
        spec: LocalSpec,
        action: LocalAction,
        now: Long,
    ): Map<String, LocalState>? {
        if (spec.kind == LocalSpec.Kind.COUNTDOWN) return null
        var state = states[widgetId] ?: LocalState()
        val key = resetKey(spec.resetEvery, now)
        if (spec.resetEvery != "never" && state.periodKey != key) state = LocalState(periodKey = key)
        state = when {
            spec.kind == LocalSpec.Kind.COUNTER && action is LocalAction.Increment ->
                bump(state, spec, action.counterId, 1) ?: return null
            spec.kind == LocalSpec.Kind.COUNTER && action is LocalAction.Decrement ->
                bump(state, spec, action.counterId, -1) ?: return null
            spec.kind == LocalSpec.Kind.CHECKLIST && action is LocalAction.Toggle -> {
                if (action.itemId !in spec.itemIds) return null
                state.copy(checked = if (action.itemId in state.checked) state.checked - action.itemId else state.checked + action.itemId)
            }
            action is LocalAction.Reset -> LocalState(periodKey = key)
            else -> return null
        }
        return states + (widgetId to state)
    }

    private fun bump(state: LocalState, spec: LocalSpec, id: String, sign: Long): LocalState? {
        val step = spec.counterSteps[id] ?: return null
        val delta = try { Math.multiplyExact(step, sign) } catch (_: ArithmeticException) { if (step > 0) Long.MAX_VALUE * sign else Long.MIN_VALUE }
        val current = state.counters[id] ?: 0L
        val sum = try { Math.addExact(current, delta) } catch (_: ArithmeticException) { if (delta < 0) Long.MIN_VALUE else Long.MAX_VALUE }
        return state.copy(counters = state.counters + (id to sum))
    }

    fun parse(json: String?): Map<String, LocalState> {
        if (json.isNullOrBlank()) return emptyMap()
        val root = runCatching { JSONObject(json) }.getOrNull() ?: return emptyMap()
        if (root.optInt("schema", 1) != 1) return emptyMap()
        return parseWidgets(root.optJSONObject("widgets"))
    }

    fun parseWidgets(widgets: JSONObject?): Map<String, LocalState> {
        if (widgets == null) return emptyMap()
        val out = mutableMapOf<String, LocalState>()
        for (id in widgets.keys()) {
            val item = widgets.optJSONObject(id) ?: continue
            val counters = item.optJSONObject("counters")?.let { c -> c.keys().asSequence().associateWith { c.optLong(it) } }.orEmpty()
            val checked = item.optJSONArray("checked")?.let { a -> (0 until a.length()).map(a::getString).toSet() }.orEmpty()
            val key = if (item.isNull("periodKey")) null else item.optString("periodKey")
            out[id] = LocalState(counters, checked, key)
        }
        return out
    }

    /** Writes the state back, keeping every key the stored JSON already had besides `widgets`. */
    fun toJson(states: Map<String, LocalState>, base: JSONObject? = null): JSONObject {
        val root = base ?: JSONObject()
        root.put("schema", 1)
        val widgets = JSONObject()
        for ((id, state) in states) {
            val counters = JSONObject()
            state.counters.forEach { (key, value) -> counters.put(key, value) }
            widgets.put(
                id,
                JSONObject()
                    .put("counters", counters)
                    .put("checked", JSONArray(state.checked.sorted()))
                    .put("periodKey", state.periodKey ?: JSONObject.NULL),
            )
        }
        return root.put("widgets", widgets)
    }

    /**
     * Rewrites one local widget's numbers and ticks in the snapshot JSON from `states`, the way the
     * app's snapshot builder would, so a tap with the app closed shows at once.
     */
    fun patchSnapshot(snapshotJson: String, widgetId: String, states: Map<String, LocalState>, now: Long): String {
        val root = JSONObject(snapshotJson)
        val widgets = root.optJSONArray("widgets") ?: return snapshotJson
        for (index in 0 until widgets.length()) {
            val entry = widgets.optJSONObject(index) ?: continue
            if (entry.optString("collectorId") != "local" || entry.optString("widgetId") != widgetId) continue
            val spec = LocalSpec.fromEntry(entry) ?: return snapshotJson
            val state = effective(states[widgetId], spec, now)
            if (spec.kind == LocalSpec.Kind.COUNTER) {
                val tiles = entry.optJSONArray("tiles") ?: return snapshotJson
                for (i in 0 until tiles.length()) {
                    val tile = tiles.optJSONObject(i) ?: continue
                    tile.put("value", (state.counters[tile.optString("id")] ?: 0L).toString())
                }
            } else {
                val rows = entry.optJSONArray("rows") ?: return snapshotJson
                for (i in 0 until rows.length()) {
                    val row = rows.optJSONObject(i) ?: continue
                    val checked = row.optString("id") in state.checked
                    row.put("checked", checked)
                    row.put("value", if (checked) "Done" else "Open")
                }
            }
        }
        return root.toString()
    }
}
