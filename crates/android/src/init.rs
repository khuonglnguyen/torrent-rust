//! One-time setup that needs the Android `Context`.

use jni::EnvUnowned;
use jni::errors::LogErrorAndDefault;
use jni::objects::JObject;

/// Called by `EngineHolder.kt` before anything else: HTTPS requests fail without it. Renaming it
/// here requires the same in Kotlin.
#[unsafe(no_mangle)]
extern "system" fn Java_app_movietorrent_EngineHolder_initNative<'a>(
    mut env: EnvUnowned<'a>,
    _this: JObject<'a>,
    context: JObject<'a>,
) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_tag("MovieTorrent")
            .with_max_level(log::LevelFilter::Info),
    );
    env.with_env(|env| rustls_platform_verifier::android::init_with_env(env, context))
        .resolve::<LogErrorAndDefault>();
}
