use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

const ARCHIVO_CONFIG: &str = "config_scanner.json";

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct ConfiguracionApp {
    pub minimo_videos: usize,
    pub discos_activos: HashSet<String>,
    pub carpetas_excluidas: HashSet<PathBuf>,
}

impl ConfiguracionApp {
    pub fn cargar() -> Option<Self> {
        let contenido = fs::read_to_string(ARCHIVO_CONFIG).ok()?;
        serde_json::from_str(&contenido).ok()
    }

    pub fn guardar(&self) {
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(ARCHIVO_CONFIG, json);
        }
    }
}
