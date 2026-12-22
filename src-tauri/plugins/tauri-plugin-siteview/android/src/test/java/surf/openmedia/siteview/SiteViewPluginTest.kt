package surf.openmedia.siteview
import app.tauri.plugin.JSObject

import android.webkit.PermissionRequest

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** The script that carries a message from a sign-in window to the page that opened it. */
class SiteViewPluginTest {
    @Test
    fun anObjectMessageReachesThePageAsAMessageEvent() {
        val script = openerMessageScript(JSONObject().put("type", "signed-in"), "https://example.com")
        assertEquals(
            "window.dispatchEvent(new MessageEvent('message',{" +
                "data:{\"type\":\"signed-in\"},origin:\"https://example.com\"}))",
            script,
        )
    }

    @Test
    fun aStringMessageStaysAString() {
        val script = openerMessageScript("done", "https://example.com")
        assertEquals(
            "window.dispatchEvent(new MessageEvent('message',{" +
                "data:\"done\",origin:\"https://example.com\"}))",
            script,
        )
    }

    @Test
    fun aListMessageKeepsItsShape() {
        val script = openerMessageScript(JSONArray().put("a").put(1), "https://example.com")
        assertEquals(
            "window.dispatchEvent(new MessageEvent('message',{" +
                "data:[\"a\",1],origin:\"https://example.com\"}))",
            script,
        )
    }

    @Test
    fun thePageCannotEndTheScriptEarly() {
        val script = openerMessageScript(
            "x');alert(1);//",
            "https://example.com\");alert(2);//",
        )
        assertEquals(
            "window.dispatchEvent(new MessageEvent('message',{" +
                "data:\"x');alert(1);//\"," +
                "origin:\"https://example.com\\\");alert(2);//\"}))",
            script,
        )
    }

    @Test
    fun aMessageThatIsNothingUsableIsNotSent() {
        assertNull(openerMessageScript(null, "https://example.com"))
        assertNull(openerMessageScript(JSONObject.NULL, "https://example.com"))
    }

    @Test
    fun permissionRequestsGrantOnlySupportedResources() {
        assertEquals(
            listOf(
                PermissionRequest.RESOURCE_VIDEO_CAPTURE,
                PermissionRequest.RESOURCE_AUDIO_CAPTURE,
            ),
            supportedPermissionResources(
                arrayOf(
                    PermissionRequest.RESOURCE_VIDEO_CAPTURE,
                    "android.webkit.resource.UNKNOWN",
                    PermissionRequest.RESOURCE_AUDIO_CAPTURE,
                ),
            ).toList(),
        )
    }

    @Test
    fun permissionRequestsWithNoSupportedResourcesGrantNothing() {
        assertEquals(
            emptyList<String>(),
            supportedPermissionResources(arrayOf("android.webkit.resource.UNKNOWN")).toList(),
        )
    }


    @Test
    fun pinShortcutArgsAreReadFromTheRustPayload() {
        val payload = """{"id":"fixture","label":"Fixture","icon":null}"""
        val args = JSObject("""{"json":${JSONObject.quote(payload)}}""")

        assertEquals(payload, parsePinShortcutJson(args))
        assertNull(pinShortcutIcon(JSONObject(parsePinShortcutJson(args))))
    }
    @Test
    fun focusGateArgsAreReadFromTheRustSnapshot() {
        val gate = parseSetFocusGateArgs(
            JSObject(
                """{"allowedSites":["example.com","news.example"],"expiresAtUnixMs":123456,"active":true}""",
            ),
        )

        assertEquals(listOf("example.com", "news.example"), gate.allowedSites)
        assertEquals(123456L, gate.expiresAtUnixMs)
        assertEquals(true, gate.active)
    }

    @Test
    fun widgetAndRefreshArgsAreReadFromTheRustPayload() {
        assertEquals("{}", parseWidgetSnapshotJson(JSObject("""{"json":"{}"}""")))
        assertEquals(PinWidgetArgs("c", "w"), parsePinWidgetArgs(JSObject("""{"collectorId":"c","widgetId":"w"}""")))
        assertEquals(listOf("a", "b"), parseWidgetStateGetIds(JSObject("""{"widgetIds":["a","b"]}""")))
        assertEquals(
            BackgroundRefreshArgs(15, "/data"),
            parseBackgroundRefreshArgs(JSObject("""{"minutes":15,"dataDir":"/data","onRefresh":{"id":3}}""")),
        )
        assertEquals(
            BackgroundRefreshArgs(null, "/data"),
            parseBackgroundRefreshArgs(JSObject("""{"minutes":null,"dataDir":"/data"}""")),
        )
    }

    @Test
    fun widgetStateApplyArgsKeepNullFieldsNull() {
        val args = parseWidgetStateApplyArgs(
            JSObject(
                """{"widgetId":"w","widgetIds":["w","x"],"operation":"inc","itemId":"i","value":2,"periodKey":null}""",
            ),
        )

        assertEquals(WidgetStateApplyArgs("w", listOf("w", "x"), "inc", "i", 2, null), args)
        assertNull(parseWidgetStateApplyArgs(JSObject("""{"widgetId":"w","widgetIds":[],"operation":"reset","itemId":null,"value":null,"periodKey":null}""")).value)
    }

    @Test
    fun focusGateUsesAllowedDomainsAndFailsOpenOnExpiry() {
        val gate = SetFocusGateArgs(listOf("example.co.uk"), 2_000L, true)

        assertEquals(true, focusGateAllows(gate, "news.example.co.uk", 1_999L))
        assertEquals(false, focusGateAllows(gate, "blocked.test", 1_999L))
        assertEquals(true, focusGateAllows(gate, "blocked.test", 2_000L))
        assertEquals(true, focusGateAllows(gate.copy(active = false), "blocked.test", 1_999L))
        assertEquals(true, focusGateAllows(null, "blocked.test", 1_999L))
    }
}
