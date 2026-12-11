pub mod probe;
pub mod privacidad;
pub mod extras;
pub mod portadas;
pub mod stats;

use crate::cache::{CacheVideos, EntradaCache};
use crate::models::{EstadoCompartido, ObjetivoEscaneo, ResumenDisco, VideoInfo};
use crate::web::{generar_html_disco, generar_indice};
use eframe::egui;
use probe::obtener_metadatos_multimedia;
use rayon::prelude::*;
use stats::{calcular_estadisticas, construir_items_busqueda};
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use walkdir::{DirEntry, WalkDir};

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

/// Tipos de archivo a catalogar (bits): 1 = videos, 2 = musica, 4 = documentos / comics. Lo fija la interfaz.
pub static TIPOS_ESCANEO: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(1);

pub fn es_musica(path: &Path) -> bool {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .map(|e| {
            matches!(
                e.as_str(),
                "mp3" | "flac" | "m4a" | "m4b" | "aac" | "ogg" | "oga" | "opus" | "wav" | "wma"
                    | "ape" | "alac" | "aiff" | "aif" | "wv" | "mpc" | "dsf" | "dff" | "mka"
            )
        })
        .unwrap_or(false)
}

pub fn es_documento(path: &Path) -> bool {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .map(|e| {
            matches!(
                e.as_str(),
                "pdf" | "epub" | "mobi" | "azw" | "azw3" | "djvu" | "djv" | "cbz" | "cbr" | "cb7"
                    | "cbt" | "doc" | "docx" | "odt" | "rtf"
            )
        })
        .unwrap_or(false)
}

/// Decide si un archivo se cataloga segun la categoria de su carpeta:
/// Musica y Documentos solo catalogan su tipo (aunque la casilla global este desactivada);
/// las categorias de video siguen las casillas globales.
fn debe_catalogar_en(path: &Path, categorias: &[(PathBuf, String)]) -> bool {
    if !(es_video_valido(path) || es_musica(path) || es_documento(path)) {
        return false;
    }
    let (categoria, _) = categoria_de_ruta(&path.to_string_lossy(), categorias);
    match categoria.as_str() {
        "Musica" => es_musica(path),
        "Documentos" => es_documento(path),
        _ => es_archivo_a_catalogar(path),
    }
}

fn es_archivo_a_catalogar(path: &Path) -> bool {
    let tipos = TIPOS_ESCANEO.load(Ordering::Relaxed);
    (tipos & 1 != 0 && es_video_valido(path))
        || (tipos & 2 != 0 && es_musica(path))
        || (tipos & 4 != 0 && es_documento(path))
}

/// Categoria de una ruta segun las carpetas marcadas (ordenadas de la mas profunda a la mas general)
fn categoria_de_ruta(ruta: &str, categorias: &[(PathBuf, String)]) -> (String, String) {
    let p = Path::new(ruta);
    for (base, cat) in categorias {
        if p.starts_with(base) {
            return (cat.clone(), base.to_string_lossy().to_string());
        }
    }
    (String::new(), String::new())
}

pub fn es_video_valido(path: &Path) -> bool {
    let Some(ext) = path.extension() else {
        return false;
    };
    let ext_str = ext.to_string_lossy().to_lowercase();

    let conocido = matches!(
        ext_str.as_str(),
        // Habituales
        "avi" | "mp4" | "mkv" | "ogm"
            // Flash
            | "flv" | "f4v"
            // Apple, Microsoft y Real
            | "mov" | "qt" | "wmv" | "asf" | "rm" | "rmvb"
            // MPEG y derivados
            | "mpg" | "mpeg" | "mpe" | "m1v" | "m2v" | "m4v" | "vob"
            // Transport stream y camaras
            | "ts" | "mts" | "m2ts"
            // Web, movil y otros
            | "webm" | "ogv" | "3gp" | "3g2" | "divx" | "mxf" | "dv"
    );
    if !conocido {
        return false;
    }

    match ext_str.as_str() {
        // .ts tambien es TypeScript: se exige un tamano minimo razonable para un video
        "ts" => path.metadata().map(|m| m.len() >= 1_000_000).unwrap_or(false),
        // Los VOB de una carpeta de DVD (VIDEO_TS) son fragmentos, no se listan
        "vob" => !path.components().any(|c| {
            c.as_os_str()
                .to_string_lossy()
                .eq_ignore_ascii_case("video_ts")
        }),
        _ => true,
    }
}

/// Hilos para analizar videos (0 = automatico: todos los nucleos logicos). Lo fija la interfaz.
pub static HILOS_ESCANEO: AtomicUsize = AtomicUsize::new(4);

