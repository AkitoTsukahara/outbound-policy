package dev.outboundpolicy

import com.intellij.openapi.options.ConfigurationException
import com.intellij.openapi.ui.TextFieldWithBrowseButton
import com.intellij.testFramework.fixtures.BasePlatformTestCase
import java.awt.Container

class CliConfigurableTest : BasePlatformTestCase() {
    private fun input(root: Container): TextFieldWithBrowseButton? =
        if (root is TextFieldWithBrowseButton) root
        else root.components.filterIsInstance<Container>().firstNotNullOfOrNull(::input)

    fun testSaveResetClearAndOverride() {
        val key = "outbound.policy.cli"
        val cli = checkNotNull(System.getProperty(key))
        val settings = CliSettings.instance()
        val saved = settings.state
        val form = CliConfigurable()
        try {
            assertFalse(checkNotNull(input(form.createComponent())).isEnabled)
            form.disposeUIResources()
            System.clearProperty(key)
            settings.loadState(CliSettings.Data())
            val path = checkNotNull(input(form.createComponent()))
            assertTrue(path.isEnabled)
            path.text = "relative"
            assertTrue(form.isModified)
            try {
                form.apply()
                fail("Relative path accepted")
            } catch (_: ConfigurationException) {
                assertEquals("", CliSettings.current())
            }
            form.reset()
            assertFalse(form.isModified)
            path.text = cli
            form.apply()
            assertEquals(cli, CliSettings.current())
            assertFalse(form.isModified)
            path.text = ""
            form.apply()
            assertEquals("", CliSettings.current())
        } finally {
            settings.loadState(saved)
            System.setProperty(key, cli)
            form.disposeUIResources()
        }
    }
}
