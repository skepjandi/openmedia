package surf.openmedia.siteview

import android.app.Activity
import android.os.Bundle
import android.widget.FrameLayout

/** A window for tests that need a WebView attached to one, as a page view is in the app. */
class CoverHostActivity : Activity() {
    lateinit var root: FrameLayout

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        root = FrameLayout(this)
        setContentView(root)
    }
}
