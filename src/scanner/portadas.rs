use crate::cache::CacheVideos;
use crate::models::{EstadoCompartido, VideoInfo};
use eframe::egui;
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{BufReader, Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const ANCHO_MAX: u32 = 160;
const ALTO_MAX: u32 = 240;
const MAX_BYTES_IMAGEN: u64 = 40 * 1024 * 1024;
const EXT_IMAGEN: [&str; 6] = ["jpg", "jpeg", "png", "webp", "gif", "bmp"];
const NOMBRES_PREFERIDOS: [&str; 8] = [
    "cover", "folder", "front", "album", "albumart", "artwork", "portada", "thumb",
];

pub(crate) fn dir_portadas() -> PathBuf {
    crate::web::ruta_web("portadas")
}

pub(crate) fn hash_texto(texto: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in texto.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn es_imagen(nombre: &str) -> bool {
    let n = nombre.to_lowercase();
    match n.rsplit_once('.') {
        Some((_, ext)) => EXT_IMAGEN.contains(&ext),
        None => false,
    }
}

fn es_carpeta_disco(nombre: &str) -> bool {
    let n = nombre.trim().to_lowercase();
    (n.starts_with("cd") || n.starts_with("disc")) && n.chars().any(|c| c.is_ascii_digit())
}

fn nombre_miniatura(origen: &Path, tamano: u64, modificado: u64) -> String {
    let clave = format!(
        "{}|{}|{}",
        origen.to_string_lossy().to_lowercase(),
        tamano,
        modificado
    );
    format!("{:016x}.jpg", hash_texto(&clave))
}

/// Reduce la imagen a una miniatura JPEG y la guarda
pub(crate) fn guardar_miniatura(bytes: &[u8], destino: &Path) -> bool {
    let Ok(imagen) = image::load_from_memory(bytes) else {
        return false;
    };
    let mini = image::DynamicImage::ImageRgb8(imagen.thumbnail(ANCHO_MAX, ALTO_MAX).to_rgb8());
    let mut salida = Cursor::new(Vec::new());
    if mini
        .write_to(&mut salida, image::ImageFormat::Jpeg)
        .is_err()
    {
        return false;
    }
    fs::write(destino, salida.into_inner()).is_ok()
}

/// Imagen de portada dentro de un ZIP (cbz, cbr que en realidad es zip, epub)
fn extraer_de_zip(path: &Path) -> Option<Vec<u8>> {
    let archivo = fs::File::open(path).ok()?;
    let mut zip = zip::ZipArchive::new(BufReader::new(archivo)).ok()?;

    let mut candidatas: Vec<(String, usize)> = Vec::new();
    for i in 0..zip.len() {
        let Ok(entrada) = zip.by_index(i) else {
            continue;
        };
        if !entrada.is_file() || entrada.size() > MAX_BYTES_IMAGEN {
            continue;
        }
        let nombre = entrada.name().replace('\\', "/");
        let minus = nombre.to_lowercase();
        let solo_nombre = nombre.rsplit('/').next().unwrap_or("");
        if minus.starts_with("__macosx/") || solo_nombre.starts_with('.') || !es_imagen(&nombre) {
            continue;
        }
        candidatas.push((nombre, i));
    }
    if candidatas.is_empty() {
        return None;
    }

    candidatas.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    let preferida = candidatas.iter().find(|(n, _)| {
        let stem = n.rsplit('/').next().unwrap_or("").to_lowercase();
        stem.contains("cover") || stem.contains("portada") || stem.starts_with("front")
    });
    let (_, indice) = preferida.unwrap_or(&candidatas[0]);

    let mut entrada = zip.by_index(*indice).ok()?;
    let mut bytes = Vec::new();
    entrada
        .by_ref()
        .take(MAX_BYTES_IMAGEN)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(bytes)
}

fn portada_de_zip(path: &Path, destino_dir: &Path) -> String {
    let (tamano, modificado) = CacheVideos::obtener_metadatos_archivo(path);
    let nombre = nombre_miniatura(path, tamano, modificado);
    let destino = destino_dir.join(&nombre);
    if !destino.exists() {
        let Some(bytes) = extraer_de_zip(path) else {
            return String::new();
        };
        if !guardar_miniatura(&bytes, &destino) {
            return String::new();
        }
    }
    format!("portadas/{}", nombre)
}

fn buscar_imagen_carpeta(dir: &Path) -> Option<PathBuf> {
    let mut imagenes: Vec<PathBuf> = fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| !n.starts_with('.') && es_imagen(n))
                    .unwrap_or(false)
        })
        .collect();
    if imagenes.is_empty() {
        return None;
    }
    imagenes.sort_by_key(|p| {
        p.file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    });

    for preferido in NOMBRES_PREFERIDOS {
        if let Some(p) = imagenes.iter().find(|p| {
            p.file_stem()
                .and_then(|s| s.to_str())
                .map(|s| s.to_lowercase().starts_with(preferido))
                .unwrap_or(false)
        }) {
            return Some(p.clone());
        }
    }
    imagenes.into_iter().next()
}

