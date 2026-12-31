package dev.outboundpolicy

import com.intellij.openapi.actionSystem.ActionManager
import com.intellij.testFramework.fixtures.BasePlatformTestCase
import java.nio.file.Files
import kotlin.system.measureNanoTime

class EvaluatorCheckTest : BasePlatformTestCase() {
    override fun runInDispatchThread() = false

    fun testRegisteredActionAndRustDecisions() {
        assertTrue(ActionManager.getInstance().getAction("OutboundPolicy.CheckEvaluator") is CheckEvaluatorAction)
        val times = List(10) {
            measureNanoTime { assertEquals(CheckResult.MATCH, EvaluatorCheck.run()) } / 1_000_000.0
        }
        println("Offline fixture milliseconds including process startup: $times")
    }

    fun testUnavailableEvaluator() {
        for (path in listOf(null, "", "outbound-policy", "/nonexistent/outbound-policy")) {
            assertEquals(CheckResult.UNKNOWN, EvaluatorCheck.run(path))
        }
    }

    fun testUntrustedOutputAndCancellation() {
        val script = Files.createTempFile("fixture cli ", ".sh")
        try {
            fun write(body: String) {
                Files.writeString(script, "#!/bin/sh\n$body\n")
                assertTrue(script.toFile().setExecutable(true, true))
            }
            write("echo '[{\"verdict\":\"allow\"}]'; exit 1")
            assertEquals(CheckResult.UNKNOWN, EvaluatorCheck.run(script.toString()))
            write("echo secret >&2; exit 0")
            assertEquals(CheckResult.UNKNOWN, EvaluatorCheck.run(script.toString()))
            val decisions = checkNotNull(javaClass.getResourceAsStream("fixtures/billing-decisions.json"))
                .bufferedReader().use { it.readText().trim() }
            val version = checkNotNull(javaClass.getResourceAsStream("cli-version.txt")).bufferedReader().use { it.readText().trim() }
            for (versions in listOf(
                "", """"version":"0.0.0","core":"0.0.0",""",
                """"version":["$version"],"core":"$version",""",
                """"version":"$version","core":["$version"],"""
            )) {
                write("""cat >/dev/null; echo '{${versions}"decisions":$decisions}'""")
                assertEquals(CheckResult.UNKNOWN, EvaluatorCheck.run(script.toString()))
            }
            write("exec sleep 10")
            var polls = 0
            val elapsed = measureNanoTime {
                assertEquals(CheckResult.UNKNOWN, EvaluatorCheck.run(script.toString(), 50))
                assertEquals(CheckResult.UNKNOWN, EvaluatorCheck.run(script.toString()) { ++polls >= 4 })
            }
            assertTrue(polls >= 4)
            assertTrue(elapsed < 3_000_000_000L)
        } finally {
            Files.deleteIfExists(script)
        }
    }
}
