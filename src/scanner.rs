use crate::html_gen::{formatear_tamano, generar_html_disco, generar_indice};
use crate::models::{
    EstadisticasGraficos, EstadoCompartido, ObjetivoEscaneo, ResumenDisco, VideoInfo,
};
use eframe::egui;
use rayon::prelude::*;
use std::collections::HashSet;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use walkdir::{DirEntry, WalkDir};

const CREATE_NO_WINDOW: u32 = 0x08000000;

pub fn es_carpeta_sistema(nombre: &str) -> bool {
    let nombre_lower = nombre.to_lowercase();
    let excluidas = [
        "windows",
        "program files",
        "program files (x86)",
        "programdata",
        "$recycle.bin",
        "system volume information",
        "appdata",
        "recovery",
        "perflogs",
        "msocache",
        "node_modules",
        ".git",
    ];
    excluidas.contains(&nombre_lower.as_str())
}

fn debe_entrar_en_carpeta(entry: &DirEntry, excluidas_usuario: &HashSet<PathBuf>) -> bool {
    if !entry.file_type().is_dir() {
        return true;
    }
    if excluidas_usuario.contains(entry.path()) {
        return false;
    }
    if let Some(nombre) = entry.file_name().to_str() {
        if es_carpeta_sistema(nombre) {
            return false;
        }
    }
    true
}

pub fn es_video_valido(path: &Path) -> bool {
    if let Some(ext) = path.extension() {
        let ext_str = ext.to_string_lossy().to_lowercase();
        return matches!(ext_str.as_str(), "avi" | "mp4" | "mkv" | "ogm");
    }
    false
}

pub fn obtener_resolucion(path: &Path) -> (String, u64, u64, u64) {
    let salida = Command::new("ffprobe.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height",
            "-of",
            "csv=s=x:p=0",
        ])
        .arg(path)
        .output();

    match salida {
        Ok(out) if out.status.success() => {
            let texto = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if let Some(primera_linea) = texto.lines().next() {
                let limpio = primera_linea.trim().trim_end_matches('x');
                let partes: Vec<&str> = limpio.split('x').collect();
                if partes.len() == 2 {
                    if let (Ok(w), Ok(h)) = (partes[0].parse::<u64>(), partes[1].parse::<u64>()) {
                        return (format!("{}x{}", w, h), w * h, w, h);
                    }
                }
            }
            ("Sin pista de vídeo".to_string(), 0, 0, 0)
        }
        Ok(_) => ("Error al leer vídeo".to_string(), 0, 0, 0),
        Err(_) => ("Error / Sin ffprobe".to_string(), 0, 0, 0),
    }
}

fn calcular_estadisticas(videos: &[VideoInfo]) -> EstadisticasGraficos {
    let mut stats = EstadisticasGraficos::default();
    for v in videos {
        if v.ancho >= 3800 || v.alto >= 2100 {
            stats.uhd += 1;
        } else if v.ancho >= 1900 || v.alto >= 1000 {
            stats.fhd += 1;
        } else if v.ancho >= 1200 || v.alto >= 700 {
            stats.hd += 1;
        } else {
            stats.otras_calidades += 1;
        }

        match v.extension.to_lowercase().as_str() {
            "mkv" => stats.mkv += 1,
            "mp4" => stats.mp4 += 1,
            "avi" => stats.avi += 1,
            _ => stats.otros_formatos += 1,
        }
    }
    stats
}

