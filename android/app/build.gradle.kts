/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Parts of this file are derived from SDL 2's Android project template, which
 * has a different license. Please see vendor/SDL/LICENSE.txt for details.
 */
import org.gradle.nativeplatform.platform.internal.DefaultNativePlatform

plugins {
    id("com.android.application") version("8.10.1")
    id("com.github.willir.rust.cargo-ndk-android") version("0.3.4")
    id("org.jetbrains.kotlin.android") version("2.0.21")
}

fun runTouchHLEVersionTool(wantBranding: Boolean): String {
    val output = providers.exec {
        commandLine("cargo", "run", "--package", "touchHLE_version")
        if (wantBranding) {
            args("--", "--branding")
        }
    }.standardOutput.asText.get().trim()

    return output
}

fun getTouchHLEBranding(): String {
    return runTouchHLEVersionTool(/* wantBranding: */ true)
}

fun getTouchHLEVersionName(): String {
    return runTouchHLEVersionTool(/* wantBranding: */ false)
}

fun join(prefix: String, separator: String, branding: String): String {
    return if (branding.isEmpty()) prefix else prefix + separator + branding
}

val desireC = providers.gradleProperty("desireC").isPresent

val sdlSources = "${rootDir.parentFile}/vendor/SDL/android-project/app/src/main/java"
// Preserve the pinned SDL submodule and adapt only the ARMv7 source set.
val legacySdl by tasks.registering(Sync::class) {
    from(sdlSources)
    into(layout.buildDirectory.dir("generated/legacySdl"))
    filteringCharset = "UTF-8"
    filesMatching("**/SDLControllerManager.java") {
        filter { line: String ->
            line.replace("String desc = joystickDevice.getDescriptor();",
                "String desc = Build.VERSION.SDK_INT >= 16 ? joystickDevice.getDescriptor() : null;")
                .replace("Vibrator vib = device.getVibrator();",
                    "if (Build.VERSION.SDK_INT < 16 || device == null) continue; Vibrator vib = device.getVibrator();")
        }
    }
}

android {
    ndkVersion = if (desireC) "23.2.8568313" else "25.2.9519653"
    compileSdk = 31
    buildFeatures {
        buildConfig = true
    }
    defaultConfig {
        val branding = getTouchHLEBranding()
        applicationId = if (desireC) "org.touchhle.android.s1surface" else "org.touchhle.android"
        if (!branding.isEmpty()) {
            applicationIdSuffix = branding.lowercase()
        }
        resValue("string", "app_name", join(if (desireC) "touchHLE S1 Surface" else "touchHLE", " ", branding))
        buildConfigField("String", "APP_NAME", "\"${join("touchHLE", " ", branding)}\"")
        manifestPlaceholders["icon"] = join("@drawable/icon", "_", branding.lowercase())
        buildConfigField("int", "APP_ICON", join("R.drawable.icon", "_", branding.lowercase()))
        versionName = join(getTouchHLEVersionName(), " ", branding)

        buildConfigField("boolean", "DESIRE_C", desireC.toString())
        minSdk = if (desireC) 16 else 21
        targetSdk = 31
        externalNativeBuild {
            ndkBuild {
                arguments(if (desireC) "APP_PLATFORM=android-16" else "APP_PLATFORM=android-21")
                // abiFilters 'armeabi-v7a', 'arm64-v8a', 'x86', 'x86_64'
                // Only 'arm64-v8a' and 'x86_64' are supported by dynarmic
                // and hence touchHLE. The 'x86_64' build works, but the main
                // use for that would be the emulator in Android Studio, and
                // its OpenGL ES implementations don't seem to work properly
                // with touchHLE, so we disable it to reduce build time and
                // avoid shipping stuff we haven't meaningfully tested.
                // Make sure this matches the cargoNdk targets below.
                abiFilters(if (desireC) "armeabi-v7a" else "arm64-v8a")
            }
        }
    }
    // The target JVM version must be the same for Java and Kotlin.
    compileOptions {
        sourceCompatibility(JavaVersion.VERSION_11)
        targetCompatibility(JavaVersion.VERSION_11)
    }
    kotlinOptions {
        jvmTarget = "11"
    }
    buildTypes {
        release {
            signingConfig = signingConfigs.getByName("debug")
            isMinifyEnabled = false
            if (desireC) signingConfigs.getByName("debug").enableV1Signing = true
            isDebuggable = true // allow use of ADB to manage files, etc
        }
        debug {
            isMinifyEnabled = false
            packaging {
                jniLibs.keepDebugSymbols.add("**/*.so")
            }
            isDebuggable = true
            isJniDebuggable = true
        }
    }

    applicationVariants.all {
        if (desireC) preBuildProvider.configure { dependsOn(legacySdl) }
        val variantName = name.replaceFirstChar { char ->
            if (char.isLowerCase()) char.titlecase() else char.toString()
        }
        tasks.named("merge${variantName}Assets").configure {
            dependsOn("externalNativeBuild${variantName}")
        }
    }

    sourceSets {
        if (desireC) {
            for (variant in listOf("debug", "release")) {
                getByName(variant).manifest.srcFile("src/desire/AndroidManifest.xml")
            }
        }
        getByName("main") {
            if (desireC) java.srcDir(layout.buildDirectory.dir("generated/legacySdl")) else java.srcDir(sdlSources)
        }
    }

    if (!project.hasProperty("EXCLUDE_NATIVE_LIBS")) {
        sourceSets {
            getByName("main") {
                jniLibs.srcDir("${projectDir}/jniLibs")
            }
        }
        externalNativeBuild {
            ndkBuild {
                path("jni/Android.mk")
            }
        }
    }

    lint {
        abortOnError = false
    }
    namespace = "org.touchhle.android"
}

