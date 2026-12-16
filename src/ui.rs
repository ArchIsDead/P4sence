use crate::droid::Ctx;
use crate::engine::{self, Cmd};
use crate::model::{Config, Profile, Rule};
use crate::state::{self, Phase};
use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

slint::include_modules!();

enum Target {
    Fallback,
    App(String),
}

type Apps = Rc<RefCell<Vec<(String, String)>>>;
type Pick = Rc<RefCell<Target>>;

fn s(v: &str) -> SharedString {
    v.into()
}

fn rows(cfg: &Config) -> Vec<ProfileRow> {
    cfg.profiles
        .iter()
        .map(|p| ProfileRow {
            id: p.id as i32,
            name: s(&p.name),
            sub: s(if p.details.is_empty() {
                &p.app_name
            } else {
                &p.details
            }),
            active: p.id == cfg.active,
        })
        .collect()
}

fn sync_profiles(app: &App) {
    let st = state::lock();
    app.set_profiles(ModelRc::new(VecModel::from(rows(&st.cfg))));
    app.set_fallback_name(s(&st.cfg.name_of(st.cfg.settings.fallback)));
    app.set_active_name(s(&st.cfg.name_of(st.cfg.active)));
}

fn sync_apps(app: &App, cache: &Apps) {
    let query = app.get_apps_query().to_lowercase();
    let st = state::lock();
    let list: Vec<AppRow> = cache
        .borrow()
        .iter()
        .filter(|(label, pkg)| {
            query.is_empty()
                || label.to_lowercase().contains(&query)
                || pkg.to_lowercase().contains(&query)
        })
        .map(|(label, pkg)| {
            let profile = st
                .cfg
                .rules
                .iter()
                .find(|r| &r.package == pkg)
                .map(|r| st.cfg.name_of(r.profile))
                .unwrap_or_default();
            AppRow {
                label: s(label),
                pkg: s(pkg),
                profile: s(&profile),
            }
        })
        .collect();
    app.set_apps(ModelRc::new(VecModel::from(list)));
}

fn load_draft(app: &App, p: &Profile) {
    app.set_edit_id(p.id as i32);
    app.set_f_name(s(&p.name));
    app.set_f_app(s(&p.app_name));
    app.set_f_kind(p.kind);
    app.set_f_details(s(&p.details));
    app.set_f_state(s(&p.state));
    app.set_f_details_url(s(&p.details_url));
    app.set_f_state_url(s(&p.state_url));
    app.set_f_large(s(&p.large_image));
    app.set_f_large_text(s(&p.large_text));
    app.set_f_small(s(&p.small_image));
    app.set_f_small_text(s(&p.small_text));
    app.set_f_b1l(s(&p.b1_label));
    app.set_f_b1u(s(&p.b1_url));
    app.set_f_b2l(s(&p.b2_label));
    app.set_f_b2u(s(&p.b2_url));
    app.set_f_time(p.time_mode);
    app.set_f_minutes(s(&p.minutes.to_string()));
    app.set_f_display(p.display);
    app.set_draft_error(s(""));
}

fn read_draft(app: &App) -> Profile {
    let minutes = app.get_f_minutes();
    let minutes = minutes.trim();
    Profile {
        id: app.get_edit_id().max(0) as u32,
        name: app.get_f_name().trim().to_string(),
        app_name: app.get_f_app().trim().to_string(),
        kind: app.get_f_kind(),
        details: app.get_f_details().trim().to_string(),
        state: app.get_f_state().trim().to_string(),
        details_url: app.get_f_details_url().trim().to_string(),
        state_url: app.get_f_state_url().trim().to_string(),
        large_image: app.get_f_large().trim().to_string(),
        large_text: app.get_f_large_text().trim().to_string(),
        small_image: app.get_f_small().trim().to_string(),
        small_text: app.get_f_small_text().trim().to_string(),
        b1_label: app.get_f_b1l().trim().to_string(),
        b1_url: app.get_f_b1u().trim().to_string(),
        b2_label: app.get_f_b2l().trim().to_string(),
        b2_url: app.get_f_b2u().trim().to_string(),
        time_mode: app.get_f_time(),
        minutes: if minutes.is_empty() {
            5
        } else {
            minutes.parse().unwrap_or(0)
        },
        display: app.get_f_display(),
    }
}

