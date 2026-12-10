use crate::models::VideoInfo;
use std::collections::BTreeMap;
use std::path::Path;

pub fn etiqueta_calidad(ancho: u64, alto: u64) -> &'static str {
    if ancho == 0 && alto == 0 {
        "SD / Otras"
    } else if ancho >= 3800 || alto >= 2100 {
        "UHD (4K)"
    } else if ancho >= 1900 || alto >= 1000 {
        "FHD (1080p)"
    } else if ancho >= 1200 || alto >= 700 {
        "HD (720p)"
    } else if ancho >= 960 || alto >= 540 {
        "SD (576p)"
    } else if ancho >= 640 || alto >= 400 {
        "SD (480p)"
    } else {
        "SD (<480p)"
    }
}

/// Calidad de un elemento: la musica y los documentos no tienen resolucion ("-")
pub fn etiqueta_calidad_video(v: &VideoInfo) -> &'static str {
    if v.categoria == "Musica" || v.categoria == "Documentos" {
        "-"
    } else {
        etiqueta_calidad(v.ancho, v.alto)
    }
}

fn es_carpeta_temporada(nombre: &str) -> bool {
    let lower = nombre.trim().to_lowercase();
    if lower == "extra"
        || lower == "extras"
        || lower.starts_with("extras ")
        || lower.starts_with("extra ")
        || lower.starts_with("temporada")
        || lower.starts_with("season")
        || lower.starts_with("temp ")
        || lower.starts_with("temp.")
        || lower.starts_with("staffel")
        || lower.starts_with("ova")
        || lower.starts_with("especial")
    {
        return true;
    }
    if (lower.starts_with('s') || lower.starts_with('t')) && lower.len() <= 4 {
        return lower[1..].chars().all(|c| c.is_ascii_digit());
    }
    false
}

fn es_carpeta_contenedor_sagas(nombre: &str) -> bool {
    let lower = nombre.trim().to_lowercase();
    lower.contains("multilogia")
        || lower.contains("multilogía")
        || lower.contains("saga")
        || lower.contains("trilogia")
        || lower.contains("trilogía")
        || lower.contains("coleccion")
        || lower.contains("colección")
}

fn detectar_saga_en_multilogias(ruta_archivo: &str) -> Option<(String, String)> {
    let path = Path::new(ruta_archivo);
    let mut padre_actual = path.parent()?;

    while let Some(abuelo) = padre_actual.parent() {
        if let Some(nombre_abuelo) = abuelo.file_name().and_then(|n| n.to_str()) {
            if es_carpeta_contenedor_sagas(nombre_abuelo) {
                if let Some(nombre_saga) = padre_actual.file_name().and_then(|n| n.to_str()) {
                    return Some((
                        nombre_saga.to_string(),
                        padre_actual.to_string_lossy().to_string(),
                    ));
                }
            }
        }
        padre_actual = abuelo;
    }

    None
}

/// Multilogias: cada subcarpeta directa de la carpeta marcada es una saga
fn detectar_saga_en_raiz(ruta_archivo: &str, raiz: &str) -> Option<(String, String)> {
    if raiz.is_empty() {
        return None;
    }
    let rel = Path::new(ruta_archivo).strip_prefix(raiz).ok()?;
    let mut componentes = rel.components();
    let primero = componentes.next()?;
    componentes.next()?;
    let nombre = primero.as_os_str().to_string_lossy().to_string();
    let ruta_saga = Path::new(raiz)
        .join(primero.as_os_str())
        .to_string_lossy()
        .to_string();
    Some((nombre, ruta_saga))
}

fn detectar_grupo_serie(ruta_archivo: &str) -> Option<(String, String)> {
    let path = Path::new(ruta_archivo);
    let padre = path.parent()?;
    let nombre_padre = padre.file_name()?.to_str()?;

    if es_carpeta_temporada(nombre_padre) {
        if let Some(abuelo) = padre.parent() {
            if let Some(nombre_abuelo) = abuelo.file_name().and_then(|n| n.to_str()) {
                return Some((
                    nombre_abuelo.to_string(),
                    abuelo.to_string_lossy().to_string(),
                ));
            }
        }
    }

    if padre.parent().and_then(|p| p.parent()).is_none() && nombre_padre.chars().count() <= 2 {
        return None;
    }

    Some((
        nombre_padre.to_string(),
        padre.to_string_lossy().to_string(),
    ))
}

pub enum ElementoTabla<'a> {
    VideoSuelto(&'a VideoInfo),
    SerieAgrupada {
        nombre_serie: String,
        ruta_carpeta: String,
        episodios: Vec<&'a VideoInfo>,
    },
}

pub fn agrupar_videos<'a>(videos: &'a [VideoInfo], es_peliculas: bool) -> Vec<ElementoTabla<'a>> {
    let mut grupos: BTreeMap<String, (String, Vec<&'a VideoInfo>)> = BTreeMap::new();
    let mut sueltos: Vec<&'a VideoInfo> = Vec::new();

    for v in videos {
        let categoria = if v.categoria.is_empty() {
            if es_peliculas {
                "Peliculas"
            } else {
                "Series"
            }
        } else {
            v.categoria.as_str()
        };
        let grupo = match categoria {
            "Peliculas" => detectar_saga_en_multilogias(&v.ruta),
            "Multilogias" => detectar_saga_en_raiz(&v.ruta, &v.raiz_categoria)
                .or_else(|| detectar_saga_en_multilogias(&v.ruta)),
            _ => detectar_grupo_serie(&v.ruta),
        };
        match grupo {
            Some((nombre, ruta)) => grupos
                .entry(ruta)
                .or_insert_with(|| (nombre, Vec::new()))
                .1
                .push(v),
            None => sueltos.push(v),
        }
    }

    let mut resultado: Vec<ElementoTabla<'a>> = Vec::new();

    for (ruta_carpeta, (nombre_serie, mut eps)) in grupos {
        if eps.len() >= 2 {
            eps.sort_by(|a, b| a.ruta.to_lowercase().cmp(&b.ruta.to_lowercase()));
            resultado.push(ElementoTabla::SerieAgrupada {
                nombre_serie,
                ruta_carpeta,
                episodios: eps,
            });
        } else if let Some(unico) = eps.pop() {
            sueltos.push(unico);
        }
    }

    for v in sueltos {
        resultado.push(ElementoTabla::VideoSuelto(v));
    }

    resultado.sort_by(|a, b| {
        let nom_a = match a {
            ElementoTabla::VideoSuelto(v) => v.nombre.to_lowercase(),
            ElementoTabla::SerieAgrupada { nombre_serie, .. } => nombre_serie.to_lowercase(),
        };
        let nom_b = match b {
            ElementoTabla::VideoSuelto(v) => v.nombre.to_lowercase(),
            ElementoTabla::SerieAgrupada { nombre_serie, .. } => nombre_serie.to_lowercase(),
        };
        nom_a.cmp(&nom_b)
    });

    resultado
}
