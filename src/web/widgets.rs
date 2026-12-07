use crate::models::{EstadisticasGraficos, VideoInfo};
use html_escape::encode_text;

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
        "<div class=\"quesito-card\"><div class=\"quesito-titulo\">{}</div><div class=\"quesito-contenido\"><svg width=\"110\" height=\"110\" viewBox=\"0 0 100 100\" style=\"transform: rotate(-90deg); flex-shrink: 0;\">{}</svg><div class=\"leyenda\">{}</div></div></div>",
        encode_text(titulo),
        svg_circulos,
        leyenda_html
    )
}

pub fn bloque_quesitos_html(stats: &EstadisticasGraficos) -> String {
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

pub fn bloque_novedades_html(items: &[(&str, &VideoInfo)], es_primer_escaneo: bool) -> String {
    if es_primer_escaneo {
        return String::from(
            "<div class=\"novedades-box novedades-vacio\"><strong>✨ Novedades entre escaneos:</strong> Primer escaneo registrado. En futuras ejecuciones aparecerán aquí los vídeos nuevos añadidos.</div>",
        );
    }

    if items.is_empty() {
        return String::from(
            "<div class=\"novedades-box novedades-vacio\"><strong>✨ Novedades entre escaneos:</strong> No se han detectado vídeos nuevos desde el último escaneo.</div>",
        );
    }

    let mut html = format!(
        "<details class=\"novedades-box novedades-con-datos\" open><summary>✨ Novedades desde el último escaneo: <strong>{} vídeos nuevos</strong> (clic para desplegar/ocultar)</summary><div class=\"novedades-lista\"><table><thead><tr><th>Ubicación</th><th>Nombre</th><th>Formato</th><th>Resolución</th><th>Tamaño</th><th>Ruta</th></tr></thead><tbody>",
        items.len()
    );

    for (ubicacion, v) in items {
        html.push_str(&format!(
            "<tr><td><span class=\"badge\">{}</span></td><td><strong>{}</strong></td><td>{}</td><td>{}</td><td>{:.2} MB</td><td class=\"ruta\">{}</td></tr>\n",
            encode_text(ubicacion),
            encode_text(&v.nombre),
            encode_text(&v.extension.to_uppercase()),
            encode_text(&v.resolucion),
            v.tamano_mb,
            encode_text(&v.ruta)
        ));
    }

    html.push_str("</tbody></table></div></details>");
    html
}
