use crate::i18n::tr;
use std::{fs::DirBuilder, os::unix::fs::DirBuilderExt, path::PathBuf, sync::OnceLock};
use gtk::glib;
use serde::{Deserialize, Serialize};

static CONFIG_FILE_PATH: OnceLock<PathBuf> = OnceLock::new();

#[derive(Serialize, Deserialize)]
pub struct EffectConfig {
    pub kind: String,
    pub enabled: bool,
    pub params: Vec<(String, f32)>,
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    use_effects: bool,
    set_default_input: bool,
    autostart_in_tray: bool,
    selected_mic: String,
    effects: Vec<EffectConfig>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            use_effects: true,
            set_default_input: true,
            autostart_in_tray: true,
            selected_mic: String::new(),
            effects: Vec::new(),
        }
    }
}

pub fn build_config_path() {
    let dir = glib::user_config_dir().join("CleanMic");

    if let Err(e) = DirBuilder::new().recursive(true).mode(0o700).create(&dir) {
        eprintln!("{} {e}", tr("Fehler beim Erstellen des Verzeichnisses CleanMic."));
        return;
    }

    let _ = CONFIG_FILE_PATH.set(dir.join("config.cfg"));
}

pub fn save_settings(effects_sav: Vec<EffectConfig>, use_effects: bool, set_deafuld_input: bool, autostart_in_tray: bool, selected_mic: String) {
    let Some(path) = CONFIG_FILE_PATH.get() else { return };
    let settings = Settings {
        use_effects,
        set_default_input: set_deafuld_input,
        autostart_in_tray,
        selected_mic,
        effects: effects_sav,
    };

    let written = toml::to_string_pretty(&settings)
        .ok().and_then(|text| std::fs::write(path, text).ok());

    if written.is_none() {
        eprintln!("{}", tr("Fehler beim Schreiben der Datei."));
    }
}

pub fn load_settings() -> (Vec<EffectConfig>, bool, bool, bool, String) {
    let s: Settings = CONFIG_FILE_PATH.get()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| toml::from_str(&text).ok())
        .unwrap_or_default();

    (s.effects, s.use_effects, s.set_default_input, s.autostart_in_tray, s.selected_mic)
}
