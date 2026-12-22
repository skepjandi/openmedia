package surf.openmedia.siteview

import android.content.Context
import android.view.View

/**
 * An opaque layer above a page view that hides the page until it has painted.
 *
 * The page view itself stays at full alpha underneath, so the WebView keeps drawing and
 * reporting its first contentful paint; the page was once hidden at alpha 0 instead, and
 * pages that were ready before their load ended reported the paint 10 s or more late.
 *
 * While the cover hides the page, the page cannot be seen, so it is also kept from touch (the
 * plugin asks [isHiding]) and from screen readers, which would otherwise read what is under it.
 */
internal class PageCover(context: Context, color: Int, private val page: View) {
    val view: View = View(context).apply {
        setBackgroundColor(color)
        visibility = View.GONE
        importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
    }

    private var painted = false

    /** True while the page is hidden behind the cover and so must not take touch. */
    val isHiding: Boolean get() = view.visibility == View.VISIBLE && !painted

    /** Puts the cover where the page's place on screen and paint state ask for it. */
    fun place(inFront: Boolean, painted: Boolean) {
        this.painted = painted
        view.animate().cancel()
        view.alpha = 1f
        val hiding = hides(inFront, painted)
        view.visibility = if (hiding) View.VISIBLE else View.GONE
        exposePage(!hiding)
    }

    /** The page has painted: gives the page back at once and fades the cover out if it is showing. */
    fun lift(fadeMs: Long) {
        painted = true
        exposePage(true)
        if (view.visibility != View.VISIBLE) return
        view.animate().alpha(0f).setDuration(fadeMs).withEndAction {
            if (painted) view.visibility = View.GONE
        }.start()
    }

    fun setColor(color: Int) {
        view.setBackgroundColor(color)
    }

    private fun exposePage(exposed: Boolean) {
        page.importantForAccessibility = if (exposed) {
            View.IMPORTANT_FOR_ACCESSIBILITY_AUTO
        } else {
            View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
        }
    }

    companion object {
        /**
         * A page out of sight needs no cover: it is not on screen. One in front hides behind the
         * cover until it has painted.
         */
        fun hides(inFront: Boolean, painted: Boolean): Boolean = inFront && !painted
    }
}
