use crate::models::{EstadisticasGraficos, ResumenDisco, VideoInfo};
use crate::web::disco_page::{construir_opciones_idioma, formatear_tamano};
use crate::web::widgets::{bloque_novedades_html, bloque_quesitos_html};
use html_escape::encode_text;
use std::collections::BTreeSet;
use std::fs;
use std::io;

const CSS: &str = include_str!("styles.css");
const INDEX_JS: &str = include_str!("index_scripts.js");

pub fn generar_indice(
    resumenes: &[ResumenDisco],
    archivo_indice: &str,
    modo_php: bool,
) -> io::Result<()> {
    let total_global_videos: usize = resumenes.iter().map(|r| r.total_videos).sum();
    let total_global_mb: f64 = resumenes.iter().map(|r| r.tamano_total_mb).sum();
    let es_primer_global = resumenes.iter().all(|r| r.es_primer_escaneo);

    let mut stats_globales = EstadisticasGraficos::default();
    let mut novedades_globales: Vec<(&str, &VideoInfo)> = Vec::new();
    let mut idiomas_globales: BTreeSet<String> = BTreeSet::new();
    let mut scripts_catalogos_html = String::new();

    for r in resumenes {
        stats_globales.sumar(&r.stats);
        for nov in &r.novedades {
            novedades_globales.push((r.letra_limpia.as_str(), nov));
        }

        let ext_rep = if modo_php { "php" } else { "html" };
        let enlace_reporte = format!("reporte_{}.{}", r.id_disco, ext_rep);

        let mut catalogo_disco = Vec::with_capacity(r.items_busqueda.len());
        for item in &r.items_busqueda {
            for a in item.audios.split(" / ") {
                idiomas_globales.insert(a.trim().to_string());
            }
            catalogo_disco.push(serde_json::json!({
                "disco": r.letra_limpia,
                "archivo": enlace_reporte,
                "conectado": r.conectado,
                "titulo": item.titulo,
                "detalle": item.detalle,
                "formato": item.formato,
                "calidad": item.calidad,
                "audios": item.audios,
                "canales": item.canales,
                "tamano": item.tamano,
                "ruta": item.ruta,
                "episodios": item.episodios
            }));
        }

        let archivo_js_disco = format!("catalogo_{}.js", r.id_disco);
        let contenido_js = format!(
            "window.CATALOGO_GLOBAL = (window.CATALOGO_GLOBAL || []).concat({});",
            serde_json::to_string(&catalogo_disco).unwrap_or_else(|_| "[]".to_string())
        );
        fs::write(&archivo_js_disco, contenido_js)?;

        scripts_catalogos_html.push_str(&format!(
            "<script src=\"{}\"></script>\n",
            encode_text(&archivo_js_disco)
        ));
    }

    let mut html = format!(
        "<!DOCTYPE html><html lang=\"es\"><head><meta charset=\"UTF-8\"><title>Índice General de Vídeos</title><style>{} body {{ max-width: 1200px; }}</style></head><body>",
        CSS
    );

    html.push_str(&format!(
        "<div class=\"top-bar\"><h1>Inventario General de Vídeos</h1><button id=\"btnTema\" class=\"btn-tema\" onclick=\"toggleTema()\">🌙 Modo Oscuro</button></div><div class=\"resumen-global\"><div class=\"resumen-item\"><span>Discos en Catálogo</span><strong>{}</strong></div><div class=\"resumen-item\"><span>Total de Vídeos</span><strong>{}</strong></div><div class=\"resumen-item\"><span>Espacio Total en Vídeos</span><strong>{}</strong></div></div>",
        resumenes.len(),
        total_global_videos,
        formatear_tamano(total_global_mb)
    ));

    html.push_str(&format!(
        r##"<div class="buscador-global-box">
            <div class="barra-filtros">
                <input type="text" id="buscadorGlobal" onkeyup="buscarGlobal()" placeholder="🔍 Buscar serie, película, formato o ruta...">
                <select id="filtroGlobalCalidad" class="select-filtro" onchange="buscarGlobal()">
                    <option value="">🎬 Todas las calidades</option>
                    <option value="UHD (4K)">UHD (4K)</option>
                    <option value="FHD (1080p)">FHD (1080p)</option>
                    <option value="HD (720p)">HD (720p)</option>
                    <option value="SD / Otras">SD / Otras</option>
                </select>
                <select id="filtroGlobalAudio" class="select-filtro" onchange="buscarGlobal()">
                    {}
                </select>
                <select id="filtroGlobalCanales" class="select-filtro" onchange="buscarGlobal()">
                    <option value="">🔈 Todos los canales</option>
                    <option value="5.1">5.1</option>
                    <option value="Stereo">Stereo</option>
                    <option value="Mono">Mono</option>
                    <option value="Otros">Otros</option>
                </select>
                <select id="filtroGlobalAnio" class="select-filtro" onchange="buscarGlobal()">
                    <option value="">📅 Todos los años</option>
                    <option value="2020">2020 - Actualidad</option>
                    <option value="2010">2010 - 2019</option>
                    <option value="2000">2000 - 2009</option>
                    <option value="1990">1990 - 1999</option>
                    <option value="1980">1980 - 1989</option>
                    <option value="clasicas">Clásicas (&lt; 1980)</option>
                </select>
                <button class="btn-sec" onclick="limpiarFiltrosGlobal()">✖ Limpiar</button>
                <button class="btn-sec" id="btnCopiarGlobal" onclick="copiarResultadosGlobales()" style="display:none;">📋 Copiar resultados</button>
            </div>
            <div id="infoBusquedaGlobal" style="margin-top:0.5rem; font-size:0.88rem; color:#475569;"></div>
            <div id="contenedorResultados" class="resultados-globales" style="display:none;">
                <table>
                    <thead>
                        <tr>
                            <th>Disco / Ubicación</th>
                            <th>Serie / Título</th>
                            <th>Info</th>
                            <th>Calidad</th>
                            <th>Audio</th>
                            <th>Tamaño</th>
                            <th>Ruta</th>
                        </tr>
                    </thead>
                    <tbody id="cuerpoResultados"></tbody>
                </table>
            </div>
        </div>"##,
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
            "<a href=\"{}\" class=\"{}\"><div class=\"disco-titulo\">{}{}</div><div class=\"disco-etiqueta\">{}</div><div class=\"disco-datos\"><span><strong>{}</strong> vídeos</span><span><strong>{}</strong></span></div></a>\n",
            encode_text(&enlace_reporte),
            clase_card,
            encode_text(&r.letra_limpia),
            badge_estado,
            encode_text(&etiqueta_texto),
            r.total_videos,
            formatear_tamano(r.tamano_total_mb)
        ));
    }

    html.push_str(&format!(
        "</div>{}<script>{}</script></body></html>",
        scripts_catalogos_html,
        INDEX_JS
    ));

    fs::write(archivo_indice, html)?;
    Ok(())
}
