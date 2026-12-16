use crate::model::Profile;
use std::ffi::{c_char, c_int, CStr, CString};

#[repr(C)]
struct Act {
    kind: c_int,
    display: c_int,
    name: *const c_char,
    details: *const c_char,
    state: *const c_char,
    details_url: *const c_char,
    state_url: *const c_char,
    large_image: *const c_char,
    large_text: *const c_char,
    small_image: *const c_char,
    small_text: *const c_char,
    b1_label: *const c_char,
    b1_url: *const c_char,
    b2_label: *const c_char,
    b2_url: *const c_char,
    start: u64,
    end: u64,
}

extern "C" {
    fn p4_init(app_id: u64);
    fn p4_shutdown();
    fn p4_run();
    fn p4_clear();
    fn p4_publish(a: *const Act);
    fn p4_poll(code: *mut c_int, buf: *mut c_char, cap: c_int) -> c_int;
}

pub enum Outcome {
    Ok,
    Failed(i32, String),
}

fn cs(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

pub fn init(app_id: u64) {
    unsafe { p4_init(app_id) }
}

pub fn shutdown() {
    unsafe { p4_shutdown() }
}

pub fn run() {
    unsafe { p4_run() }
}

pub fn clear() {
    unsafe { p4_clear() }
}

pub fn publish(p: &Profile, start: u64, end: u64) {
    let name = cs(&p.app_name);
    let details = cs(&p.details);
    let state = cs(&p.state);
    let details_url = cs(&p.details_url);
    let state_url = cs(&p.state_url);
    let large_image = cs(&p.large_image);
    let large_text = cs(&p.large_text);
    let small_image = cs(&p.small_image);
    let small_text = cs(&p.small_text);
    let b1_label = cs(&p.b1_label);
    let b1_url = cs(&p.b1_url);
    let b2_label = cs(&p.b2_label);
    let b2_url = cs(&p.b2_url);
    let act = Act {
        kind: p.kind,
        display: p.display,
        name: name.as_ptr(),
        details: details.as_ptr(),
        state: state.as_ptr(),
        details_url: details_url.as_ptr(),
        state_url: state_url.as_ptr(),
        large_image: large_image.as_ptr(),
        large_text: large_text.as_ptr(),
        small_image: small_image.as_ptr(),
        small_text: small_text.as_ptr(),
        b1_label: b1_label.as_ptr(),
        b1_url: b1_url.as_ptr(),
        b2_label: b2_label.as_ptr(),
        b2_url: b2_url.as_ptr(),
        start,
        end,
    };
    unsafe { p4_publish(&act) }
}

pub fn poll() -> Option<Outcome> {
    let mut code: c_int = 0;
    let mut buf = [0 as c_char; 512];
    let r = unsafe { p4_poll(&mut code, buf.as_mut_ptr(), buf.len() as c_int) };
    match r {
        1 => Some(Outcome::Ok),
        2 => {
            let text = unsafe { CStr::from_ptr(buf.as_ptr()) }
                .to_string_lossy()
                .into_owned();
            Some(Outcome::Failed(code, text))
        }
        _ => None,
    }
}
