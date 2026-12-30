package dev.outboundpolicy

import com.intellij.openapi.actionSystem.AnActionEvent
import com.intellij.openapi.progress.ProgressIndicator
import com.intellij.openapi.progress.Task
import com.intellij.openapi.project.DumbAwareAction
import com.intellij.openapi.ui.Messages

class CheckEvaluatorAction : DumbAwareAction() {
    override fun actionPerformed(e: AnActionEvent) {
        val project = e.project
        val title = "Outbound Policy · Offline Check"
        object : Task.Backgroundable(project, title, true) {
            private var result = CheckResult.UNKNOWN

            override fun run(indicator: ProgressIndicator) {
                result = EvaluatorCheck.run { indicator.isCanceled || project?.isDisposed == true }
            }

            override fun onSuccess() = show(result)
            override fun onCancel() = show(CheckResult.UNKNOWN)

            private fun show(outcome: CheckResult) {
                if (project?.isDisposed == true) return
                if (outcome == CheckResult.MATCH) {
                    Messages.showInfoMessage(project,
                        "Bundled examples match Rust.\nPOST · ALLOW · explicit_allow (invoice-notification)\n" +
                            "GET · DENY · no_match\nNo project requests were checked or sent.", title)
                } else {
                    Messages.showWarningDialog(project,
                        "UNKNOWN · Offline check incomplete. Check outbound.policy.cli and the CLI version.\n" +
                            "No permission was established.", title)
                }
            }
        }.queue()
    }
}
