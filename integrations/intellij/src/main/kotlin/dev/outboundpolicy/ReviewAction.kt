package dev.outboundpolicy

import com.intellij.ide.trustedProjects.TrustedProjects
import com.intellij.openapi.actionSystem.AnActionEvent
import com.intellij.openapi.editor.Document
import com.intellij.openapi.fileEditor.FileDocumentManager
import com.intellij.openapi.fileEditor.FileEditorManager
import com.intellij.openapi.progress.ProgressIndicator
import com.intellij.openapi.progress.Task
import com.intellij.openapi.project.DumbAwareAction
import com.intellij.openapi.project.Project
import com.intellij.openapi.ui.DialogWrapper
import com.intellij.openapi.ui.Messages
import com.intellij.openapi.ui.ValidationInfo
import com.intellij.openapi.vfs.VFileProperty
import com.intellij.openapi.vfs.VirtualFile
import com.intellij.ui.components.JBScrollPane
import java.awt.Dimension
import java.awt.GridLayout
import javax.swing.*

internal class ReportPicker(project: Project, private val files: List<VirtualFile>) : DialogWrapper(project) {
    private val labels = arrayOf("Select an open file…", *files.mapIndexed { i, file ->
        "${i + 1} · ${file.name}  (${file.parent?.name.orEmpty()})"
    }.toTypedArray())
    private val choices = List(6) { JComboBox(labels) }
    val selected get() = choices.mapNotNull { files.getOrNull(it.selectedIndex - 1) }

    init {
        title = "Outbound Policy · Local Reports"
        init()
    }

    public override fun createCenterPanel() = JPanel(GridLayout(0, 2, 12, 8)).apply {
        listOf("Current", "Previous (optional)").forEachIndexed { period, name ->
            listOf("Policy", "Trusted scope", "Events or inventory").forEachIndexed { i, label ->
                add(JLabel("$name · $label"))
                add(choices[3 * period + i])
            }
        }
    }

    override fun doValidate(): ValidationInfo? {
        if (choices.take(3).any { it.selectedIndex == 0 } || selected.size !in listOf(3, 6))
            return ValidationInfo("Select all three inputs for each period.")
        return null
    }
}

internal class ReportDialog(project: Project, private val report: String) : DialogWrapper(project) {
    init {
        title = "Outbound Policy · Inventory and Violations"
        init()
    }

    override fun createActions() = arrayOf(okAction)
    public override fun createCenterPanel() = JBScrollPane(JTextArea(report).apply {
        isEditable = false
        lineWrap = true
        wrapStyleWord = true
        caretPosition = 0
        margin = java.awt.Insets(12, 12, 12, 12)
    }).apply { preferredSize = Dimension(820, 480) }
}

class ReviewAction : DumbAwareAction() {
    override fun actionPerformed(e: AnActionEvent) {
        val project = e.project ?: return
        fun unknown() = Messages.showWarningDialog(project,
            "UNKNOWN · Check trust, open files, sizes, policy, scope and CLI. No changes made.", "Outbound Policy")
        if (!TrustedProjects.isProjectTrusted(project)) return unknown()
        val files = FileEditorManager.getInstance(project).openFiles.filter {
            it.isInLocalFileSystem && !it.`is`(VFileProperty.SYMLINK) && it.extension in setOf("json", "jsonl")
        }
        if (files.size < 3) {
            Messages.showInfoMessage(project, "Open the policy, trusted scope and event or inventory files first.", "Outbound Policy")
            return
        }
        val picker = ReportPicker(project, files)
        if (!picker.showAndGet()) return
        val documents = picker.selected.map {
            FileDocumentManager.getInstance().getCachedDocument(it)?.takeIf { doc -> doc.textLength <= MAX_CHARS }
                ?: return unknown()
        }
        val stamps = documents.map(Document::getModificationStamp)
        fun period(i: Int) = Period(documents[i].text, documents[i+1].text, documents[i+2].text)
        val current = period(0)
        val previous = if (documents.size == 6) period(3) else null
        object : Task.Backgroundable(project, "Reviewing local outbound reports", true) {
            private var report: String? = null
            override fun run(indicator: ProgressIndicator) {
                report = Bridge.review(current, previous)
            }
            override fun onCancel() {
                if (!project.isDisposed) unknown()
            }
            override fun onSuccess() {
                if (project.isDisposed) return
                val text = report
                if (text.isNullOrBlank() || !TrustedProjects.isProjectTrusted(project) ||
                    stamps != documents.map(Document::getModificationStamp)) return unknown()
                ReportDialog(project, text).show()
            }
        }.queue()
    }
}
