package dev.outboundpolicy

import com.intellij.codeInsight.completion.*
import com.intellij.codeInsight.lookup.LookupElementBuilder
import com.intellij.codeInspection.*
import com.intellij.ide.trustedProjects.TrustedProjects
import com.intellij.json.psi.*
import com.intellij.psi.PsiFile
import com.intellij.psi.util.PsiTreeUtil

class PolicyCompletion : CompletionContributor() {
    override fun fillCompletionVariants(parameters: CompletionParameters, result: CompletionResultSet) {
        if (parameters.originalFile.name != POLICY) return
        val literal = PsiTreeUtil.getParentOfType(parameters.position, JsonStringLiteral::class.java) ?: return
        val property = literal.parent as? JsonProperty ?: return
        val obj = property.parent as? JsonObject ?: return
        val root = obj.parent is JsonFile
        val names = when {
            property.nameElement == literal -> {
                val keys = if (root) listOf("schema_version", "policy_version", "mode", "rules")
                    else listOf("id", "client", "effect", "origin", "methods", "path", "ips")
                keys.filter { obj.findProperty(it) == null }
            }
            root && property.name == "mode" -> listOf("discovery", "report_only", "enforce")
            !root && property.name == "effect" -> listOf("allow", "deny")
            else -> emptyList()
        }
        names.forEach { result.addElement(LookupElementBuilder.create(it)) }
    }
}

class PolicyInspection : LocalInspectionTool() {
    override fun checkFile(file: PsiFile, manager: InspectionManager, isOnTheFly: Boolean): Array<ProblemDescriptor>? {
        if (file.name != POLICY || file !is JsonFile || !TrustedProjects.isProjectTrusted(file.project)) return null
        val root = file.topLevelValue ?: return null
        val answer = if (file.textLength <= MAX_CHARS) Bridge.inspect(file.text) else null
        if (answer?.get("decisions")?.let { it.isJsonArray && it.asJsonArray.size() == 0 } == true) return null
        val error = answer?.get("config_error")
        val reason = when {
            error == null -> null
            error.isJsonObject -> error.asJsonObject.keySet().singleOrNull()
            error.isJsonPrimitive -> error.asString
            else -> null
        }
        val obj = root as? JsonObject
        val target = when (reason) {
            "invalid_rule", "duplicate_id" -> {
                val rules = obj?.findProperty("rules")?.value as? JsonArray
                val index = error?.asJsonObject?.getAsJsonObject(reason)?.get("index")?.asInt
                index?.let { rules?.valueList?.getOrNull(it) }
            }
            "unsupported_version" -> obj?.findProperty("schema_version")?.value
            "invalid_policy_version" -> obj?.findProperty("policy_version")?.value
            else -> null
        } ?: root
        val message = when (reason) {
            "invalid_rule", "duplicate_id", "invalid_schema", "invalid_policy_version", "unsupported_version" ->
                "Outbound Policy · $reason"
            else -> "Outbound Policy · UNKNOWN · validation unavailable"
        }
        return arrayOf(manager.createProblemDescriptor(target, message, isOnTheFly,
            LocalQuickFix.EMPTY_ARRAY, ProblemHighlightType.GENERIC_ERROR_OR_WARNING))
    }
}
