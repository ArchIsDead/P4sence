mod droid;
mod engine;
mod ffi;
mod model;
mod state;
mod ui;

use jni::objects::{JClass, JObject, JString};
use jni::sys::jboolean;
use jni::JNIEnv;
use std::path::PathBuf;

#[no_mangle]
pub extern "system" fn Java_dev_archisdead_p4sence_PresenceService_nativeStart<'l>(
    mut env: JNIEnv<'l>,
    _class: JClass<'l>,
    svc: JObject<'l>,
    dir: JString<'l>,
    boot: jboolean,
) {
    let Ok(vm) = env.get_java_vm() else {
        return;
    };
    let Ok(obj) = env.new_global_ref(&svc) else {
        return;
    };
    let Ok(path) = env.get_string(&dir) else {
        return;
    };
    let path: String = path.into();
    engine::start(droid::Ctx::new(vm, obj), PathBuf::from(path), boot != 0);
}

#[no_mangle]
pub extern "system" fn Java_dev_archisdead_p4sence_PresenceService_nativeStop(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
) {
    engine::stop();
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: slint::android::AndroidApp) {
    let dir = app.internal_data_path().expect("no data dir");
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr() as *mut jni::sys::JavaVM) }
        .expect("no jvm");
    let obj = {
        let mut env = vm.attach_current_thread().expect("attach failed");
        let raw = unsafe { JObject::from_raw(app.activity_as_ptr() as jni::sys::jobject) };
        env.new_global_ref(&raw).expect("global ref failed")
    };
    let ctx = droid::Ctx::new(vm, obj);
    slint::android::init(app).expect("slint init failed");
    ui::run(ctx, dir).expect("ui failed");
}
