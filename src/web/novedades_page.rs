use crate::models::VideoInfo;
use crate::web::disco_page::formatear_tamano;
use crate::web::grouper::etiqueta_calidad;
use html_escape::encode_text;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io;

const CSS: &str = include_str!("styles.css");
const ARCHIVO_HISTORIAL: &str = "historial_novedades.json";
const MAX_POR_TIPO: usize = 1000;

/// (tipo interno, archivo de la pagina, texto de la pestana)
const TIPOS: [(&str, &str, &str); 3] = [
    ("Video", "novedades.html", "\u{1F3AC} V\u{ED}deos"),
    ("Musica", "novedades_musica.html", "\u{1F3B5} M\u{FA}sica"),
    (
        "Documentos",
        "novedades_documentos.html",
        "\u{1F4C4} Documentos / c\u{F3}mics",
    ),
];

const CSS_EXTRA: &str = r##"
.tabla-nov { width: 100%; border-collapse: collapse; background: white; font-size: 0.9rem; }
.tabla-nov th { background: #0f172a; color: white; padding: 0.55rem 0.8rem; text-align: left; }
.tabla-nov td { padding: 0.55rem 0.8rem; border-bottom: 1px solid #e2e8f0; }
details.grupo-nov { margin-bottom: 1rem; background: white; border: 1px solid #e2e8f0; border-radius: 8px; padding: 0.6rem 1rem; overflow-x: auto; }
details.grupo-nov > summary { cursor: pointer; font-weight: 700; padding: 0.3rem 0; }
.pestanas-nov { display: flex; flex-wrap: wrap; gap: 0.5rem; margin: 0 0 1rem 0; }
.pestana-nov { padding: 0.55rem 1rem; border-radius: 6px; background: #e2e8f0; color: #0f172a; text-decoration: none; font-weight: 600; }
.pestana-nov.activa { background: #0f172a; color: white; }
body.dark-mode .tabla-nov { background: #111827; }
body.dark-mode .tabla-nov th { background: #1e293b; }
body.dark-mode .tabla-nov td { border-bottom-color: #1f2937; color: #e2e8f0; }
body.dark-mode details.grupo-nov { background: #111827; border-color: #1f2937; }
body.dark-mode .pestana-nov { background: #1e293b; color: #e2e8f0; }
body.dark-mode .pestana-nov.activa { background: #2563eb; color: white; }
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
    /// "Video", "Musica" o "Documentos" (vacio en el historial antiguo = Video)
    #[serde(default)]
    pub tipo: String,
    pub disco: String,
    pub nombre: String,
    pub extension: String,
    pub resolucion: String,
    pub calidad: String,
    pub audios: String,
    pub tamano: String,
    pub ruta: String,
}

fn tipo_de(n: &NovedadRegistrada) -> &str {
    if n.tipo.is_empty() {
        "Video"
    } else {
        n.tipo.as_str()
    }
}

/// Convierte las novedades de video de un disco en registros (sin los videos ilegibles)
pub fn convertir(disco: &str, novedades: &[VideoInfo]) -> Vec<NovedadRegistrada> {
    let mut lista: Vec<NovedadRegistrada> = novedades
        .iter()
        .filter(|v| v.ancho > 0 && v.alto > 0)
        .map(|v| NovedadRegistrada {
            fecha: String::new(),
            tipo: "Video".to_string(),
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

/// Convierte la musica y los documentos nuevos de un disco en registros
pub fn convertir_otros(disco: &str, items: &[VideoInfo]) -> Vec<NovedadRegistrada> {
    let mut lista: Vec<NovedadRegistrada> = items
        .iter()
        .map(|v| NovedadRegistrada {
            fecha: String::new(),
            tipo: if v.categoria == "Musica" {
                "Musica".to_string()
            } else {
                "Documentos".to_string()
            },
            disco: disco.to_string(),
            nombre: v.nombre.clone(),
            extension: v.extension.to_uppercase(),
            resolucion: "-".to_string(),
            calidad: "-".to_string(),
            audios: "-".to_string(),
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

/// Anade las novedades del escaneo al historial (las mas recientes primero) y regenera las tres paginas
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

        let mut contadores: HashMap<String, usize> = HashMap::new();
        combinado.retain(|n| {
            let c = contadores.entry(tipo_de(n).to_string()).or_insert(0);
            *c += 1;
            *c <= MAX_POR_TIPO
        });
        historial = combinado;
        guardar_historial(&historial);
    }

    for (tipo, archivo, _) in TIPOS {
        let _ = generar_pagina(tipo, archivo, &historial, archivo_indice);
    }
}

fn generar_pagina(
    tipo_actual: &str,
    archivo_actual: &str,
    historial: &[NovedadRegistrada],
    archivo_indice: &str,
) -> io::Result<()> {
    let lista_tipo: Vec<&NovedadRegistrada> = historial
        .iter()
        .filter(|n| tipo_de(n) == tipo_actual)
        .collect();

    let mut grupos: Vec<(&str, Vec<&NovedadRegistrada>)> = Vec::new();
    for n in lista_tipo.iter().copied() {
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

    let mut pestanas = String::from("<div class=\"pestanas-nov\">");
    for (tipo, archivo, etiqueta) in TIPOS {
        let cuantos = historial.iter().filter(|n| tipo_de(n) == tipo).count();
        let clase = if tipo == tipo_actual {
            "pestana-nov activa"
        } else {
            "pestana-nov"
        };
        pestanas.push_str(&format!(
            "<a class=\"{}\" href=\"{}\">{} ({})</a>",
            clase, archivo, etiqueta, cuantos
        ));
    }
    pestanas.push_str("</div>");

    let mut html = String::new();
    html.push_str("<!DOCTYPE html><html lang=\"es\"><head><meta charset=\"UTF-8\"><title>\u{DA}ltimas novedades</title><style>");
    html.push_str(CSS);
    html.push_str(CSS_EXTRA);
    html.push_str("</style></head><body>");

    html.push_str(&format!(
        "<div class=\"top-bar\"><div><h1>\u{1F195} \u{DA}ltimas novedades</h1><div class=\"stats\">{} archivos nuevos en {} escaneos (se conservan los \u{FA}ltimos {} de cada tipo)</div></div><div style=\"display:flex;gap:0.6rem;align-items:center;\"><button id=\"btnTema\" class=\"btn-tema\" onclick=\"toggleTema()\">\u{1F319} Modo Oscuro</button><a href=\"{}\" class=\"btn-volver\">\u{2190} Volver al \u{CD}ndice</a></div></div>",
        lista_tipo.len(),
        grupos.len(),
        MAX_POR_TIPO,
        encode_text(archivo_indice)
    ));
    html.push_str(&pestanas);

    html.push_str("<div class=\"controles-tabla barra-filtros\"><input type=\"text\" id=\"buscadorNov\" placeholder=\"Filtrar por t\u{ED}tulo, disco o ruta...\"><button class=\"btn-sec\" onclick=\"limpiarNov()\">\u{2716} Limpiar</button></div>");

    if grupos.is_empty() {
        let (singular, ayuda) = match tipo_actual {
            "Musica" => (
                "de m\u{FA}sica",
                " Activa el escaneo de m\u{FA}sica en Ajustes \u{25B8} Escaneo. La primera vez que se cataloga un disco no se marca nada como nuevo.",
            ),
            "Documentos" => (
                "de documentos",
                " Activa el escaneo de documentos en Ajustes \u{25B8} Escaneo. La primera vez que se cataloga un disco no se marca nada como nuevo.",
            ),
            _ => ("de v\u{ED}deos", ""),
        };
        html.push_str(&format!(
            "<p>Todav\u{ED}a no hay novedades {} registradas. Aparecer\u{E1}n aqu\u{ED} tras el pr\u{F3}ximo escaneo que encuentre archivos nuevos.{}</p>",
            singular, ayuda
        ));
    }

    let es_video = tipo_actual == "Video";
    let cabecera = if es_video {
        "<th>Disco</th><th>Archivo</th><th>Formato</th><th>Resoluci\u{F3}n</th><th>Audio</th><th>Tama\u{F1}o</th><th>Ruta</th>"
    } else {
        "<th>Disco</th><th>Archivo</th><th>Formato</th><th>Tama\u{F1}o</th><th>Ruta</th>"
    };

    for (i, (fecha, lista)) in grupos.iter().enumerate() {
        let mut filas = String::new();
        for n in lista {
            if es_video {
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
            } else {
                filas.push_str(&format!(
                    "<tr><td><strong>{}</strong></td><td>{}</td><td><span class=\"badge\">{}</span></td><td>{}</td><td class=\"ruta\">{}</td></tr>\n",
                    encode_text(&n.disco),
                    encode_text(&n.nombre),
                    encode_text(&n.extension),
                    encode_text(&n.tamano),
                    encode_text(&n.ruta)
                ));
            }
        }
        let abierto = if i < 3 { " open" } else { "" };
        html.push_str(&format!(
            "<details class=\"grupo-nov\"{}><summary>\u{1F4C5} {} \u{2014} {} archivos nuevos</summary><table class=\"tabla-nov\"><thead><tr>{}</tr></thead><tbody>{}</tbody></table></details>\n",
            abierto,
            encode_text(*fecha),
            lista.len(),
            cabecera,
            filas
        ));
    }

    html.push_str("<script>");
    html.push_str(JS_NOVEDADES);
    html.push_str("</script></body></html>");

    let ruta = crate::web::ruta_web(archivo_actual);
    crate::web::escribir_si_cambia(ruta, &html)?;
    Ok(())
}

/// Quita del historial las novedades de un disco y regenera las paginas
pub fn quitar_disco(titulo: &str, archivo_indice: &str) {
    let mut historial = cargar_historial();
    let antes = historial.len();
    historial.retain(|n| n.disco != titulo);
    if historial.len() != antes {
        guardar_historial(&historial);
    }
    for (tipo, archivo, _) in TIPOS {
        let _ = generar_pagina(tipo, archivo, &historial, archivo_indice);
    }
}
