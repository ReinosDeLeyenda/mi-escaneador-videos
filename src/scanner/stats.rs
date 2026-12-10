use crate::models::{EstadisticasGraficos, ItemBuscadorGlobal, VideoInfo};
use crate::web::disco_page::formatear_tamano;
use crate::web::grouper::{agrupar_videos, etiqueta_calidad_video, ElementoTabla};
use std::collections::BTreeSet;

pub fn calcular_estadisticas(videos: &[VideoInfo]) -> EstadisticasGraficos {
    let mut stats = EstadisticasGraficos::default();
    for v in videos {
        if v.categoria == "Musica" || v.categoria == "Documentos" {
            continue;
        }
        match etiqueta_calidad_video(v) {
            "UHD (4K)" => stats.uhd += 1,
            "FHD (1080p)" => stats.fhd += 1,
            "HD (720p)" => stats.hd += 1,
            "SD (576p)" => stats.sd576 += 1,
            "SD (480p)" => stats.sd480 += 1,
            "SD (<480p)" => stats.sd_menos += 1,
            _ => stats.otras_calidades += 1,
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

        for ch in v.canales.split(" / ") {
            match ch.trim() {
                "Mono" => stats.mono += 1,
                "Stereo" => stats.stereo += 1,
                "5.1" => stats.surround_51 += 1,
                "2.1" => stats.dos_uno += 1,
                "7.1" => stats.siete_uno += 1,
                "Atmos" => stats.atmos += 1,
                "DTS:X" => stats.dtsx += 1,
                "Inmersivo" => stats.inmersivo += 1,
                "Otros" => stats.otros_canales += 1,
                _ => {}
            }
        }

        if !v.codec.is_empty() && v.codec != "Desconocido" {
            *stats.codecs.entry(v.codec.clone()).or_insert(0) += 1;
        }
        for s in v.subtitulos.split(" / ") {
            match s.trim() {
                "No" => stats.subs_no += 1,
                "Integrados" => stats.subs_integrados += 1,
                "Separados" => stats.subs_separados += 1,
                "Quemados" => stats.subs_quemados += 1,
                _ => {}
            }
        }
    }
    stats
}

pub fn construir_items_busqueda(
    videos: &[VideoInfo],
    es_peliculas: bool,
) -> Vec<ItemBuscadorGlobal> {
    let elementos_agrupados = agrupar_videos(videos, es_peliculas);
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
                        etiqueta_calidad_video(v)
                    ),
                    audios: v.audios.clone(),
                    canales: v.canales.clone(),
                    codec: v.codec.clone(),
                    subtitulos: v.subtitulos.clone(),
                    tamano: formatear_tamano(v.tamano_mb),
                    ruta: v.ruta.clone(),
                    episodios: Vec::new(),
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
                let mut chs = BTreeSet::new();
                let mut mb_tot = 0.0;
                let mut codecs_s: BTreeSet<String> = BTreeSet::new();
                let mut subs_s: BTreeSet<String> = BTreeSet::new();
                let mut eps_busqueda = Vec::with_capacity(episodios.len());

                for ep in &episodios {
                    let ep_cal = format!(
                        "{} ({})",
                        ep.resolucion,
                        etiqueta_calidad_video(ep)
                    );
                    cals.insert(etiqueta_calidad_video(ep));
                    fmts.insert(ep.extension.to_uppercase());
                    for a in ep.audios.split(" / ") {
                        auds.insert(a.to_string());
                    }
                    for c in ep.canales.split(" / ") {
                        if c != "-" && !c.is_empty() {
                            chs.insert(c.to_string());
                        }
                    }
                    mb_tot += ep.tamano_mb;
                    if !ep.codec.is_empty() {
                        codecs_s.insert(ep.codec.clone());
                    }
                    for s in ep.subtitulos.split(" / ") {
                        if !s.is_empty() {
                            subs_s.insert(s.to_string());
                        }
                    }

                    eps_busqueda.push(ItemBuscadorGlobal {
                        titulo: ep.nombre.clone(),
                        detalle: "Capítulo".to_string(),
                        formato: ep.extension.to_uppercase(),
                        calidad: ep_cal,
                        audios: ep.audios.clone(),
                        canales: ep.canales.clone(),
                        codec: ep.codec.clone(),
                        subtitulos: ep.subtitulos.clone(),
                        tamano: formatear_tamano(ep.tamano_mb),
                        ruta: ep.ruta.clone(),
                        episodios: Vec::new(),
                    });
                }

                let unidad = match episodios.first().map(|e| e.categoria.as_str()).unwrap_or("") {
            "Peliculas" | "Multilogias" => "pelis",
            "Documentales" => "documentales",
            "Musica" => "pistas",
            "Documentos" => "archivos",
            "" if es_peliculas => "pelis",
            _ => "episodios",
        };
                let canales_str = if chs.is_empty() {
                    "-".to_string()
                } else {
                    chs.into_iter().collect::<Vec<_>>().join(" / ")
                };

                items_busqueda.push(ItemBuscadorGlobal {
                    titulo: format!("📁 {}", nombre_serie),
                    detalle: format!("{} {}", episodios.len(), unidad),
                    formato: fmts.into_iter().collect::<Vec<_>>().join(" / "),
                    calidad: cals.into_iter().collect::<Vec<_>>().join(" / "),
                    audios: auds.into_iter().collect::<Vec<_>>().join(" / "),
                    codec: codecs_s.into_iter().collect::<Vec<_>>().join(" / "),
                    subtitulos: subs_s.into_iter().collect::<Vec<_>>().join(" / "),
                    canales: canales_str,
                    tamano: formatear_tamano(mb_tot),
                    ruta: ruta_carpeta,
                    episodios: eps_busqueda,
                });
            }
        }
    }

    items_busqueda
}
