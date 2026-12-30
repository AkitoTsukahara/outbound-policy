package dev.outboundpolicy

import java.nio.file.Files
import java.nio.file.Path
import java.util.concurrent.TimeUnit
import kotlin.io.path.deleteIfExists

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
        if (executable.isNullOrBlank() || cancelled()) return CheckResult.UNKNOWN
        return try {
            val cli = Path.of(executable)
            if (!cli.isAbsolute || !Files.isRegularFile(cli) || !Files.isExecutable(cli)) {
                return CheckResult.UNKNOWN
            }
            val dir = Files.createTempDirectory("outbound-policy-")
            val policy = dir.resolve("billing.json")
            val input = dir.resolve("observations.jsonl")
            val output = dir.resolve("result.json")
            try {
                Files.write(policy, fixture("billing.json"))
                Files.write(input, fixture("observations.jsonl"))
                val expected = fixture("billing-decisions.json").toString(Charsets.UTF_8).trimEnd()
                if (expected.isBlank() || cancelled()) return CheckResult.UNKNOWN
                val process = ProcessBuilder(executable, "--json", "evaluate", policy.toString(), input.toString())
                    .directory(dir.toFile())
                    .redirectOutput(output.toFile())
                    .redirectError(ProcessBuilder.Redirect.DISCARD)
                    .start()
                try {
                    process.outputStream.close()
                    val start = System.nanoTime()
                    do {
                        if (cancelled() || System.nanoTime() - start >= TimeUnit.MILLISECONDS.toNanos(timeoutMs)) {
                            return CheckResult.UNKNOWN
                        }
                    } while (!process.waitFor(25, TimeUnit.MILLISECONDS))

                    // One denial implies exit 1. A partial or changed response cannot pass.
                    if (!cancelled() && process.exitValue() == 1 && Files.size(output) in 1..4096 &&
                        Files.readString(output).trimEnd() == expected
                    ) CheckResult.MATCH else CheckResult.UNKNOWN
                } finally {
                    if (process.isAlive) process.destroyForcibly().waitFor(1, TimeUnit.SECONDS)
                }
            } finally {
                listOf(output, input, policy, dir).forEach { it.deleteIfExists() }
            }
        } catch (_: InterruptedException) {
            Thread.currentThread().interrupt()
            CheckResult.UNKNOWN
        } catch (_: Exception) {
            CheckResult.UNKNOWN
        }
    }
}
