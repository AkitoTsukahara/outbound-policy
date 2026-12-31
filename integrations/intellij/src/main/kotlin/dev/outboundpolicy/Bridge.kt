package dev.outboundpolicy

import com.google.gson.Gson
import com.google.gson.JsonObject
import com.google.gson.JsonParser
import com.intellij.openapi.progress.ProcessCanceledException
import com.intellij.openapi.progress.ProgressManager
import java.nio.file.Files
import java.nio.file.Path
import java.util.concurrent.FutureTask
import java.util.concurrent.TimeUnit

internal const val POLICY = "outbound-policy.json"
internal const val MAX_CHARS = 1_000_000
internal class Observation(val client: String, val method: String, val raw_url: String, val resolution: com.google.gson.JsonElement? = null)
internal class Period(val policy: String, val scope: String, val data: String)

/** Pipe only. Do not log child output or include project content in argv. */
internal object Bridge {
    private val gson = Gson()
    fun inspect(policy: String, observations: List<Observation> = emptyList()): JsonObject? {
        if (policy.length > MAX_CHARS || observations.size > 256) return null
        return query(mapOf("op" to "inspect", "policy" to policy, "observations" to observations))
    }

    fun review(current: Period, previous: Period?): String? =
        query(mapOf("op" to "review", "current" to current, "previous" to previous))
            ?.get("report")?.takeIf { it.isJsonPrimitive }?.asString

    private val expectedVersion by lazy {
        javaClass.getResourceAsStream("cli-version.txt")?.bufferedReader()?.use { it.readText().trim() }
    }

    internal fun query(
        input: Any,
        cli: String? = System.getProperty("outbound.policy.cli"),
        timeoutMs: Long = 5000,
        cancelled: () -> Boolean = { false }
    ): JsonObject? {
        if (cli.isNullOrBlank() || cancelled()) return null
        try {
            val path = Path.of(cli)
            if (!path.isAbsolute || !Files.isRegularFile(path) || !Files.isExecutable(path)) return null
            val bytes = gson.toJson(input).toByteArray()
            if (bytes.size >= 16 * 1024 * 1024) return null
            ProgressManager.checkCanceled()
            val child = ProcessBuilder(cli, "--json", "ide")
                .directory(path.parent.toFile()).redirectError(ProcessBuilder.Redirect.DISCARD).start()
            try {
                val write = FutureTask { child.outputStream.use { it.write(bytes) } }
                val read = FutureTask { child.inputStream.use { it.readNBytes(2_000_001) } }
                Thread.ofPlatform().daemon().start(write)
                Thread.ofPlatform().daemon().start(read)
                val start = System.nanoTime()
                do {
                    ProgressManager.checkCanceled()
                    if (cancelled() || System.nanoTime() - start >= TimeUnit.MILLISECONDS.toNanos(timeoutMs)) return null
                } while (!child.waitFor(20, TimeUnit.MILLISECONDS))
                if (child.exitValue() != 0) return null
                write.get(250, TimeUnit.MILLISECONDS)
                val result = read.get(250, TimeUnit.MILLISECONDS)
                if (result.size > 2_000_000) return null
                ProgressManager.checkCanceled()
                val reply = JsonParser.parseString(result.toString(Charsets.UTF_8)).asJsonObject
                val version = expectedVersion?.takeIf { it.isNotBlank() } ?: return null
                fun matches(key: String): Boolean {
                    val value = reply.get(key) ?: return false
                    return value.isJsonPrimitive && value.asJsonPrimitive.isString && value.asString == version
                }
                return reply.takeIf { !cancelled() && matches("version") && matches("core") }
            } finally {
                if (child.isAlive) child.destroyForcibly()
            }
        } catch (cancel: ProcessCanceledException) {
            throw cancel
        } catch (_: InterruptedException) {
            Thread.currentThread().interrupt()
        } catch (_: Exception) {
            // Missing or incompatible CLI. Never fall back to an allow.
        }
        return null
    }
}
