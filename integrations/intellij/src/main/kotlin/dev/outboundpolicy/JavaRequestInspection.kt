package dev.outboundpolicy

import com.google.gson.JsonElement
import com.intellij.codeInspection.*
import com.intellij.ide.trustedProjects.TrustedProjects
import com.intellij.openapi.project.DumbService
import com.intellij.openapi.vfs.VFileProperty
import com.intellij.psi.*
import com.intellij.psi.util.InheritanceUtil
import com.intellij.psi.util.PsiTreeUtil

private data class Candidate(val location: PsiElement, val request: Observation? = null)

private val marker = Regex("""// outbound-policy-client: ([A-Za-z0-9._-]{1,64})""")
private val sdkCalls = setOf("get", "post", "put", "delete", "patch", "request", "send", "sendAsync", "execute", "fetch")

private fun PsiMethodCallExpression.canResolve() = !project.isDefault && !DumbService.isDumb(project)

private fun PsiMethodCallExpression.isCollectionAccess(): Boolean {
    if (!canResolve()) return false
    val owner = resolveMethod()?.containingClass ?: return false
    return InheritanceUtil.isInheritor(owner, "java.util.Map") ||
        InheritanceUtil.isInheritor(owner, "java.util.List")
}

private fun PsiMethodCallExpression.ownerIs(name: String): Boolean {
    if (!canResolve()) return false
    val resolution = resolveMethodGenerics()
    return resolution.isValidResult && (resolution.element as? PsiMethod)?.containingClass?.qualifiedName == name
}

private const val HTTP_BUILDER = "java.net.http.HttpRequest.Builder"

private fun extract(builder: PsiMethodCallExpression, client: String): Candidate {
    val fallback = Candidate(builder.methodExpression.referenceNameElement ?: builder)
    if (!builder.ownerIs("java.net.http.HttpRequest")) return fallback
    val uri = builder.argumentList.expressions.singleOrNull() as? PsiMethodCallExpression ?: return fallback
    if (uri.methodExpression.referenceName != "create" || !uri.ownerIs("java.net.URI")) return fallback
    val expression = uri.argumentList.expressions.singleOrNull() ?: return fallback
    val raw = (expression as? PsiLiteralExpression)?.value as? String ?: return Candidate(expression)
    val reference = builder.parent as? PsiReferenceExpression ?: return Candidate(expression)
    val next = reference.parent as? PsiMethodCallExpression ?: return Candidate(expression)
    if (!next.ownerIs(HTTP_BUILDER)) return Candidate(expression)
    val method = when (reference.referenceName) {
        "build" -> if (next.argumentList.expressionCount == 0) "GET" else return Candidate(expression)
        "GET", "DELETE", "POST", "PUT" -> {
            val verb = reference.referenceName ?: return Candidate(expression)
            val count = if (verb == "POST" || verb == "PUT") 1 else 0
            val end = next.parent as? PsiReferenceExpression
            val build = end?.parent as? PsiMethodCallExpression ?: return Candidate(expression)
            if (next.argumentList.expressionCount != count || next.argumentList.expressions.any { it.type == null } ||
                end.referenceName != "build" || build.argumentList.expressionCount != 0 ||
                !build.ownerIs(HTTP_BUILDER)) return Candidate(expression)
            verb
        }
        else -> return Candidate(expression)
    }
    return Candidate(expression, Observation(client, method, raw))
}

private fun describe(reply: JsonElement?): String {
    val unknown = "UNKNOWN · unresolved request or policy"
    if (reply == null || !reply.isJsonObject) return unknown
    val decision = reply.asJsonObject
    val ids = decision["rule_ids"]?.takeIf { it.isJsonArray }?.asJsonArray?.map {
        if (!it.isJsonPrimitive || !it.asString.matches(Regex("[A-Za-z0-9._-]{1,64}"))) return unknown
        it.asString
    } ?: return unknown
    val reason = decision["reason"]?.takeIf { it.isJsonPrimitive }?.asString
    val verdict = decision["verdict"]?.takeIf { it.isJsonPrimitive }?.asString
    val label = when {
        verdict == "allow" && reason == "explicit_allow" && ids.isNotEmpty() -> "ALLOW candidate"
        verdict == "deny" && reason == "explicit_deny" && ids.isNotEmpty() -> "DENY candidate"
        verdict == "deny" && reason == "no_match" && ids.isEmpty() -> "DENY candidate"
        reason in setOf("needs_resolution", "invalid_url", "invalid_request", "dns_incomplete", "parser_mismatch") -> "UNKNOWN"
        else -> return unknown
    }
    return listOf(label, reason, ids.joinToString(", ")).filterNot { it.isNullOrEmpty() }.joinToString(" · ")
}

class JavaRequestInspection : LocalInspectionTool() {
    override fun checkFile(file: PsiFile, manager: InspectionManager, isOnTheFly: Boolean): Array<ProblemDescriptor>? {
        if (file !is PsiJavaFile || file.textLength > MAX_CHARS || !TrustedProjects.isProjectTrusted(file.project)) return null
        val client = marker.matchEntire(file.text.lineSequence().first().trim())?.groupValues?.get(1) ?: return null
        val candidates = PsiTreeUtil.findChildrenOfType(file, PsiMethodCallExpression::class.java).mapNotNull {
            val name = it.methodExpression.referenceName
            when {
                name == "newBuilder" -> extract(it, client)
                (name == "get" || name == "put") && it.isCollectionAccess() -> null
                name in sdkCalls -> Candidate(it.methodExpression.referenceNameElement ?: it)
                else -> null
            }
        }
        if (candidates.isEmpty()) return null
        val requests = candidates.mapNotNull { it.request }
        val policy = file.containingDirectory?.virtualFile?.findChild(POLICY)?.takeIf {
            !it.`is`(VFileProperty.SYMLINK) && !it.isDirectory && it.length <= 4L * MAX_CHARS
        }?.let { file.manager.findFile(it) }?.takeIf { it.textLength <= MAX_CHARS }
        val reply = if (policy != null && requests.isNotEmpty()) Bridge.inspect(policy.text, requests) else null
        val decisions = reply?.get("decisions")?.takeIf { it.isJsonArray && it.asJsonArray.size() == requests.size }
            ?.asJsonArray?.iterator()
        return candidates.map { candidate ->
            val message = if (candidate.request == null) "UNKNOWN · dynamic URL or unsupported call"
                else describe(decisions?.next())
            val style = if (candidate.request == null || message.startsWith("ALLOW")) ProblemHighlightType.WEAK_WARNING
                else ProblemHighlightType.GENERIC_ERROR_OR_WARNING
            manager.createProblemDescriptor(candidate.location, "Outbound Policy · $message", isOnTheFly,
                LocalQuickFix.EMPTY_ARRAY, style)
        }.toTypedArray()
    }
}
