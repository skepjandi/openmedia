package surf.openmedia.siteview

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Runs `shared/widget-state-vectors.json`, the cases the Rust and Swift reducers also pass. */
class LocalWidgetActionsTest {
    private fun spec(widget: JSONObject): LocalSpec {
        val reset = widget.optString("resetEvery", "never")
        return when (widget.getString("kind")) {
            "counter" -> {
                val counters = widget.getJSONArray("counters")
                LocalSpec(
                    LocalSpec.Kind.COUNTER,
                    counterSteps = (0 until counters.length()).associate {
                        val c = counters.getJSONObject(it)
                        c.getString("id") to (if (c.isNull("step")) 1L else c.getLong("step"))
                    },
                    resetEvery = reset,
                )
            }
            "checklist" -> {
                val items = widget.getJSONArray("items")
                LocalSpec(LocalSpec.Kind.CHECKLIST, itemIds = (0 until items.length()).map { items.getJSONObject(it).getString("id") }.toSet(), resetEvery = reset)
            }
            else -> LocalSpec(LocalSpec.Kind.COUNTDOWN)
        }
    }

    private fun action(json: JSONObject): LocalAction = when (json.getString("kind")) {
        "increment" -> LocalAction.Increment(json.getString("counterId"))
        "decrement" -> LocalAction.Decrement(json.getString("counterId"))
        "toggle" -> LocalAction.Toggle(json.getString("itemId"))
        else -> LocalAction.Reset
    }

    @Test
    fun sharedOperationVectors() {
        val text = requireNotNull(javaClass.classLoader?.getResourceAsStream("widget-state-vectors.json"))
            .bufferedReader().use { it.readText() }
        val cases = JSONObject(text).getJSONArray("cases")
        assertTrue(cases.length() >= 19)
        for (index in 0 until cases.length()) {
            val case = cases.getJSONObject(index)
            val name = case.getString("name")
            val widget = case.getJSONObject("widget")
            val before = LocalWidgetReducer.parseWidgets(case.getJSONObject("before").optJSONObject("widgets"))
            val result = LocalWidgetReducer.apply(before, widget.getString("id"), spec(widget), action(case.getJSONObject("action")), case.getLong("now"))
            if (case.isNull("after")) {
                assertNull("$name: should be refused", result)
            } else {
                val expected = LocalWidgetReducer.parseWidgets(case.getJSONObject("after").optJSONObject("widgets"))
                assertEquals(name, expected, result)
            }
        }
    }

    @Test
    fun aTapShowsInTheSnapshotAndAStaleDayReadsAsEmpty() {
        val snapshot = """{"schema":3,"generatedAt":1,"default":null,"widgets":[
          {"collectorId":"local","collectorName":"Local","widgetId":"steps","name":"Steps","template":"counter","status":"ok",
           "tiles":[{"id":"a","label":"A","value":"0","unit":null,"delta":null,"goal":null,"step":2}],"interactive":true,"resetEvery":"day"},
          {"collectorId":"local","collectorName":"Local","widgetId":"todo","name":"Todo","template":"checklist","status":"ok",
           "rows":[{"id":"x","title":"X","subtitle":null,"value":"Open","delta":null,"checked":false,"openTarget":null}],"interactive":true,"resetEvery":"never"}]}"""
        val now = 1_789_000_000L
        val entries = JSONObject(snapshot).getJSONArray("widgets")
        var states = emptyMap<String, LocalState>()
        val counter = requireNotNull(LocalSpec.fromEntry(entries.getJSONObject(0)))
        states = LocalWidgetReducer.apply(states, "steps", counter, LocalAction.Increment("a"), now)!!
        states = LocalWidgetReducer.apply(states, "steps", counter, LocalAction.Increment("a"), now)!!
        val today = JSONObject(LocalWidgetReducer.patchSnapshot(snapshot, "steps", states, now))
        assertEquals("4", today.getJSONArray("widgets").getJSONObject(0).getJSONArray("tiles").getJSONObject(0).getString("value"))
        val tomorrow = JSONObject(LocalWidgetReducer.patchSnapshot(snapshot, "steps", states, now + 86_400))
        assertEquals("0", tomorrow.getJSONArray("widgets").getJSONObject(0).getJSONArray("tiles").getJSONObject(0).getString("value"))
        val list = requireNotNull(LocalSpec.fromEntry(entries.getJSONObject(1)))
        states = LocalWidgetReducer.apply(states, "todo", list, LocalAction.Toggle("x"), now)!!
        val row = JSONObject(LocalWidgetReducer.patchSnapshot(snapshot, "todo", states, now)).getJSONArray("widgets").getJSONObject(1).getJSONArray("rows").getJSONObject(0)
        assertEquals(true, row.getBoolean("checked"))
        assertEquals("Done", row.getString("value"))
    }

    @Test
    fun theStateRoundTripsThroughTheSharedFileShape() {
        val states = mapOf("steps" to LocalState(mapOf("a" to 3L), setOf("y", "x"), "day:5"))
        val json = LocalWidgetReducer.toJson(states).toString()
        assertEquals(states, LocalWidgetReducer.parse(json))
        assertEquals(emptyMap<String, LocalState>(), LocalWidgetReducer.parse("""{"schema":2,"widgets":{"steps":{}}}"""))
    }
}
