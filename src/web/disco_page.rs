use crate::models::{ResumenDisco, VideoInfo};
use crate::web::grouper::{agrupar_videos, etiqueta_calidad_video, ElementoTabla};
use crate::web::widgets::{bloque_novedades_html, bloque_quesitos_html};
use html_escape::encode_text;
use std::collections::BTreeSet;
use crate::web::ruta_web;
use std::io;

const CSS: &str = include_str!("styles.css");
const JS: &str = include_str!("scripts.js");

/// Miniatura de portada para la primera celda de una fila (vacia si no hay)
/// Sinopsis bajo el titulo (vacia si no hay)
pub fn sinopsis_html(texto: &str) -> String {
    if texto.trim().is_empty() {
        return String::new();
    }
    format!(
        "<span class=\"sinopsis\" title=\"{}\">{}</span>",
        html_escape::encode_double_quoted_attribute(texto),
        encode_text(texto)
    )
}

/// Vista previa de un capitulo (vacia si no hay)
pub fn vista_previa_html(ruta: &str) -> String {
    if ruta.is_empty() {
        return String::new();
    }
    format!(
        "<img class=\"vista\" loading=\"lazy\" src=\"{}\" alt=\"\"> ",
        encode_text(ruta)
    )
}

pub fn miniatura_html(portada: &str) -> String {
    if portada.is_empty() {
        return String::new();
    }
    format!(
        "<img class=\"portada\" loading=\"lazy\" src=\"{}\" alt=\"\"> ",
        encode_text(portada)
    )
}

pub fn formatear_tamano(mb: f64) -> String {
    if mb >= 1024.0 {
        format!("{:.2} GB", mb / 1024.0)
    } else {
        format!("{:.2} MB", mb)
    }
}

pub fn construir_opciones_idioma(idiomas: &BTreeSet<String>) -> String {
    let mut out = String::from("<option value=\"\">🔊 Todos los idiomas</option>");
    for lang in idiomas {
        if lang != "-" && !lang.is_empty() {
            out.push_str(&format!(
                "<option value=\"{}\">{}</option>",
                encode_text(lang),
                encode_text(lang)
            ));
        }
    }
    out
}

