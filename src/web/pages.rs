use crate::models::{EstadisticasGraficos, ResumenDisco, VideoInfo};
use crate::web::grouper::{agrupar_videos, etiqueta_calidad, ElementoTabla};
use crate::web::widgets::{bloque_novedades_html, bloque_quesitos_html};
use html_escape::encode_text;
use std::collections::BTreeSet;
use std::fs;
use std::io;

const CSS: &str = include_str!("styles.css");
const JS: &str = include_str!("scripts.js");

pub fn formatear_tamano(mb: f64) -> String {
    if mb >= 1024.0 {
        format!("{:.2} GB", mb / 1024.0)
    } else {
        format!("{:.2} MB", mb)
    }
}

fn construir_opciones_idioma(idiomas: &BTreeSet<String>) -> String {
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
) -> io::Result<()> {
    let elementos = agrupar_videos(videos);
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

    let mut html = format!(
        "<!DOCTYPE html><html lang=\"es\"><head><meta charset=\"UTF-8\"><title>Vídeos en {}</title><style>{}</style></head><body>",
        encode_text(&resumen.letra_limpia),
        CSS
    );

    html.push_str(&format!(
        "<div class=\"top-bar\"><div><h1>{}{}</h1><div class=\"stats\">Vídeos totales: <strong>{}</strong> ({} entradas agrupadas) | Espacio total: <strong>{}</strong></div></div><a href=\"{}\" class=\"btn-volver\">← Volver al Índice</a></div>",
        encode_text(&resumen.letra_limpia),
        titulo_etiqueta,
        resumen.total_videos,
        elementos.len(),
        formatear_tamano(resumen.tamano_total_mb),
        encode_text(archivo_indice)
    ));

    html.push_str(&bloque_quesitos_html(&resumen.stats));

    let novedades_disco: Vec<(&str, &VideoInfo)> = resumen
        .novedades
        .iter()
        .map(|v| (resumen.letra_limpia.as_str(), v))
        .collect();
    html.push_str(&bloque_novedades_html(
        &novedades_disco,
        resumen.es_primer_escaneo,
    ));

    html.push_str(&format!(
        "<div class=\"controles-tabla barra-filtros\"><input type=\"text\" id=\"buscador\" onkeyup=\"filtrar()\" placeholder=\"Filtrar por título, serie o ruta...\"><select id=\"filtroCalidad\" class=\"select-filtro\" onchange=\"filtrar()\"><option value=\"\">🎬 Todas las calidades</option><option value=\"UHD (4K)\">UHD (4K)</option><option value=\"FHD (1080p)\">FHD (1080p)</option><option value=\"HD (720p)\">HD (720p)</option><option value=\"SD / Otras\">SD / Otras</option></select><select id=\"filtroAudio\" class=\"select-filtro\" onchange=\"filtrar()\">{}</select><button class=\"btn-sec\" onclick=\"limpiarFiltrosDisco()\">✖ Limpiar</button><button class=\"btn-sec\" onclick=\"toggleTodasSeries(true)\">+ Expandir series</button><button class=\"btn-sec\" onclick=\"toggleTodasSeries(false)\">- Contraer</button></div>",
        construir_opciones_idioma(&idiomas_disco)
    ));

    html.push_str(
        "<table id=\"tabla\"><thead><tr><th onclick=\"ordenarTabla(0, 'texto')\">Serie / Título</th><th onclick=\"ordenarTabla(1, 'texto')\">Formato</th><th onclick=\"ordenarTabla(2, 'numero')\">Calidad / Resolución</th><th onclick=\"ordenarTabla(3, 'texto')\">Audio</th><th onclick=\"ordenarTabla(4, 'numero')\">Tamaño Total</th><th onclick=\"ordenarTabla(5, 'texto')\">Ruta</th></tr></thead><tbody>",
    );
    for (idx_grupo, elem) in elementos.iter().enumerate() {
        match elem {
            ElementoTabla::VideoSuelto(v) => {
                let badge_nuevo = if v.es_nuevo && !resumen.es_primer_escaneo {
                    "<span class=\"badge-nuevo\">NUEVO</span>"
                } else {
                    ""
                };
                let cal = etiqueta_calidad(v.ancho, v.alto);

                html.push_str(&format!(
                    "<tr class=\"fila-principal\" data-grupo=\"suelto_{}\" data-calidad=\"{}\" data-audio=\"{}\"><td><strong>{}</strong>{}</td><td><span class=\"badge\">{}</span></td><td data-valor=\"{}\">{} <span style=\"color:#64748b;font-size:0.85em;\">({})</span></td><td><span class=\"badge\">{}</span></td><td data-valor=\"{:.4}\">{}</td><td class=\"ruta\">{}</td></tr>\n",
                    idx_grupo,
                    encode_text(cal),
                    encode_text(&v.audios),
                    encode_text(&v.nombre),
                    badge_nuevo,
                    encode_text(&v.extension.to_uppercase()),
                    v.pixeles_totales,
                    encode_text(&v.resolucion),
                    cal,
                    encode_text(&v.audios),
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
                let mut total_mb_serie = 0.0_f64;
                let mut max_pixeles = 0_u64;
                let mut tiene_nuevos = false;

                for ep in episodios {
                    calidades_set.insert(etiqueta_calidad(ep.ancho, ep.alto));
                    formatos_set.insert(ep.extension.to_uppercase());
                    for a in ep.audios.split(" / ") {
                        audios_set.insert(a.to_string());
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
                let badge_nuevo = if tiene_nuevos {
                    "<span class=\"badge-nuevo\">NUEVOS</span>"
                } else {
                    ""
                };

                html.push_str(&format!(
                    "<tr class=\"fila-principal fila-serie\" data-grupo=\"{}\" data-calidad=\"{}\" data-audio=\"{}\"><td><button class=\"btn-expand\" id=\"btn_{}\" onclick=\"toggleSerie('{}')\">+</button><strong>📁 {}</strong><span class=\"badge-eps\">{} eps.</span>{}</td><td><span class=\"badge\">{}</span></td><td data-valor=\"{}\"><strong>{}</strong></td><td><span class=\"badge\">{}</span></td><td data-valor=\"{:.4}\"><strong>{}</strong></td><td class=\"ruta\">{}</td></tr>\n",
                    id_det,
                    encode_text(&calidades_texto),
                    encode_text(&audios_texto),
                    id_det,
                    id_det,
                    encode_text(nombre_serie),
                    episodios.len(),
                    badge_nuevo,
                    encode_text(&formatos_texto),
                    max_pixeles,
                    encode_text(&calidades_texto),
                    encode_text(&audios_texto),
                    total_mb_serie,
                    formatear_tamano(total_mb_serie),
                    encode_text(ruta_carpeta)
                ));

                html.push_str(&format!(
                    "<tr class=\"fila-detalles\" id=\"det_{}\" style=\"display: none;\"><td colspan=\"6\"><table class=\"subtabla-eps\"><thead><tr><th>Capítulo</th><th>Formato</th><th>Resolución</th><th>Audio</th><th>Tamaño</th><th>Ruta Completa</th></tr></thead><tbody>",
                    id_det
                ));

                for ep in episodios {
                    let ep_nuevo = if ep.es_nuevo && !resumen.es_primer_escaneo {
                        "<span class=\"badge-nuevo\">NUEVO</span>"
                    } else {
                        ""
                    };
                    let ep_cal = etiqueta_calidad(ep.ancho, ep.alto);
                    html.push_str(&format!(
                        "<tr data-calidad=\"{}\" data-audio=\"{}\"><td>{}{}</td><td>{}</td><td>{} ({})</td><td>{}</td><td>{:.2} MB</td><td class=\"ruta\">{}</td></tr>\n",
                        encode_text(ep_cal),
                        encode_text(&ep.audios),
                        encode_text(&ep.nombre),
                        ep_nuevo,
                        encode_text(&ep.extension.to_uppercase()),
                        encode_text(&ep.resolucion),
                        ep_cal,
                        encode_text(&ep.audios),
                        ep.tamano_mb,
                        encode_text(&ep.ruta)
                    ));
                }

                html.push_str("</tbody></table></td></tr>\n");
            }
        }
    }

    html.push_str(&format!("</tbody></table><script>{}</script></body></html>", JS));
    fs::write(&resumen.archivo_html, html)?;
    Ok(())
}
pub fn generar_indice(resumenes: &[ResumenDisco], archivo_indice: &str) -> io::Result<()> {
    let total_global_videos: usize = resumenes.iter().map(|r| r.total_videos).sum();
    let total_global_mb: f64 = resumenes.iter().map(|r| r.tamano_total_mb).sum();
    let es_primer_global = resumenes.iter().all(|r| r.es_primer_escaneo);

    let mut stats_globales = EstadisticasGraficos::default();
    let mut novedades_globales: Vec<(&str, &VideoInfo)> = Vec::new();
    let mut idiomas_globales: BTreeSet<String> = BTreeSet::new();
    let mut catalogo_js = Vec::new();

    for r in resumenes {
        stats_globales.sumar(&r.stats);
        for nov in &r.novedades {
            novedades_globales.push((r.letra_limpia.as_str(), nov));
        }
        for item in &r.items_busqueda {
            for a in item.audios.split(" / ") {
                idiomas_globales.insert(a.trim().to_string());
            }
            catalogo_js.push(serde_json::json!({
                "disco": r.letra_limpia,
                "archivo": r.archivo_html,
                "conectado": r.conectado,
                "titulo": item.titulo,
                "detalle": item.detalle,
                "formato": item.formato,
                "calidad": item.calidad,
                "audios": item.audios,
                "tamano": item.tamano,
                "ruta": item.ruta
            }));
        }
    }

    let contenido_js = format!(
        "window.CATALOGO_GLOBAL = {};",
        serde_json::to_string(&catalogo_js).unwrap_or_else(|_| "[]".to_string())
    );
    fs::write("catalogo_global.js", contenido_js)?;

    let mut html = format!(
        "<!DOCTYPE html><html lang=\"es\"><head><meta charset=\"UTF-8\"><title>Índice General de Vídeos</title><style>{} body {{ max-width: 1200px; }}</style></head><body>",
        CSS
    );

    html.push_str(&format!(
        "<h1>Inventario General de Vídeos</h1><div class=\"resumen-global\"><div class=\"resumen-item\"><span>Discos en Catálogo</span><strong>{}</strong></div><div class=\"resumen-item\"><span>Total de Vídeos</span><strong>{}</strong></div><div class=\"resumen-item\"><span>Espacio Total en Vídeos</span><strong>{}</strong></div></div>",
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
                <button class="btn-sec" onclick="limpiarFiltrosGlobal()">✖ Limpiar</button>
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

        html.push_str(&format!(
            "<a href=\"{}\" class=\"{}\"><div class=\"disco-titulo\">{}{}</div><div class=\"disco-etiqueta\">{}</div><div class=\"disco-datos\"><span><strong>{}</strong> vídeos</span><span><strong>{}</strong></span></div></a>\n",
            encode_text(&r.archivo_html),
            clase_card,
            encode_text(&r.letra_limpia),
            badge_estado,
            encode_text(&etiqueta_texto),
            r.total_videos,
            formatear_tamano(r.tamano_total_mb)
        ));
    }

    html.push_str(
        r##"</div>
        <script src="catalogo_global.js"></script>
        <script>
            function escaparHtml(str) {
                return String(str).replace(/[&<>"']/g, m => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[m]));
            }

            function limpiarFiltrosGlobal() {
                document.getElementById("buscadorGlobal").value = "";
                document.getElementById("filtroGlobalCalidad").value = "";
                document.getElementById("filtroGlobalAudio").value = "";
                buscarGlobal();
            }

            function buscarGlobal() {
                const q = document.getElementById("buscadorGlobal").value.trim().toLowerCase();
                const qCal = document.getElementById("filtroGlobalCalidad").value.toLowerCase();
                const qAud = document.getElementById("filtroGlobalAudio").value.toLowerCase();
                const cont = document.getElementById("contenedorResultados");
                const cuerpo = document.getElementById("cuerpoResultados");
                const info = document.getElementById("infoBusquedaGlobal");

                if (q.length < 2 && qCal === "" && qAud === "") {
                    cont.style.display = "none";
                    info.innerText = "";
                    return;
                }

                const datos = window.CATALOGO_GLOBAL || [];
                const coincidencias = [];
                for (let i = 0; i < datos.length; i++) {
                    const item = datos[i];
                    if (qCal !== "" && !(item.calidad || "").toLowerCase().includes(qCal)) {
                        continue;
                    }
                    if (qAud !== "") {
                        const idiomas = (item.audios || "").split(" / ").map(s => s.trim().toLowerCase());
                        if (!idiomas.includes(qAud)) continue;
                    }
                    if (q.length >= 2) {
                        const texto = (item.titulo + " " + item.disco + " " + item.formato + " " + item.ruta).toLowerCase();
                        if (!texto.includes(q)) continue;
                    }
                    coincidencias.push(item);
                    if (coincidencias.length >= 150) break;
                }

                cont.style.display = "block";
                if (coincidencias.length === 0) {
                    info.innerText = "No se encontraron coincidencias con esa combinación de filtros.";
                    cuerpo.innerHTML = "";
                    return;
                }

                info.innerText = coincidencias.length >= 150
                    ? "Mostrando los primeros 150 resultados (afina el texto o los filtros para acotar):"
                    : `Se encontraron ${coincidencias.length} coincidencias:`;

                let filas = "";
                for (const it of coincidencias) {
                    const cls = it.conectado ? "link-disco-res" : "link-disco-res link-disco-off";
                    const tagOff = it.conectado ? "" : " (Off)";
                    filas += `<tr>
                        <td><a href="${escaparHtml(it.archivo)}" class="${cls}">${escaparHtml(it.disco)}${tagOff}</a></td>
                        <td><strong>${escaparHtml(it.titulo)}</strong></td>
                        <td>${escaparHtml(it.detalle)} · <span class="badge">${escaparHtml(it.formato)}</span></td>
                        <td>${escaparHtml(it.calidad)}</td>
                        <td><span class="badge">${escaparHtml(it.audios || "-")}</span></td>
                        <td>${escaparHtml(it.tamano)}</td>
                        <td class="ruta">${escaparHtml(it.ruta)}</td>
                    </tr>`;
                }
                cuerpo.innerHTML = filas;
            }
        </script>
        </body></html>"##,
    );

    fs::write(archivo_indice, html)?;
    Ok(())
}
