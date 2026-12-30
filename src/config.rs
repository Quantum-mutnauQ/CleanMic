use crate::i18n::tr;
use std::{fs::DirBuilder, os::unix::fs::DirBuilderExt, path::PathBuf, sync::OnceLock};
use gtk::glib;

static CONFIG_FILE_PATH: OnceLock<PathBuf> = OnceLock::new();

pub struct EffectConfig {
    pub id: u64,
    pub kind: String,
    pub enabled: bool,
    pub params: Vec<(String, f32)>,
}

impl EffectConfig {
    pub fn set(&mut self, name: &str, value: f32) {
        if let Some(id) = name.strip_prefix("remove_") {
            let suffix = format!("_{id}");
            self.params.retain(|(n, _)| !n.ends_with(&suffix));
            return;
        }
        match self.params.iter_mut().find(|(n, _)| n == name) {
            Some(p) => p.1 = value,
            None => self.params.push((name.to_string(), value)),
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



pub fn save_settings(){
    println!("save config");

}

pub fn load_settings(){
    println!("load confing");

}