pub fn generar_html_disco(
    resumen: &ResumenDisco,
    videos: &[VideoInfo],
    archivo_indice: &str,
    modo_php: bool,
) -> io::Result<()> {
    let elementos = agrupar_videos(videos, resumen.es_peliculas);
    let mut idiomas_disco: BTreeSet<String> = BTreeSet::new();
    for v in videos {
        for a in v.audios.split(" / ") {
            idiomas_disco.insert(a.trim().to_string());
        }
    }

    let titulo_etiqueta = if resumen.etiqueta.is_empty() {
        String::new()
    } else {
        format!(" ({})", encode_text(&resumen.etiqueta))
    };

    let mut cabecera_html = format!(
        "<!DOCTYPE html><html lang=\"es\"><head><meta charset=\"UTF-8\"><title>Vídeos en {}</title><style>{}</style></head><body>",
        encode_text(&resumen.letra_limpia),
        CSS
    );

    let tiene_grupos = elementos
        .iter()
        .any(|e| matches!(e, ElementoTabla::SerieAgrupada { .. }));

    let sub_stats = if !tiene_grupos {
        format!("Vídeos totales: <strong>{}</strong>", resumen.total_videos)
    } else {
        format!(
            "Vídeos totales: <strong>{}</strong> ({} entradas agrupadas)",
            resumen.total_videos,
            elementos.len()
        )
    };
    let mut sub_stats = sub_stats;
    if resumen.total_musica > 0 {
        sub_stats.push_str(&format!(
            " | M\u{FA}sica: <strong>{}</strong>",
            resumen.total_musica
        ));
    }
    if resumen.total_documentos > 0 {
        sub_stats.push_str(&format!(
            " | Documentos / C\u{F3}mics: <strong>{}</strong>",
            resumen.total_documentos
        ));
    }

    cabecera_html.push_str(&format!(
        "<div class=\"top-bar\"><div><h1>{}{}</h1><div class=\"stats\">{} | Espacio total: <strong>{}</strong></div></div><div style=\"display:flex;gap:0.6rem;align-items:center;\"><button id=\"btnTema\" class=\"btn-tema\" onclick=\"toggleTema()\">🌙 Modo Oscuro</button><a href=\"{}\" class=\"btn-volver\">← Volver al Índice</a></div></div>",
        encode_text(&resumen.letra_limpia),
        titulo_etiqueta,
        sub_stats,
        formatear_tamano(resumen.tamano_total_mb),
        encode_text(archivo_indice)
    ));

    cabecera_html.push_str(&bloque_quesitos_html(&resumen.stats));

    let novedades_disco: Vec<(&str, &VideoInfo)> = resumen
        .novedades
        .iter()
        .map(|v| (resumen.letra_limpia.as_str(), v))
        .collect();
    cabecera_html.push_str(&bloque_novedades_html(
        &novedades_disco,
        resumen.es_primer_escaneo,
    ));

    let botones_series = if !tiene_grupos {
        ""
    } else {
        "<button class=\"btn-sec\" onclick=\"toggleTodasSeries(true)\">+ Expandir</button><button class=\"btn-sec\" onclick=\"toggleTodasSeries(false)\">- Contraer</button>"
    };

    cabecera_html.push_str(&format!(
        "<div class=\"controles-tabla barra-filtros\"><input type=\"text\" id=\"buscador\" onkeyup=\"filtrar()\" placeholder=\"Filtrar por título, serie o ruta...\"><select id=\"filtroCalidad\" class=\"select-filtro\" onchange=\"filtrar()\"><option value=\"\">🎬 Todas las calidades</option><option value=\"UHD (4K)\">UHD (4K)</option><option value=\"FHD (1080p)\">FHD (1080p)</option><option value=\"HD (720p)\">HD (720p)</option><option value=\"SD (576p)\">SD (576p)</option><option value=\"SD (480p)\">SD (480p)</option><option value=\"SD (&lt;480p)\">SD (&lt;480p)</option><option value=\"SD / Otras\">SD / Otras (sin clasificar)</option></select><select id=\"filtroAudio\" class=\"select-filtro\" onchange=\"filtrar()\">{}</select><select id=\"filtroCanales\" class=\"select-filtro\" onchange=\"filtrar()\"><option value=\"\">🔈 Todos los canales</option><option value=\"Atmos\">Dolby Atmos</option><option value=\"DTS:X\">DTS:X</option><option value=\"7.1\">7.1</option><option value=\"5.1\">5.1</option><option value=\"2.1\">2.1</option><option value=\"Stereo\">Stereo</option><option value=\"Mono\">Mono</option><option value=\"Inmersivo\">Inmersivo (9.1+)</option><option value=\"Otros\">Otros</option></select><select id=\"filtroAnio\" class=\"select-filtro\" onchange=\"filtrar()\"><option value=\"\">📅 Todos los años</option><option value=\"2020\">2020 - Actualidad</option><option value=\"2010\">2010 - 2019</option><option value=\"2000\">2000 - 2009</option><option value=\"1990\">1990 - 1999</option><option value=\"1980\">1980 - 1989</option><option value=\"clasicas\">Clásicas (&lt; 1980)</option></select><button class=\"btn-sec\" onclick=\"limpiarFiltrosDisco()\">✖ Limpiar</button><button class=\"btn-sec\" id=\"btnCopiarDisco\" onclick=\"copiarResultadosDisco()\">📋 Copiar</button>{}</div>",
        construir_opciones_idioma(&idiomas_disco),
        botones_series
    ));

    let col_titulo = "T\u{ED}tulo / Serie / Saga";

    cabecera_html.push_str(&format!(
        "<table id=\"tabla\"><thead><tr><th onclick=\"ordenarTabla(0, 'texto')\">{}</th><th onclick=\"ordenarTabla(1, 'texto')\">Formato</th><th onclick=\"ordenarTabla(2, 'numero')\">Calidad / Resolución</th><th onclick=\"ordenarTabla(3, 'texto')\">Audio</th><th onclick=\"ordenarTabla(4, 'numero')\">Tamaño Total</th><th onclick=\"ordenarTabla(5, 'texto')\">Ruta</th></tr></thead><tbody>",
        col_titulo
    ));
    let mut filas_tabla = String::new();

    for (idx_grupo, elem) in elementos.iter().enumerate() {
        match elem {
            ElementoTabla::VideoSuelto(v) => {
                let badge_nuevo = if v.es_nuevo && !resumen.es_primer_escaneo {
                    "<span class=\"badge-nuevo\">NUEVO</span>"
                } else {
                    ""
                };
                let cal = etiqueta_calidad_video(v);

                filas_tabla.push_str(&format!(
                    "<tr class=\"fila-principal\" data-grupo=\"suelto_{}\" data-calidad=\"{}\" data-audio=\"{}\" data-canales=\"{}\" data-codec=\"{}\" data-subs=\"{}\"><td><strong>{}</strong>{}</td><td><span class=\"badge\">{}</span></td><td data-valor=\"{}\">{} <span style=\"color:#64748b;font-size:0.85em;\">({})</span></td><td><span class=\"badge\">{}</span> <small style=\"color:#64748b;\">({})</small></td><td data-valor=\"{:.4}\">{}</td><td class=\"ruta\">{}</td></tr>\n",
                    idx_grupo,
                    encode_text(cal),
                    encode_text(&v.audios),
                    encode_text(&v.canales),
                    encode_text(&v.codec),
                    encode_text(&v.subtitulos),
                    format!("{}{}{}", miniatura_html(&v.portada), encode_text(&v.nombre), sinopsis_html(&v.sinopsis)),
                    badge_nuevo,
                    encode_text(&v.extension.to_uppercase()),
                    v.pixeles_totales,
                    encode_text(&v.resolucion),
                    cal,
                    encode_text(&v.audios),
                    encode_text(&v.canales),
                    v.tamano_mb,
                    formatear_tamano(v.tamano_mb),
                    encode_text(&v.ruta)
                ));
            }
            ElementoTabla::SerieAgrupada {
                nombre_serie,
                ruta_carpeta,
                episodios,
            } => {
                let id_det = format!("serie_{}", idx_grupo);
                let mut calidades_set: BTreeSet<&str> = BTreeSet::new();
                let mut formatos_set: BTreeSet<String> = BTreeSet::new();
                let mut audios_set: BTreeSet<String> = BTreeSet::new();
                let mut canales_set: BTreeSet<String> = BTreeSet::new();
                let mut total_mb_serie = 0.0_f64;
                let mut max_pixeles = 0_u64;
                let mut tiene_nuevos = false;

                for ep in episodios {
                    calidades_set.insert(etiqueta_calidad_video(ep));
                    formatos_set.insert(ep.extension.to_uppercase());
                    for a in ep.audios.split(" / ") {
                        audios_set.insert(a.to_string());
                    }
                    for c in ep.canales.split(" / ") {
                        if c != "-" && !c.is_empty() {
                            canales_set.insert(c.to_string());
                        }
                    }
                    total_mb_serie += ep.tamano_mb;
                    if ep.pixeles_totales > max_pixeles {
                        max_pixeles = ep.pixeles_totales;
                    }
                    if ep.es_nuevo && !resumen.es_primer_escaneo {
                        tiene_nuevos = true;
                    }
                }

                let calidades_texto = calidades_set.into_iter().collect::<Vec<_>>().join(" / ");
                let formatos_texto = formatos_set.into_iter().collect::<Vec<_>>().join(" / ");
                let audios_texto = audios_set.into_iter().collect::<Vec<_>>().join(" / ");
                let canales_texto = if canales_set.is_empty() {
                    "-".to_string()
                } else {
                    canales_set.into_iter().collect::<Vec<_>>().join(" / ")
                };
                let mut codecs_set: BTreeSet<String> = BTreeSet::new();
                let mut subs_set: BTreeSet<String> = BTreeSet::new();
                for ep in episodios {
                    if !ep.codec.is_empty() {
                        codecs_set.insert(ep.codec.clone());
                    }
                    for s in ep.subtitulos.split(" / ") {
                        if !s.is_empty() {
                            subs_set.insert(s.to_string());
                        }
                    }
                }
                let codecs_texto = codecs_set.into_iter().collect::<Vec<_>>().join(" / ");
                let subs_texto = subs_set.into_iter().collect::<Vec<_>>().join(" / ");
                let portada_grupo = episodios
                    .iter()
                    .map(|e| e.portada.as_str())
                    .find(|p| !p.is_empty())
                    .unwrap_or("");
                let es_grupo_pelis = matches!(
                    episodios.first().map(|e| e.categoria.as_str()).unwrap_or(""),
                    "Peliculas" | "Multilogias"
                );
                let sinopsis_grupo = if es_grupo_pelis {
                    ""
                } else {
                    episodios
                        .iter()
                        .map(|e| e.sinopsis.as_str())
                        .find(|s| !s.is_empty())
                        .unwrap_or("")
                };
                let badge_nuevo = if tiene_nuevos {
                    "<span class=\"badge-nuevo\">NUEVOS</span>"
                } else {
                    ""
                };

                let unidad_item = match episodios.first().map(|e| e.categoria.as_str()).unwrap_or("") {
                    "Peliculas" | "Multilogias" => "pelis",
                    "Documentales" => "docs",
                    "Musica" => "pistas",
                    "Documentos" => "archivos",
                    "" if resumen.es_peliculas => "pelis",
                    _ => "eps.",
                };

                filas_tabla.push_str(&format!(
                    "<tr class=\"fila-principal fila-serie\" data-grupo=\"{}\" data-calidad=\"{}\" data-audio=\"{}\" data-canales=\"{}\" data-codec=\"{}\" data-subs=\"{}\"><td><button class=\"btn-expand\" id=\"btn_{}\" onclick=\"toggleSerie('{}')\">+</button><strong>📁 {}</strong><span class=\"badge-eps\">{} {}</span>{}</td><td><span class=\"badge\">{}</span></td><td data-valor=\"{}\"><strong>{}</strong></td><td><span class=\"badge\">{}</span> <small style=\"color:#64748b;\">({})</small></td><td data-valor=\"{:.4}\"><strong>{}</strong></td><td class=\"ruta\">{}</td></tr>\n",
                    id_det,
                    encode_text(&calidades_texto),
                    encode_text(&audios_texto),
                    encode_text(&canales_texto),
                    encode_text(&codecs_texto),
                    encode_text(&subs_texto),
                    id_det,
                    id_det,
                    format!("{}{}{}", miniatura_html(portada_grupo), encode_text(nombre_serie), sinopsis_html(sinopsis_grupo)),
                    episodios.len(),
                    unidad_item,
                    badge_nuevo,
                    encode_text(&formatos_texto),
                    max_pixeles,
                    encode_text(&calidades_texto),
                    encode_text(&audios_texto),
                    encode_text(&canales_texto),
                    total_mb_serie,
                    formatear_tamano(total_mb_serie),
                    encode_text(ruta_carpeta)
                ));

                filas_tabla.push_str(&format!(
                    "<tr class=\"fila-detalles\" id=\"det_{}\" style=\"display: none;\"><td colspan=\"6\"><table class=\"subtabla-eps\"><thead><tr><th>Título</th><th>Formato</th><th>Resolución</th><th>Audio</th><th>Tamaño</th><th>Ruta Completa</th></tr></thead><tbody>",
                    id_det
                ));

                for ep in episodios {
                    let ep_nuevo = if ep.es_nuevo && !resumen.es_primer_escaneo {
                        "<span class=\"badge-nuevo\">NUEVO</span>"
                    } else {
                        ""
                    };
                    let ep_cal = etiqueta_calidad_video(ep);
                    filas_tabla.push_str(&format!(
                        "<tr data-calidad=\"{}\" data-audio=\"{}\" data-canales=\"{}\" data-codec=\"{}\" data-subs=\"{}\"><td>{}{}</td><td>{}</td><td>{} ({})</td><td>{} <small style=\"color:#64748b;\">({})</small></td><td>{:.2} MB</td><td class=\"ruta\">{}</td></tr>\n",
                        encode_text(ep_cal),
                        encode_text(&ep.audios),
                        encode_text(&ep.canales),
                        encode_text(&ep.codec),
                        encode_text(&ep.subtitulos),
                        format!("{}{}{}", if matches!(ep.categoria.as_str(), "Documentos" | "Peliculas" | "Multilogias") { miniatura_html(&ep.portada) } else { vista_previa_html(&ep.vista_previa) }, encode_text(&ep.nombre), if matches!(ep.categoria.as_str(), "Peliculas" | "Multilogias") { sinopsis_html(&ep.sinopsis) } else { String::new() }),
                        ep_nuevo,
                        encode_text(&ep.extension.to_uppercase()),
                        encode_text(&ep.resolucion),
                        ep_cal,
                        encode_text(&ep.audios),
                        encode_text(&ep.canales),
                        ep.tamano_mb,
                        encode_text(&ep.ruta)
                    ));
                }

                filas_tabla.push_str("</tbody></table></td></tr>\n");
            }
        }
    }

    let pie_html = if modo_php { crate::web::escribir_si_cambia(ruta_web("recursos_disco_js.txt"), JS)?; String::from("</tbody></table>\n<script>\n<?php if (file_exists('recursos_disco_js.txt')) { readfile('recursos_disco_js.txt'); } ?>\n</script>\n</body>\n</html>") } else { format!("</tbody></table><script>{}</script></body></html>", JS) };

    if modo_php {
        let archivo_txt = format!("reporte_{}.txt", resumen.id_disco);
        crate::web::escribir_si_cambia(ruta_web(&archivo_txt), &filas_tabla)?;

        let php_envoltorio = format!(
            "{}\n<?php if (file_exists('{}')) {{ readfile('{}'); }} ?>\n{}",
            cabecera_html, archivo_txt, archivo_txt, pie_html
        );
        crate::web::escribir_si_cambia(ruta_web(&resumen.archivo_html), php_envoltorio)?;
    } else {
        let html_completo = format!("{}{}{}", cabecera_html, filas_tabla, pie_html);
        crate::web::escribir_si_cambia(ruta_web(&resumen.archivo_html), html_completo)?;
    }

    Ok(())
}