// cargo-ndk derives the native sysroot from defaultConfig. NDK r23
// starts at 16. Set the installation floor separately for ARMv7.
if (desireC) {
    androidComponents.beforeVariants { it.minSdk = 9 }
}

cargoNdk {
    // Make sure this matches the android abiFilters above.
    targets = arrayListOf(if (desireC) "arm" else "arm64")
    module = ".."
    librariesNames = arrayListOf("libtouchHLE.so", "libSDL2.so", "libc++_shared.so")
    extraCargoEnv = mapOf(
        "ANDROID_NDK" to android.ndkDirectory.toString(),
        "ANDROID_NDK_HOME" to android.ndkDirectory.toString(),
        "CMAKE_TOOLCHAIN_FILE_armv7_linux_androideabi" to rootProject.file("desire.cmake").absolutePath,
    )

    if (DefaultNativePlatform.host().operatingSystem.isWindows) {
        val binPath =
            android.ndkDirectory.toPath().resolve("toolchains/llvm/prebuilt/windows-x86_64/bin")
        val clangPath = binPath.resolve("clang.exe")
        val clangXXPath = binPath.resolve("clang++.exe")

        if (!clangPath.toFile().exists()) {
            throw GradleException("NDK clang compiler not found at expected location: $clangPath")
        }
        if (!clangXXPath.toFile().exists()) {
            throw GradleException("NDK clang++ compiler not found at expected location: $clangXXPath")
        }

        extraCargoEnv.putAll(
            mapOf(
                "CC" to clangPath.toString(),
                "CXX" to clangXXPath.toString(),
                // The default generator on Windows (Visual Studio) does not respect
                // the CC and CXX environment variables. Using Ninja ensures that
                // the specified compilers are used
                "CMAKE_GENERATOR" to "Ninja",
            )
        )
    }
    // The default feature, "static", makes us use static linking for SDL2 and OpenAL Soft.
    // For Android, we need dynamic linking for SDL2, but static linking for OpenAL Soft.
    extraCargoBuildArguments = arrayListOf(
        "--lib",
        "--no-default-features",
        "--features",
        "openal-static,sdl2/bundled," + (if (desireC) "cpu-native" else "cpu-dynarmic")
    )
}

dependencies {
    implementation(fileTree("libs") {
        include("*.jar")
    })
}