pub fn ejecutar_escaneo(
    objetivos: Vec<ObjetivoEscaneo>,
    minimo_videos: usize,
    estado: Arc<Mutex<EstadoCompartido>>,
    ctx: egui::Context,
) {
    let archivo_indice = "index_videos.html";
    let mut resumenes: Vec<ResumenDisco> = Vec::new();

    for (idx, obj) in objetivos.iter().enumerate() {
        {
            let mut st = estado.lock().unwrap();
            st.progresos[idx].estado = "Buscando archivos de vídeo...".to_string();
        }
        ctx.request_repaint();

        let mut rutas_videos: Vec<PathBuf> = Vec::new();
        let walker = WalkDir::new(&obj.ruta)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| debe_entrar_en_carpeta(e, &obj.carpetas_excluidas));

        for entry in walker.filter_map(|e| e.ok()) {
            let path = entry.path();
            if path.is_file() && es_video_valido(path) {
                rutas_videos.push(path.to_path_buf());
                if rutas_videos.len() % 30 == 0 {
                    let mut st = estado.lock().unwrap();
                    st.progresos[idx].estado =
                        format!("Buscando... ({} encontrados)", rutas_videos.len());
                    ctx.request_repaint();
                }
            }
        }

        if rutas_videos.len() < minimo_videos {
            let mut st = estado.lock().unwrap();
            st.progresos[idx].estado = format!(
                "Omitido ({} vídeos encontrados, mínimo: {})",
                rutas_videos.len(),
                minimo_videos
            );
            st.progresos[idx].terminado = true;
            ctx.request_repaint();
            continue;
        }

        let total = rutas_videos.len();
        {
            let mut st = estado.lock().unwrap();
            st.progresos[idx].total = total;
            st.progresos[idx].estado = "Analizando resoluciones...".to_string();
        }
        ctx.request_repaint();

        let contador = AtomicUsize::new(0);
        let videos_encontrados: Vec<VideoInfo> = rutas_videos
            .par_iter()
            .map(|path| {
                let nombre = path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                let extension = path
                    .extension()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                let ruta = path.to_string_lossy().to_string();
                let tamano_mb = path
                    .metadata()
                    .map(|m| m.len() as f64 / (1024.0 * 1024.0))
                    .unwrap_or(0.0);

                let (resolucion, pixeles_totales, ancho, alto) = obtener_resolucion(path);

                let procesados = contador.fetch_add(1, Ordering::Relaxed) + 1;
                if procesados % 5 == 0 || procesados == total {
                    let mut st = estado.lock().unwrap();
                    st.progresos[idx].actual = procesados;
                    st.progresos[idx].estado = format!("Analizando: {}", nombre);
                    ctx.request_repaint();
                }

                VideoInfo {
                    ruta,
                    nombre,
                    extension,
                    resolucion,
                    pixeles_totales,
                    tamano_mb,
                    ancho,
                    alto,
                }
            })
            .collect();

        let tamano_total_mb: f64 = videos_encontrados.iter().map(|v| v.tamano_mb).sum();
        let stats = calcular_estadisticas(&videos_encontrados);
        let archivo_html = format!("reporte_{}.html", obj.id_limpio);

        let resumen = ResumenDisco {
            letra_limpia: obj.titulo.clone(),
            etiqueta: obj.etiqueta.clone(),
            archivo_html: archivo_html.clone(),
            total_videos: videos_encontrados.len(),
            tamano_total_mb,
            stats,
        };

        let estado_final = match generar_html_disco(&resumen, &videos_encontrados, archivo_indice) {
            Ok(_) => format!(
                "Completado: {} vídeos ({}) -> {}",
                resumen.total_videos,
                formatear_tamano(tamano_total_mb),
                archivo_html
            ),
            Err(e) => format!("Error al guardar HTML: {}", e),
        };

        {
            let mut st = estado.lock().unwrap();
            st.progresos[idx].actual = total;
            st.progresos[idx].estado = estado_final;
            st.progresos[idx].terminado = true;
        }
        ctx.request_repaint();

        resumenes.push(resumen);
    }

    let mut st = estado.lock().unwrap();
    st.en_ejecucion = false;
    if resumenes.is_empty() {
        st.mensaje_final = Some(
            "Ningún disco alcanzó el mínimo de vídeos requerido. No se generó índice."
                .to_string(),
        );
        st.indice_generado = false;
    } else {
        match generar_indice(&resumenes, archivo_indice) {
            Ok(_) => {
                st.mensaje_final = Some(format!(
                    "¡Proceso finalizado! Índice maestro guardado en '{}'.",
                    archivo_indice
                ));
                st.indice_generado = true;
            }
            Err(e) => {
                st.mensaje_final = Some(format!("Error al generar el índice maestro: {}", e));
                st.indice_generado = false;
            }
        }
    }
    ctx.request_repaint();
}
