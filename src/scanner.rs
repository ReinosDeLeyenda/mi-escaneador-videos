use crate::cache::{CacheVideos, EntradaCache};
use crate::models::{
    EstadisticasGraficos, EstadoCompartido, ItemBuscadorGlobal, ObjetivoEscaneo, ResumenDisco,
    VideoInfo,
};
use crate::web::disco_page::formatear_tamano;
use crate::web::grouper::{agrupar_videos, etiqueta_calidad, ElementoTabla};
use crate::web::{generar_html_disco, generar_indice};
use eframe::egui;
use rayon::prelude::*;
use std::collections::{BTreeSet, HashSet};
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

fn parsear_salida_ffprobe(texto: &str) -> Option<(String, u64, u64, u64, String)> {
    let mut resolucion = String::new();
    let mut pixeles = 0_u64;
    let mut ancho = 0_u64;
    let mut alto = 0_u64;
    let mut video_encontrado = false;
    let mut lista_audios: Vec<String> = Vec::new();

    for linea in texto.lines() {
        let partes: Vec<&str> = linea.trim().split('|').collect();
        if partes.is_empty() {
            continue;
        }
        match partes[0] {
            "video" if !video_encontrado => {
                if partes.len() >= 3 {
                    if let (Ok(w), Ok(h)) = (partes[1].parse::<u64>(), partes[2].parse::<u64>()) {
                        if w > 0 && h > 0 {
                            resolucion = format!("{}x{}", w, h);
                            pixeles = w * h;
                            ancho = w;
                            alto = h;
                            video_encontrado = true;
                        }
                    }
                }
            }
            "audio" => {
                let lang_raw = partes.get(1).copied().unwrap_or("");
                let title_raw = partes.get(2).copied().unwrap_or("");
                let mut idioma = crate::lang_detector::normalizar_codigo_idioma(lang_raw);
                if idioma == "Sin idioma" {
                    if let Some(desde_titulo) =
                        crate::lang_detector::deducir_desde_titulo_pista(title_raw)
                    {
                        idioma = desde_titulo;
                    }
                }
                lista_audios.push(idioma);
            }
            _ => {}
        }
    }

    if video_encontrado || !lista_audios.is_empty() {
        let res_final = if video_encontrado {
            resolucion
        } else {
            "Sin pista de vídeo".to_string()
        };
        let audios_texto = if lista_audios.is_empty() {
            "Sin audio".to_string()
        } else {
            lista_audios.join(" / ")
        };
        return Some((res_final, pixeles, ancho, alto, audios_texto));
    }

    None
}

