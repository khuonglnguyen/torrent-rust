import com.android.build.gradle.internal.api.BaseVariantOutputImpl

plugins {
    id("com.android.application")
}

val workspace = rootDir.parentFile
val jniLibs = layout.buildDirectory.dir("rustJniLibs")

// The version comes from Cargo.toml so it only has to be changed in one place.
val appVersion = Regex("""(?m)^version = "(\d+)\.(\d+)\.(\d+)"""")
    .find(workspace.resolve("Cargo.toml").readText())!!
    .destructured.let { (major, minor, patch) -> listOf(major, minor, patch).map(String::toInt) }

// CPU architectures to build: ./gradlew assembleDebug -Pabis=arm64-v8a,x86_64
val abis = (findProperty("abis") as String? ?: "arm64-v8a").split(",")

android {
    namespace = "app.movietorrent"
    compileSdk = 36
    ndkVersion = "28.2.13676358"

    defaultConfig {
        applicationId = "app.movietorrent"
        minSdk = 26
        // From 35, Android limits dataSync foreground services to 6 hours per day,
        // which is not enough for large movies.
        targetSdk = 34
        versionCode = appVersion.let { (major, minor, patch) -> major * 10000 + minor * 100 + patch }
        versionName = appVersion.joinToString(".")
        ndk { abiFilters += abis }
    }

    buildTypes {
        release {
            // Installed copies are signed with the debug key; Android rejects updates signed with
            // any other key.
            signingConfig = signingConfigs["debug"]
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    // The file attached to GitHub releases, e.g. torrent-android-0.1.4.apk.
    applicationVariants.matching { it.name == "release" }.all {
        outputs.all { (this as BaseVariantOutputImpl).outputFileName = "torrent-android-$versionName.apk" }
    }

    sourceSets["main"].jniLibs.srcDir(jniLibs)

    // The project is distributed outside the Play Store, so it doesn't need the latest targetSdk.
    lint { disable += "ExpiredTargetSdkVersion" }
}

dependencies {
    // Force transitive kotlin-stdlib artifacts to the same version to avoid duplicate classes.
    implementation(platform("org.jetbrains.kotlin:kotlin-bom:1.8.22"))
    implementation("androidx.appcompat:appcompat:1.7.1")
    // Must match the version supported by the `android-activity` crate.
    implementation("androidx.games:games-activity:4.4.0")
}

// Always build Rust with the release profile: debug builds are too slow and too big for phones.
val cargoBuild by tasks.registering(Exec::class) {
    workingDir = workspace
    environment("ANDROID_NDK_HOME", android.ndkDirectory.path)
    commandLine(
        listOf("cargo", "ndk", "--platform", "${android.defaultConfig.minSdk}") +
            abis.flatMap { listOf("--target", it) } +
            listOf("--output-dir", jniLibs.get().asFile.path) +
            listOf("build", "--release", "--package", "movie-torrent-android"),
    )
}

tasks.named("preBuild") { dependsOn(cargoBuild) }