fn is_link(v: &str) -> bool {
    v.starts_with("https://") || v.starts_with("http://")
}

fn check(p: &Profile) -> Option<String> {
    if p.name.is_empty() {
        return Some("Give the profile a name".into());
    }
    if p.app_name.chars().count() > 128 {
        return Some("App name is too long".into());
    }
    for (label, v) in [("Details", &p.details), ("State", &p.state)] {
        let n = v.chars().count();
        if n == 1 {
            return Some(format!("{label} needs at least 2 characters"));
        }
        if n > 128 {
            return Some(format!("{label} is too long"));
        }
    }
    for (label, v) in [("Details link", &p.details_url), ("State link", &p.state_url)] {
        if !v.is_empty() && !is_link(v) {
            return Some(format!("{label} must start with https://"));
        }
    }
    for (n, label, url) in [(1, &p.b1_label, &p.b1_url), (2, &p.b2_label, &p.b2_url)] {
        if label.is_empty() != url.is_empty() {
            return Some(format!("Button {n} needs both a label and a link"));
        }
        if !url.is_empty() && !is_link(url) {
            return Some(format!("Button {n} link must start with https://"));
        }
        if label.chars().count() > 32 {
            return Some(format!("Button {n} label is too long"));
        }
    }
    if p.time_mode == 2 && !(1..=1440).contains(&p.minutes) {
        return Some("Countdown minutes must be between 1 and 1440".into());
    }
    None
}

fn save_profile(app: &App, use_it: bool) {
    let mut p = read_draft(app);
    if let Some(e) = check(&p) {
        app.set_draft_error(s(&e));
        return;
    }
    app.set_draft_error(s(""));
    {
        let mut st = state::lock();
        if p.id == 0 {
            p.id = st.cfg.take_id();
        }
        match st.cfg.profiles.iter_mut().find(|x| x.id == p.id) {
            Some(slot) => *slot = p.clone(),
            None => st.cfg.profiles.push(p.clone()),
        }
        if use_it || st.cfg.profile(st.cfg.active).is_none() {
            st.cfg.active = p.id;
        }
        st.note(format!("saved profile {}", p.name));
        st.persist();
    }
    app.set_edit_id(p.id as i32);
    sync_profiles(app);
}

fn delete_profile(app: &App, id: u32) {
    {
        let mut st = state::lock();
        st.cfg.profiles.retain(|p| p.id != id);
        st.cfg.rules.retain(|r| r.profile != id);
        if st.cfg.settings.fallback == id {
            st.cfg.settings.fallback = 0;
        }
        if st.cfg.profiles.is_empty() {
            let nid = st.cfg.take_id();
            st.cfg.profiles.push(Profile {
                id: nid,
                name: "New profile".into(),
                app_name: "P4sence".into(),
                time_mode: 1,
                minutes: 5,
                ..Profile::default()
            });
        }
        if st.cfg.profile(st.cfg.active).is_none() {
            st.cfg.active = st.cfg.profiles[0].id;
        }
        st.persist();
    }
    sync_profiles(app);
}

fn copy_profile(app: &App, id: u32) {
    {
        let mut st = state::lock();
        if let Some(mut p) = st.cfg.profile(id).cloned() {
            p.id = st.cfg.take_id();
            p.name = format!("{} copy", p.name);
            st.cfg.profiles.push(p);
            st.persist();
        }
    }
    sync_profiles(app);
}

fn read_settings(app: &App) {
    let mut st = state::lock();
    st.cfg.settings.app_id = app.get_app_id().trim().to_string();
    st.cfg.settings.dark = app.global::<Theme>().get_dark();
    st.cfg.settings.autoswitch = app.get_autoswitch();
    st.cfg.settings.autostart = app.get_autostart();
    st.cfg.settings.detect_secs = app.get_detect().clamp(1, 30) as u32;
    st.cfg.settings.refresh_mins = app.get_refresh().clamp(1, 60) as u32;
    st.persist();
}

