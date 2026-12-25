plugins {
    id("com.android.application")
}

val workspace = rootDir.parentFile
val jniLibs = layout.buildDirectory.dir("rustJniLibs")

// Phiên bản lấy từ Cargo.toml để chỉ phải sửa một nơi.
val appVersion = Regex("""(?m)^version = "(\d+)\.(\d+)\.(\d+)"""")
    .find(workspace.resolve("Cargo.toml").readText())!!
    .destructured.let { (major, minor, patch) -> listOf(major, minor, patch).map(String::toInt) }

// Kiến trúc CPU cần build: ./gradlew assembleDebug -Pabis=arm64-v8a,x86_64
val abis = (findProperty("abis") as String? ?: "arm64-v8a").split(",")

android {
    namespace = "app.movietorrent"
    compileSdk = 36
    ndkVersion = "28.2.13676358"

    defaultConfig {
        applicationId = "app.movietorrent"
        minSdk = 26
        // Từ 35, Android giới hạn foreground service loại dataSync 6 giờ mỗi ngày,
        // không đủ cho phim dung lượng lớn.
        targetSdk = 34
        versionCode = appVersion.let { (major, minor, patch) -> major * 10000 + minor * 100 + patch }
        versionName = appVersion.joinToString(".")
        ndk { abiFilters += abis }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    sourceSets["main"].jniLibs.srcDir(jniLibs)

    // Dự án phát hành ngoài Play Store nên không cần targetSdk mới nhất.
    lint { disable += "ExpiredTargetSdkVersion" }
}

dependencies {
    // Ép các bản kotlin-stdlib kéo theo gián tiếp về cùng phiên bản, tránh trùng lớp.
    implementation(platform("org.jetbrains.kotlin:kotlin-bom:1.8.22"))
    implementation("androidx.appcompat:appcompat:1.7.1")
    // Phải khớp phiên bản mà crate `android-activity` hỗ trợ.
    implementation("androidx.games:games-activity:4.4.0")
}

// Luôn build Rust ở profile release: bản debug quá chậm và quá lớn cho điện thoại.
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
