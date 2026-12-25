package surf.openmedia

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class MainActivityTest {
    @Test
    fun activityExtendsWryActivityDirectly() {
        assertEquals(WryActivity::class.java, MainActivity::class.java.superclass)
    }

    @Test
    fun aWebAddressTravelsInsideTheAppsOwnLink() {
        assertEquals(
            "openmedia://open?url=https%3A%2F%2Fexample.com%2Fa%3Fb%3D1%26c%3D2%23d",
            openLink("https://example.com/a?b=1&c=2#d"),
        )
        assertEquals("openmedia://open?url=HTTP%3A%2F%2Fexample.com", openLink("HTTP://example.com"))
    }

    @Test
    fun otherAddressesStayAsTheyAre() {
        assertNull(openLink("openmedia://favorite/1"))
        assertNull(openLink("javascript:alert(1)"))
        assertNull(openLink(null))
    }
}
