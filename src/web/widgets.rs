use crate::models::{EstadisticasGraficos, VideoInfo};
use crate::web::disco_page::formatear_tamano;
use crate::web::grouper::etiqueta_calidad;
use html_escape::encode_text;

pub fn generar_svg_quesito(
    titulo: &str,
    tipo_filtro: &str,
    segmentos: &[(&str, usize, &str)],
) -> String {
    let total: usize = segmentos.iter().map(|s| s.1).sum();
    if total == 0 {
        return String::new();
    }

    let radio = 36.0_f64;
    let circunferencia = 2.0 * std::f64::consts::PI * radio;
    let mut acumulado = 0.0_f64;
    let mut circulos_svg = String::new();
    let mut leyenda_html = String::new();

    for (etiqueta, valor, color) in segmentos {
        let pct = (*valor as f64 / total as f64) * 100.0;
        let esc_tipo = encode_text(tipo_filtro);
        let esc_etiqueta = encode_text(etiqueta);
        let accion_click = if *valor > 0 {
            format!("onclick=\"filtrarDesdeQuesito('{}', '{}')\"", esc_tipo, esc_etiqueta)
        } else {
            String::new()
        };
        let clase_click = if *valor > 0 { " quesito-clicable" } else { "" };

        if *valor > 0 {
            let longitud = (*valor as f64 / total as f64) * circunferencia;
            let offset = -acumulado;
            circulos_svg.push_str(&format!(
                "<circle class=\"sector-quesito\" {} r=\"{}\" cx=\"50\" cy=\"50\" fill=\"transparent\" stroke=\"{}\" stroke-width=\"16\" stroke-dasharray=\"{:.2} {:.2}\" stroke-dashoffset=\"{:.2}\"><title>{}: {} ({:.1}%)</title></circle>",
                accion_click, radio, color, longitud, circunferencia, offset, esc_etiqueta, valor, pct
            ));
            acumulado += longitud;
        }
        leyenda_html.push_str(&format!(
            "<div class=\"leyenda-item{}\" {}><span class=\"leyenda-color\" style=\"background:{};\"></span><span>{}</span><strong>{} ({:.1}%)</strong></div>",
            clase_click, accion_click, color, esc_etiqueta, valor, pct
        ));
    }

    format!(
        "<div class=\"grafico-card\" data-tipo=\"{}\"><h3>{}</h3><div class=\"grafico-contenido\"><svg viewBox=\"0 0 100 100\" class=\"donut-svg\" style=\"transform: rotate(-90deg);\"><circle r=\"{}\" cx=\"50\" cy=\"50\" fill=\"transparent\" stroke=\"#e2e8f0\" stroke-width=\"16\" />{}</svg><div class=\"leyenda\">{}</div></div></div>",
        encode_text(tipo_filtro),
        encode_text(titulo),
        radio,
        circulos_svg,
        leyenda_html
    )
}

