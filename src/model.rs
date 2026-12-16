use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Profile {
    pub id: u32,
    pub name: String,
    pub app_name: String,
    pub kind: i32,
    pub details: String,
    pub state: String,
    pub details_url: String,
    pub state_url: String,
    pub large_image: String,
    pub large_text: String,
    pub small_image: String,
    pub small_text: String,
    pub b1_label: String,
    pub b1_url: String,
    pub b2_label: String,
    pub b2_url: String,
    pub time_mode: i32,
    pub minutes: u32,
    pub display: i32,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Rule {
    pub package: String,
    pub profile: u32,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
    pub app_id: String,
    pub dark: bool,
    pub detect_secs: u32,
    pub refresh_mins: u32,
    pub autoswitch: bool,
    pub autostart: bool,
    pub fallback: u32,
    pub tutorial_done: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            app_id: String::new(),
            dark: true,
            detect_secs: 3,
            refresh_mins: 4,
            autoswitch: false,
            autostart: false,
            fallback: 0,
            tutorial_done: false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Config {
    pub profiles: Vec<Profile>,
    pub rules: Vec<Rule>,
    pub settings: Settings,
    pub active: u32,
    pub running: bool,
    pub next_id: u32,
}

impl Config {
    pub fn load(dir: &Path) -> Config {
        let parsed = fs::read(dir.join("config.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Config>(&b).ok());
        let mut cfg = parsed.unwrap_or_default();
        if cfg.profiles.is_empty() {
            let id = cfg.take_id();
            cfg.profiles.push(Profile {
                id,
                name: "Chill".into(),
                app_name: "P4sence".into(),
                details: "Just chilling".into(),
                state: "On my phone".into(),
                time_mode: 1,
                minutes: 5,
                ..Profile::default()
            });
            cfg.active = id;
        }
        cfg
    }

    pub fn save(&self, dir: &Path) {
        let tmp = dir.join("config.json.tmp");
        if let Ok(bytes) = serde_json::to_vec(self) {
            if fs::write(&tmp, bytes).is_ok() {
                let _ = fs::rename(&tmp, dir.join("config.json"));
            }
        }
        let marker = dir.join("autostart");
        if self.settings.autostart {
            let _ = fs::write(&marker, b"1");
        } else {
            let _ = fs::remove_file(&marker);
        }
    }

    pub fn take_id(&mut self) -> u32 {
        let max = self.profiles.iter().map(|p| p.id).max().unwrap_or(0);
        self.next_id = self.next_id.max(max) + 1;
        self.next_id
    }

    pub fn profile(&self, id: u32) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.id == id)
    }

    pub fn name_of(&self, id: u32) -> String {
        self.profile(id).map(|p| p.name.clone()).unwrap_or_default()
    }
}