fn toggle_run(app: &App, ctx: &Ctx) {
    let mut st = state::lock();
    if st.cfg.running {
        st.cfg.running = false;
        st.persist();
        if !st.engine_up {
            st.phase = Phase::Off;
            st.note = "Stopped".into();
        }
        return;
    }
    let valid = st
        .cfg
        .settings
        .app_id
        .trim()
        .parse::<u64>()
        .map(|v| v > 0)
        .unwrap_or(false);
    if !valid {
        st.phase = Phase::Fail;
        st.note = "Add your Application ID in Settings first".into();
        drop(st);
        app.set_tab(4);
        app.set_sub(0);
        return;
    }
    st.cfg.running = true;
    st.phase = Phase::Wait;
    st.note = "Starting up".into();
    st.persist();
    drop(st);
    ctx.begin();
}

fn pick_choose(app: &App, target: &Pick, id: u32) {
    {
        let mut st = state::lock();
        match &*target.borrow() {
            Target::Fallback => st.cfg.settings.fallback = id,
            Target::App(pkg) => {
                st.cfg.rules.retain(|r| &r.package != pkg);
                if id != 0 {
                    st.cfg.rules.push(Rule {
                        package: pkg.clone(),
                        profile: id,
                    });
                }
            }
        }
        st.persist();
    }
    app.set_pick_open(false);
    sync_profiles(app);
}

fn sync_live(app: &App, ctx: &Ctx, beat: u32) {
    let logs = app.get_tab() == 4 && app.get_sub() == 1;
    {
        let st = state::lock();
        app.set_phase(match st.phase {
            Phase::Off => 0,
            Phase::Wait => 1,
            Phase::Live => 2,
            Phase::Fail => 3,
        });
        app.set_note(s(&st.note));
        app.set_running(st.cfg.running);
        app.set_engine_up(st.engine_up);
        app.set_shown_name(s(&st.cfg.name_of(st.shown)));
        app.set_current_app(s(st.current.as_deref().unwrap_or("")));
        if logs {
            let lines: Vec<SharedString> = st.logs.iter().map(|l| s(l)).collect();
            app.set_logs(ModelRc::new(VecModel::from(lines)));
        }
    }
    if beat % 3 == 0 {
        app.set_discord_ok(ctx.discord());
        app.set_usage_ok(ctx.granted());
    }
}

fn load_all(app: &App) {
    let st = state::lock();
    let c = &st.cfg.settings;
    app.global::<Theme>().set_dark(c.dark);
    app.set_app_id(s(&c.app_id));
    app.set_autoswitch(c.autoswitch);
    app.set_autostart(c.autostart);
    app.set_detect(c.detect_secs as i32);
    app.set_refresh(c.refresh_mins as i32);
    app.set_show_tutorial(!c.tutorial_done);
    let first = st.cfg.profile(st.cfg.active).cloned();
    drop(st);
    if let Some(p) = first {
        load_draft(app, &p);
    }
    sync_profiles(app);
}

