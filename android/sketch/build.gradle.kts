plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.plugin.compose")
    id("org.jetbrains.kotlin.plugin.serialization")
}

android {
    namespace = "no.pradhan.agentview.sketch"
    compileSdk = 36
    defaultConfig { minSdk = 26 }
    buildFeatures { compose = true }
    testOptions { unitTests.isIncludeAndroidResources = true }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    val bom = platform("androidx.compose:compose-bom:2026.03.01")
    implementation(bom)
    implementation("io.github.anshuman13:tilework-compose:0.6.0-dev")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.activity:activity-compose:1.12.4")
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.12.0")

    testImplementation("junit:junit:4.13.2")
    testImplementation(bom)
    testImplementation("androidx.compose.ui:ui-test-junit4")
    debugImplementation("androidx.compose.ui:ui-test-manifest")
    testImplementation("org.robolectric:robolectric:4.18.1")
}

// `-Psketch=<screen.json> -PsketchOut=<folder>` draws that sketch to pictures (PictureTest).
val sketch = providers.gradleProperty("sketch").orNull
val sketchOut = providers.gradleProperty("sketchOut").orNull
tasks.withType<Test>().configureEach {
    sketch?.let { systemProperty("sketch", it); inputs.file(it) }
    sketchOut?.let { systemProperty("sketchOut", it); outputs.dir(it) }
    testLogging.showStandardStreams = true
}
