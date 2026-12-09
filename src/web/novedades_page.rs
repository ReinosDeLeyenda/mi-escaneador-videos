use crate::models::VideoInfo;
use crate::web::disco_page::formatear_tamano;
use crate::web::grouper::etiqueta_calidad;
use html_escape::encode_text;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;

const CSS: &str = include_str!("styles.css");
const ARCHIVO_HISTORIAL: &str = "historial_novedades.json";
const MAX_ENTRADAS: usize = 1000;

const CSS_EXTRA: &str = r##"
.tabla-nov { width: 100%; border-collapse: collapse; background: white; font-size: 0.9rem; }
.tabla-nov th { background: #0f172a; color: white; padding: 0.55rem 0.8rem; text-align: left; }
.tabla-nov td { padding: 0.55rem 0.8rem; border-bottom: 1px solid #e2e8f0; }
details.grupo-nov { margin-bottom: 1rem; background: white; border: 1px solid #e2e8f0; border-radius: 8px; padding: 0.6rem 1rem; overflow-x: auto; }
details.grupo-nov > summary { cursor: pointer; font-weight: 700; padding: 0.3rem 0; }
body.dark-mode .tabla-nov { background: #111827; }
body.dark-mode .tabla-nov th { background: #1e293b; }
body.dark-mode .tabla-nov td { border-bottom-color: #1f2937; color: #e2e8f0; }
body.dark-mode details.grupo-nov { background: #111827; border-color: #1f2937; }
"##;

const JS_NOVEDADES: &str = r##"
function actualizarTextoBotonTema() {
    const btn = document.getElementById("btnTema");
    if (!btn) return;
    const esOscuro = document.body.classList.contains("dark-mode");
    btn.innerText = esOscuro ? "\u2600\uFE0F Modo Claro" : "\uD83C\uDF19 Modo Oscuro";
}

function toggleTema() {
    const esOscuro = document.body.classList.toggle("dark-mode");
    try { localStorage.setItem("tema_videoteca", esOscuro ? "dark" : "light"); } catch (e) {}
    actualizarTextoBotonTema();
}

(function iniciarTema() {
    let guardado = null;
    try { guardado = localStorage.getItem("tema_videoteca"); } catch (e) {}
    const prefiereOscuro = window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches;
    if (guardado === "dark" || (!guardado && prefiereOscuro)) {
        document.body.classList.add("dark-mode");
    }
    actualizarTextoBotonTema();
})();

function filtrarNov() {
    const q = document.getElementById("buscadorNov").value.trim().toLowerCase();
    document.querySelectorAll("details.grupo-nov").forEach(function (g) {
        let alguna = false;
        g.querySelectorAll("tbody tr").forEach(function (tr) {
            const ok = q === "" || tr.textContent.toLowerCase().includes(q);
            tr.style.display = ok ? "" : "none";
            if (ok) alguna = true;
        });
        g.style.display = alguna ? "" : "none";
        if (q !== "" && alguna) g.open = true;
    });
}

function limpiarNov() {
    document.getElementById("buscadorNov").value = "";
    filtrarNov();
}

(function () {
    const inp = document.getElementById("buscadorNov");
    if (inp) inp.addEventListener("input", filtrarNov);
})();
"##;

#[derive(Serialize, Deserialize, Clone)]
pub struct NovedadRegistrada {
    pub fecha: String,
    pub disco: String,
    pub nombre: String,
    pub extension: String,
    pub resolucion: String,
    pub calidad: String,
    pub audios: String,
    pub tamano: String,
    pub ruta: String,
}

/// Convierte las novedades de un disco en registros para el historial (sin los videos ilegibles)
pub fn convertir(disco: &str, novedades: &[VideoInfo]) -> Vec<NovedadRegistrada> {
    let mut lista: Vec<NovedadRegistrada> = novedades
        .iter()
        .filter(|v| v.ancho > 0 && v.alto > 0)
        .map(|v| NovedadRegistrada {
            fecha: String::new(),
            disco: disco.to_string(),
            nombre: v.nombre.clone(),
            extension: v.extension.to_uppercase(),
            resolucion: v.resolucion.clone(),
            calidad: etiqueta_calidad(v.ancho, v.alto).to_string(),
            audios: v.audios.clone(),
            tamano: formatear_tamano(v.tamano_mb),
            ruta: v.ruta.clone(),
        })
        .collect();
    lista.sort_by(|a, b| a.ruta.to_lowercase().cmp(&b.ruta.to_lowercase()));
    lista
}

fn cargar_historial() -> Vec<NovedadRegistrada> {
    fs::read_to_string(ARCHIVO_HISTORIAL)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn guardar_historial(historial: &[NovedadRegistrada]) {
    if let Ok(json) = serde_json::to_string(historial) {
        let _ = fs::write(ARCHIVO_HISTORIAL, json);
    }
}

/// Anade las novedades del escaneo al historial (las mas recientes primero) y regenera la pagina
pub fn registrar_y_generar(nuevas: Vec<NovedadRegistrada>, archivo_indice: &str) {
    let mut historial = cargar_historial();

    if !nuevas.is_empty() {
        let fecha = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
        let mut combinado: Vec<NovedadRegistrada> = nuevas
            .into_iter()
            .map(|mut n| {
                n.fecha = fecha.clone();
                n
            })
            .collect();
        combinado.append(&mut historial);
        combinado.truncate(MAX_ENTRADAS);
        historial = combinado;
        guardar_historial(&historial);
    }

    let _ = generar_pagina(&historial, archivo_indice);
}

fn generar_pagina(historial: &[NovedadRegistrada], archivo_indice: &str) -> io::Result<()> {
    let mut grupos: Vec<(&str, Vec<&NovedadRegistrada>)> = Vec::new();
    for n in historial {
        let es_nuevo_grupo = match grupos.last() {
            Some((f, _)) => *f != n.fecha.as_str(),
            None => true,
        };
        if es_nuevo_grupo {
            grupos.push((n.fecha.as_str(), vec![n]));
        } else if let Some(ultimo) = grupos.last_mut() {
            ultimo.1.push(n);
        }
    }

    let mut html = String::new();
    html.push_str("<!DOCTYPE html><html lang=\"es\"><head><meta charset=\"UTF-8\"><title>\u{DA}ltimas novedades</title><style>");
    html.push_str(CSS);
    html.push_str(CSS_EXTRA);
    html.push_str("</style></head><body>");

    html.push_str(&format!(
        "<div class=\"top-bar\"><div><h1>\u{1F195} \u{DA}ltimas novedades</h1><div class=\"stats\">{} v\u{ED}deos nuevos en {} escaneos (se conservan los \u{FA}ltimos {})</div></div><div style=\"display:flex;gap:0.6rem;align-items:center;\"><button id=\"btnTema\" class=\"btn-tema\" onclick=\"toggleTema()\">\u{1F319} Modo Oscuro</button><a href=\"{}\" class=\"btn-volver\">\u{2190} Volver al \u{CD}ndice</a></div></div>",
        historial.len(),
        grupos.len(),
        MAX_ENTRADAS,
        encode_text(archivo_indice)
    ));

    html.push_str("<div class=\"controles-tabla barra-filtros\"><input type=\"text\" id=\"buscadorNov\" placeholder=\"Filtrar por t\u{ED}tulo, disco o ruta...\"><button class=\"btn-sec\" onclick=\"limpiarNov()\">\u{2716} Limpiar</button></div>");

    if grupos.is_empty() {
        html.push_str("<p>Todav\u{ED}a no hay novedades registradas. Aparecer\u{E1}n aqu\u{ED} tras el pr\u{F3}ximo escaneo que encuentre v\u{ED}deos nuevos.</p>");
    }

    for (i, (fecha, lista)) in grupos.iter().enumerate() {
        let mut filas = String::new();
        for n in lista {
            filas.push_str(&format!(
                "<tr><td><strong>{}</strong></td><td>{}</td><td><span class=\"badge\">{}</span></td><td>{} ({})</td><td><span class=\"badge\">{}</span></td><td>{}</td><td class=\"ruta\">{}</td></tr>\n",
                encode_text(&n.disco),
                encode_text(&n.nombre),
                encode_text(&n.extension),
                encode_text(&n.resolucion),
                encode_text(&n.calidad),
                encode_text(&n.audios),
                encode_text(&n.tamano),
                encode_text(&n.ruta)
            ));
        }
        let abierto = if i < 3 { " open" } else { "" };
        html.push_str(&format!(
            "<details class=\"grupo-nov\"{}><summary>\u{1F4C5} {} \u{2014} {} v\u{ED}deos nuevos</summary><table class=\"tabla-nov\"><thead><tr><th>Disco</th><th>Archivo</th><th>Formato</th><th>Resoluci\u{F3}n</th><th>Audio</th><th>Tama\u{F1}o</th><th>Ruta</th></tr></thead><tbody>{}</tbody></table></details>\n",
            abierto,
            encode_text(*fecha),
            lista.len(),
            filas
        ));
    }

    html.push_str("<script>");
    html.push_str(JS_NOVEDADES);
    html.push_str("</script></body></html>");

    let ruta = crate::web::ruta_web("novedades.html");
    crate::web::escribir_si_cambia(ruta, html)?;
    Ok(())
}
