use crate::models::{EstadisticasGraficos, ResumenDisco, VideoInfo};
use crate::web::disco_page::{construir_opciones_idioma, formatear_tamano};
use crate::web::widgets::{bloque_novedades_html, bloque_quesitos_html};
use html_escape::encode_text;
use std::collections::BTreeSet;
use crate::web::{ruta_web, DIR_WEB};
use std::fs;
use std::io;

const CSS: &str = include_str!("styles.css");
const INDEX_JS: &str = include_str!("index_scripts.js");
const MAX_BYTES_JS_CHUNK: usize = 800_000;

fn texto_otros_tipos(r: &ResumenDisco) -> String {
    let mut s = String::new();
    if r.total_musica > 0 {
        s.push_str(&format!(" \u{B7} {} audios", r.total_musica));
    }
    if r.total_documentos > 0 {
        s.push_str(&format!(" \u{B7} {} docs", r.total_documentos));
    }
    s
}

pub fn generar_indice(
    resumenes: &[ResumenDisco],
    archivo_indice: &str,
    modo_php: bool,
) -> io::Result<()> {
    let total_global_videos: usize = resumenes.iter().map(|r| r.total_videos).sum();
    let total_global_mb: f64 = resumenes.iter().map(|r| r.tamano_total_mb).sum();
    let es_primer_global = resumenes.iter().all(|r| r.es_primer_escaneo);
    let mut total_peliculas = 0_usize;
    let mut total_series = 0_usize;
    let mut total_capitulos = 0_usize;
    for r in resumenes {
        if r.es_peliculas {
            total_peliculas += r.total_videos;
        } else {
            total_series += r.items_busqueda.len();
            total_capitulos += r.total_videos;
        }
    }

    let mut stats_globales = EstadisticasGraficos::default();
    let mut novedades_globales: Vec<(&str, &VideoInfo)> = Vec::new();
    let mut idiomas_globales: BTreeSet<String> = BTreeSet::new();
    let mut scripts_catalogos_html = String::new();

    crate::web::iniciar_registro();

    for r in resumenes {
        stats_globales.sumar(&r.stats);
        for nov in &r.novedades {
            novedades_globales.push((r.letra_limpia.as_str(), nov));
        }

        let ext_rep = if modo_php { "php" } else { "html" };
        let enlace_reporte = format!("reporte_{}.{}", r.id_disco, ext_rep);

        if modo_php {
            let mut items_disco = Vec::with_capacity(r.items_busqueda.len());
            for item in &r.items_busqueda {
                for a in item.audios.split(" / ") {
                    idiomas_globales.insert(a.trim().to_string());
                }
                items_disco.push(serde_json::json!({
                    "disco": r.letra_limpia,
                    "archivo": enlace_reporte,
                    "conectado": r.conectado,
                    "titulo": item.titulo,
                    "detalle": item.detalle,
                    "formato": item.formato,
                    "calidad": item.calidad,
                    "audios": item.audios,
                    "canales": item.canales,
                    "codec": item.codec,
                    "subtitulos": item.subtitulos,
                    "tamano": item.tamano,
                    "ruta": item.ruta,
                    "episodios": item.episodios
                }));
            }

            let archivo_txt = format!("catalogo_{}.txt", r.id_disco);
            let json_str = serde_json::to_string(&items_disco).unwrap_or_else(|_| "[]".to_string());
            crate::web::escribir_si_cambia(ruta_web(&archivo_txt), json_str)?;

            scripts_catalogos_html.push_str(&format!(
                "<script>window.CATALOGO_GLOBAL = (window.CATALOGO_GLOBAL || []).concat(<?php if (file_exists('{}')) {{ readfile('{}'); }} else {{ echo '[]'; }} ?>);</script>\n",
                archivo_txt, archivo_txt
            ));
        } else {
            let mut chunk_actual: Vec<serde_json::Value> = Vec::new();
            let mut bytes_estimados = 0_usize;
            let mut num_parte = 1_usize;

            for item in &r.items_busqueda {
                for a in item.audios.split(" / ") {
                    idiomas_globales.insert(a.trim().to_string());
                }

                let obj_json = serde_json::json!({
                    "disco": r.letra_limpia,
                    "archivo": enlace_reporte,
                    "conectado": r.conectado,
                    "titulo": item.titulo,
                    "detalle": item.detalle,
                    "formato": item.formato,
                    "calidad": item.calidad,
                    "audios": item.audios,
                    "canales": item.canales,
                    "codec": item.codec,
                    "subtitulos": item.subtitulos,
                    "tamano": item.tamano,
                    "ruta": item.ruta,
                    "episodios": item.episodios
                });

                let texto_item = obj_json.to_string();
                let len_item = texto_item.len() + 1;

                if !chunk_actual.is_empty() && (bytes_estimados + len_item) > MAX_BYTES_JS_CHUNK {
                    let archivo_js = format!("catalogo_{}_{}.js", r.id_disco, num_parte);
                    let arr_str =
                        serde_json::to_string(&chunk_actual).unwrap_or_else(|_| "[]".to_string());
                    let contenido_js = format!(
                        "window.CATALOGO_GLOBAL = (window.CATALOGO_GLOBAL || []).concat({});",
                        arr_str
                    );
                    crate::web::escribir_si_cambia(ruta_web(&archivo_js), contenido_js)?;
                    scripts_catalogos_html.push_str(&format!(
                        "<script src=\"{}\"></script>\n",
                        encode_text(&archivo_js)
                    ));

                    chunk_actual.clear();
                    bytes_estimados = 0;
                    num_parte += 1;
                }

                bytes_estimados += len_item;
                chunk_actual.push(obj_json);
            }

            if !chunk_actual.is_empty() {
                let archivo_js = if num_parte == 1 {
                    format!("catalogo_{}.js", r.id_disco)
                } else {
                    format!("catalogo_{}_{}.js", r.id_disco, num_parte)
                };
                let arr_str =
                    serde_json::to_string(&chunk_actual).unwrap_or_else(|_| "[]".to_string());
                let contenido_js = format!(
                    "window.CATALOGO_GLOBAL = (window.CATALOGO_GLOBAL || []).concat({});",
                    arr_str
                );
                crate::web::escribir_si_cambia(ruta_web(&archivo_js), contenido_js)?;
                scripts_catalogos_html.push_str(&format!(
                    "<script src=\"{}\"></script>\n",
                    encode_text(&archivo_js)
                ));
            }
        }
    }
    let mut html = format!(
        "<!DOCTYPE html><html lang=\"es\"><head><meta charset=\"UTF-8\"><title>Índice General de Vídeos</title><style>{} body {{ max-width: 1200px; }}</style></head><body>",
        CSS
    );

    html.push_str(&format!(
        "<div class=\"top-bar\"><h1>Inventario General de Vídeos</h1><div style=\"display:flex;gap:0.6rem;align-items:center;\"><a href=\"novedades.html\" class=\"btn-volver\">\u{1F195} \u{DA}ltimas novedades</a><button id=\"btnTema\" class=\"btn-tema\" onclick=\"toggleTema()\">🌙 Modo Oscuro</button></div></div><div class=\"resumen-global\"><div class=\"resumen-item\"><span>Discos en Catálogo</span><strong>{}</strong></div><div class=\"resumen-item\"><span>Películas</span><strong>{}</strong></div><div class=\"resumen-item\"><span>Series</span><strong>{}</strong></div><div class=\"resumen-item\"><span>Capítulos de series</span><strong>{}</strong></div><div class=\"resumen-item\"><span>Total de Vídeos</span><strong>{}</strong></div><div class=\"resumen-item\"><span>Espacio Total en Vídeos</span><strong>{}</strong></div></div>",
        resumenes.len(),
        total_peliculas,
        total_series,
        total_capitulos,
        total_global_videos,
        formatear_tamano(total_global_mb)
    ));

    html.push_str(&format!(
        "<div class=\"buscador-global-box\"><div class=\"barra-filtros\"><input type=\"text\" id=\"buscadorGlobal\" onkeyup=\"buscarGlobal()\" placeholder=\"🔍 Buscar serie, película, formato o ruta...\"><select id=\"filtroGlobalCalidad\" class=\"select-filtro\" onchange=\"buscarGlobal()\"><option value=\"\">🎬 Todas las calidades</option><option value=\"UHD (4K)\">UHD (4K)</option><option value=\"FHD (1080p)\">FHD (1080p)</option><option value=\"HD (720p)\">HD (720p)</option><option value=\"SD (576p)\">SD (576p)</option><option value=\"SD (480p)\">SD (480p)</option><option value=\"SD (&lt;480p)\">SD (&lt;480p)</option><option value=\"SD / Otras\">SD / Otras (sin clasificar)</option></select><select id=\"filtroGlobalAudio\" class=\"select-filtro\" onchange=\"buscarGlobal()\">{}</select><select id=\"filtroGlobalCanales\" class=\"select-filtro\" onchange=\"buscarGlobal()\"><option value=\"\">🔈 Todos los canales</option><option value=\"Atmos\">Dolby Atmos</option><option value=\"DTS:X\">DTS:X</option><option value=\"7.1\">7.1</option><option value=\"5.1\">5.1</option><option value=\"2.1\">2.1</option><option value=\"Stereo\">Stereo</option><option value=\"Mono\">Mono</option><option value=\"Inmersivo\">Inmersivo (9.1+)</option><option value=\"Otros\">Otros</option></select><select id=\"filtroGlobalAnio\" class=\"select-filtro\" onchange=\"buscarGlobal()\"><option value=\"\">📅 Todos los años</option><option value=\"2020\">2020 - Actualidad</option><option value=\"2010\">2010 - 2019</option><option value=\"2000\">2000 - 2009</option><option value=\"1990\">1990 - 1999</option><option value=\"1980\">1980 - 1989</option><option value=\"clasicas\">Clásicas (&lt; 1980)</option></select><button class=\"btn-sec\" onclick=\"limpiarFiltrosGlobal()\">✖ Limpiar</button><button class=\"btn-sec\" id=\"btnCopiarGlobal\" onclick=\"copiarResultadosGlobales()\" style=\"display:none;\">📋 Copiar resultados</button></div><div id=\"infoBusquedaGlobal\" style=\"margin-top:0.5rem; font-size:0.88rem; color:#475569;\"></div><div id=\"contenedorResultados\" class=\"resultados-globales\" style=\"display:none;\"><table><thead><tr><th>Disco / Ubicación</th><th>Serie / Título</th><th>Info</th><th>Calidad</th><th>Audio</th><th>Tamaño</th><th>Ruta</th></tr></thead><tbody id=\"cuerpoResultados\"></tbody></table></div></div>",
        construir_opciones_idioma(&idiomas_globales)
    ));

    html.push_str(&bloque_quesitos_html(&stats_globales));
    html.push_str(&bloque_novedades_html(
        &novedades_globales,
        es_primer_global,
    ));
    html.push_str("<div class=\"grid\">\n");

    let ext_rep = if modo_php { "php" } else { "html" };
    for r in resumenes {
        let etiqueta_texto = if r.etiqueta.is_empty() {
            "Sin etiqueta".to_string()
        } else {
            r.etiqueta.clone()
        };

        let clase_card = if r.conectado {
            "card"
        } else {
            "card card-offline"
        };

        let badge_estado = if !r.conectado {
            "<span class=\"badge-offline\">DESCONECTADO</span>".to_string()
        } else if !r.novedades.is_empty() {
            format!("<span class=\"badge-nuevo\">+{}</span>", r.novedades.len())
        } else {
            String::new()
        };

        let enlace_reporte = format!("reporte_{}.{}", r.id_disco, ext_rep);

        html.push_str(&format!(
            "<a href=\"{}\" class=\"{}\"><div class=\"disco-titulo\">{}{}</div><div class=\"disco-etiqueta\">{}</div><div class=\"disco-datos\"><span><strong>{}</strong> v\u{ED}deos{}</span><span><strong>{}</strong></span></div></a>\n",
            encode_text(&enlace_reporte),
            clase_card,
            encode_text(&r.letra_limpia),
            badge_estado,
            encode_text(&etiqueta_texto),
            r.total_videos,
            texto_otros_tipos(r),
            formatear_tamano(r.tamano_total_mb)
        ));
    }

    html.push_str(&format!(
        "</div>{}<script>{}</script></body></html>",
        scripts_catalogos_html,
        INDEX_JS
    ));

    crate::web::limpiar_catalogos_obsoletos();
    crate::web::escribir_si_cambia(ruta_web(archivo_indice), html)?;
    Ok(())
}
