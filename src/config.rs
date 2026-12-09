use crate::models::ResumenDisco;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;

const ARCHIVO_CONFIG: &str = "config_scanner.json";
const ARCHIVO_HISTORIAL: &str = "historial_discos.json";

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct ConfiguracionApp {
    pub minimo_videos: usize,
    pub discos_activos: HashSet<String>,
    pub carpetas_excluidas: HashSet<PathBuf>,
    #[serde(default)]
    pub etiquetas_personalizadas: HashMap<String, String>,
    #[serde(default)]
    pub discos_peliculas: HashSet<String>,
    #[serde(default)]
    pub modo_hosting_php: bool,
    #[serde(default = "valor_true")]
    pub cerrar_a_bandeja: bool,
    #[serde(default)]
    pub auto_escaneo: bool,
    #[serde(default = "minutos_defecto")]
    pub auto_minutos: u32,
    #[serde(default)]
    pub auto_al_iniciar: bool,
    #[serde(default)]
    pub auto_subir: bool,
    #[serde(default)]
    pub ftp_host: String,
    #[serde(default)]
    pub ftp_usuario: String,
    #[serde(default)]
    pub ftp_clave: String,
    #[serde(default)]
    pub ftp_carpeta: String,
}

fn valor_true() -> bool {
    true
}

fn minutos_defecto() -> u32 {
    360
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

pub fn cargar_historial_discos() -> HashMap<String, ResumenDisco> {
    if let Ok(contenido) = fs::read_to_string(ARCHIVO_HISTORIAL) {
        if let Ok(mapa) = serde_json::from_str(&contenido) {
            return mapa;
        }
    }
    HashMap::new()
}

pub fn guardar_historial_discos(historial: &HashMap<String, ResumenDisco>) {
    if let Ok(json) = serde_json::to_string_pretty(historial) {
        let _ = fs::write(ARCHIVO_HISTORIAL, json);
    }
}