pub fn obtener_metadatos_multimedia(path: &Path) -> (String, u64, u64, u64, String) {
    let salida = Command::new("ffprobe.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-v",
            "quiet",
            "-err_detect",
            "ignore_err",
            "-show_entries",
            "stream=codec_type,width,height:stream_tags=language,title",
            "-of",
            "csv=p=0:s=|",
        ])
        .arg(path)
        .output();

    if let Ok(out) = &salida {
        let texto = String::from_utf8_lossy(&out.stdout);
        if let Some(datos) = parsear_salida_ffprobe(&texto) {
            return datos;
        }
    }

    let salida_rescate = Command::new("ffprobe.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-v",
            "error",
            "-err_detect",
            "ignore_err",
            "-fflags",
            "+genpts+igndts+discardcorrupt",
            "-analyzeduration",
            "100M",
            "-probesize",
            "100M",
            "-show_entries",
            "stream=codec_type,width,height:stream_tags=language,title",
            "-of",
            "csv=p=0:s=|",
        ])
        .arg(path)
        .output();

    match salida_rescate {
        Ok(out) => {
            let texto = String::from_utf8_lossy(&out.stdout);
            if let Some(datos) = parsear_salida_ffprobe(&texto) {
                return datos;
            }

            let err_msg = String::from_utf8_lossy(&out.stderr);
            let motivo = err_msg
                .lines()
                .next()
                .unwrap_or("Archivo dañado o ilegible")
                .trim();
            let resumen_err = if motivo.is_empty() {
                "Archivo dañado o ilegible".to_string()
            } else {
                format!("Error: {}", motivo.chars().take(45).collect::<String>())
            };

            (resumen_err, 0, 0, 0, "-".to_string())
        }
        Err(_) => (
            "Error / Sin ffprobe".to_string(),
            0,
            0,
            0,
            "-".to_string(),
        ),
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

        let mut idiomas_unicos = BTreeSet::new();
        for a in v.audios.split(" / ") {
            let limpio = a.trim();
            if !limpio.is_empty() && limpio != "-" && limpio != "Sin audio" {
                idiomas_unicos.insert(limpio.to_string());
            }
        }
        for lang in idiomas_unicos {
            *stats.idiomas.entry(lang).or_insert(0) += 1;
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
    let mut historial = crate::config::cargar_historial_discos();

    for item in historial.values_mut() {
        item.conectado = false;
        item.novedades.clear();
        item.es_primer_escaneo = false;
    }

    let mut cache = CacheVideos::cargar();
    let cache_estaba_vacia = cache.entradas.is_empty();
    let mut hubo_nuevos_en_cache = false;
    let mut algun_escaneo_exitoso = false;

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
                if rutas_videos.len() % 50 == 0 {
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
            st.progresos[idx].estado = "Comprobando caché y analizando pistas...".to_string();
        }
        ctx.request_repaint();

        let contador = AtomicUsize::new(0);
        let desde_cache = AtomicUsize::new(0);
        let nuevas_entradas: Mutex<Vec<(String, EntradaCache)>> = Mutex::new(Vec::new());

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
                let (tamano_bytes, modificado_seg) = CacheVideos::obtener_metadatos_archivo(path);
                let tamano_mb = tamano_bytes as f64 / (1024.0 * 1024.0);

                let datos_video = if let Some(entry) = cache.entradas.get(&ruta) {
                    if entry.tamano_bytes == tamano_bytes
                        && entry.modificado_seg == modificado_seg
                        && !entry.audios.is_empty()
                    {
                        desde_cache.fetch_add(1, Ordering::Relaxed);
                        Some((
                            entry.resolucion.clone(),
                            entry.pixeles_totales,
                            entry.ancho,
                            entry.alto,
                            entry.audios.clone(),
                        ))
                    } else {
                        None
                    }
                } else {
                    None
                };

                let (resolucion, pixeles_totales, ancho, alto, mut audios, es_nuevo) =
                    match datos_video {
                        Some(cached) => (cached.0, cached.1, cached.2, cached.3, cached.4, false),
                        None => {
                            let analizado = obtener_metadatos_multimedia(path);
                            if analizado.2 > 0 && analizado.3 > 0 {
                                nuevas_entradas.lock().unwrap().push((
                                    ruta.clone(),
                                    EntradaCache {
                                        tamano_bytes,
                                        modificado_seg,
                                        resolucion: analizado.0.clone(),
                                        pixeles_totales: analizado.1,
                                        ancho: analizado.2,
                                        alto: analizado.3,
                                        audios: analizado.4.clone(),
                                    },
                                ));
                            }
                            (
                                analizado.0,
                                analizado.1,
                                analizado.2,
                                analizado.3,
                                analizado.4,
                                true,
                            )
                        }
                    };

                if audios.contains("Sin idioma") {
                    let pistas: Vec<&str> = audios.split(" / ").collect();
                    let num_sin = pistas.iter().filter(|&&p| p == "Sin idioma").count();
                    if let Some(deducido) = crate::lang_detector::deducir_idiomas_por_ruta(
                        &ruta,
                        &obj.etiqueta,
                        obj.es_peliculas,
                        num_sin,
                    ) {
                        let mut finales: BTreeSet<String> = BTreeSet::new();
                        for p in &pistas {
                            if *p != "Sin idioma" {
                                finales.insert(p.to_string());
                            }
                        }
                        for d in deducido.split(" / ") {
                            finales.insert(d.to_string());
                        }
                        audios = finales.into_iter().collect::<Vec<_>>().join(" / ");

                        if ancho > 0 && alto > 0 {
                            nuevas_entradas.lock().unwrap().push((
                                ruta.clone(),
                                EntradaCache {
                                    tamano_bytes,
                                    modificado_seg,
                                    resolucion: resolucion.clone(),
                                    pixeles_totales,
                                    ancho,
                                    alto,
                                    audios: audios.clone(),
                                },
                            ));
                        }
                    }
                }

                let procesados = contador.fetch_add(1, Ordering::Relaxed) + 1;
                if procesados % 20 == 0 || procesados == total {
                    let mut st = estado.lock().unwrap();
                    st.progresos[idx].actual = procesados;
                    st.progresos[idx].estado = format!("Procesando: {}", nombre);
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
                    audios,
                    es_nuevo,
                }
            })
            .collect();
        let lista_nuevos = nuevas_entradas.into_inner().unwrap();
        let num_nuevos = lista_nuevos.len();
        if num_nuevos > 0 {
            hubo_nuevos_en_cache = true;
            for (k, v) in lista_nuevos {
                cache.entradas.insert(k, v);
            }
        }

        let num_cacheados = desde_cache.load(Ordering::Relaxed);
        let tamano_total_mb: f64 = videos_encontrados.iter().map(|v| v.tamano_mb).sum();
        let stats = calcular_estadisticas(&videos_encontrados);
        let archivo_html = format!("reporte_{}.html", obj.id_limpio);

        let novedades: Vec<VideoInfo> = if cache_estaba_vacia {
            Vec::new()
        } else {
            videos_encontrados
                .iter()
                .filter(|v| v.es_nuevo)
                .cloned()
                .collect()
        };

        let elementos_agrupados = agrupar_videos(&videos_encontrados, obj.es_peliculas);
        let mut items_busqueda = Vec::with_capacity(elementos_agrupados.len());

        for elem in elementos_agrupados {
            match elem {
                ElementoTabla::VideoSuelto(v) => {
                    items_busqueda.push(ItemBuscadorGlobal {
                        titulo: v.nombre.clone(),
                        detalle: "Película / Archivo".to_string(),
                        formato: v.extension.to_uppercase(),
                        calidad: format!(
                            "{} ({})",
                            v.resolucion,
                            etiqueta_calidad(v.ancho, v.alto)
                        ),
                        audios: v.audios.clone(),
                        tamano: formatear_tamano(v.tamano_mb),
                        ruta: v.ruta.clone(),
                    });
                }
                ElementoTabla::SerieAgrupada {
                    nombre_serie,
                    ruta_carpeta,
                    episodios,
                } => {
                    let mut cals = BTreeSet::new();
                    let mut fmts = BTreeSet::new();
                    let mut auds = BTreeSet::new();
                    let mut mb_tot = 0.0;
                    for ep in &episodios {
                        cals.insert(etiqueta_calidad(ep.ancho, ep.alto));
                        fmts.insert(ep.extension.to_uppercase());
                        for a in ep.audios.split(" / ") {
                            auds.insert(a.to_string());
                        }
                        mb_tot += ep.tamano_mb;
                    }
                    let unidad = if obj.es_peliculas { "pelis" } else { "episodios" };
                    items_busqueda.push(ItemBuscadorGlobal {
                        titulo: format!("📁 {}", nombre_serie),
                        detalle: format!("{} {}", episodios.len(), unidad),
                        formato: fmts.into_iter().collect::<Vec<_>>().join(" / "),
                        calidad: cals.into_iter().collect::<Vec<_>>().join(" / "),
                        audios: auds.into_iter().collect::<Vec<_>>().join(" / "),
                        tamano: formatear_tamano(mb_tot),
                        ruta: ruta_carpeta,
                    });
                }
            }
        }

        let resumen = ResumenDisco {
            id_disco: obj.id_limpio.clone(),
            letra_limpia: obj.titulo.clone(),
            etiqueta: obj.etiqueta.clone(),
            archivo_html: archivo_html.clone(),
            total_videos: videos_encontrados.len(),
            tamano_total_mb,
            stats,
            novedades,
            es_primer_escaneo: cache_estaba_vacia,
            conectado: true,
            fecha_escaneo: "Actualizado hoy".to_string(),
            items_busqueda,
            es_peliculas: obj.es_peliculas,
        };

        let estado_final = match generar_html_disco(&resumen, &videos_encontrados, archivo_indice) {
            Ok(_) => {
                algun_escaneo_exitoso = true;
                historial.insert(obj.id_limpio.clone(), resumen.clone());
                format!(
                    "Completado: {} vídeos ({} de caché, {} nuevos) -> {}",
                    resumen.total_videos, num_cacheados, num_nuevos, archivo_html
                )
            }
            Err(e) => format!("Error al guardar HTML: {}", e),
        };

        {
            let mut st = estado.lock().unwrap();
            st.progresos[idx].actual = total;
            st.progresos[idx].estado = estado_final;
            st.progresos[idx].terminado = true;
        }
        ctx.request_repaint();
    }

    if hubo_nuevos_en_cache {
        cache.guardar();
    }

    let mut todos_los_discos: Vec<ResumenDisco> = historial.values().cloned().collect();
    todos_los_discos.sort_by(|a, b| {
        b.conectado
            .cmp(&a.conectado)
            .then_with(|| a.letra_limpia.to_lowercase().cmp(&b.letra_limpia.to_lowercase()))
    });

    if algun_escaneo_exitoso {
        crate::config::guardar_historial_discos(&historial);
    }

    let mut st = estado.lock().unwrap();
    st.en_ejecucion = false;
    if todos_los_discos.is_empty() {
        st.mensaje_final = Some(
            "Ningún disco alcanzó el mínimo de vídeos requerido. No se generó índice."
                .to_string(),
        );
        st.indice_generado = false;
    } else {
        match generar_indice(&todos_los_discos, archivo_indice) {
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
