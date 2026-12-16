use crate::model::Config;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, PartialEq)]
pub enum Phase {
    Off,
    Wait,
    Live,
    Fail,
}

pub struct Shared {
    pub cfg: Config,
    pub dir: PathBuf,
    pub rev: u64,
    pub phase: Phase,
    pub note: String,
    pub shown: u32,
    pub current: Option<String>,
    pub usage_ok: bool,
    pub engine_up: bool,
    pub logs: VecDeque<String>,
}

impl Shared {
    pub fn persist(&mut self) {
        self.rev += 1;
        self.cfg.save(&self.dir);
    }

    pub fn note(&mut self, msg: impl AsRef<str>) {
        let secs = started().elapsed().as_secs();
        let line = format!("{:02}:{:02}  {}", secs / 60 % 100, secs % 60, msg.as_ref());
        self.logs.push_front(line);
        self.logs.truncate(200);
    }
}

static STATE: OnceLock<Mutex<Shared>> = OnceLock::new();
static START: OnceLock<Instant> = OnceLock::new();

fn started() -> &'static Instant {
    START.get_or_init(Instant::now)
}

pub fn init(dir: PathBuf) {
    started();
    STATE.get_or_init(|| {
        let cfg = Config::load(&dir);
        Mutex::new(Shared {
            cfg,
            dir,
            rev: 1,
            phase: Phase::Off,
            note: "Tap Start to show your status".into(),
            shown: 0,
            current: None,
            usage_ok: false,
            engine_up: false,
            logs: VecDeque::new(),
        })
    });
}

pub fn lock() -> MutexGuard<'static, Shared> {
    STATE
        .get()
        .expect("state not initialised")
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

pub fn log(msg: impl AsRef<str>) {
    lock().note(msg);
}

pub fn set_status(phase: Phase, note: impl Into<String>) {
    let mut s = lock();
    s.phase = phase;
    s.note = note.into();
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
