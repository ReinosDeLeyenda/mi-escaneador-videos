pub mod disco_page;
pub mod grouper;
pub mod index_page;
pub mod novedades_page;
pub mod widgets;

pub use disco_page::generar_html_disco;
pub use index_page::generar_indice;

use std::fs;
use std::path::PathBuf;

/// Carpeta con todo lo que se sube al servidor (separada del binario y de la configuracion)
pub const DIR_WEB: &str = "web";

pub fn ruta_web(nombre: &str) -> PathBuf {
    let _ = fs::create_dir_all(DIR_WEB);
    PathBuf::from(DIR_WEB).join(nombre)
}

pub static CAMBIOS_WEB: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

static ESCRITOS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Escribe el archivo solo si su contenido ha cambiado; si es identico no lo toca
/// y conserva su fecha de modificacion. Devuelve true si ha escrito.
pub fn escribir_si_cambia<P: AsRef<std::path::Path>, C: AsRef<[u8]>>(
    ruta: P,
    contenido: C,
) -> std::io::Result<bool> {
    let ruta = ruta.as_ref();
    if let Some(nombre) = ruta.file_name().and_then(|n| n.to_str()) {
        if let Ok(mut v) = ESCRITOS.lock() {
            v.push(nombre.to_string());
        }
    }

    let nuevo = contenido.as_ref();
    if let Ok(meta) = std::fs::metadata(ruta) {
        if meta.len() == nuevo.len() as u64 {
            if let Ok(actual) = std::fs::read(ruta) {
                if actual == nuevo {
                    return Ok(false);
                }
            }
        }
    }

    std::fs::write(ruta, nuevo)?;
    CAMBIOS_WEB.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    Ok(true)
}

pub fn iniciar_registro() {
    if let Ok(mut v) = ESCRITOS.lock() {
        v.clear();
    }
}

/// Borra solo los catalogos que ya no se generan (disco eliminado, menos fragmentos...)
pub fn limpiar_catalogos_obsoletos() {
    let vigentes: Vec<String> = ESCRITOS.lock().map(|v| v.clone()).unwrap_or_default();
    let Ok(entradas) = std::fs::read_dir(std::path::PathBuf::from(DIR_WEB)) else {
        return;
    };
    for entry in entradas.flatten() {
        let path = entry.path();
        if let Some(nombre) = path.file_name().and_then(|n| n.to_str()) {
            if nombre.starts_with("catalogo_")
                && (nombre.ends_with(".js") || nombre.ends_with(".txt"))
                && !vigentes.iter().any(|v| v == nombre)
            {
                if std::fs::remove_file(&path).is_ok() {
                    CAMBIOS_WEB.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                }
            }
        }
    }
}
