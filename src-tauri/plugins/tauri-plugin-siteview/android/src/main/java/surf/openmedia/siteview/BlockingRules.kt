package surf.openmedia.siteview

import java.io.File
import java.io.Reader
import java.io.StringReader
import java.util.regex.Pattern

internal data class AdBlockSelection(
    val globallyEnabled: Boolean,
    val disabledSites: Set<String>,
) {
    fun enabledFor(scope: String): Boolean = globallyEnabled && scope !in disabledSites
}

/**
 * Blocks the requests a WebKit content rule list would block.
 *
 * Android's WebView has no content rule list API, so the same rule files the iOS side hands to
 * WebKit are matched here, request by request, from `shouldInterceptRequest`. The rule format is
 * WebKit's: a `url-filter` regular expression plus optional domain, resource-type and load-type
 * conditions, and an action of `block` or `ignore-previous-rules`.
 *
 * The rules arrive ordered the way WebKit expects them: every blocking rule first, then the
 * exceptions. An exception therefore cancels a block, which is what `ignore-previous-rules` means.
 */
class BlockingRules {
    private class Bucket(
        val byHost: Map<String, List<Rule>>,
        val general: List<Rule>,
    ) {
        val isEmpty: Boolean get() = byHost.isEmpty() && general.isEmpty()
    }

    /**
     * One rule file. Blocking rules and exceptions are kept apart (an exception is only read once
     * a block matched), and an exception only cancels blocks of its own file: WebKit compiles
     * every list on its own, so `ignore-previous-rules` never reaches into another list.
     */
    private class ListRules(val blocking: Bucket, val exceptions: Bucket)

    private class Snapshot(val lists: List<ListRules>) {
        val isEmpty: Boolean get() = lists.all { it.blocking.isEmpty }
    }

    /**
     * The filter is compiled the first time a request gets past the cheap tests, not when the list
     * is read: a list holds well over a hundred thousand rules and a page only ever reaches a few.
     */
    private class Rule(
        val filter: String,
        /** A literal the URL must contain for the pattern to have any chance of matching. */
        val literal: String?,
        val ifDomains: List<String>?,
        val unlessDomains: List<String>?,
        val resourceTypes: Set<String>?,
        val loadTypes: Set<String>?,
        val blocks: Boolean,
    ) {
        @Volatile
        private var compiled: Pattern? = null

        private fun pattern(): Pattern {
            compiled?.let { return it }
            val pattern = runCatching { Pattern.compile(filter, Pattern.CASE_INSENSITIVE) }
                .getOrDefault(NEVER)
            compiled = pattern
            return pattern
        }

        fun matches(
            url: String,
            topHost: String,
            resourceType: String,
            firstParty: Boolean,
        ): Boolean {
            if (resourceTypes != null && resourceType !in resourceTypes) return false
            if (loadTypes != null) {
                val kind = if (firstParty) "first-party" else "third-party"
                if (kind !in loadTypes) return false
            }
            // WebKit reads these two against the document being browsed, not the request.
            if (ifDomains != null && ifDomains.none { domainMatches(it, topHost) }) return false
            if (unlessDomains != null && unlessDomains.any { domainMatches(it, topHost) }) return false
            if (literal != null && !url.contains(literal, ignoreCase = true)) return false
            return pattern().matcher(url).find()
        }
    }

    @Volatile
    private var snapshot = EMPTY

    /**
     * Reads the rule files and replaces the rules in force. A file that is missing is skipped.
     * Each file is streamed, so no more than one rule is ever held as parsed JSON.
     */
    fun load(paths: List<String>) {
        val sources = ArrayList<() -> Reader>()
        for (path in paths) {
            val file = File(path)
            if (file.isFile) sources.add { file.bufferedReader() }
        }
        loadSources(sources)
    }

    /** Replaces the rules in force with the given rule lists, one text per list. */
    fun loadTexts(texts: List<String>) {
        loadSources(texts.map { text -> { StringReader(text) } })
    }

    private fun loadSources(sources: List<() -> Reader>) {
        val pool = Pool()
        val lists = ArrayList<ListRules>()
        for (open in sources) {
            val rules = runCatching { open().use { parse(it, pool) } }.getOrNull() ?: continue
            val blockHost = HashMap<String, MutableList<Rule>>()
            val blockGeneral = ArrayList<Rule>()
            val exceptHost = HashMap<String, MutableList<Rule>>()
            val exceptGeneral = ArrayList<Rule>()
            for (rule in rules) {
                val host = hostOf(rule.filter)
                val (byHost, general) = if (rule.blocks) blockHost to blockGeneral else exceptHost to exceptGeneral
                if (host == null) general.add(rule) else byHost.getOrPut(host) { ArrayList() }.add(rule)
            }
            for (byHost in listOf(blockHost, exceptHost)) {
                for (bucket in byHost.values) (bucket as ArrayList<Rule>).trimToSize()
            }
            blockGeneral.trimToSize()
            exceptGeneral.trimToSize()
            lists.add(ListRules(Bucket(blockHost, blockGeneral), Bucket(exceptHost, exceptGeneral)))
        }
        snapshot = Snapshot(lists)
    }

