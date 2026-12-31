// SPDX-License-Identifier: GPL-3.0-or-later
package app.nectarlink.android.ui

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class StartupPromptTest {
    @Test
    fun disclosureDefersStartupChoicesEvenWhenClipboardBecomesAvailable() {
        fun next(disclosing: Boolean, clipboard: Boolean) =
            startupPrompt(disclosing, pairingLink = false, clipboard = clipboard, notifications = true)

        assertEquals(StartupPrompt.Disclosure, next(true, false))
        assertEquals(StartupPrompt.Disclosure, next(true, true))
        assertEquals(StartupPrompt.Clipboard, next(false, true))
        assertEquals(StartupPrompt.Notifications, next(false, false))
    }

    @Test
    fun unpairedStartupReleasesNetworkPromptAfterLink() {
        fun next(link: Boolean) =
            startupPrompt(disclosing = false, pairingLink = link, clipboard = false, notifications = false)

        assertEquals(StartupPrompt.PairingLink, next(true))
        assertNull(next(false))
    }
}
