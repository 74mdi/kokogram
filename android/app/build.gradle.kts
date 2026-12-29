plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "app.kokogram"
    compileSdk = 34
    defaultConfig {
        applicationId = "app.kokogram"
        minSdk = 26
        targetSdk = 34
        // CI passes the run number and the tag, so every release installs over the last one. Local builds stay at 1.
        versionCode = (System.getenv("KOKOGRAM_VERSION_CODE") ?: "1").toInt()
        versionName = System.getenv("KOKOGRAM_VERSION_NAME") ?: "0.12.3"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        // With the orchestrator below, each test gets a clean app as well as a clean process. Without this a test that
        // signs up leaves its session stored, and the next test's Model resumes it instead of showing the sign-in
        // screen it means to drive.
        testInstrumentationRunnerArguments["clearPackageData"] = "true"
        // The phone build is arm64 only. The debug build also carries x86_64 so the emulator job can run the
        // instrumentation tests against the same code. The extra ABI belongs to the debug build type and not here:
        // declared here it reached the release too, and the published 0.12.2 APK advertises x86_64 while carrying
        // no x86_64 core - a device of that kind would install it and find nothing to load.
        ndk { abiFilters += "arm64-v8a" }
    }
    // The release key comes from the environment (CI secrets), never from the repo. Local builds may use debug; release CI must opt into the guard.
    val releaseKey = System.getenv("KOKOGRAM_KEYSTORE_FILE")
    val releaseSigningRequired = System.getenv("KOKOGRAM_RELEASE_SIGNING") == "true"
    val releaseStorePassword = System.getenv("KOKOGRAM_KEYSTORE_PASSWORD")
    val releaseKeyAlias = System.getenv("KOKOGRAM_KEY_ALIAS")
    val releaseKeyPassword = System.getenv("KOKOGRAM_KEY_PASSWORD")
    if (releaseSigningRequired && listOf(releaseKey, releaseStorePassword, releaseKeyAlias, releaseKeyPassword).any { it.isNullOrBlank() }) {
        error("Release signing is required, but the Android keystore environment is incomplete")
    }
    signingConfigs {
        if (releaseKey != null) create("release") {
            storeFile = file(releaseKey)
            storeType = System.getenv("KOKOGRAM_KEYSTORE_TYPE") ?: "PKCS12"
            storePassword = releaseStorePassword
            keyAlias = releaseKeyAlias
            keyPassword = releaseKeyPassword
        }
    }
    buildTypes {
        debug {
            ndk { abiFilters += "x86_64" }
        }
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = signingConfigs.getByName(if (releaseKey != null) "release" else "debug")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions { jvmTarget = "17" }
    buildFeatures { compose = true }
    sourceSets["main"].kotlin.srcDir("../../design/generated")
    sourceSets["main"].res.srcDir("../../design/res")
    testOptions {
        unitTests.isIncludeAndroidResources = true
        // AndroidX Test Orchestrator runs each instrumentation test in its own app process. That is the answer to the
        // limit found on 2026-12-28: hosting KokogramApp a second time in one process gives no composition, so only the
        // first hosted test class in a run could ever draw a screen, and every screen cell after it was blocked. One
        // process per test lifts that, at the cost of a restart per test (about twenty seconds across the suite).
        // It applies to the device run only; the JVM tests are untouched.
        execution = "ANDROIDX_TEST_ORCHESTRATOR"
    }
    // The JVM tests can load the real core (JNA) when a host build sits at this path, which CI provides.
    tasks.withType<Test>().configureEach {
        System.getProperty("kokogram.native.dir")?.let { systemProperty("jna.library.path", it) }
        // A test that prints is how a probe answers a question without a device; without this the numbers it prints are
        // thrown away and the only thing left is a pass or a fail.
        testLogging { showStandardStreams = true }
    }
    packaging { jniLibs { useLegacyPackaging = false } }
}

dependencies {
    implementation("net.java.dev.jna:jna:5.14.0@aar")
    // The aar above is the Android build of JNA. The JVM tests run on a desktop JVM, where the
    // desktop jar is what can load a host build of the core.
    testImplementation("net.java.dev.jna:jna:5.14.0")
    implementation(platform("androidx.compose:compose-bom:2024.09.00"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.activity:activity-compose:1.9.2")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.8.5")
    implementation("org.unifiedpush.android:connector:2.5.0")
    implementation("androidx.security:security-crypto:1.1.0-alpha06")
    testImplementation("junit:junit:4.13.2")
    // Compose UI tests run on the JVM with Robolectric, so CI needs no emulator. Test-only, never in the APK.
    testImplementation("org.robolectric:robolectric:4.13")
    // Robolectric fetches its android-all jar from Maven Central at test run time, and that download is a coin flip: on
    // 2026-12-29 CI got HTTP 429 from repo1.maven.org and 46 tests died in MavenArtifactFetcher. Resolving it as a test
    // dependency makes Gradle fetch it, with Gradle's own retries and cache, and the tests then read it from disk.
    testImplementation("org.robolectric:android-all-instrumented:14-robolectric-10818077-i6")
    testImplementation("androidx.compose.ui:ui-test-junit4")
    debugImplementation("androidx.compose.ui:ui-test-manifest")
    // The emulator job runs these on a device, through the real input connection.
    // The compose BOM above is on the implementation configuration only, so the test configuration needs its own
    // or the artifact resolves with an empty version.
    androidTestImplementation(platform("androidx.compose:compose-bom:2024.09.00"))
    androidTestImplementation("androidx.compose.ui:ui-test-junit4")
    androidTestImplementation("androidx.test.ext:junit:1.2.1")
    androidTestImplementation("androidx.test:runner:1.6.2")
    androidTestImplementation("androidx.test.espresso:espresso-core:3.6.1")
    // The orchestrator APK itself. Version checked against Google's Maven index on 2026-12-28: 1.6.1 is the newest
    // stable, and it matches the runner 1.6.2 above.
    androidTestUtil("androidx.test:orchestrator:1.6.1")
}

/** The android-all jar Robolectric would otherwise download at run time, copied where the tests can read it offline. */
val robolectricJar = tasks.register<Copy>("robolectricJar") {
    // Deferred: the test classpath configuration is created by the Android plugin after this block is read.
    from(provider {
        configurations.getByName("debugUnitTestRuntimeClasspath")
            .filter(org.gradle.api.specs.Spec { f: java.io.File -> f.name.startsWith("android-all-instrumented") })
    })
    into(layout.buildDirectory.dir("robolectric-deps"))
}

tasks.withType<Test>().configureEach {
    dependsOn(robolectricJar)
    systemProperty("robolectric.offline", "true")
    systemProperty("robolectric.dependency.dir", layout.buildDirectory.dir("robolectric-deps").get().asFile.absolutePath)
}
