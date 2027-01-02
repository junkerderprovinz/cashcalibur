plugins {
    id("com.android.application") version "9.5.3"
    id("org.jetbrains.kotlin.plugin.compose") version "2.5.0"
    id("org.jetbrains.kotlin.plugin.serialization") version "2.5.0"
}

val release = findProperty("cashcaliburVersion") as String
val (major, minor, patch) = release.split(".").map { it.toInt() }

android {
    namespace = "cashcalibur.halleluja.design"
    compileSdk {
        version = release(37) { minorApiLevel = 2 }
    }

    defaultConfig {
        applicationId = "cashcalibur.halleluja.design"
        minSdk = 29
        targetSdk = 36
        versionCode = major * 10000 + minor * 100 + patch
        versionName = release
        manifestPlaceholders["appLabel"] = "@string/app_name"
        // A test copy sits beside the app from the store, which would
        // otherwise update a test build away.
        if (findProperty("cashcaliburTestCopy") == "true") {
            applicationIdSuffix = ".test"
            manifestPlaceholders["appLabel"] = "CashCalibur Test"
        }
    }

    // A committed debug key keeps test builds updatable across machines. It is
    // Android's published debug key and grants nothing.
    signingConfigs {
        getByName("debug") {
            storeFile = rootProject.file("debug.keystore")
            storePassword = "android"
            keyAlias = "androiddebugkey"
            keyPassword = "android"
        }
        create("release") {
            val store = System.getenv("ANDROID_KEYSTORE")
            if (store != null) {
                storeFile = file(store)
                storePassword = System.getenv("ANDROID_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("ANDROID_KEY_ALIAS")
                keyPassword = System.getenv("ANDROID_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            // Without the key a release build is a local test build, and an
            // unsigned APK does not install. The release workflow refuses a
            // debug-signed result. One line, because F-Droid strips signing
            // lines one at a time before it builds.
            val key = if (System.getenv("ANDROID_KEYSTORE") != null) "release" else "debug"
            signingConfig = signingConfigs.getByName(key)
        }
    }

    // F-Droid ships our signed APK and refuses one that carries the
    // dependency metadata block, which only Google can read. The bundle for
    // Play keeps it.
    dependenciesInfo {
        includeInApk = false
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlin {
        compilerOptions {
            jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
        }
    }

    testOptions {
        unitTests.isReturnDefaultValues = true
    }
}

dependencies {
    implementation("com.github.junkerderprovinz:glimstone:v5.5.3")
    implementation(platform("androidx.compose:compose-bom:2026.12.00"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.activity:activity-compose:1.13.1")
    implementation("androidx.core:core-ktx:1.20.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.11.0")
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.13.0")
    implementation("com.squareup.okhttp3:okhttp:5.5.1")
    implementation("com.squareup.okhttp3:okhttp-sse:5.5.1")
    // The pictures of bookings and categories come from the server and stay
    // in a cache on the phone.
    implementation("io.coil-kt.coil3:coil-compose:3.7.0")
    implementation("io.coil-kt.coil3:coil-network-okhttp:3.7.0")

    testImplementation("junit:junit:4.13.2")
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.11.0")
    testImplementation("com.squareup.okhttp3:mockwebserver3:5.5.1")
    testImplementation("com.squareup.okhttp3:okhttp-tls:5.5.1")
}

// The info page names the design system the app is built with.
val glimstone = configurations["implementation"].dependencies.first { it.name == "glimstone" }.version!!.removePrefix("v")
android.defaultConfig.buildConfigField("String", "GLIMSTONE", "\"$glimstone\"")