pub fn run(ctx: Ctx, dir: PathBuf) -> Result<(), slint::PlatformError> {
    state::init(dir);
    let app = App::new()?;
    let ctx = Rc::new(ctx);
    let apps: Apps = Rc::new(RefCell::new(Vec::new()));
    let target: Pick = Rc::new(RefCell::new(Target::Fallback));

    load_all(&app);
    sync_live(&app, &ctx, 0);
    if state::lock().cfg.running {
        ctx.begin();
    }

    let w = app.as_weak();
    let c = ctx.clone();
    app.on_toggle_run(move || {
        if let Some(a) = w.upgrade() {
            toggle_run(&a, &c);
        }
    });

    let w = app.as_weak();
    app.on_settings_changed(move || {
        if let Some(a) = w.upgrade() {
            read_settings(&a);
        }
    });

    let w = app.as_weak();
    app.on_save_profile(move |use_it| {
        if let Some(a) = w.upgrade() {
            save_profile(&a, use_it);
        }
    });

    let w = app.as_weak();
    app.on_new_profile(move || {
        if let Some(a) = w.upgrade() {
            load_draft(
                &a,
                &Profile {
                    name: "New profile".into(),
                    app_name: "P4sence".into(),
                    time_mode: 1,
                    minutes: 5,
                    ..Profile::default()
                },
            );
            a.set_tab(1);
        }
    });

    let w = app.as_weak();
    app.on_edit_profile(move |id| {
        if let Some(a) = w.upgrade() {
            let found = state::lock().cfg.profile(id as u32).cloned();
            if let Some(p) = found {
                load_draft(&a, &p);
                a.set_tab(1);
            }
        }
    });

    let w = app.as_weak();
    app.on_copy_profile(move |id| {
        if let Some(a) = w.upgrade() {
            copy_profile(&a, id as u32);
        }
    });

    let w = app.as_weak();
    app.on_delete_profile(move |id| {
        if let Some(a) = w.upgrade() {
            delete_profile(&a, id as u32);
        }
    });

    let w = app.as_weak();
    app.on_use_profile(move |id| {
        if let Some(a) = w.upgrade() {
            {
                let mut st = state::lock();
                st.cfg.active = id as u32;
                st.persist();
            }
            sync_profiles(&a);
        }
    });

    let w = app.as_weak();
    let t = target.clone();
    let cache = apps.clone();
    app.on_app_tap(move |pkg| {
        if let Some(a) = w.upgrade() {
            let label = cache
                .borrow()
                .iter()
                .find(|(_, p)| p.as_str() == pkg.as_str())
                .map(|(l, _)| l.clone())
                .unwrap_or_else(|| pkg.to_string());
            *t.borrow_mut() = Target::App(pkg.to_string());
            a.set_pick_title(s(&format!("Profile for {label}")));
            a.set_pick_open(true);
        }
    });

    let w = app.as_weak();
    let t = target.clone();
    app.on_fallback_tap(move || {
        if let Some(a) = w.upgrade() {
            *t.borrow_mut() = Target::Fallback;
            a.set_pick_title(s("When no app matches"));
            a.set_pick_open(true);
        }
    });

    let w = app.as_weak();
    let t = target.clone();
    let cache = apps.clone();
    app.on_pick_choose(move |id| {
        if let Some(a) = w.upgrade() {
            pick_choose(&a, &t, id.max(0) as u32);
            sync_apps(&a, &cache);
        }
    });

    let w = app.as_weak();
    let cache = apps.clone();
    app.on_apps_filter(move || {
        if let Some(a) = w.upgrade() {
            sync_apps(&a, &cache);
        }
    });

    let w = app.as_weak();
    let c = ctx.clone();
    let cache = apps.clone();
    app.on_tab_changed(move |tab| {
        if let Some(a) = w.upgrade() {
            if tab == 3 {
                *cache.borrow_mut() = c.apps();
                sync_apps(&a, &cache);
            }
            if tab == 3 || tab == 4 {
                a.set_usage_ok(c.granted());
            }
        }
    });

    let c = ctx.clone();
    app.on_grant_usage(move || c.open_usage());
    let c = ctx.clone();
    app.on_battery(move || c.battery());
    let c = ctx.clone();
    app.on_notif(move || c.notif());

    app.on_done_tutorial(move || {
        let mut st = state::lock();
        st.cfg.settings.tutorial_done = true;
        st.persist();
    });

    app.on_reconnect(|| engine::send(Cmd::Reset));

    let w = app.as_weak();
    app.on_clear_logs(move || {
        state::lock().logs.clear();
        if let Some(a) = w.upgrade() {
            a.set_logs(ModelRc::new(VecModel::from(Vec::<SharedString>::new())));
        }
    });

    let timer = Timer::default();
    let w = app.as_weak();
    let c = ctx.clone();
    let beat = Cell::new(0u32);
    timer.start(TimerMode::Repeated, Duration::from_millis(1000), move || {
        if let Some(a) = w.upgrade() {
            beat.set(beat.get().wrapping_add(1));
            sync_live(&a, &c, beat.get());
        }
    });

    app.run()
}
