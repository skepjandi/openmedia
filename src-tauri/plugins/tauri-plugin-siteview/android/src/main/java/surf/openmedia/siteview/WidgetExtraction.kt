package surf.openmedia.siteview

import org.json.JSONArray
import org.json.JSONObject

internal object WidgetExtraction {
    fun extract(body: String, from: JSONObject, parse: JSONObject): Any {
        val raw = when (from.getString("kind")) {
            "body" -> body
            "path" -> jsonText(JSONObject(body), from.getString("path"))
            else -> throw IllegalArgumentException("unsupported extraction source")
        }
        return when (parse.getString("kind")) {
            "number" -> {
                val number = numberOf(raw, parse.optString("decimal", "dot"))
                val min = parse.optDouble("min").takeIf { parse.has("min") && !it.isNaN() }
                val max = parse.optDouble("max").takeIf { parse.has("max") && !it.isNaN() }
                require(min == null || number >= min) { "the number is outside its limits" }
                require(max == null || number <= max) { "the number is outside its limits" }
                number
            }
            "text" -> {
                val text = raw.trim().split(Regex("\\s+")).filter(String::isNotEmpty).joinToString(" ")
                require(text.isNotEmpty()) { "the text is empty" }
                require(text.codePointCount(0, text.length) <= parse.optInt("maxChars", 200)) { "the text is too long" }
                text
            }
            "regex" -> {
                val match = Regex(parse.getString("pattern")).find(raw)
                val group = parse.optInt("group", 1)
                val found = match?.groups?.let { groups -> if (group in 0 until groups.size) groups[group]?.value else null }
                    ?.trim()?.takeIf(String::isNotEmpty)
                    ?: throw IllegalArgumentException("the pattern did not match")
                if (parse.optBoolean("number", false)) numberOf(found, "dot") else found.codePoints().limit(500).toArray().let { points -> String(points, 0, points.size) }
            }
            else -> throw IllegalArgumentException("unsupported parse kind")
        }
    }

    private fun jsonText(root: JSONObject, path: String): String {
        var current: Any = root
        for (segment in path.split('.')) {
            val at = segment.indexOf('[').let { if (it < 0) segment.length else it }
            val key = segment.substring(0, at)
            current = when (current) {
                is JSONObject -> if (key.isEmpty()) current else current.opt(key)
                else -> null
            } ?: throw IllegalArgumentException("path missing")
            var indexes = segment.substring(at)
            while (indexes.startsWith("[")) {
                val end = indexes.indexOf(']')
                require(end > 1) { "invalid array index" }
                val index = indexes.substring(1, end).toIntOrNull() ?: throw IllegalArgumentException("invalid array index")
                current = when (current) {
                    is JSONArray -> if (index in 0 until current.length()) current.get(index) else null
                    else -> null
                } ?: throw IllegalArgumentException("path missing")
                indexes = indexes.substring(end + 1)
            }
            require(indexes.isEmpty()) { "invalid array index" }
        }
        return when (current) {
            is String -> current
            is Number -> current.toString()
            else -> throw IllegalArgumentException("path did not resolve to a scalar")
        }
    }

    private fun numberOf(raw: String, decimal: String): Double {
        val point = if (decimal == "comma") ',' else '.'
        val group = if (decimal == "comma") '.' else ','
        val cleaned = StringBuilder()
        val chars = raw.trim().iterator()
        val remaining = raw.trim().toList()
        var index = 0
        while (chars.hasNext()) {
            val c = chars.next()
            val started = cleaned.any(Char::isDigit)
            when {
                c.isDigit() && c.code < 128 -> cleaned.append(c)
                c == '-' && cleaned.isEmpty() -> cleaned.append(c)
                c == point && started -> {
                    require(!cleaned.contains('.')) { "the number has two decimal points" }
                    cleaned.append('.')
                }
                c == point && remaining.getOrNull(index + 1)?.let { it.isDigit() && it.code < 128 } == true -> cleaned.append("0.")
                started && (c == group || c.isWhitespace() || c == '\'') -> Unit
                started -> break
                else -> cleaned.clear()
            }
            index++
        }
        val value = cleaned.toString().toDoubleOrNull()?.takeIf(Double::isFinite)
            ?: throw IllegalArgumentException("no number was found")
        return value
    }
}