    fun clear() {
        snapshot = EMPTY
    }

    /** True when the request must not leave the device. */
    fun blocks(url: String, isMainFrame: Boolean, topUrl: String?): Boolean {
        val current = snapshot
        if (current.isEmpty) return false
        val host = hostOfUrl(url) ?: return false
        val resourceType = resourceTypeOf(url, isMainFrame)
        val firstParty = isFirstParty(host, topUrl)
        // The document being browsed; a main-frame load is its own document.
        val topHost = if (isMainFrame) host else topUrl?.let { hostOfUrl(it) } ?: host

        val suffixes = suffixesOf(host)
        fun any(bucket: Bucket): Boolean {
            for (suffix in suffixes) {
                val rules = bucket.byHost[suffix] ?: continue
                if (rules.any { it.matches(url, topHost, resourceType, firstParty) }) return true
            }
            return bucket.general.any { it.matches(url, topHost, resourceType, firstParty) }
        }
        return current.lists.any { any(it.blocking) && !any(it.exceptions) }
    }

    /** Condition lists repeat from rule to rule; each distinct one is held once. */
    private class Pool {
        private val lists = HashMap<List<String>, List<String>>()
        private val sets = HashMap<List<String>, Set<String>>()

        fun list(values: List<String>): List<String> = lists.getOrPut(values) { values }

        fun set(values: List<String>): Set<String> = sets.getOrPut(values) { values.toHashSet() }
    }

    /** A list that is not valid JSON has no rules; one that breaks off part-way is dropped whole. */
    private fun parse(reader: Reader, pool: Pool): List<Rule> {
        val rules = ArrayList<Rule>()
        JsonStream(reader).forEachObject { obj -> ruleOf(obj, pool)?.let(rules::add) }
        return rules
    }

    private fun ruleOf(obj: Map<String, Any?>, pool: Pool): Rule? {
        val action = obj["action"] as? Map<*, *> ?: return null
        val blocks = when (action["type"]) {
            "block" -> true
            "ignore-previous-rules" -> false
            else -> return null
        }
        val trigger = obj["trigger"] as? Map<*, *> ?: return null
        val filter = trigger["url-filter"] as? String ?: return null
        if (filter.isEmpty()) return null
        return Rule(
            filter = filter,
            literal = literalHint(filter),
            ifDomains = stringList(trigger, "if-domain")?.let(pool::list),
            unlessDomains = stringList(trigger, "unless-domain")?.let(pool::list),
            resourceTypes = stringList(trigger, "resource-type")?.let(pool::set),
            loadTypes = stringList(trigger, "load-type")?.let(pool::set),
            blocks = blocks,
        )
    }

    private fun stringList(trigger: Map<*, *>, key: String): List<String>? {
        val array = trigger[key] as? List<*> ?: return null
        val out = ArrayList<String>(array.size)
        for (value in array) if (value is String && value.isNotEmpty()) out.add(value)
        return out
    }

    /** Every dot-suffix of a host, so a rule for `ads.example.com` is found for `a.ads.example.com`. */
    private fun suffixesOf(host: String): List<String> {
        val labels = host.split(".")
        if (labels.size <= 1) return listOf(host)
        val out = ArrayList<String>(labels.size)
        for (i in labels.indices) out.add(labels.subList(i, labels.size).joinToString("."))
        return out
    }

    private fun isFirstParty(host: String, topUrl: String?): Boolean {
        val topHost = topUrl?.let { hostOfUrl(it) } ?: return true
        return DomainScope.registrableDomain(host) == DomainScope.registrableDomain(topHost)
    }

    private fun resourceTypeOf(url: String, isMainFrame: Boolean): String {
        if (isMainFrame) return "document"
        val path = pathOfUrl(url)?.lowercase() ?: return "raw"
        return when {
            path.endsWith(".css") -> "style-sheet"
            path.endsWith(".js") || path.endsWith(".mjs") -> "script"
            path.endsWith(".png") || path.endsWith(".jpg") || path.endsWith(".jpeg") ||
                path.endsWith(".gif") || path.endsWith(".webp") || path.endsWith(".bmp") ||
                path.endsWith(".ico") || path.endsWith(".avif") -> "image"
            path.endsWith(".svg") -> "svg-document"
            path.endsWith(".woff") || path.endsWith(".woff2") || path.endsWith(".ttf") ||
                path.endsWith(".otf") || path.endsWith(".eot") -> "font"
            path.endsWith(".mp4") || path.endsWith(".webm") || path.endsWith(".m4v") ||
                path.endsWith(".mov") || path.endsWith(".mp3") || path.endsWith(".m4a") ||
                path.endsWith(".ogg") || path.endsWith(".wav") || path.endsWith(".flac") -> "media"
            else -> "raw"
        }
    }