fn portada_de_carpeta(dir: &Path, destino_dir: &Path) -> String {
    let mut candidata = buscar_imagen_carpeta(dir);
    if candidata.is_none() {
        let es_cd = dir
            .file_name()
            .and_then(|n| n.to_str())
            .map(es_carpeta_disco)
            .unwrap_or(false);
        if es_cd {
            if let Some(padre) = dir.parent() {
                candidata = buscar_imagen_carpeta(padre);
            }
        }
    }
    let Some(imagen) = candidata else {
        return String::new();
    };

    let (tamano, modificado) = CacheVideos::obtener_metadatos_archivo(&imagen);
    let nombre = nombre_miniatura(&imagen, tamano, modificado);
    let destino = destino_dir.join(&nombre);
    if !destino.exists() {
        if tamano > MAX_BYTES_IMAGEN {
            return String::new();
        }
        let Ok(bytes) = fs::read(&imagen) else {
            return String::new();
        };
        if !guardar_miniatura(&bytes, &destino) {
            return String::new();
        }
    }
    format!("portadas/{}", nombre)
}

/// Carpetas cuyo nombre contiene alguna de estas palabras se consideran de comics
const PALABRAS_COMIC: [&str; 5] = ["comic", "c\u{F3}mic", "manga", "historiet", "tebeo"];

/// Los PDF y EPUB solo reciben portada si estan dentro de una carpeta de comics
fn carpeta_de_comics(ruta: &str) -> bool {
    Path::new(ruta)
        .parent()
        .map(|p| {
            p.components().any(|c| {
                let nombre = c.as_os_str().to_string_lossy().to_lowercase();
                PALABRAS_COMIC.iter().any(|k| nombre.contains(k))
            })
        })
        .unwrap_or(false)
}

fn guardar_dyn(imagen: image::DynamicImage, destino: &Path) -> bool {
    let mini = image::DynamicImage::ImageRgb8(imagen.thumbnail(ANCHO_MAX, ALTO_MAX).to_rgb8());
    let mut salida = Cursor::new(Vec::new());
    if mini
        .write_to(&mut salida, image::ImageFormat::Jpeg)
        .is_err()
    {
        return false;
    }
    fs::write(destino, salida.into_inner()).is_ok()
}

/// pdfium.dll junto al ejecutable (o en la carpeta de trabajo, o del sistema)
fn enlazar_pdfium() -> Option<pdfium_render::prelude::Pdfium> {
    use pdfium_render::prelude::*;

    let enlace = match Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path("./")) {
        Ok(b) => Ok(b),
        Err(_) => match std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        {
            Some(dir) => Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(&dir)),
            None => Pdfium::bind_to_system_library(),
        },
    }
    .or_else(|_| Pdfium::bind_to_system_library())
    .ok()?;
    Some(Pdfium::new(enlace))
}

