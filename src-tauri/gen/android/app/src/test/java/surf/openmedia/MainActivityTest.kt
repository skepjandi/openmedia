package surf.openmedia

import org.junit.Assert.assertEquals
import org.junit.Test

class MainActivityTest {
    @Test
    fun activityExtendsWryActivityDirectly() {
        assertEquals(WryActivity::class.java, MainActivity::class.java.superclass)
    }
}
