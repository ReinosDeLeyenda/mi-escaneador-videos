use crate::models::{EstadisticasGraficos, ResumenDisco, VideoInfo};
use html_escape::encode_text;
use std::fs;
use std::io;

pub fn formatear_tamano(mb: f64) -> String {
    if mb >= 1024.0 {
        format!("{:.2} GB", mb / 1024.0)
    } else {
        format!("{:.2} MB", mb)
    }
}

fn construir_quesito_svg(titulo: &str, segmentos: &[(&str, usize, &str)]) -> String {
    let total: usize = segmentos.iter().map(|s| s.1).sum();
    let radio = 36.0_f64;
    let circunferencia = 2.0 * std::f64::consts::PI * radio;

    let mut svg_circulos = String::new();
    let mut leyenda_html = String::new();
    let mut acumulado = 0.0_f64;

    if total == 0 {
        svg_circulos.push_str(&format!(
            "<circle r=\"{}\" cx=\"50\" cy=\"50\" fill=\"transparent\" stroke=\"#e2e8f0\" stroke-width=\"16\" />",
            radio
        ));
    } else {
        for (etiqueta, valor, color) in segmentos {
            let porcentaje = (*valor as f64 / total as f64) * 100.0;
            if *valor > 0 {
                let longitud = (*valor as f64 / total as f64) * circunferencia;
                let offset = -acumulado;
                svg_circulos.push_str(&format!(
                    "<circle r=\"{:.2}\" cx=\"50\" cy=\"50\" fill=\"transparent\" stroke=\"{}\" stroke-width=\"16\" stroke-dasharray=\"{:.2} {:.2}\" stroke-dashoffset=\"{:.2}\"><title>{}: {} ({:.1}%)</title></circle>\n",
                    radio, color, longitud, circunferencia, offset, etiqueta, valor, porcentaje
                ));
                acumulado += longitud;
            }

            leyenda_html.push_str(&format!(
                "<div class=\"leyenda-item\"><span class=\"dot\" style=\"background:{}\"></span><span class=\"leyenda-lbl\">{}</span><strong>{}</strong> <span class=\"leyenda-pct\">({:.1}%)</span></div>\n",
                color, etiqueta, valor, porcentaje
            ));
        }
    }

    format!(
        r##"<div class="quesito-card">
            <div class="quesito-titulo">{}</div>
            <div class="quesito-contenido">
                <svg width="110" height="110" viewBox="0 0 100 100" style="transform: rotate(-90deg); flex-shrink: 0;">
                    {}
                </svg>
                <div class="leyenda">
                    {}
                </div>
            </div>
        </div>"##,
        encode_text(titulo),
        svg_circulos,
        leyenda_html
    )
}

fn bloque_quesitos_html(stats: &EstadisticasGraficos) -> String {
    let q_calidades = construir_quesito_svg(
        "Calidades de Vídeo",
        &[
            ("UHD (4K)", stats.uhd, "#7c3aed"),
            ("FHD (1080p)", stats.fhd, "#2563eb"),
            ("HD (720p)", stats.hd, "#0d9488"),
            ("Otras", stats.otras_calidades, "#94a3b8"),
        ],
    );

    let q_formatos = construir_quesito_svg(
        "Tipo de Archivos",
        &[
            ("MKV", stats.mkv, "#ea580c"),
            ("MP4", stats.mp4, "#16a34a"),
            ("AVI", stats.avi, "#eab308"),
            ("Otros", stats.otros_formatos, "#64748b"),
        ],
    );

    format!(
        "<div class=\"quesitos-grid\">\n{}\n{}\n</div>\n",
        q_calidades, q_formatos
    )
}

fn bloque_novedades_html(items: &[(&str, &VideoInfo)], es_primer_escaneo: bool) -> String {
    if es_primer_escaneo {
        return String::from(
            r##"<div class="novedades-box novedades-vacio">
                <strong>✨ Novedades entre escaneos:</strong> Primer escaneo registrado. En futuras ejecuciones aparecerán aquí los vídeos nuevos añadidos.
            </div>"##,
        );
    }

    if items.is_empty() {
        return String::from(
            r##"<div class="novedades-box novedades-vacio">
                <strong>✨ Novedades entre escaneos:</strong> No se han detectado vídeos nuevos desde el último escaneo.
            </div>"##,
        );
    }

    let mut html = format!(
        r##"<details class="novedades-box novedades-con-datos" open>
            <summary>✨ Novedades desde el último escaneo: <strong>{} vídeos nuevos</strong> (clic para desplegar/ocultar)</summary>
            <div class="novedades-lista">
                <table>
                    <thead>
                        <tr>
                            <th>Ubicación</th>
                            <th>Nombre</th>
                            <th>Formato</th>
                            <th>Resolución</th>
                            <th>Tamaño</th>
                            <th>Ruta</th>
                        </tr>
                    </thead>
                    <tbody>
"##,
        items.len()
    );

    for (ubicacion, v) in items {
        html.push_str(&format!(
            "<tr>
                <td><span class=\"badge\">{}</span></td>
                <td><strong>{}</strong></td>
                <td>{}</td>
                <td>{}</td>
                <td>{:.2} MB</td>
                <td class=\"ruta\">{}</td>
            </tr>\n",
            encode_text(ubicacion),
            encode_text(&v.nombre),
            encode_text(&v.extension.to_uppercase()),
            encode_text(&v.resolucion),
            v.tamano_mb,
            encode_text(&v.ruta)
        ));
    }

    html.push_str(
        r##"                    </tbody>
                </table>
            </div>
        </details>"##,
    );

    html
}