/// Deja como maximo 4 segmentos: los 3 mayores y "Otros" con el resto
fn agrupar_en_otros<'a>(
    ordenados: Vec<(&'a str, usize, &'a str)>,
    otros_previos: usize,
) -> Vec<(&'a str, usize, &'a str)> {
    let hay_otros = otros_previos > 0;
    if ordenados.len() + usize::from(hay_otros) <= 4 {
        let mut v = ordenados;
        if hay_otros {
            v.push(("Otros", otros_previos, "#94a3b8"));
        }
        return v;
    }
    let mut v: Vec<(&'a str, usize, &'a str)> = ordenados.iter().take(3).cloned().collect();
    let resto: usize = ordenados.iter().skip(3).map(|s| s.1).sum::<usize>() + otros_previos;
    v.push(("Otros", resto, "#94a3b8"));
    v
}
pub fn bloque_quesitos_html(stats: &EstadisticasGraficos) -> String {
    let mut calidades_nombradas: Vec<(&str, usize, &str)> = vec![
        ("UHD (4K)", stats.uhd, "#8b5cf6"),
        ("FHD (1080p)", stats.fhd, "#2563eb"),
        ("HD (720p)", stats.hd, "#10b981"),
        ("SD (576p)", stats.sd576, "#f59e0b"),
        ("SD (480p)", stats.sd480, "#f97316"),
        ("SD (<480p)", stats.sd_menos, "#ef4444"),
    ];
    calidades_nombradas.retain(|s| s.1 > 0);
    calidades_nombradas.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    // Maximo 4 segmentos: las 3 calidades mas frecuentes y "Otros" con el resto
    let segs_calidad = agrupar_en_otros(calidades_nombradas, stats.otras_calidades);
    let q_calidad = generar_svg_quesito("Distribuci\u{F3}n por Calidad", "calidad", &segs_calidad);
    let q_formato = generar_svg_quesito(
        "Distribución por Formato",
        "formato",
        &[
            ("MKV", stats.mkv, "#0ea5e9"),
            ("MP4", stats.mp4, "#f59e0b"),
            ("AVI", stats.avi, "#ef4444"),
            ("Otros", stats.otros_formatos, "#64748b"),
        ],
    );

    let mut lista_idiomas: Vec<(&str, usize)> = stats
        .idiomas
        .iter()
        .filter(|(k, _)| *k != "-" && *k != "Sin audio" && !k.is_empty())
        .map(|(k, v)| (k.as_str(), *v))
        .collect();

    lista_idiomas.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));

    let colores_idiomas = ["#ec4899", "#14b8a6", "#f97316", "#64748b"];
    let mut segs_idiomas: Vec<(&str, usize, &str)> = Vec::new();
    let mut otros_count = 0_usize;

    for (idx, (lang, count)) in lista_idiomas.into_iter().enumerate() {
        if idx < 3 {
            segs_idiomas.push((lang, count, colores_idiomas[idx]));
        } else {
            otros_count += count;
        }
    }
    if otros_count > 0 {
        segs_idiomas.push(("Otros", otros_count, colores_idiomas[3]));
    }

    let q_idiomas = generar_svg_quesito("Distribución por Idioma", "idioma", &segs_idiomas);

    // Canales: maximo 4 segmentos (los 3 mayores y "Otros" con el resto)
    let mut canales_nombrados: Vec<(&str, usize, &str)> = vec![
        ("5.1", stats.surround_51, "#6366f1"),
        ("7.1", stats.siete_uno, "#8b5cf6"),
        ("Stereo", stats.stereo, "#06b6d4"),
        ("2.1", stats.dos_uno, "#14b8a6"),
        ("Mono", stats.mono, "#eab308"),
        ("Atmos", stats.atmos, "#ec4899"),
        ("DTS:X", stats.dtsx, "#f97316"),
        ("Inmersivo", stats.inmersivo, "#22c55e"),
    ];
    canales_nombrados.retain(|s| s.1 > 0);
    canales_nombrados.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    let segs_canales = agrupar_en_otros(canales_nombrados, stats.otros_canales);
    let q_canales = generar_svg_quesito("Distribuci\u{F3}n por Canales", "canales", &segs_canales);

    // Codec de video: los 3 mas frecuentes y "Otros"
    let mut lista_codecs: Vec<(&str, usize)> = stats
        .codecs
        .iter()
        .filter(|(k, _)| !k.is_empty() && k.as_str() != "Desconocido")
        .map(|(k, v)| (k.as_str(), *v))
        .collect();
    lista_codecs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    let colores_codecs = ["#3b82f6", "#f59e0b", "#10b981", "#64748b"];
    let mut segs_codecs: Vec<(&str, usize, &str)> = Vec::new();
    let mut otros_codecs = 0_usize;
    for (idx, (nombre, n)) in lista_codecs.into_iter().enumerate() {
        if idx < 3 {
            segs_codecs.push((nombre, n, colores_codecs[idx]));
        } else {
            otros_codecs += n;
        }
    }
    if otros_codecs > 0 {
        segs_codecs.push(("Otros", otros_codecs, colores_codecs[3]));
    }
    let q_codec = generar_svg_quesito("Distribuci\u{F3}n por C\u{F3}dec", "codec", &segs_codecs);

    let q_subs = generar_svg_quesito(
        "Distribuci\u{F3}n por Subt\u{ED}tulos",
        "subtitulos",
        &[
            ("Integrados", stats.subs_integrados, "#6366f1"),
            ("Separados", stats.subs_separados, "#14b8a6"),
            ("Quemados", stats.subs_quemados, "#f97316"),
            ("No", stats.subs_no, "#94a3b8"),
        ],
    );

    format!(
        "<div class=\"graficos-grid\">{}{}{}{}{}{}</div>",
        q_calidad, q_formato, q_idiomas, q_canales, q_codec, q_subs
    )
}

pub fn bloque_novedades_html(novedades: &[(&str, &VideoInfo)], es_primer_escaneo: bool) -> String {
    if es_primer_escaneo || novedades.is_empty() {
        return String::new();
    }

    let mut filas = String::new();
    for (disco, v) in novedades.iter().take(60) {
        filas.push_str(&format!(
            "<tr><td><strong>{}</strong></td><td>{}</td><td><span class=\"badge\">{}</span></td><td>{} ({})</td><td><span class=\"badge\">{} ({})</span></td><td>{}</td><td class=\"ruta\">{}</td></tr>\n",
            encode_text(disco),
            encode_text(&v.nombre),
            encode_text(&v.extension.to_uppercase()),
            encode_text(&v.resolucion),
            etiqueta_calidad(v.ancho, v.alto),
            encode_text(&v.audios),
            encode_text(&v.canales),
            formatear_tamano(v.tamano_mb),
            encode_text(&v.ruta)
        ));
    }

    let extra = if novedades.len() > 60 {
        format!(
            "<div style=\"margin-top:0.6rem;font-size:0.85rem;color:#166534;\">... y {} vídeos nuevos más.</div>",
            novedades.len() - 60
        )
    } else {
        String::new()
    };

    format!(
        "<details class=\"novedades-box\" open><summary>🆕 Novedades detectadas en este escaneo ({} vídeos nuevos)</summary><div class=\"novedades-tabla-wrap\"><table><thead><tr><th>Ubicación</th><th>Archivo</th><th>Formato</th><th>Calidad</th><th>Audio</th><th>Tamaño</th><th>Ruta</th></tr></thead><tbody>{}</tbody></table>{}</div></details>",
        novedades.len(),
        filas,
        extra
    )
}
