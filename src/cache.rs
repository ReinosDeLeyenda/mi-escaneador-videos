use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::UNIX_EPOCH;

const ARCHIVO_CACHE: &str = "cache_videos.json";

#[derive(Serialize, Deserialize, Clone)]
pub struct EntradaCache {
    pub tamano_bytes: u64,
    pub modificado_seg: u64,
    pub resolucion: String,
    pub pixeles_totales: u64,
    pub ancho: u64,
    pub alto: u64,
    #[serde(default)]
    pub audios: String,
    #[serde(default)]
    pub canales: String,
}

#[derive(Serialize, Deserialize, Default)]
pub struct CacheVideos {
    pub entradas: HashMap<String, EntradaCache>,
}

impl CacheVideos {
    pub fn cargar() -> Self {
        if let Ok(contenido) = fs::read_to_string(ARCHIVO_CACHE) {
            if let Ok(cache) = serde_json::from_str(&contenido) {
                return cache;
            }
        }
        Self::default()
    }

    pub fn guardar(&self) {
        if let Ok(json) = serde_json::to_string(self) {
            let _ = fs::write(ARCHIVO_CACHE, json);
        }
    }

    pub fn obtener_metadatos_archivo(path: &Path) -> (u64, u64) {
        if let Ok(meta) = path.metadata() {
            let tamano = meta.len();
            let mod_seg = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            return (tamano, mod_seg);
        }
        (0, 0)
    }
}