/// Dibuja la primera pagina de un PDF y guarda su miniatura
fn render_primera_pagina(
    pdfium: &pdfium_render::prelude::Pdfium,
    path: &Path,
    destino: &Path,
) -> bool {
    use pdfium_render::prelude::*;

    let Ok(documento) = pdfium.load_pdf_from_file(path, None) else {
        return false;
    };
    let paginas = documento.pages();
    let Ok(pagina) = paginas.get(0) else {
        return false;
    };
    let config = PdfRenderConfig::new()
        .set_target_width((ANCHO_MAX * 2) as i32)
        .set_maximum_height((ALTO_MAX * 2) as i32)
        .set_format(PdfBitmapFormat::BGRA);
    let Ok(bitmap) = pagina.render_with_config(&config) else {
        return false;
    };

    let ancho = bitmap.width() as u32;
    let alto = bitmap.height() as u32;
    let crudo = bitmap.as_raw_bytes();
    let crudo: &[u8] = crudo.as_ref();
    if ancho == 0 || alto == 0 || crudo.len() < (ancho as usize) * (alto as usize) * 4 {
        return false;
    }

    let mut rgb = image::RgbImage::new(ancho, alto);
    for (i, px) in rgb.pixels_mut().enumerate() {
        let o = i * 4;
        *px = image::Rgb([crudo[o + 2], crudo[o + 1], crudo[o]]);
    }
    guardar_dyn(image::DynamicImage::ImageRgb8(rgb), destino)
}

