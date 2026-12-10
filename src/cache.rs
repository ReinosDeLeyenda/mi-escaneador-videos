use serde::{Deserialize, Serialize};
use crate::models::VideoInfo;
use std::collections::{HashMap, HashSet};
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
    #[serde(default)]
    pub version: u8,
}

#[derive(Serialize, Deserialize, Default)]
pub struct CacheVideos {
    pub entradas: HashMap<String, EntradaCache>,
    #[serde(default)]
    pub extras: HashMap<String, ExtrasCache>,
    #[serde(default)]
    pub conocidos: HashMap<String, HashSet<u64>>,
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

    /// Devuelve la musica y los documentos que no se habian visto antes en este disco.
    /// La primera vez que se cataloga un tipo en un disco solo se registra (sin novedades).
    /// El bool indica si ha cambiado el registro (hay que guardar la cache).
    pub fn detectar_nuevos_otros(
        &mut self,
        id_disco: &str,
        items: &[VideoInfo],
    ) -> (Vec<VideoInfo>, bool) {
        let mut nuevos: Vec<VideoInfo> = Vec::new();
        let mut cambio = false;

        for tipo in ["Musica", "Documentos"] {
            let presentes: Vec<&VideoInfo> =
                items.iter().filter(|v| v.categoria == tipo).collect();
            if presentes.is_empty() {
                continue;
            }
            let clave = format!("{}|{}", id_disco, tipo);
            let primera_vez = !self.conocidos.contains_key(&clave);
            let conjunto = self.conocidos.entry(clave).or_default();
            for v in presentes {
                if conjunto.insert(hash_ruta(&v.ruta)) {
                    cambio = true;
                    if !primera_vez {
                        nuevos.push(v.clone());
                    }
                }
            }
        }
        (nuevos, cambio)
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

/// Version del formato de la cache. La 2 incluye Atmos, DTS:X, 2.1, 7.1 e Inmersivo.
pub const VERSION_CACHE: u8 = 2;

/// Entradas anteriores con sonido envolvente u "Otros" pudieron ocultar un 7.1, 2.1,
/// Atmos o DTS:X: se vuelven a analizar una vez. Las de solo Mono/Stereo no cambian.
pub fn requiere_reanalisis(e: &EntradaCache) -> bool {
    e.version < VERSION_CACHE && (e.canales.contains("5.1") || e.canales.contains("Otros"))
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct ExtrasCache {
    pub tamano_bytes: u64,
    pub modificado_seg: u64,
    #[serde(default)]
    pub codec: String,
    #[serde(default)]
    pub subs_internos: bool,
}

fn hash_ruta(ruta: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in ruta.to_lowercase().bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}
