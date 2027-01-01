use crate::i18n::tr;
use std::{fs::DirBuilder, os::unix::fs::DirBuilderExt, path::PathBuf, sync::OnceLock};
use gtk::glib;

static CONFIG_FILE_PATH: OnceLock<PathBuf> = OnceLock::new();

pub struct EffectConfig {
    pub kind: String,
    pub enabled: bool,
    pub params: Vec<(String, f32)>,
}

pub fn format_effects(effects: &[EffectConfig]) -> String {
    let mut config = String::from("(");

    for effect in effects {
        config.push_str("{");
        config.push_str(&format!("kind={};enabled={};", effect.kind, effect.enabled));
        config.push_str("params = {");

        for (name, value) in &effect.params {
            config.push_str(&format!(
                "{}={};",
                name, value
            ));
        }
        config.push_str("};},");
    }

    config.push_str(");");

    config
}

pub fn parse_effects(effects: String) -> Vec<EffectConfig> {
    let mut result = Vec::new();

    for effect in effects.split("},") {
        let effect = effect.trim();

        if effect.is_empty() {
            continue;
        }

        let effect = effect.trim_start_matches('{').trim_end_matches(");").trim_end_matches('}').trim();

        let Some((main, params)) = effect.split_once("params = {") else {
            continue;
        };

        let mut kind = None;
        let mut enabled = None;

        for field in main.split(';') {
            let Some((key, value)) = field.split_once('=') else {
                continue;
            };

            match key.trim() {
                "kind" => kind = Some(value.trim().to_string()),
                "enabled" => enabled = value.trim().parse::<bool>().ok(),
                _ => {}
            }
        }

        let mut parsed_params = Vec::new();

        let params = params.trim_end_matches("};").trim_end_matches('}');

        for param in params.split(';') {
            let Some((name, value)) = param.split_once('=') else {
                continue;
            };

            if let Ok(value) = value.trim().parse::<f32>() {
                parsed_params.push((name.trim().to_string(), value));
            }
        }

        if let (Some(kind), Some(enabled)) = (kind, enabled) {
            result.push(EffectConfig {
                kind,
                enabled,
                params: parsed_params,
            });
        }
    }

    result
}


pub fn build_config_path() {
    let dir = glib::user_config_dir().join("CleanMic");

    if let Err(e) = DirBuilder::new().recursive(true).mode(0o700).create(&dir) {
        eprintln!("{} {e}", tr("Fehler beim Erstellen des Verzeichnisses CleanMic."));
        return;
    }

    let _ = CONFIG_FILE_PATH.set(dir.join("config.cfg"));
}


pub fn save_settings(effects_sav: Vec<EffectConfig>, use_effects:bool, set_deafuld_input:bool, autostart_in_tray:bool, selected_mic:String){
    println!("save config");
    
    let setting = format_effects(&effects_sav);

    println!("Config: {}", setting);

    println!("Use Effects: {}; Set Deafult imput: {}; Autostart in tray {}; Selectet Mic: {}", use_effects, set_deafuld_input, autostart_in_tray, selected_mic);
}

pub fn load_settings() -> (Vec<EffectConfig>, bool, bool, bool, String) {
    println!("load confing");

    (Vec::<EffectConfig>::new(), true, true, true, "".to_string())
}
