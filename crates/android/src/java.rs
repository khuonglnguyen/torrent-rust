//! Bridge to `MainActivity.java`. Renaming or changing parameter types here requires the same in
//! Java.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use eframe::egui;
use jni::objects::{JObject, JString, JValue};
use jni::refs::Global;
use jni::signature::MethodSignature;
use jni::strings::JNIStr;
use jni::{Env, EnvUnowned, JavaVM, jni_sig, jni_str};

use winit::platform::android::activity::AndroidApp;

type OnText = Box<dyn FnOnce(String) + Send>;

static REPAINT: OnceLock<egui::Context> = OnceLock::new();
static BACK_PRESSED: AtomicBool = AtomicBool::new(false);
static TEXT_SIZE_CHANGED: AtomicBool = AtomicBool::new(false);
static ON_TEXT: Mutex<Option<OnText>> = Mutex::new(None);

pub fn set_repaint_target(ctx: egui::Context) {
    let _ = REPAINT.set(ctx);
}

fn repaint() {
    if let Some(ctx) = REPAINT.get() {
        ctx.request_repaint();
    }
}

pub fn take_back_press() -> bool {
    BACK_PRESSED.swap(false, Ordering::Relaxed)
}

pub fn take_text_size_change() -> bool {
    TEXT_SIZE_CHANGED.swap(false, Ordering::Relaxed)
}

/// Calls methods of `MainActivity`; usable from any thread.
#[derive(Clone)]
pub struct Activity {
    vm: JavaVM,
    app: AndroidApp,
}

impl Activity {
    pub fn new(app: AndroidApp) -> Self {
        // SAFETY: the JavaVM pointer comes from android-activity and is valid for the process
        // lifetime.
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
        Self { vm, app }
    }

    fn with<T>(
        &self,
        f: impl FnOnce(&mut Env, &JObject) -> jni::errors::Result<T>,
    ) -> jni::errors::Result<T> {
        self.vm.attach_current_thread(|env| {
            let raw = self.app.activity_as_ptr() as jni::sys::jobject;
            // SAFETY: the global reference stays valid as long as `self.app` is alive.
            let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
            let res = f(env, &activity);
            if res.is_err() && env.exception_check() {
                env.exception_describe();
                env.exception_clear();
            }
            res
        })
    }

    /// Calls a `void` method; errors are only logged because there is nothing else to do.
    fn call(&self, name: &JNIStr, sig: MethodSignature, args: impl FnOnce(&mut Env) -> jni::errors::Result<Vec<Arg>>) {
        let res = self.with(|env, activity| {
            let args = args(env)?;
            let values: Vec<JValue> = args.iter().map(Arg::value).collect();
            env.call_method(activity, name, sig, &values)?;
            Ok(())
        });
        if let Err(e) = res {
            log::error!("Java call {name:?} failed: {e}");
        }
    }

    pub fn init_tls(&self) -> jni::errors::Result<()> {
        self.with(|env, activity| {
            let context = env.new_local_ref(activity)?;
            rustls_platform_verifier::android::init_with_env(env, context)
        })
    }

    pub fn download_dir(&self) -> jni::errors::Result<String> {
        self.with(|env, activity| {
            let dir = env
                .call_method(activity, jni_str!("downloadDir"), jni_sig!(() -> JString), &[])?
                .l()?;
            env.cast_local::<JString>(dir)?.try_to_string(env)
        })
    }

    /// Converts sp to dp according to the font size the user chose in Android settings.
    pub fn sp_to_dp(&self, sp: f32) -> jni::errors::Result<f32> {
        self.with(|env, activity| {
            env.call_method(activity, jni_str!("spToDp"), jni_sig!((jfloat) -> jfloat), &[JValue::Float(sp)])?.f()
        })
    }

    pub fn show_fatal(&self, message: &str) {
        self.call(jni_str!("showFatal"), jni_sig!((JString) -> void), |env| Ok(vec![Arg::text(env, message)?]));
    }

    pub fn copy_text(&self, text: &str) {
        self.call(jni_str!("copyText"), jni_sig!((JString) -> void), |env| Ok(vec![Arg::text(env, text)?]));
    }

    pub fn ask_text(&self, current: &str, on_done: OnText) {
        *ON_TEXT.lock().unwrap() = Some(on_done);
        self.call(jni_str!("askText"), jni_sig!((JString) -> void), |env| Ok(vec![Arg::text(env, current)?]));
    }

    pub fn open_downloads(&self) {
        self.call(jni_str!("openDownloads"), jni_sig!(() -> void), |_| Ok(vec![]));
    }

    pub fn install_apk(&self, path: &str) {
        self.call(jni_str!("installApk"), jni_sig!((JString) -> void), |env| Ok(vec![Arg::text(env, path)?]));
    }

    pub fn leave(&self) {
        self.call(jni_str!("leave"), jni_sig!(() -> void), |_| Ok(vec![]));
    }

    pub fn set_downloading(&self, active: bool, text: &str, percent: i32) {
        self.call(jni_str!("setDownloading"), jni_sig!((jboolean, JString, jint) -> void), |env| {
            Ok(vec![Arg::Bool(active), Arg::text(env, text)?, Arg::Int(percent)])
        });
    }
}

enum Arg {
    Bool(bool),
    Int(i32),
    Text(Global<JString<'static>>),
}

impl Arg {
    fn text(env: &mut Env, s: &str) -> jni::errors::Result<Self> {
        let s = env.new_string(s)?;
        Ok(Arg::Text(env.new_global_ref(s)?))
    }

    fn value(&self) -> JValue<'_> {
        match self {
            Arg::Bool(b) => JValue::Bool(*b),
            Arg::Int(i) => JValue::Int(*i),
            Arg::Text(s) => JValue::from(s.as_obj()),
        }
    }
}

// ---------------------------------------------------------------- called by Java

#[unsafe(no_mangle)]
extern "system" fn Java_app_movietorrent_MainActivity_onBack(_env: EnvUnowned, _this: JObject) {
    BACK_PRESSED.store(true, Ordering::Relaxed);
    repaint();
}

#[unsafe(no_mangle)]
extern "system" fn Java_app_movietorrent_MainActivity_onTextSizeChanged(_env: EnvUnowned, _this: JObject) {
    TEXT_SIZE_CHANGED.store(true, Ordering::Relaxed);
    repaint();
}

#[unsafe(no_mangle)]
extern "system" fn Java_app_movietorrent_MainActivity_onText<'a>(
    mut env: EnvUnowned<'a>,
    _this: JObject<'a>,
    text: JString<'a>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let text = text.try_to_string(env)?;
        if let Some(on_done) = ON_TEXT.lock().unwrap().take() {
            on_done(text);
        }
        Ok(())
    })
    .resolve::<jni::errors::LogErrorAndDefault>();
}

#[unsafe(no_mangle)]
extern "system" fn Java_app_movietorrent_MainActivity_shutdownEngine(_env: EnvUnowned, _this: JObject) {
    super::shutdown();
}