const CSS_COMUN: &str = r##"
        .quesitos-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(310px, 1fr)); gap: 1.2rem; margin-bottom: 1.2rem; }
        .quesito-card { background: white; border: 1px solid #e2e8f0; border-radius: 8px; padding: 1rem 1.3rem; box-shadow: 0 2px 5px rgba(0,0,0,0.04); }
        .quesito-titulo { font-weight: 700; color: #0f172a; margin-bottom: 0.7rem; font-size: 0.95rem; border-bottom: 1px solid #f1f5f9; padding-bottom: 0.4rem; }
        .quesito-contenido { display: flex; align-items: center; gap: 1.4rem; }
        .leyenda { display: flex; flex-direction: column; gap: 0.35rem; font-size: 0.88rem; width: 100%; }
        .leyenda-item { display: flex; align-items: center; gap: 0.5rem; }
        .dot { width: 11px; height: 11px; border-radius: 50%; flex-shrink: 0; }
        .leyenda-lbl { flex-grow: 1; color: #334155; }
        .leyenda-pct { color: #64748b; font-size: 0.82rem; }
        .novedades-box { border-radius: 8px; padding: 0.9rem 1.2rem; margin-bottom: 1.5rem; font-size: 0.95rem; }
        .novedades-vacio { background: #f1f5f9; border: 1px solid #cbd5e1; color: #475569; }
        .novedades-con-datos { background: #f0fdf4; border: 1px solid #86efac; color: #14532d; }
        .novedades-con-datos summary { cursor: pointer; font-size: 1rem; user-select: none; }
        .novedades-lista { margin-top: 0.9rem; max-height: 280px; overflow-y: auto; background: white; border-radius: 6px; border: 1px solid #bbf7d0; }
        .novedades-lista table { width: 100%; border-collapse: collapse; font-size: 0.88rem; }
        .novedades-lista th { background: #166534; color: white; padding: 0.55rem 0.8rem; text-align: left; position: sticky; top: 0; }
        .novedades-lista td { padding: 0.55rem 0.8rem; border-bottom: 1px solid #e2e8f0; color: #1e293b; }
        .badge-nuevo { background: #16a34a; color: white; padding: 0.15rem 0.45rem; border-radius: 4px; font-size: 0.72em; font-weight: 700; margin-left: 0.4rem; }
"##;

pub fn generar_html_disco(
    resumen: &ResumenDisco,
    videos: &[VideoInfo],
    archivo_indice: &str,
) -> io::Result<()> {
    let mut html = String::from(
        r##"<!DOCTYPE html>
<html lang="es">
<head>
    <meta charset="UTF-8">
    <title>Vídeos en "##,
    );

    html.push_str(&encode_text(&resumen.letra_limpia));
    html.push_str(
        r##"</title>
    <style>
        body { font-family: 'Segoe UI', system-ui, sans-serif; margin: 2rem; background: #f8fafc; color: #1e293b; }
        .top-bar { display: flex; justify-content: space-between; align-items: center; margin-bottom: 1rem; }
        .btn-volver { display: inline-block; padding: 0.6rem 1.1rem; background: #0f172a; color: white; text-decoration: none; border-radius: 6px; font-weight: 600; font-size: 0.9rem; }
        .btn-volver:hover { background: #334155; }
        h1 { color: #0f172a; margin: 0.2rem 0; }
        .stats { margin-bottom: 1rem; font-size: 1.05rem; color: #475569; }
        input { padding: 0.6rem 1rem; width: 380px; margin-bottom: 1.2rem; border: 1px solid #cbd5e1; border-radius: 6px; font-size: 0.95rem; }
        table#tabla { width: 100%; border-collapse: collapse; background: white; box-shadow: 0 2px 6px rgba(0,0,0,0.06); border-radius: 8px; overflow: hidden; }
        table#tabla th, table#tabla td { padding: 0.85rem 1rem; text-align: left; border-bottom: 1px solid #e2e8f0; }
        table#tabla th { background: #0f172a; color: white; cursor: pointer; user-select: none; }
        table#tabla th:hover { background: #1e293b; }
        table#tabla th::after { content: ' ⇅'; font-size: 0.8em; opacity: 0.6; }
        table#tabla tr:hover { background: #f1f5f9; }
        .badge { padding: 0.25rem 0.6rem; border-radius: 4px; font-size: 0.8em; font-weight: 600; background: #e2e8f0; color: #334155; }
        .ruta { font-size: 0.85rem; color: #64748b; word-break: break-all; }
"##,
    );
    html.push_str(CSS_COMUN);
    html.push_str(
        r##"    </style>
</head>
<body>
    <div class="top-bar">
        <div>
            <h1>"##,
    );

    html.push_str(&encode_text(&resumen.letra_limpia));
    if !resumen.etiqueta.is_empty() {
        html.push_str(&format!(" ({})", encode_text(&resumen.etiqueta)));
    }
    html.push_str(&format!(
        r##"</h1>
            <div class="stats">Vídeos encontrados: <strong>{}</strong> | Espacio total: <strong>{}</strong></div>
        </div>
        <a href="{}" class="btn-volver">← Volver al Índice</a>
    </div>
"##,
        resumen.total_videos,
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

    html.push_str(
        r##"    <input type="text" id="buscador" onkeyup="filtrar()" placeholder="Filtrar por nombre, formato, resolución o ruta...">
    <table id="tabla">
        <thead>
            <tr>
                <th onclick="ordenarTabla(0, 'texto')">Nombre</th>
                <th onclick="ordenarTabla(1, 'texto')">Formato</th>
                <th onclick="ordenarTabla(2, 'numero')">Resolución</th>
                <th onclick="ordenarTabla(3, 'numero')">Tamaño (MB)</th>
                <th onclick="ordenarTabla(4, 'texto')">Ruta Completa</th>
            </tr>
        </thead>
        <tbody>
"##,
    );

    for v in videos {
        let etiqueta_nuevo = if v.es_nuevo && !resumen.es_primer_escaneo {
            "<span class=\"badge-nuevo\">NUEVO</span>"
        } else {
            ""
        };

        html.push_str(&format!(
            "<tr>
                <td><strong>{}</strong>{}</td>
                <td><span class=\"badge\">{}</span></td>
                <td data-valor=\"{}\">{}</td>
                <td data-valor=\"{:.4}\">{:.2} MB</td>
                <td class=\"ruta\">{}</td>
            </tr>\n",
            encode_text(&v.nombre),
            etiqueta_nuevo,
            encode_text(&v.extension.to_uppercase()),
            v.pixeles_totales,
            encode_text(&v.resolucion),
            v.tamano_mb,
            v.tamano_mb,
            encode_text(&v.ruta)
        ));
    }

    html.push_str(
        r##"        </tbody>
    </table>
    <script>
        function filtrar() {
            const filtro = document.getElementById("buscador").value.toLowerCase();
            const filas = document.querySelectorAll("#tabla tbody tr");
            filas.forEach(fila => {
                const texto = fila.innerText.toLowerCase();
                fila.style.display = texto.includes(filtro) ? "" : "none";
            });
        }

        let ordenAscendente = true;
        function ordenarTabla(columna, tipo) {
            const tabla = document.getElementById("tabla");
            const tbody = tabla.querySelector("tbody");
            const filas = Array.from(tbody.querySelectorAll("tr"));

            filas.sort((a, b) => {
                const celdaA = a.children[columna];
                const celdaB = b.children[columna];

                let valA = tipo === 'numero' ? parseFloat(celdaA.getAttribute('data-valor')) || 0 : celdaA.innerText.toLowerCase();
                let valB = tipo === 'numero' ? parseFloat(celdaB.getAttribute('data-valor')) || 0 : celdaB.innerText.toLowerCase();

                if (valA < valB) return ordenAscendente ? -1 : 1;
                if (valA > valB) return ordenAscendente ? 1 : -1;
                return 0;
            });

            ordenAscendente = !ordenAscendente;
            filas.forEach(fila => tbody.appendChild(fila));
        }
    </script>
</body>
</html>"##,
    );

    fs::write(&resumen.archivo_html, html)?;
    Ok(())
}

pub fn generar_indice(resumenes: &[ResumenDisco], archivo_indice: &str) -> io::Result<()> {
    let total_global_videos: usize = resumenes.iter().map(|r| r.total_videos).sum();
    let total_global_mb: f64 = resumenes.iter().map(|r| r.tamano_total_mb).sum();
    let es_primer_global = resumenes.iter().all(|r| r.es_primer_escaneo);

    let mut stats_globales = EstadisticasGraficos::default();
    let mut novedades_globales: Vec<(&str, &VideoInfo)> = Vec::new();

    for r in resumenes {
        stats_globales.sumar(&r.stats);
        for nov in &r.novedades {
            novedades_globales.push((r.letra_limpia.as_str(), nov));
        }
    }

    let mut html = format!(
        r##"<!DOCTYPE html>
<html lang="es">
<head>
    <meta charset="UTF-8">
    <title>Índice General de Vídeos</title>
    <style>
        body {{ font-family: 'Segoe UI', system-ui, sans-serif; margin: 2rem; background: #f8fafc; color: #1e293b; max-width: 1150px; }}
        h1 {{ color: #0f172a; margin-bottom: 0.6rem; }}
        .resumen-global {{ background: #0f172a; color: white; padding: 1.2rem 1.5rem; border-radius: 8px; margin-bottom: 1.5rem; display: flex; gap: 3rem; }}
        .resumen-item span {{ display: block; font-size: 0.85rem; color: #94a3b8; }}
        .resumen-item strong {{ font-size: 1.5rem; }}
        .grid {{ display: grid; grid-template-columns: repeat(auto-fill, minmax(280px, 1fr)); gap: 1.2rem; }}
        .card {{ background: white; border: 1px solid #e2e8f0; border-radius: 8px; padding: 1.4rem; box-shadow: 0 2px 5px rgba(0,0,0,0.04); text-decoration: none; color: inherit; display: block; }}
        .card:hover {{ border-color: #0f172a; box-shadow: 0 6px 14px rgba(0,0,0,0.08); }}
        .disco-titulo {{ font-size: 1.25rem; font-weight: 700; color: #0f172a; margin-bottom: 0.3rem; }}
        .disco-etiqueta {{ font-size: 0.9rem; color: #64748b; margin-bottom: 1rem; }}
        .disco-datos {{ display: flex; justify-content: space-between; border-top: 1px solid #f1f5f9; padding-top: 0.8rem; font-size: 0.95rem; }}
        .badge {{ padding: 0.2rem 0.5rem; border-radius: 4px; font-size: 0.8em; font-weight: 600; background: #e2e8f0; color: #334155; }}
        .ruta {{ font-size: 0.82rem; color: #64748b; word-break: break-all; }}
{}
    </style>
</head>
<body>
    <h1>Inventario General de Vídeos</h1>
    <div class="resumen-global">
        <div class="resumen-item">
            <span>Ubicaciones Analizadas</span>
            <strong>{}</strong>
        </div>
        <div class="resumen-item">
            <span>Total de Vídeos</span>
            <strong>{}</strong>
        </div>
        <div class="resumen-item">
            <span>Espacio Total en Vídeos</span>
            <strong>{}</strong>
        </div>
    </div>
"##,
        CSS_COMUN,
        resumenes.len(),
        total_global_videos,
        formatear_tamano(total_global_mb)
    );

    html.push_str(&bloque_quesitos_html(&stats_globales));
    html.push_str(&bloque_novedades_html(
        &novedades_globales,
        es_primer_global,
    ));
    html.push_str("    <div class=\"grid\">\n");

    for r in resumenes {
        let etiqueta_texto = if r.etiqueta.is_empty() {
            "Sin etiqueta".to_string()
        } else {
            r.etiqueta.clone()
        };

        let badge_nov_disco = if !r.novedades.is_empty() {
            format!(
                "<span class=\"badge-nuevo\">+{}</span>",
                r.novedades.len()
            )
        } else {
            String::new()
        };

        html.push_str(&format!(
            "<a href=\"{}\" class=\"card\">\n",
            encode_text(&r.archivo_html)
        ));
        html.push_str(&format!(
            "<div class=\"disco-titulo\">{}{}</div>\n",
            encode_text(&r.letra_limpia),
            badge_nov_disco
        ));
        html.push_str(&format!(
            "<div class=\"disco-etiqueta\">{}</div>\n",
            encode_text(&etiqueta_texto)
        ));
        html.push_str(&format!(
            "<div class=\"disco-datos\"><span><strong>{}</strong> vídeos</span><span><strong>{}</strong></span></div>\n",
            r.total_videos,
            formatear_tamano(r.tamano_total_mb)
        ));
        html.push_str("</a>\n");
    }

    html.push_str("    </div>\n</body>\n</html>");

    fs::write(archivo_indice, html)?;
    Ok(())
}