/// Rellena la portada de los cbz/cbr/epub y de la musica (una vez por carpeta)
pub fn completar_portadas(
    videos: &mut [VideoInfo],
    estado: &Arc<Mutex<EstadoCompartido>>,
    idx: usize,
    ctx: &egui::Context,
) {
    let mut tareas_zip: Vec<usize> = Vec::new();
    let mut tareas_pdf: Vec<usize> = Vec::new();
    let mut dirs_musica: HashSet<PathBuf> = HashSet::new();
    for (i, v) in videos.iter().enumerate() {
        match v.categoria.as_str() {
            "Documentos" => {
                let ext = v.extension.to_lowercase();
                let en_comics = carpeta_de_comics(&v.ruta);
                if matches!(ext.as_str(), "cbz" | "cbr" | "epub") {
                    tareas_zip.push(i);
                } else if ext == "pdf"
                    && en_comics
                    && crate::scanner::metadatos::PORTADAS_PDF.load(Ordering::Relaxed)
                {
                    tareas_pdf.push(i);
                }
            }
            "Musica" => {
                if let Some(dir) = Path::new(&v.ruta).parent() {
                    dirs_musica.insert(dir.to_path_buf());
                }
            }
            _ => {}
        }
    }
    if tareas_zip.is_empty() && tareas_pdf.is_empty() && dirs_musica.is_empty() {
        return;
    }

    let destino = dir_portadas();
    let _ = fs::create_dir_all(&destino);
    let total = tareas_zip.len() + tareas_pdf.len() + dirs_musica.len();

    if let Ok(mut st) = estado.lock() {
        st.progresos[idx].actual = 0;
        st.progresos[idx].total = total;
        st.progresos[idx].estado = format!("Generando portadas (0/{})...", total);
    }
    ctx.request_repaint();

    let contador = AtomicUsize::new(0);
    let reportar = |n: usize| {
        if n % 25 == 0 || n == total {
            if let Ok(mut st) = estado.lock() {
                st.progresos[idx].actual = n;
                st.progresos[idx].total = total;
                st.progresos[idx].estado = format!("Generando portadas ({}/{})...", n, total);
            }
            ctx.request_repaint();
        }
    };

    let vistas: &[VideoInfo] = &*videos;
    let portadas_zip: Vec<(usize, String)> = tareas_zip
        .par_iter()
        .map(|&i| {
            let p = portada_de_zip(Path::new(&vistas[i].ruta), &destino);
            reportar(contador.fetch_add(1, Ordering::Relaxed) + 1);
            (i, p)
        })
        .collect();

    let mut portadas_pdf: Vec<(usize, String)> = Vec::new();
    if !tareas_pdf.is_empty() {
        match enlazar_pdfium() {
            Some(pdfium) => {
                for &i in &tareas_pdf {
                    let ruta = Path::new(&vistas[i].ruta);
                    let (tamano, modificado) = CacheVideos::obtener_metadatos_archivo(ruta);
                    let nombre = nombre_miniatura(ruta, tamano, modificado);
                    let destino_jpg = destino.join(&nombre);
                    let ok = destino_jpg.exists() || render_primera_pagina(&pdfium, ruta, &destino_jpg);
                    portadas_pdf.push((
                        i,
                        if ok {
                            format!("portadas/{}", nombre)
                        } else {
                            String::new()
                        },
                    ));
                    reportar(contador.fetch_add(1, Ordering::Relaxed) + 1);
                }
            }
            None => {
                if let Ok(mut st) = estado.lock() {
                    st.progresos[idx].estado =
                        "PDF: falta pdfium.dll junto al .exe; se omiten sus portadas".to_string();
                }
                ctx.request_repaint();
                contador.fetch_add(tareas_pdf.len(), Ordering::Relaxed);
            }
        }
    }

    let mut archivos_audio: HashMap<PathBuf, Vec<PathBuf>> = HashMap::new();
    for v in vistas.iter() {
        if v.categoria == "Musica" {
            if let Some(dir) = Path::new(&v.ruta).parent() {
                archivos_audio
                    .entry(dir.to_path_buf())
                    .or_default()
                    .push(PathBuf::from(&v.ruta));
            }
        }
    }

    let dirs: Vec<PathBuf> = dirs_musica.into_iter().collect();
    let mut portadas_dir: HashMap<PathBuf, String> = dirs
        .par_iter()
        .map(|d| {
            let mut p = portada_de_carpeta(d, &destino);
            if p.is_empty() {
                p = crate::scanner::metadatos::portada_incrustada_dir(
                    d,
                    archivos_audio.get(d).map(|v| v.as_slice()).unwrap_or(&[]),
                    &destino,
                );
            }
            reportar(contador.fetch_add(1, Ordering::Relaxed) + 1);
            (d.clone(), p)
        })
        .collect();

    if crate::scanner::metadatos::PORTADAS_AUDIO_WEB.load(Ordering::Relaxed) {
        let pendientes: Vec<PathBuf> = dirs
            .iter()
            .filter(|d| portadas_dir.get(*d).map(|p| p.is_empty()).unwrap_or(true))
            .cloned()
            .collect();
        if !pendientes.is_empty() {
            let progreso = |n: usize, total_web: usize| {
                if n % 10 == 0 || n == total_web {
                    if let Ok(mut st) = estado.lock() {
                        st.progresos[idx].actual = n;
                        st.progresos[idx].total = total_web;
                        st.progresos[idx].estado =
                            format!("Buscando car\u{E1}tulas en internet ({}/{})...", n, total_web);
                    }
                    ctx.request_repaint();
                }
            };
            let encontradas = crate::scanner::metadatos::completar_caratulas_web(
                &pendientes,
                &archivos_audio,
                &destino,
                &progreso,
            );
            for (d, p) in encontradas {
                portadas_dir.insert(d, p);
            }
        }
    }
    for (i, p) in portadas_zip.into_iter().chain(portadas_pdf) {
        videos[i].portada = p;
    }
    for v in videos.iter_mut() {
        if v.categoria == "Musica" {
            if let Some(dir) = Path::new(&v.ruta).parent() {
                if let Some(p) = portadas_dir.get(dir) {
                    v.portada = p.clone();
                }
            }
        }
    }
}
