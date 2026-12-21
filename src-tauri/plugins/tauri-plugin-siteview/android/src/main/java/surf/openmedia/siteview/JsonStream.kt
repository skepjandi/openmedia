package surf.openmedia.siteview

import java.io.Reader

/**
 * Reads a JSON array of objects one element at a time. A content rule list holds well over a
 * hundred thousand rules, and parsing it whole (`JSONArray`) builds every one of them as a map at
 * once, which is more than a phone's app heap will give. Here only the element being read exists.
 *
 * Objects arrive as maps, arrays as lists and strings as strings; numbers, booleans and null as
 * their text, which nothing in a rule list reads. Malformed input throws [IllegalArgumentException].
 */
internal class JsonStream(private val reader: Reader) {
    private val buffer = CharArray(BUFFER_SIZE)
    private var position = 0
    private var limit = 0

    /** Calls [action] with each object of the top-level array, in order; other elements are skipped. */
    fun forEachObject(action: (Map<String, Any?>) -> Unit) {
        require(skipSpace() == '['.code) { "not an array" }
        position++
        if (skipSpace() == ']'.code) return
        while (true) {
            @Suppress("UNCHECKED_CAST")
            (readValue() as? Map<String, Any?>)?.let(action)
            when (skipSpace()) {
                ','.code -> position++
                ']'.code -> return
                else -> throw IllegalArgumentException("expected , or ]")
            }
        }
    }

    private fun readValue(): Any? = when (val c = skipSpace()) {
        '{'.code -> readObject()
        '['.code -> readArray()
        '"'.code -> readString()
        -1 -> throw IllegalArgumentException("unexpected end")
        else -> readLiteral(c)
    }

    private fun readObject(): Map<String, Any?> {
        position++
        val map = HashMap<String, Any?>(4)
        if (skipSpace() == '}'.code) {
            position++
            return map
        }
        while (true) {
            require(skipSpace() == '"'.code) { "expected a key" }
            val key = readString()
            require(skipSpace() == ':'.code) { "expected :" }
            position++
            map[key] = readValue()
            when (skipSpace()) {
                ','.code -> position++
                '}'.code -> {
                    position++
                    return map
                }
                else -> throw IllegalArgumentException("expected , or }")
            }
        }
    }

    private fun readArray(): List<Any?> {
        position++
        val list = ArrayList<Any?>(2)
        if (skipSpace() == ']'.code) {
            position++
            return list
        }
        while (true) {
            list.add(readValue())
            when (skipSpace()) {
                ','.code -> position++
                ']'.code -> {
                    position++
                    return list
                }
                else -> throw IllegalArgumentException("expected , or ]")
            }
        }
    }

    private fun readString(): String {
        position++
        val out = StringBuilder()
        while (true) {
            val c = next()
            when (c) {
                -1 -> throw IllegalArgumentException("unterminated string")
                '"'.code -> return out.toString()
                '\\'.code -> out.append(readEscape())
                else -> out.append(c.toChar())
            }
        }
    }

    private fun readEscape(): Char = when (val c = next()) {
        '"'.code, '\\'.code, '/'.code -> c.toChar()
        'b'.code -> '\b'
        'f'.code -> '\u000C'
        'n'.code -> '\n'
        'r'.code -> '\r'
        't'.code -> '\t'
        'u'.code -> {
            var code = 0
            repeat(4) {
                val digit = Character.digit(next(), 16)
                require(digit >= 0) { "bad \\u escape" }
                code = code * 16 + digit
            }
            code.toChar()
        }
        else -> throw IllegalArgumentException("bad escape")
    }

    private fun readLiteral(first: Int): String {
        require(first == '-'.code || first in '0'.code..'9'.code || first in 'a'.code..'z'.code) {
            "unexpected character"
        }
        val out = StringBuilder()
        while (true) {
            val c = peek()
            val part = c == '-'.code || c == '+'.code || c == '.'.code || c in '0'.code..'9'.code ||
                c in 'a'.code..'z'.code || c in 'A'.code..'Z'.code
            if (!part) return out.toString()
            out.append(c.toChar())
            position++
        }
    }

    /** The next character that is not white space, left unread, or -1 at the end. */
    private fun skipSpace(): Int {
        while (true) {
            val c = peek()
            if (c != ' '.code && c != '\n'.code && c != '\r'.code && c != '\t'.code) return c
            position++
        }
    }

    private fun peek(): Int {
        if (position >= limit && !fill()) return -1
        return buffer[position].code
    }

    private fun next(): Int {
        val c = peek()
        if (c != -1) position++
        return c
    }

    private fun fill(): Boolean {
        val read = reader.read(buffer, 0, buffer.size)
        position = 0
        limit = maxOf(read, 0)
        return read > 0
    }

    private companion object {
        const val BUFFER_SIZE = 16 * 1024
    }
}
