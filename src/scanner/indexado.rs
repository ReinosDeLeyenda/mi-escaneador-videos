use crate::cache::CacheVideos;
use crate::models::ResumenDisco;
use std::fs;
use std::path::Path;

fn normalizar(ruta: &str) -> String {
    ruta.replace('/', "\\").to_lowercase()
}

/// Carpeta comun (con "\" final) de todas las rutas del disco; vacia si hay menos de 2 rutas
/// o no tienen nada en comun
fn prefijo_comun(rutas: &[String]) -> String {
    if rutas.len() < 2 {
        return String::new();
    }
    let mut comun: Option<Vec<String>> = None;
    for r in rutas {
        let partes: Vec<String> = normalizar(r).split('\\').map(|s| s.to_string()).collect();
        comun = Some(match comun {
            None => partes,
            Some(c) => c
                .into_iter()
                .zip(partes)
                .take_while(|(a, b)| a == b)
                .map(|(a, _)| a)
                .collect(),
        });
    }
    let Some(mut c) = comun else {
        return String::new();
    };
    while c.last().map(|p| p.is_empty()).unwrap_or(false) {
        c.pop();
    }
    if !c.iter().any(|p| !p.is_empty()) {
        return String::new();
    }
    format!("{}\\", c.join("\\"))
}

/// Archivos web de ese disco: su reporte y sus catalogos (con coincidencia exacta del identificador)
fn es_archivo_web_de(nombre: &str, id: &str, archivo_html: &str) -> bool {
    let n = nombre.to_lowercase();
    let id_l = id.to_lowercase();
    if n == archivo_html.to_lowercase() {
        return true;
    }
    for ext in ["php", "html", "txt"] {
        if n == format!("reporte_{}.{}", id_l, ext) {
            return true;
        }
    }
    let prefijo = format!("catalogo_{}", id_l);
    if let Some(resto) = n.strip_prefix(prefijo.as_str()) {
        if resto == ".txt" || resto == ".js" {
            return true;
        }
        if let Some(num) = resto
            .strip_prefix('_')
            .and_then(|r| r.strip_suffix(".js"))
        {
            return !num.is_empty() && num.chars().all(|c| c.is_ascii_digit());
        }
    }
    false
}

/// Quita un disco, una unidad de red o una carpeta del indexado: lo borra del historial,
/// elimina sus paginas web, regenera el indice y, si se pide, olvida su cache de analisis.
/// Los archivos originales del disco no se tocan.
pub fn borrar(id: &str, modo_php: bool, olvidar_cache: bool) -> Result<String, String> {
    let mut historial = crate::config::cargar_historial_discos();
    let Some(resumen) = historial.remove(id) else {
        return Err("ya no figura en el indexado".to_string());
    };
    crate::config::guardar_historial_discos(&historial);

    // Paginas web de ese disco
    let mut archivos = 0_usize;
    if let Ok(entradas) = fs::read_dir(Path::new(crate::web::DIR_WEB)) {
        for entrada in entradas.flatten() {
            let ruta = entrada.path();
            if !ruta.is_file() {
                continue;
            }
            let Some(nombre) = ruta.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if es_archivo_web_de(nombre, id, &resumen.archivo_html)
                && fs::remove_file(&ruta).is_ok()
            {
                archivos += 1;
            }
        }
    }

    // Indice sin ese disco
    let archivo_indice = if modo_php {
        "index.php"
    } else {
        "index_videos.html"
    };
    let mut restantes: Vec<ResumenDisco> = historial.values().cloned().collect();
    restantes.sort_by(|a, b| {
        b.conectado.cmp(&a.conectado).then_with(|| {
            a.letra_limpia
                .to_lowercase()
                .cmp(&b.letra_limpia.to_lowercase())
        })
    });
    let indice_ok = crate::web::generar_indice(&restantes, archivo_indice, modo_php).is_ok();
    crate::web::novedades_page::quitar_disco(&resumen.letra_limpia, archivo_indice);

    // Cache de analisis
    let mut olvidadas = 0_usize;
    let mut aviso_cache = String::new();
    if olvidar_cache {
        let rutas: Vec<String> = resumen.items_busqueda.iter().map(|i| i.ruta.clone()).collect();
        let prefijo = prefijo_comun(&rutas);
        let mut cache = CacheVideos::cargar();
        if prefijo.is_empty() {
            aviso_cache =
                " No se pudo determinar su carpeta: la cach\u{E9} no se ha tocado.".to_string();
        } else {
            let antes = cache.entradas.len();
            cache
                .entradas
                .retain(|k, _| !normalizar(k).starts_with(&prefijo));
            olvidadas += antes - cache.entradas.len();
            let antes_extras = cache.extras.len();
            cache
                .extras
                .retain(|k, _| !normalizar(k).starts_with(&prefijo));
            olvidadas += antes_extras - cache.extras.len();
        }
        let clave_conocida = format!("{}|", id);
        cache.conocidos.retain(|k, _| !k.starts_with(&clave_conocida));
        cache.guardar();
    }

    let mut texto = format!(
        "Borrado del indexado: {}. {} archivos web eliminados; {}",
        resumen.letra_limpia,
        archivos,
        if indice_ok {
            "\u{ED}ndice regenerado."
        } else {
            "no se pudo regenerar el \u{ED}ndice."
        }
    );
    if olvidar_cache && aviso_cache.is_empty() {
        texto.push_str(&format!(" Cach\u{E9}: {} entradas olvidadas.", olvidadas));
    }
    texto.push_str(&aviso_cache);
    texto.push_str(" Si ya subiste sus p\u{E1}ginas al servidor, b\u{F3}rralas tambi\u{E9}n all\u{ED}.");
    Ok(texto)
}
