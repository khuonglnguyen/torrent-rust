plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}


// The version comes from Cargo.toml so it only has to be changed in one place.
val appVersion = Regex("""(?m)^version = "(\d+)\.(\d+)\.(\d+)"""")
    .find(rootDir.resolve("../Cargo.toml").readText())!!
    .destructured.let { (major, minor, patch) -> listOf(major, minor, patch).map(String::toInt) }

// CPU architectures to build: ./gradlew assembleDebug -Pabis=arm64-v8a,x86_64
val rustAbis = (findProperty("abis") as String? ?: "arm64-v8a").split(",")

android {
    namespace = "app.movietorrent"
    compileSdk {
        version = release(37) { minorApiLevel = 1 }
    }
    ndkVersion = "28.2.13676358"

    defaultConfig {
        applicationId = "app.movietorrent"
        minSdk = 26
        // From 35, Android limits dataSync foreground services to 6 hours per day,
        // which is not enough for large movies.
        targetSdk = 34
        versionCode = appVersion.let { (major, minor, patch) -> major * 10000 + minor * 100 + patch }
        versionName = appVersion.joinToString(".")
        ndk { abiFilters += rustAbis }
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

    // The project is distributed outside the Play Store, so it doesn't need the latest targetSdk.
    lint { disable += "ExpiredTargetSdkVersion" }
}

// The file attached to GitHub releases, e.g. torrent-android-0.1.4.apk.
androidComponents {
    onVariants(selector().withBuildType("release")) { variant ->
        variant.outputs.forEach { it.outputFileName = "torrent-android-${it.versionName.get()}.apk" }
    }
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2026.12.00"))
    implementation("androidx.activity:activity-compose:1.13.1")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.core:core-ktx:1.20.0")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.11.1")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.11.1")
    // Used by the code UniFFI generates.
    implementation("net.java.dev.jna:jna:5.19.1@aar")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.11.0")

    testImplementation("junit:junit:4.13.2")
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.11.0")
}

/** Builds crates/android. Always runs: Cargo itself knows what has changed. */
abstract class BuildRust @Inject constructor(private val exec: ExecOperations) : DefaultTask() {
    @get:Internal
    abstract val workspace: DirectoryProperty

    @get:Internal
    abstract val ndk: DirectoryProperty

    @get:Input
    abstract val abis: ListProperty<String>

    @get:Input
    abstract val minSdk: Property<Int>

    @get:OutputDirectory
    abstract val output: DirectoryProperty

    init {
        outputs.upToDateWhen { false }
    }

    @TaskAction
    fun build() {
        exec.exec {
            workingDir = workspace.get().asFile
            environment("ANDROID_NDK_HOME", ndk.get().asFile.path)
            // Always use the release profile: debug builds are too slow and too big for phones.
            commandLine(
                listOf("cargo", "ndk", "--platform", "${minSdk.get()}") +
                    abis.get().flatMap { listOf("--target", it) } +
                    listOf("--output-dir", output.get().asFile.path) +
                    listOf("build", "--release", "--package", "movie-torrent-android"),
            )
        }
    }
}

/** Generates the Kotlin side of crates/android with UniFFI. */
abstract class GenerateBindings @Inject constructor(private val exec: ExecOperations) : DefaultTask() {
    @get:Internal
    abstract val workspace: DirectoryProperty

    @get:InputFiles
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val sources: ConfigurableFileCollection

    @get:OutputDirectory
    abstract val output: DirectoryProperty

    @TaskAction
    fun generate() {
        exec.exec {
            workingDir = workspace.get().asFile
            commandLine(
                "cargo", "run", "--quiet", "--package", "uniffi-bindgen", "--",
                "generate", "src:movie_torrent_android", "--language", "kotlin", "--no-format",
                "--out-dir", output.get().asFile.path,
            )
        }
    }
}

val buildRust = tasks.register<BuildRust>("buildRust") {
    workspace = rootDir.parentFile
    ndk = androidComponents.sdkComponents.ndkDirectory
    abis = rustAbis
    minSdk = android.defaultConfig.minSdk
}

val generateBindings = tasks.register<GenerateBindings>("generateBindings") {
    workspace = rootDir.parentFile
    sources.from(rootDir.resolve("../crates/android"), rootDir.resolve("../Cargo.lock"))
}

androidComponents {
    onVariants {
        it.sources.jniLibs!!.addGeneratedSourceDirectory(buildRust, BuildRust::output)
        it.sources.kotlin!!.addGeneratedSourceDirectory(generateBindings, GenerateBindings::output)
    }
}
