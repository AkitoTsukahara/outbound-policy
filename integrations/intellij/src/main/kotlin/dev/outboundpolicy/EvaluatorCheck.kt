package dev.outboundpolicy

import com.google.gson.JsonParser
import com.intellij.openapi.progress.ProcessCanceledException

internal enum class CheckResult { MATCH, UNKNOWN }

/** Only checks the two bundled observations. No project data or executable discovery. */
internal object EvaluatorCheck {
    private fun fixture(name: String): ByteArray =
        checkNotNull(javaClass.getResourceAsStream("fixtures/$name")).use { it.readBytes() }

    fun run(
        executable: String? = System.getProperty("outbound.policy.cli"),
        timeoutMs: Long = 5000,
        cancelled: () -> Boolean = { false }
    ): CheckResult {
        return try {
            val requests = fixture("observations.jsonl").toString(Charsets.UTF_8).lineSequence()
                .filter { it.isNotBlank() }.map { JsonParser.parseString(it) }.toList()
            val expected = JsonParser.parseString(fixture("billing-decisions.json").toString(Charsets.UTF_8))
            val body = mapOf("op" to "inspect", "policy" to fixture("billing.json").toString(Charsets.UTF_8),
                "observations" to requests)
            val reply = Bridge.query(body, executable, timeoutMs, cancelled)
            if (requests.size == 2 && expected == reply?.get("decisions")) CheckResult.MATCH else CheckResult.UNKNOWN
        } catch (_: ProcessCanceledException) {
            CheckResult.UNKNOWN
        } catch (_: Exception) {
            CheckResult.UNKNOWN
        }
    }
}
