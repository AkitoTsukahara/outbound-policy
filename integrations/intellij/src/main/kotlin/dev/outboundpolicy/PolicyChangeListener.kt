package dev.outboundpolicy

import com.intellij.codeInsight.daemon.DaemonCodeAnalyzer
import com.intellij.openapi.application.ApplicationManager
import com.intellij.openapi.editor.event.DocumentEvent
import com.intellij.openapi.editor.event.DocumentListener
import com.intellij.openapi.fileEditor.FileDocumentManager
import com.intellij.openapi.fileEditor.FileEditorManager
import com.intellij.openapi.project.Project
import com.intellij.openapi.project.ProjectManager
import com.intellij.openapi.vfs.VirtualFile
import com.intellij.psi.PsiDocumentManager
import com.intellij.psi.PsiManager

internal fun affectedJava(project: Project, policy: VirtualFile): List<VirtualFile> =
    FileEditorManager.getInstance(project).openFiles.filter {
        it.extension == "java" && it.parent == policy.parent
    }

class PolicyChangeListener : DocumentListener {
    override fun documentChanged(event: DocumentEvent) {
        val document = event.document
        val policy = FileDocumentManager.getInstance().getFile(document) ?: return
        if (policy.name != POLICY) return
        val stamp = document.modificationStamp
        ApplicationManager.getApplication().invokeLater {
            if (!policy.isValid || document.modificationStamp != stamp) return@invokeLater
            for (project in ProjectManager.getInstance().openProjects) {
                if (project.isDisposed || !project.isInitialized) continue
                PsiDocumentManager.getInstance(project).performForCommittedDocument(document) {
                    if (!project.isDisposed && policy.isValid && document.modificationStamp == stamp) {
                        for (file in affectedJava(project, policy)) {
                            val psi = PsiManager.getInstance(project).findFile(file) ?: continue
                            DaemonCodeAnalyzer.getInstance(project).restart(psi, this)
                        }
                    }
                }
            }
        }
    }
}
