package dev.outboundpolicy

import com.intellij.codeInsight.daemon.DaemonCodeAnalyzer
import com.intellij.openapi.application.ApplicationManager
import com.intellij.openapi.components.*
import com.intellij.openapi.fileChooser.FileChooserDescriptorFactory
import com.intellij.openapi.options.Configurable
import com.intellij.openapi.options.ConfigurationException
import com.intellij.openapi.progress.ProgressIndicator
import com.intellij.openapi.progress.Task
import com.intellij.openapi.project.ProjectManager
import com.intellij.openapi.ui.TextFieldWithBrowseButton
import com.intellij.ui.DocumentAdapter
import java.awt.BorderLayout
import java.nio.file.Files
import java.nio.file.InvalidPathException
import java.nio.file.Path
import javax.swing.*
import javax.swing.event.DocumentEvent

@Service(Service.Level.APP)
@State(name = "OutboundPolicyCli", storages = [Storage("outbound-policy-cli.xml", roamingType = RoamingType.DISABLED)])
class CliSettings : PersistentStateComponent<CliSettings.Data> {
    class Data(var path: String = "")
    @Volatile private var data = Data()
    override fun getState() = data
    override fun loadState(state: Data) { data = state }

    companion object {
        fun instance(): CliSettings = ApplicationManager.getApplication().getService(CliSettings::class.java)
        fun overridePath() = System.getProperty("outbound.policy.cli")?.takeIf { it.isNotBlank() }
        fun current() = overridePath() ?: instance().state.path
    }
}

internal fun validExecutable(value: String): Boolean = try {
    val path = Path.of(value)
    path.isAbsolute && Files.isRegularFile(path) && Files.isExecutable(path)
} catch (_: InvalidPathException) {
    false
}

class CliConfigurable : Configurable {
    private var field: TextFieldWithBrowseButton? = null
    override fun getDisplayName() = "Outbound Policy"

    override fun createComponent(): JComponent {
        val input = TextFieldWithBrowseButton()
        field = input
        val override = CliSettings.overridePath() != null
        input.addBrowseFolderListener(null, FileChooserDescriptorFactory.singleFile())
        input.isEnabled = !override
        val check = JButton("Check CLI")
        val status = JLabel(" ")
        val required = Bridge.expectedVersion
        input.addDocumentListener(object : DocumentAdapter() {
            override fun textChanged(e: DocumentEvent) { status.text = " " }
        })
        check.addActionListener {
            val selected = input.text
            if (!validExecutable(selected)) {
                status.text = "UNKNOWN · Select an executable file using an absolute path."
                return@addActionListener
            }
            check.isEnabled = false
            status.text = "Checking bundled examples…"
            object : Task.Backgroundable(null, "Checking Outbound Policy CLI", true) {
                private var result = CheckResult.UNKNOWN
                override fun run(indicator: ProgressIndicator) {
                    result = EvaluatorCheck.run(selected) { indicator.isCanceled }
                }
                override fun onFinished() {
                    if (field !== input) return
                    check.isEnabled = true
                    if (selected != input.text) return
                    status.text = if (result == CheckResult.MATCH) "Matched CLI and core $required"
                        else "UNKNOWN · Check executable permissions and install CLI $required."
                }
            }.queue()
        }
        reset()
        return JPanel(BorderLayout(0, 8)).apply {
            add(JLabel("Local CLI · required version $required"), BorderLayout.NORTH)
            add(input, BorderLayout.CENTER)
            add(JPanel(BorderLayout(0, 8)).apply {
                add(JLabel(if (override) "Path set by -Doutbound.policy.cli. Remove it and restart to edit."
                    else "Choose a trusted executable. The check runs bundled examples only."), BorderLayout.NORTH)
                add(check, BorderLayout.WEST)
                add(status, BorderLayout.SOUTH)
            }, BorderLayout.SOUTH)
        }.let { form -> JPanel(BorderLayout()).apply { add(form, BorderLayout.NORTH) } }
    }

    override fun isModified() = field?.let { it.text != CliSettings.current() } ?: false
    override fun reset() { field?.text = CliSettings.current() }
    override fun apply() {
        val path = field?.text ?: return
        if (CliSettings.overridePath() != null || !isModified()) return
        if (path.isNotEmpty() && !validExecutable(path))
            throw ConfigurationException("Choose an executable by absolute path or clear the field.")
        CliSettings.instance().loadState(CliSettings.Data(path))
        for (project in ProjectManager.getInstance().openProjects) {
            if (!project.isDisposed) DaemonCodeAnalyzer.getInstance(project).restart(this)
        }
    }

    override fun disposeUIResources() {
        field?.dispose()
        field = null
    }
}
