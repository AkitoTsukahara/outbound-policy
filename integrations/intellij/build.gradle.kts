import org.jetbrains.intellij.platform.gradle.TestFrameworkType

plugins {
    kotlin("jvm") version "2.5.0"
    id("org.jetbrains.intellij.platform") version "2.20.1"
}

group = "dev.outboundpolicy"
version = "0.1.0"

repositories {
    mavenCentral()
    intellijPlatform { defaultRepositories() }
}

dependencies {
    testImplementation("junit:junit:4.13.2")
    intellijPlatform {
        val sdk = providers.gradleProperty("localIdea").orNull
        if (sdk == null) intellijIdea("2026.3.2") else local(sdk)
        testFramework(TestFrameworkType.Platform)
        bundledPlugin("com.intellij.java")
        bundledPlugin("com.intellij.modules.json")
    }
}

kotlin { jvmToolchain(21) }
intellijPlatform {
    buildSearchableOptions = false
    pluginConfiguration {
        ideaVersion {
            sinceBuild = "263"
            untilBuild = "263.*"
        }
    }
}

tasks.processResources {
    val cliVersion = project.version.toString()
    inputs.property("cliVersion", cliVersion)
    filesMatching("dev/outboundpolicy/cli-version.txt") { expand("version" to cliVersion) }
    from("../../LICENSE") { into("META-INF") }
    from(listOf("../../examples/billing.json", "../../fixtures/observations.jsonl", "../../fixtures/billing-decisions.json")) {
        into("dev/outboundpolicy/fixtures")
    }
}

val cliPath = providers.gradleProperty("policyCli")
val previewDir = providers.gradleProperty("previewDir")
tasks.test {
    previewDir.orNull?.let { systemProperty("outbound.preview", it) }
    useJUnit()
    systemProperty("outbound.policy.cli", cliPath.getOrElse(""))
    outputs.upToDateWhen { false }
}
tasks.runIde {
    systemProperty("outbound.policy.cli", cliPath.getOrElse(""))
}

tasks.processTestResources {
    from("../../fixtures/conformance.json")
    from("../../fixtures/inventory") { into("inventory") }
}