pub fn ejecutar_escaneo(
    objetivos: Vec<ObjetivoEscaneo>,
    minimo_videos: usize,
    modo_php: bool,
    estado: Arc<Mutex<EstadoCompartido>>,
    ctx: egui::Context,
) {
    let hilos = HILOS_ESCANEO.load(Ordering::Relaxed);
    match rayon::ThreadPoolBuilder::new().num_threads(hilos).build() {
        Ok(pool) => pool.install(move || {
            ejecutar_escaneo_interno(objetivos, minimo_videos, modo_php, estado, ctx)
        }),
        Err(_) => ejecutar_escaneo_interno(objetivos, minimo_videos, modo_php, estado, ctx),
    }
}

fn ejecutar_escaneo_interno(
    objetivos: Vec<ObjetivoEscaneo>,
    minimo_videos: usize,
    modo_php: bool,
    estado: Arc<Mutex<EstadoCompartido>>,
    ctx: egui::Context,
) {
    let archivo_indice = if modo_php {
        "index.php"
    } else {
        "index_videos.html"
    };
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
    let mut avisos_privacidad: Vec<(String, Vec<privacidad::AvisoPrivacidad>)> =
        Vec::new();
    let mut novedades_para_historial: Vec<crate::web::novedades_page::NovedadRegistrada> =
        Vec::new();
    let mut total_nuevos = 0_usize;

    for (idx, obj) in objetivos.iter().enumerate() {
        {
            let mut st = estado.lock().unwrap();
            st.progresos[idx].estado = "Buscando archivos de vídeo...".to_string();
        }
        ctx.request_repaint();

        let mut rutas_videos: Vec<PathBuf> = Vec::new();
        let mut subs_por_dir: std::collections::HashMap<PathBuf, Vec<String>> =
            std::collections::HashMap::new();
        let walker = WalkDir::new(&obj.ruta)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| debe_entrar_en_carpeta(e, &obj.carpetas_excluidas));

        for entry in walker.filter_map(|e| e.ok()) {
            let path = entry.path();
            if extras::es_subtitulo(path) && entry.file_type().is_file() {
                extras::registrar_subtitulo(&mut subs_por_dir, path);
                continue;
            }
            if path.is_file() && debe_catalogar_en(path, &obj.categorias) {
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
        let mut videos_encontrados: Vec<VideoInfo> = rutas_videos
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

                if !es_video_valido(path) {
                    let procesados = contador.fetch_add(1, Ordering::Relaxed) + 1;
                    if procesados % 200 == 0 || procesados == total {
                        let mut st = estado.lock().unwrap();
                        st.progresos[idx].actual = procesados;
                        st.progresos[idx].estado = format!("Listando: {}", nombre);
                        ctx.request_repaint();
                    }
                    return VideoInfo {
                        ruta,
                        nombre,
                        extension,
                        resolucion: "-".to_string(),
                        tamano_mb,
                        audios: "-".to_string(),
                        canales: "-".to_string(),
                        categoria: (if es_musica(path) { "Musica" } else { "Documentos" })
                            .to_string(),
                        ..Default::default()
                    };
                }

                let datos_video = if let Some(entry) = cache.entradas.get(&ruta) {
                    if entry.tamano_bytes == tamano_bytes
                        && entry.modificado_seg == modificado_seg
                        && !entry.audios.is_empty()
                        && !entry.canales.is_empty()
                        && !crate::cache::requiere_reanalisis(entry)
                    {
                        desde_cache.fetch_add(1, Ordering::Relaxed);
                        Some((
                            entry.resolucion.clone(),
                            entry.pixeles_totales,
                            entry.ancho,
                            entry.alto,
                            entry.audios.clone(),
                            entry.canales.clone(),
                        ))
                    } else {
                        None
                    }
                } else {
                    None
                };

                let era_conocido = cache
                    .entradas
                    .get(&ruta)
                    .map(|e| {
                        e.tamano_bytes == tamano_bytes
                            && e.modificado_seg == modificado_seg
                            && !e.audios.is_empty()
                            && !e.canales.is_empty()
                    })
                    .unwrap_or(false);
                let (resolucion, pixeles_totales, ancho, alto, mut audios, canales, es_nuevo) =
                    match datos_video {
                        Some(cached) => (
                            cached.0, cached.1, cached.2, cached.3, cached.4, cached.5, false,
                        ),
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
                                        canales: analizado.5.clone(),
                                        version: crate::cache::VERSION_CACHE,
                                    },
                                ));
                            }
                            (
                                analizado.0,
                                analizado.1,
                                analizado.2,
                                analizado.3,
                                analizado.4,
                                analizado.5,
                                !era_conocido,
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
                                    canales: canales.clone(),
                                    version: crate::cache::VERSION_CACHE,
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
                    canales,
                    es_nuevo,
                    codec: String::new(),
                    subtitulos: String::new(),
                    ..Default::default()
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

        if extras::completar_extras(
            &mut videos_encontrados,
            &mut cache,
            &subs_por_dir,
            &estado,
            idx,
            &ctx,
        ) {
            hubo_nuevos_en_cache = true;
            cache.guardar();
        }

        portadas::completar_portadas(&mut videos_encontrados, &estado, idx, &ctx);

        let avisos_disco = privacidad::detectar(&videos_encontrados);
        if !avisos_disco.is_empty() {
            avisos_privacidad.push((obj.titulo.clone(), avisos_disco));
        }

        let num_cacheados = desde_cache.load(Ordering::Relaxed);
        for v in videos_encontrados.iter_mut() {
            if v.categoria == "Musica" || v.categoria == "Documentos" {
                continue;
            }
            let (cat, raiz) = categoria_de_ruta(&v.ruta, &obj.categorias);
            v.categoria = cat;
            v.raiz_categoria = raiz;
        }
        let total_musica = videos_encontrados
            .iter()
            .filter(|v| v.categoria == "Musica")
            .count();
        let total_documentos = videos_encontrados
            .iter()
            .filter(|v| v.categoria == "Documentos")
            .count();
        let total_solo_videos = videos_encontrados.len() - total_musica - total_documentos;
        let tamano_total_mb: f64 = videos_encontrados.iter().map(|v| v.tamano_mb).sum();
        let stats = calcular_estadisticas(&videos_encontrados);
        let ext_salida = if modo_php { "php" } else { "html" };
        let archivo_html = format!("reporte_{}.{}", obj.id_limpio, ext_salida);

        let novedades: Vec<VideoInfo> = if cache_estaba_vacia {
            Vec::new()
        } else {
            videos_encontrados
                .iter()
                .filter(|v| v.es_nuevo)
                .cloned()
                .collect()
        };

        let num_novedades = novedades.len();
        total_nuevos += num_novedades;

        novedades_para_historial.extend(crate::web::novedades_page::convertir(&obj.titulo, &novedades));
        let (nuevos_otros, cambio_conocidos) =
            cache.detectar_nuevos_otros(&obj.id_limpio, &videos_encontrados);
        if cambio_conocidos {
            hubo_nuevos_en_cache = true;
        }
        novedades_para_historial.extend(crate::web::novedades_page::convertir_otros(
            &obj.titulo,
            &nuevos_otros,
        ));
        let items_busqueda = construir_items_busqueda(&videos_encontrados, obj.es_peliculas);

        let resumen = ResumenDisco {
            id_disco: obj.id_limpio.clone(),
            letra_limpia: obj.titulo.clone(),
            etiqueta: obj.etiqueta.clone(),
            archivo_html: archivo_html.clone(),
            total_videos: total_solo_videos,
            total_musica,
            total_documentos,
            tamano_total_mb,
            stats,
            novedades,
            es_primer_escaneo: cache_estaba_vacia,
            conectado: true,
            fecha_escaneo: "Actualizado hoy".to_string(),
            items_busqueda,
            es_peliculas: obj.es_peliculas,
        };

        let estado_final =
            match generar_html_disco(&resumen, &videos_encontrados, archivo_indice, modo_php) {
                Ok(_) => {
                    algun_escaneo_exitoso = true;
                    historial.insert(obj.id_limpio.clone(), resumen.clone());
                    format!(
                        "Completado: {} vídeos ({} de caché, {} nuevos) -> {}",
                        resumen.total_videos, num_cacheados, num_novedades, archivo_html
                    )
                }
                Err(e) => format!("Error al guardar reporte: {}", e),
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

    crate::web::novedades_page::registrar_y_generar(novedades_para_historial, archivo_indice);
    let total_avisos = privacidad::guardar_avisos(&avisos_privacidad);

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
        match generar_indice(&todos_los_discos, archivo_indice, modo_php) {
            Ok(_) => {
                let texto_nuevos = if cache_estaba_vacia {
                    "Primer escaneo: no hay novedades que mostrar.".to_string()
                } else {
                    format!("V\u{ED}deos nuevos encontrados: {}.", total_nuevos)
                };
                st.mensaje_final = Some(format!(
                    "\u{A1}Proceso finalizado! {} \u{CD}ndice maestro guardado en '{}'.",
                    texto_nuevos, archivo_indice
                ));
                st.indice_generado = true;
            }
            Err(e) => {
                st.mensaje_final = Some(format!("Error al generar el índice maestro: {}", e));
                st.indice_generado = false;
            }
        }
    }
    if total_avisos > 0 {
        if let Some(mensaje) = st.mensaje_final.as_mut() {
            mensaje.push_str(&format!(
                " \u{26A0} {} documentos posiblemente privados (ver avisos_privacidad.txt).",
                total_avisos
            ));
        }
    }
    ctx.request_repaint();
}
