use crate::droid::Ctx;
use crate::ffi::{self, Outcome};
use crate::model::{Config, Profile};
use crate::state::{self, now_secs, Phase};
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const OWN: &str = "dev.archisdead.p4sence";
const TICK: Duration = Duration::from_millis(250);
const STALL: Duration = Duration::from_secs(35);

pub enum Cmd {
    Reset,
    Quit,
}

struct Handle {
    tx: Sender<Cmd>,
    join: JoinHandle<()>,
}

static HANDLE: Mutex<Option<Handle>> = Mutex::new(None);

fn handle() -> std::sync::MutexGuard<'static, Option<Handle>> {
    HANDLE.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn send(cmd: Cmd) {
    if let Some(h) = handle().as_ref() {
        let _ = h.tx.send(cmd);
    }
}

pub fn start(ctx: Ctx, dir: PathBuf, boot: bool) {
    state::init(dir);
    let mut slot = handle();
    if slot.is_some() {
        return;
    }
    {
        let mut s = state::lock();
        if boot {
            s.cfg.running = true;
            s.persist();
        }
        s.engine_up = true;
        s.note("service started");
    }
    let (tx, rx) = mpsc::channel();
    let join = thread::spawn(move || {
        let mut e = Eng::new();
        loop {
            match rx.recv_timeout(TICK) {
                Ok(Cmd::Quit) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(Cmd::Reset) => e.reset(),
                Err(RecvTimeoutError::Timeout) => {}
            }
            ffi::run();
            e.tick(&ctx);
            if e.done {
                break;
            }
        }
        e.teardown();
        let mut s = state::lock();
        s.engine_up = false;
        s.note("service stopped");
    });
    *slot = Some(Handle { tx, join });
}

pub fn stop() {
    let taken = handle().take();
    if let Some(h) = taken {
        let _ = h.tx.send(Cmd::Quit);
        let _ = h.join.join();
    }
}

struct Eng {
    live: bool,
    app_id: u64,
    shown: Option<u32>,
    rev: u64,
    since: u64,
    last_pub: Option<Instant>,
    pending: Option<Instant>,
    retry_at: Option<Instant>,
    fails: u32,
    resets: u32,
    last_detect: Option<Instant>,
    deep: bool,
    warned: bool,
    done: bool,
}

fn pick(cfg: &Config, current: &Option<String>) -> Option<u32> {
    if cfg.settings.autoswitch {
        if let Some(pkg) = current {
            if let Some(r) = cfg.rules.iter().find(|r| &r.package == pkg) {
                if cfg.profile(r.profile).is_some() {
                    return Some(r.profile);
                }
            }
        }
        if cfg.profile(cfg.settings.fallback).is_some() {
            return Some(cfg.settings.fallback);
        }
        return None;
    }
    cfg.profile(cfg.active)
        .or_else(|| cfg.profiles.first())
        .map(|p| p.id)
}

fn times(p: &Profile, since: u64) -> (u64, u64) {
    match p.time_mode {
        1 => (since, 0),
        2 => (0, since + u64::from(p.minutes.max(1)) * 60),
        _ => (0, 0),
    }
}

impl Eng {
    fn new() -> Eng {
        Eng {
            live: false,
            app_id: 0,
            shown: None,
            rev: 0,
            since: 0,
            last_pub: None,
            pending: None,
            retry_at: None,
            fails: 0,
            resets: 0,
            last_detect: None,
            deep: true,
            warned: false,
            done: false,
        }
    }

    fn boot(&mut self, id: u64) {
        if self.live {
            ffi::shutdown();
        }
        ffi::init(id);
        self.live = true;
        self.app_id = id;
        self.shown = None;
        self.pending = None;
        self.last_pub = None;
        self.retry_at = None;
        self.fails = 0;
        self.resets = 0;
        state::log("discord client ready");
    }

    fn reset(&mut self) {
        if self.live {
            self.boot(self.app_id);
            state::log("reconnect requested");
        }
    }

    fn teardown(&mut self) {
        if self.live {
            ffi::clear();
            for _ in 0..6 {
                ffi::run();
                thread::sleep(Duration::from_millis(150));
            }
            ffi::shutdown();
            self.live = false;
            self.shown = None;
            self.pending = None;
        }
    }

    fn halt(&mut self, ctx: &Ctx) {
        self.teardown();
        {
            let mut s = state::lock();
            s.phase = Phase::Off;
            s.note = "Stopped".into();
            s.shown = 0;
        }
        self.done = true;
        ctx.end();
    }

