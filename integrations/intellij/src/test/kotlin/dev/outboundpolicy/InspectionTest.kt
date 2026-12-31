package dev.outboundpolicy

import com.intellij.lang.annotation.HighlightSeverity
import com.intellij.openapi.actionSystem.ActionManager
import com.intellij.testFramework.fixtures.BasePlatformTestCase

class InspectionTest : BasePlatformTestCase() {
    private fun resource(name: String) = checkNotNull(javaClass.getResourceAsStream(name))
        .bufferedReader().use { it.readText() }

    fun testPolicyCompletionAndErrorPosition() {
        myFixture.configureByText(POLICY, """{"mode":"<caret>"}""")
        val variants = myFixture.completeBasic().map { it.lookupString }
        assertTrue(variants.containsAll(listOf("discovery", "report_only", "enforce")))
        myFixture.finishLookup('\n')
        myFixture.enableInspections(PolicyInspection())
        val bad = resource("fixtures/billing.json").replace("https://notify.example", "*")
        myFixture.configureByText(POLICY, bad)
        val error = myFixture.doHighlighting().single { it.description?.contains("invalid_rule") == true }
        assertEquals(bad.indexOf('{', 1), error.startOffset)
        assertFalse(error.description.contains("invoice-notification"))
    }

    fun testRuleKeyCompletion() {
        myFixture.configureByText(POLICY, """{"rules":[{"client":"billing","<caret>":""}]}""")
        val keys = myFixture.completeBasic().map { it.lookupString }
        assertTrue(keys.containsAll(listOf("id", "effect", "methods", "path", "origin", "ips")))
        assertFalse(keys.contains("client"))
    }

    fun testMissingPolicyAndOptIn() {
        myFixture.enableInspections(JavaRequestInspection())
        val source = """
            class Demo { void build() {
              java.net.http.HttpRequest.newBuilder(java.net.URI.create("https://notify.example")).build();
            } }
        """.trimIndent()
        myFixture.configureByText("Demo.java", source)
        assertFalse(myFixture.doHighlighting().any { it.description?.startsWith("Outbound Policy") == true })
        myFixture.configureByText("Demo.java", "// outbound-policy-client: billing\n" + source)
        val issue = myFixture.doHighlighting().single { it.description?.startsWith("Outbound Policy") == true }
        assertTrue(issue.description.contains("UNKNOWN"))
    }

    fun testWhitespacePolicy() {
        myFixture.enableInspections(PolicyInspection())
        myFixture.configureByText(POLICY, "   ")
        assertTrue(myFixture.doHighlighting().any { it.description?.contains("invalid_schema") == true })
    }

    private fun addHttpTypes() {
        myFixture.addFileToProject("java/lang/String.java", "package java.lang; public final class String {}")
        myFixture.addFileToProject("java/net/URI.java",
            "package java.net; public class URI { public static native URI create(java.lang.String url); }")
        myFixture.addFileToProject("java/net/http/HttpRequest.java", """
            package java.net.http;
            public class HttpRequest {
                public interface BodyPublisher {}
                public static native Builder newBuilder(java.net.URI uri);
                public interface Builder {
                    Builder POST(BodyPublisher body);
                    Builder GET();
                    HttpRequest build();
                }
            }
        """.trimIndent())
    }

    fun testUnresolvedBuilderAndBody() {
        myFixture.addFileToProject(POLICY, resource("fixtures/billing.json"))
        myFixture.enableInspections(JavaRequestInspection())
        val source = """
            // outbound-policy-client: billing
            class Demo { void example() {
                java.net.http.HttpRequest.newBuilder(java.net.URI.create("https://notify.example/v1/invoices")).POST(undefinedBody).build();
            } }
        """.trimIndent()
        fun checkUnknown() {
            myFixture.configureByText("Demo.java", source)
            val issue = myFixture.doHighlighting().single { it.description?.startsWith("Outbound Policy") == true }
            assertTrue(issue.description.contains("UNKNOWN") && issue.severity == HighlightSeverity.WEAK_WARNING)
        }
        checkUnknown()
        addHttpTypes()
        checkUnknown()
    }

    fun testPolicyChangeScope() {
        val policy = myFixture.addFileToProject("billing/$POLICY", "{}").virtualFile
        val nearby = myFixture.addFileToProject("billing/Near.java", "class Near {}").virtualFile
        val other = myFixture.addFileToProject("other/Far.java", "class Far {}").virtualFile
        myFixture.openFileInEditor(other)
        myFixture.openFileInEditor(nearby)
        assertEquals(listOf(nearby), affectedJava(project, policy))
        assertTrue(affectedJava(project, myFixture.addFileToProject("unused/$POLICY", "{}").virtualFile).isEmpty())
    }

