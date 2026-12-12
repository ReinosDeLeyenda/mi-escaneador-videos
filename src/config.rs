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
    #[serde(default)]
    pub categorias_carpetas: HashMap<PathBuf, String>,
    #[serde(default = "tipo_activo_por_defecto")]
    pub escanear_videos: bool,
    #[serde(default)]
    pub escanear_musica: bool,
    #[serde(default)]
    pub escanear_documentos: bool,
    #[serde(default = "portadas_pdf_defecto")]
    pub portadas_pdf: bool,
    #[serde(default)]
    pub portadas_audio_web: bool,
    #[serde(default)]
    pub meta_video: bool,
    /// "Emby", "Jellyfin", "Plex" o "TMDB"
    #[serde(default)]
    pub meta_fuente: String,
    #[serde(default)]
    pub meta_url: String,
    #[serde(default)]
    pub meta_clave: String,
    #[serde(default = "idioma_meta_defecto")]
    pub meta_idioma: String,
    #[serde(default)]
    pub meta_previews: bool,
    #[serde(default = "max_previews_defecto")]
    pub meta_max_previews: usize,
    #[serde(default)]
    pub carpetas_red: Vec<String>,
    #[serde(default = "hilos_defecto")]
    pub hilos: usize,
}

fn valor_true() -> bool {
    true
}

fn minutos_defecto() -> u32 {
    360
}

const PREFIJO_DPAPI: &str = "dpapi:";
const ENTROPIA_DPAPI: &[u8] = b"video_scanner_ftp";

fn a_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

fn de_hex(texto: &str) -> Option<Vec<u8>> {
    if texto.len() % 2 != 0 {
        return None;
    }
    (0..texto.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(texto.get(i..i + 2)?, 16).ok())
        .collect()
}

/// Cifra con DPAPI (ligado al usuario y al equipo de Windows). Devuelve "dpapi:<hex>".
fn cifrar_dpapi(texto: &str) -> Option<String> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CryptProtectData, CRYPT_INTEGER_BLOB};

    if texto.is_empty() {
        return Some(String::new());
    }

    let entrada = CRYPT_INTEGER_BLOB {
        cbData: texto.len() as u32,
        pbData: texto.as_ptr() as *mut u8,
    };
    let entropia = CRYPT_INTEGER_BLOB {
        cbData: ENTROPIA_DPAPI.len() as u32,
        pbData: ENTROPIA_DPAPI.as_ptr() as *mut u8,
    };
    let mut salida = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };

    let ok = unsafe {
        CryptProtectData(
            &entrada,
            std::ptr::null(),
            &entropia,
            std::ptr::null(),
            std::ptr::null(),
            1,
            &mut salida,
        )
    };
    if ok == 0 || salida.pbData.is_null() {
        return None;
    }

    let bytes =
        unsafe { std::slice::from_raw_parts(salida.pbData, salida.cbData as usize).to_vec() };
    unsafe {
        let _ = LocalFree(salida.pbData as _);
    }
    Some(format!("{}{}", PREFIJO_DPAPI, a_hex(&bytes)))
}

/// Descifra un valor "dpapi:<hex>". Devuelve None si no se puede (otro usuario u otro equipo).
fn descifrar_dpapi(guardado: &str) -> Option<String> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CryptUnprotectData, CRYPT_INTEGER_BLOB};

    let hex = guardado.strip_prefix(PREFIJO_DPAPI)?;
    if hex.is_empty() {
        return Some(String::new());
    }
    let mut datos = de_hex(hex)?;

    let entrada = CRYPT_INTEGER_BLOB {
        cbData: datos.len() as u32,
        pbData: datos.as_mut_ptr(),
    };
    let entropia = CRYPT_INTEGER_BLOB {
        cbData: ENTROPIA_DPAPI.len() as u32,
        pbData: ENTROPIA_DPAPI.as_ptr() as *mut u8,
    };
    let mut salida = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };

    let ok = unsafe {
        CryptUnprotectData(
            &entrada,
            std::ptr::null_mut(),
            &entropia,
            std::ptr::null(),
            std::ptr::null(),
            1,
            &mut salida,
        )
    };
    if ok == 0 || salida.pbData.is_null() {
        return None;
    }

    let bytes =
        unsafe { std::slice::from_raw_parts(salida.pbData, salida.cbData as usize).to_vec() };
    unsafe {
        std::ptr::write_bytes(salida.pbData, 0, salida.cbData as usize);
        let _ = LocalFree(salida.pbData as _);
    }
    String::from_utf8(bytes).ok()
}

fn hilos_defecto() -> usize {
    4
}

fn tipo_activo_por_defecto() -> bool {
    true
}

fn portadas_pdf_defecto() -> bool {
    true
}

fn idioma_meta_defecto() -> String {
    "es-ES".to_string()
}

fn max_previews_defecto() -> usize {
    300
}

impl ConfiguracionApp {
    pub fn cargar() -> Option<Self> {
        let contenido = fs::read_to_string(ARCHIVO_CONFIG).ok()?;
        let mut cfg: Self = serde_json::from_str(&contenido).ok()?;
        // Clave cifrada con DPAPI; una clave antigua en claro se acepta y se cifra al guardar
        if cfg.ftp_clave.starts_with(PREFIJO_DPAPI) {
            cfg.ftp_clave = descifrar_dpapi(&cfg.ftp_clave).unwrap_or_default();
        }
        if cfg.meta_clave.starts_with(PREFIJO_DPAPI) {
            cfg.meta_clave = descifrar_dpapi(&cfg.meta_clave).unwrap_or_default();
        }
        Some(cfg)
    }

    pub fn guardar(&self) {
        let mut copia = self.clone();
        // Nunca se escribe la clave en claro: si el cifrado falla, se guarda vacia
        copia.ftp_clave = cifrar_dpapi(&self.ftp_clave).unwrap_or_default();
        copia.meta_clave = cifrar_dpapi(&self.meta_clave).unwrap_or_default();
        if let Ok(json) = serde_json::to_string_pretty(&copia) {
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