    fn poll(&mut self) {
        while let Some(o) = ffi::poll() {
            self.pending = None;
            match o {
                Outcome::Ok => {
                    self.fails = 0;
                    self.resets = 0;
                    self.retry_at = None;
                    let mut s = state::lock();
                    let name = s.cfg.name_of(s.shown);
                    s.phase = Phase::Live;
                    s.note = "Your status is up on Discord".into();
                    s.note(format!("live: {name}"));
                }
                Outcome::Failed(code, text) => {
                    self.fails += 1;
                    let wait = (15u64 << (self.fails - 1).min(2)).min(60);
                    self.retry_at = Some(Instant::now() + Duration::from_secs(wait));
                    self.last_pub = None;
                    let detail = if text.is_empty() {
                        format!("code {code}")
                    } else {
                        text
                    };
                    let mut s = state::lock();
                    s.phase = Phase::Fail;
                    s.note = format!("Discord said no ({detail}). Retrying in {wait}s");
                    s.note(format!("publish failed: {detail}"));
                }
            }
        }
        if let Some(t) = self.pending {
            if t.elapsed() >= STALL {
                self.pending = None;
                self.last_pub = None;
                if self.resets < 2 {
                    self.resets += 1;
                    state::log("no answer from discord, reconnecting");
                    self.boot(self.app_id);
                } else {
                    self.retry_at = Some(Instant::now() + Duration::from_secs(60));
                    state::set_status(
                        Phase::Fail,
                        "Discord isn't answering. Open the Discord app and try Reconnect",
                    );
                }
            }
        }
    }

    fn detect(&mut self, ctx: &Ctx, secs: u32) {
        let now = Instant::now();
        if let Some(t) = self.last_detect {
            if now.duration_since(t) < Duration::from_secs(u64::from(secs.max(1))) {
                return;
            }
        }
        self.last_detect = Some(now);
        let ok = ctx.granted();
        state::lock().usage_ok = ok;
        if !ok {
            if !self.warned {
                self.warned = true;
                state::log("usage access is off, auto switch can't see your apps");
            }
            return;
        }
        self.warned = false;
        let window: i64 = if self.deep { 6 * 3_600_000 } else { 180_000 };
        if let Some(pkg) = ctx.foreground(window) {
            self.deep = false;
            if pkg != OWN {
                let mut s = state::lock();
                if s.current.as_deref() != Some(pkg.as_str()) {
                    s.note(format!("open app: {pkg}"));
                    s.current = Some(pkg);
                }
            }
        }
    }

    fn show(&mut self, pid: u32, rev: u64, refresh: u32) {
        let now = Instant::now();
        let changed = self.shown != Some(pid) || self.rev != rev;
        let due = self
            .last_pub
            .map_or(true, |t| t.elapsed() >= Duration::from_secs(u64::from(refresh.max(1)) * 60));
        let ready = self.retry_at.map_or(true, |t| now >= t);
        if self.pending.is_some() || !ready || !(changed || due) {
            return;
        }
        let profile = state::lock().cfg.profile(pid).cloned();
        let Some(p) = profile else {
            return;
        };
        if self.shown != Some(pid) {
            self.since = now_secs();
        }
        let (start, end) = times(&p, self.since);
        ffi::publish(&p, start, end);
        self.shown = Some(pid);
        self.rev = rev;
        self.pending = Some(now);
        self.last_pub = Some(now);
        let mut s = state::lock();
        s.shown = pid;
        s.phase = Phase::Wait;
        s.note = "Sending to Discord".into();
        s.note(format!("sending: {}", p.name));
    }

    fn idle(&mut self) {
        if self.shown.is_some() {
            ffi::clear();
            self.shown = None;
            self.pending = None;
            self.last_pub = None;
            state::log("status cleared");
        }
        let mut s = state::lock();
        s.shown = 0;
        s.phase = Phase::Wait;
        s.note = "Waiting for an app with a profile".into();
    }

    fn tick(&mut self, ctx: &Ctx) {
        self.poll();
        let (running, id_text, auto, detect, refresh) = {
            let s = state::lock();
            (
                s.cfg.running,
                s.cfg.settings.app_id.clone(),
                s.cfg.settings.autoswitch,
                s.cfg.settings.detect_secs,
                s.cfg.settings.refresh_mins,
            )
        };
        if !running {
            self.halt(ctx);
            return;
        }
        let id = match id_text.trim().parse::<u64>() {
            Ok(v) if v > 0 => v,
            _ => {
                state::set_status(Phase::Fail, "Add your Application ID in Settings");
                return;
            }
        };
        if !self.live || self.app_id != id {
            self.boot(id);
        }
        if auto {
            self.detect(ctx, detect);
        }
        let (target, rev) = {
            let s = state::lock();
            (pick(&s.cfg, &s.current), s.rev)
        };
        match target {
            Some(pid) => self.show(pid, rev, refresh),
            None => self.idle(),
        }
    }
}
