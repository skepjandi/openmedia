package surf.openmedia.siteview

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
class WidgetExtractionTest {
    @Test
    fun sharedExtractionVectorsMatch() {
        val vectors = JSONObject(
            requireNotNull(javaClass.classLoader?.getResourceAsStream("collector-extract-vectors.json")) {
                "collector-extract-vectors.json test resource is missing"
            }.bufferedReader().use { it.readText() }
        ).getJSONArray("cases")
        for (index in 0 until vectors.length()) {
            val vector = vectors.getJSONObject(index)
            val name = vector.getString("name")
            val result = runCatching {
                WidgetExtraction.extract(
                    vector.getString("body"),
                    vector.getJSONObject("from"),
                    vector.getJSONObject("parse"),
                )
            }
            if (vector.optBoolean("failure", false)) {
                assertTrue("$name should fail", result.isFailure)
            } else {
                val expected = vector.get("expected")
                val actual = result.getOrElse { throw AssertionError("$name: ${it.message}", it) }
                if (expected is Number) assertEquals(name, expected.toDouble(), (actual as Number).toDouble(), 0.0)
                else assertEquals(name, expected, actual)
            }
        }
    }
}