    /**
     * The host a host-anchored filter names, or null when the filter is not host-anchored.
     *
     * The converter writes host rules as `^[^:]+:(//)?([^/]+\.)?<host>`, so the host is what
     * follows that prefix up to the first path or wildcard.
     */
    private fun hostOf(filter: String): String? {
        if (!filter.startsWith(HOST_PREFIX)) return null
        val rest = filter.substring(HOST_PREFIX.length)
        val host = StringBuilder()
        var i = 0
        while (i < rest.length) {
            val c = rest[i]
            if (c == '\\') {
                if (i + 1 >= rest.length || rest[i + 1] != '.') return null
                host.append('.')
                i += 2
                continue
            }
            // A path or a character class ends the host. Anything else (a wildcard, an unescaped
            // dot, a quantifier) means the host may continue, so the rule cannot be filed by it.
            if (c == '/' || c == '[') break
            if (c in ".*?()]{}|^$+") return null
            host.append(c)
            i += 1
        }
        val value = host.toString()
        return if (value.contains('.')) value else null
    }

    /**
     * A literal the URL must contain for the filter to match. Only literal runs are used, so a
     * match can never be lost: the run appears verbatim in every string the filter accepts.
     */
    private fun literalHint(filter: String): String? {
        val run = StringBuilder()
        var best: String? = null
        var i = 0
        while (i < filter.length) {
            val c = filter[i]
            if (c == '\\' && i + 1 < filter.length) {
                val next = filter[i + 1]
                if (next == '.' || next == '/' || next == '-' || next == '_' || next == '=' ||
                    next == '?' || next == '&' || next == '%' || next == '+' || next == ',' ||
                    next == ';' || next == ':' || next == '@' || next == '~' || next == '#'
                ) {
                    run.append(next)
                    i += 2
                    continue
                }
                // Any other escape stands for a character of its own, so the run ends here.
                if (run.length >= MIN_LITERAL) best = run.toString()
                run.clear()
                i += 2
                continue
            }
            if (c == '[') {
                if (run.length >= MIN_LITERAL) best = run.toString()
                run.clear()
                val close = filter.indexOf(']', i)
                i = if (close < 0) filter.length else close + 1
                continue
            }
            if (c in ".^$*+?(){}|") {
                // The character before one of these may be absent (`https?`), so it is no part of the run.
                if (c in "?*{" && run.isNotEmpty()) run.setLength(run.length - 1)
                if (run.length >= MIN_LITERAL) best = run.toString()
                run.clear()
                i += 1
                continue
            }
            run.append(c)
            i += 1
        }
        if (run.length >= MIN_LITERAL) best = run.toString()
        return best
    }

    internal companion object {
        private val AUTHORITY = Regex("^[a-zA-Z][a-zA-Z0-9+.-]*://(?:[^/?#@]*@)?(\\[[^\\]]*\\]|[^/?#:]+)")
        private val PATH = Regex("^[a-zA-Z][a-zA-Z0-9+.-]*://[^/?#]*([^?#]*)")

        /** The lower-case host of a URL; plain string work, so it does not need Android's Uri. */
        fun hostOfUrl(url: String): String? =
            AUTHORITY.find(url)?.groupValues?.get(1)?.lowercase()?.takeIf { it.isNotEmpty() }

        fun pathOfUrl(url: String): String? = PATH.find(url)?.groupValues?.get(1)

        /**
         * WebKit's domain conditions: `*example.org` covers the domain and its subdomains, a plain
         * `example.org` covers only that exact host.
         */
        fun domainMatches(raw: String, host: String): Boolean {
            return if (raw.startsWith("*")) {
                DomainScope.contains(raw.removePrefix("*"), host)
            } else {
                raw.equals(host, ignoreCase = true)
            }
        }

        const val HOST_PREFIX = "^[^:]+:(//)?([^/]+\\.)?"
        const val MIN_LITERAL = 4
        private val EMPTY = Snapshot(emptyList())

        /** Stands in for a filter that does not compile: it matches nothing. */
        private val NEVER: Pattern = Pattern.compile("(?!)")
    }
}
