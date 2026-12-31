package dev.outboundpolicy

import com.google.gson.Gson
import com.google.gson.JsonParser
import com.intellij.testFramework.fixtures.BasePlatformTestCase

class ContractTest : BasePlatformTestCase() {
    override fun runInDispatchThread() = false

    fun testSharedDecisions() {
        val data = checkNotNull(javaClass.getResourceAsStream("/conformance.json")).reader().use {
            JsonParser.parseReader(it).asJsonObject
        }
        val requests = Gson().fromJson(data["observations"], Array<Observation>::class.java).toList()
        val policy = data.getAsJsonObject("policy")
        for (mode in listOf("discovery", "report_only", "enforce")) {
            policy.addProperty("mode", mode)
            val result = checkNotNull(Bridge.inspect(policy.toString(), requests))
            assertEquals(data["decisions"], result["decisions"])
            assertFalse(result.toString().contains("marker"))
        }
    }
}
