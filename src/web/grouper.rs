use crate::models::VideoInfo;
use std::collections::BTreeMap;
use std::path::Path;

pub fn etiqueta_calidad(ancho: u64, alto: u64) -> &'static str {
    if ancho >= 3800 || alto >= 2100 {
        "UHD (4K)"
    } else if ancho >= 1900 || alto >= 1000 {
        "FHD (1080p)"
    } else if ancho >= 1200 || alto >= 700 {
        "HD (720p)"
    } else {
        "SD / Otras"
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

fn detectar_grupo_serie(ruta_archivo: &str) -> Option<(String, String)> {
    let path = Path::new(ruta_archivo);
    let padre = path.parent()?;
    let nombre_padre = padre.file_name()?.to_str()?;

    let lower_padre = nombre_padre.to_lowercase();
    if matches!(
        lower_padre.as_str(),
        "hd" | "dvdrip" | "screener" | "peliculas" | "peliculas uhd" | "peliculas multilogias"
    ) {
        return None;
    }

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

    if padre.parent().and_then(|p| p.parent()).is_none() && nombre_padre.len() <= 2 {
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

pub fn agrupar_videos<'a>(videos: &'a [VideoInfo]) -> Vec<ElementoTabla<'a>> {
    let mut grupos: BTreeMap<String, (String, Vec<&'a VideoInfo>)> = BTreeMap::new();
    let mut sueltos: Vec<&'a VideoInfo> = Vec::new();

    for v in videos {
        if let Some((nombre_serie, ruta_carpeta)) = detectar_grupo_serie(&v.ruta) {
            grupos
                .entry(ruta_carpeta.clone())
                .or_insert_with(|| (nombre_serie, Vec::new()))
                .1
                .push(v);
        } else {
            sueltos.push(v);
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