    fun testRequests() {
        addHttpTypes()
        myFixture.addFileToProject(POLICY, resource("fixtures/billing.json"))
        myFixture.enableInspections(JavaRequestInspection())
        val source = """
            // outbound-policy-client: billing
            class Demo {
              void example(String url, java.net.http.HttpRequest.BodyPublisher body) {
                java.net.http.HttpRequest.newBuilder(java.net.URI.create("https://notify.example/v1/invoices")).POST(body).build();
                java.net.http.HttpRequest.newBuilder(java.net.URI.create("https://notify.example/v1/secret")).GET().build();
                java.net.http.HttpRequest.newBuilder(java.net.URI.create(url)).GET().build();
                sdk.fetch(url);
              }
            }
        """.trimIndent()
        myFixture.configureByText("Demo.java", source)
        val issues = myFixture.doHighlighting().filter { it.description?.startsWith("Outbound Policy") == true }
        assertEquals(4, issues.size)
        assertTrue(issues.none { it.description.contains("secret") })
        assertEquals(source.indexOf("\"https"), issues.single { it.description.contains("explicit_allow · invoice-notification") }.startOffset)
        assertEquals(source.lastIndexOf("\"https"), issues.single { it.description.contains("DENY candidate · no_match") }.startOffset)
        assertEquals(2, issues.count { it.description.contains("UNKNOWN") })
    }

    fun testCollectionAccessAndUnresolvedCalls() {
        // Supply minimal Java declarations even when the light fixture has no JDK.
        myFixture.addFileToProject("java/util/Map.java",
            "package java.util; public interface Map { int get(int key); int put(int key, int value); }")
        myFixture.addFileToProject("java/util/List.java",
            "package java.util; public interface List { int get(int index); }")
        myFixture.enableInspections(JavaRequestInspection())
        val source = """
            // outbound-policy-client: billing
            class Demo {
              void example(java.util.Map map, java.util.List list) {
                map.put(1, 2);
                map.get(1);
                list.get(0);
                sdk.get(0);
                sdk.newBuilder();
              }
            }
        """.trimIndent()
        myFixture.configureByText("Demo.java", source)
        val issues = myFixture.doHighlighting().filter { it.description?.startsWith("Outbound Policy") == true }
        assertEquals(setOf(source.lastIndexOf("get"), source.indexOf("newBuilder")), issues.map { it.startOffset }.toSet())
        assertTrue(issues.all { it.description.contains("UNKNOWN") && it.severity == HighlightSeverity.WEAK_WARNING })
    }

    fun testReview() {
        assertTrue(ActionManager.getInstance().getAction("OutboundPolicy.Review") is ReviewAction)
        fun period(i: Int) = Period(resource("/inventory/policy-$i.json"), resource("/inventory/scope-$i.json"),
            resource("/inventory/events-$i.jsonl"))
        val old = period(1)
        val current = period(2)
        val result = checkNotNull(Bridge.review(current, old))
        assertTrue(result.contains("新規違反  policy  billing  https://notify.example  POST"))
        assertTrue(result.contains("未承認・パス要確認"))
        System.getProperty("outbound.preview")?.let { directory ->
            val files = listOf(2, 1).flatMap { i ->
                listOf("policy-$i.json", "scope-$i.json", "events-$i.jsonl").map {
                    myFixture.addFileToProject("inventory/$it", resource("/inventory/$it")).virtualFile
                }
            }
            val picker = ReportPicker(project, files)
            val dialog = ReportDialog(project, result)
            try {
                val form = picker.createCenterPanel()
                form.components.filterIsInstance<javax.swing.JComboBox<*>>().forEachIndexed { i, box ->
                    box.selectedIndex = i + 1
                }
                assertEquals(files, picker.selected)
                renderPanel(form, directory, "inputs", 760, 230)
                renderPanel(dialog.createCenterPanel(), directory, "comparison", 840, 238)
            } finally {
                picker.close(1)
                dialog.close(1)
            }
        }
        val overlap = checkNotNull(Bridge.review(current, current))
        assertTrue(overlap.contains("比較不能") && overlap.contains("OverlappingWindows"))
        fun sample(period: Period) = Period(period.policy,
            period.scope.replace("sampling_percent\": 100", "sampling_percent\": 50"), period.data)
        val sampled = checkNotNull(Bridge.review(sample(current), sample(old)))
        assertTrue(sampled.contains("PartialSample"))
        for (text in listOf(overlap, sampled)) {
            assertTrue(text.contains("違反（比較なし）"))
            assertFalse(text.contains("新規違反") || text.contains("継続違反"))
        }
        assertNull(Bridge.review(Period(current.policy, current.scope, "secret"), old))
        val next = Period(current.policy, scope = current.scope.replace("300", "400").replace("200", "300"),
            data = current.data.replace("290", "390").replace("270", "370").replace("210", "310"))
        assertTrue(Bridge.review(next, current)?.contains("継続違反") == true)
    }

    private fun renderPanel(panel: javax.swing.JComponent, directory: String, name: String, w: Int, h: Int) {
        fun layout(parent: java.awt.Container) {
            parent.doLayout()
            parent.components.filterIsInstance<java.awt.Container>().forEach(::layout)
        }
        panel.setSize(w, h)
        layout(panel)
        val image = java.awt.image.BufferedImage(2 * w, 2 * h, java.awt.image.BufferedImage.TYPE_INT_RGB)
        val g = image.createGraphics()
        try {
            g.scale(2.0, 2.0)
            g.color = panel.background
            g.fillRect(0, 0, w, h)
            panel.printAll(g)
        } finally {
            g.dispose()
        }
        javax.imageio.ImageIO.write(image, "png", java.io.File(directory, "$name.png"))
    }
}
