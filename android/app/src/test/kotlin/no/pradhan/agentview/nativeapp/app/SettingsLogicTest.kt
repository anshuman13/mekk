package no.pradhan.agentview.nativeapp.app

import no.pradhan.agentview.nativeapp.app.quiet.DEFAULT_QUIET
import org.junit.Assert.assertEquals
import org.junit.Test

class SettingsLogicTest {
    @Test fun notificationsSayWhichKindsAreOn() {
        val off = DEFAULT_QUIET.copy(on = false)
        assertEquals("Off", noticesText(emptySet(), DEFAULT_QUIET))
        assertEquals("On, quiet 22 to 07", noticesText(NoticeKind.entries.toSet(), DEFAULT_QUIET))
        assertEquals("Needs you, Failed", noticesText(setOf(NoticeKind.Failed, NoticeKind.Approval), off))
    }

    @Test fun aSetupRowOpensTheAccounts() {
        assertEquals("accounts", settingsGroup("models"))
        assertEquals(null, settingsGroup(null))
    }
}
