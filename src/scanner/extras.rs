use crate::cache::{CacheVideos, ExtrasCache};
use crate::models::{EstadoCompartido, VideoInfo};
use eframe::egui;
use rayon::prelude::*;
use serde_json::Value;
use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const CREATE_NO_WINDOW: u32 = 0x08000000;

pub fn es_subtitulo(path: &Path) -> bool {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .map(|e| {
            matches!(
                e.as_str(),
                "srt" | "ass" | "ssa" | "sub" | "idx" | "vtt" | "sup"
            )
        })
        .unwrap_or(false)
}

pub fn registrar_subtitulo(mapa: &mut HashMap<PathBuf, Vec<String>>, path: &Path) {
    if let (Some(dir), Some(nombre)) = (path.parent(), path.file_name()) {
        mapa.entry(dir.to_path_buf())
            .or_default()
            .push(nombre.to_string_lossy().to_lowercase());
    }
}

fn tiene_subs_separados(ruta: &str, mapa: &HashMap<PathBuf, Vec<String>>) -> bool {
    let path = Path::new(ruta);
    let (Some(dir), Some(stem)) = (path.parent(), path.file_stem()) else {
        return false;
    };
    let stem = stem.to_string_lossy().to_lowercase();
    mapa.get(dir)
        .map(|lista| {
            lista.iter().any(|f| {
                f.strip_prefix(stem.as_str())
                    .map(|resto| resto.starts_with('.'))
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

fn marca_subs_quemados(nombre_lower: &str, extension: &str) -> bool {
    let tokens: Vec<&str> = nombre_lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();

    const EXPLICITOS: [&str; 5] = ["hardsub", "hardsubs", "hardcoded", "hc", "quemados"];
    if tokens.iter().any(|t| EXPLICITOS.contains(t)) {
        return true;
    }

    if matches!(extension, "avi" | "mp4") {
        const GENERICOS: [&str; 8] = [
            "sub",
            "subs",
            "subt",
            "subtitulado",
            "subtitulada",
            "subtitulos",
            "subtitles",
            "subtitled",
        ];
        return tokens.iter().any(|t| GENERICOS.contains(t));
    }
    false
}

fn etiquetas_subtitulos(integrados: bool, separados: bool, nombre: &str, extension: &str) -> String {
    let mut etiquetas: Vec<&str> = Vec::new();
    if integrados {
        etiquetas.push("Integrados");
    }
    if separados {
        etiquetas.push("Separados");
    }
    if etiquetas.is_empty()
        && marca_subs_quemados(&nombre.to_lowercase(), &extension.to_lowercase())
    {
        etiquetas.push("Quemados");
    }
    if etiquetas.is_empty() {
        "No".to_string()
    } else {
        etiquetas.join(" / ")
    }
}

fn nombre_codec(crudo: &str) -> String {
    match crudo.to_lowercase().as_str() {
        "h264" => "H.264".to_string(),
        "hevc" | "h265" => "HEVC".to_string(),
        "av1" => "AV1".to_string(),
        "vp9" => "VP9".to_string(),
        "vp8" => "VP8".to_string(),
        "mpeg4" | "msmpeg4v1" | "msmpeg4v2" | "msmpeg4v3" => "MPEG-4 (Xvid/DivX)".to_string(),
        "mpeg2video" => "MPEG-2".to_string(),
        "mpeg1video" => "MPEG-1".to_string(),
        "vc1" => "VC-1".to_string(),
        "wmv1" | "wmv2" | "wmv3" => "WMV".to_string(),
        "theora" => "Theora".to_string(),
        "h263" | "h263p" => "H.263".to_string(),
        "vvc" => "VVC".to_string(),
        "prores" => "ProRes".to_string(),
        "" => "Desconocido".to_string(),
        otro => otro.to_uppercase(),
    }
}

/// Devuelve (codec de la primera pista de video, hay pistas de subtitulos). None si ffprobe falla.
fn sondear_extras(path: &Path) -> Option<(String, bool)> {
    let salida = Command::new("ffprobe.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-v",
            "quiet",
            "-err_detect",
            "ignore_err",
            "-show_entries",
            "stream=codec_type,codec_name",
            "-of",
            "json",
        ])
        .arg(path)
        .output()
        .ok()?;

    let texto = String::from_utf8_lossy(&salida.stdout);
    let json: Value = serde_json::from_str(&texto).ok()?;
    let streams = json.get("streams")?.as_array()?;
    if streams.is_empty() {
        return None;
    }

    let mut codec = String::new();
    let mut subs = false;
    for s in streams {
        match s.get("codec_type").and_then(|v| v.as_str()).unwrap_or("") {
            "video" if codec.is_empty() => {
                codec = s
                    .get("codec_name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_lowercase();
            }
            "subtitle" => subs = true,
            _ => {}
        }
    }
    Some((codec, subs))
}

/// Rellena codec y subtitulos de cada video. Devuelve true si ha analizado algo nuevo (hay que guardar la cache).
pub fn completar_extras(
    videos: &mut [VideoInfo],
    cache: &mut CacheVideos,
    subs_por_dir: &HashMap<PathBuf, Vec<String>>,
    estado: &Arc<Mutex<EstadoCompartido>>,
    idx: usize,
    ctx: &egui::Context,
) -> bool {
    let vistas: &[VideoInfo] = &*videos;
    let metas: Vec<(u64, u64)> = vistas
        .par_iter()
        .map(|v| CacheVideos::obtener_metadatos_archivo(Path::new(&v.ruta)))
        .collect();

    let pendientes: Vec<usize> = (0..vistas.len())
        .filter(|&i| {
            if vistas[i].categoria == "Musica" || vistas[i].categoria == "Documentos" {
                return false;
            }
            !cache
                .extras
                .get(&vistas[i].ruta)
                .map(|e| e.tamano_bytes == metas[i].0 && e.modificado_seg == metas[i].1)
                .unwrap_or(false)
        })
        .collect();

    let mut hubo_cambios = false;

    if !pendientes.is_empty() {
        let total = pendientes.len();
        {
            let mut st = estado.lock().unwrap();
            st.progresos[idx].actual = 0;
            st.progresos[idx].total = total;
            st.progresos[idx].estado =
                format!("Analizando c\u{F3}decs y subt\u{ED}tulos (0/{})...", total);
        }
        ctx.request_repaint();

        let contador = AtomicUsize::new(0);
        let resultados: Vec<(usize, Option<(String, bool)>)> = pendientes
            .par_iter()
            .map(|&i| {
                let r = sondear_extras(Path::new(&vistas[i].ruta));
                let n = contador.fetch_add(1, Ordering::Relaxed) + 1;
                if n % 50 == 0 || n == total {
                    let mut st = estado.lock().unwrap();
                    st.progresos[idx].actual = n;
                    st.progresos[idx].estado = format!(
                        "Analizando c\u{F3}decs y subt\u{ED}tulos ({}/{})...",
                        n, total
                    );
                    ctx.request_repaint();
                }
                (i, r)
            })
            .collect();

        for (i, r) in resultados {
            if let Some((codec, subs)) = r {
                cache.extras.insert(
                    vistas[i].ruta.clone(),
                    ExtrasCache {
                        tamano_bytes: metas[i].0,
                        modificado_seg: metas[i].1,
                        codec,
                        subs_internos: subs,
                    },
                );
                hubo_cambios = true;
            }
        }
    }

    for v in videos.iter_mut() {
        if v.categoria == "Musica" || v.categoria == "Documentos" {
            continue;
        }
        let (crudo, subs_int) = cache
            .extras
            .get(&v.ruta)
            .map(|e| (e.codec.clone(), e.subs_internos))
            .unwrap_or_default();
        v.codec = nombre_codec(&crudo);
        let separados = tiene_subs_separados(&v.ruta, subs_por_dir);
        v.subtitulos = etiquetas_subtitulos(subs_int, separados, &v.nombre, &v.extension);
    }

    hubo_cambios
}
