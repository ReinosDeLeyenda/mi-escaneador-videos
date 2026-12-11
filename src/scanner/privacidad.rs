use crate::models::VideoInfo;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

const ARCHIVO_AVISOS: &str = "avisos_privacidad.txt";
const ARCHIVO_REGLAS: &str = "palabras_sensibles.json";

/// Las carpetas de comics se consideran contenido publico: sus PDF pequenos no se avisan
const PALABRAS_COMIC: [&str; 5] = ["comic", "c\u{F3}mic", "manga", "historiet", "tebeo"];

/// Palabras de fabrica: se guardan en palabras_sensibles.json la primera vez y desde ahi se editan
const PALABRAS_DEFECTO: &[&str] = &[
    "factura", "facturas", "invoice", "contrato", "contratos", "contract", "n\u{F3}mina", "nomina",
    "nominas", "payslip", "recibo", "recibos", "receipt", "dni", "nie", "pasaporte", "passport",
    "hacienda", "irpf", "declaraci\u{F3}n", "declaracion", "renta", "extracto", "iban", "banco",
    "bank", "statement", "seguro", "p\u{F3}liza", "poliza", "hipoteca", "escritura", "certificado",
    "informe m\u{E9}dico", "informe medico", "anal\u{ED}tica", "analitica", "receta", "curr\u{ED}culum",
    "curriculum", "cv", "presupuesto", "albar\u{E1}n", "albaran", "multa", "sentencia", "demanda",
    "testamento", "divorcio", "empadronamiento", "vida laboral", "contrase\u{F1}a", "contrasena",
    "password", "tarjeta", "pin", "carnet", "matr\u{ED}cula", "matricula", "tax", "tasa",
];

static REGLAS_INVALIDAS: AtomicBool = AtomicBool::new(false);

#[derive(Serialize, Deserialize, Clone)]
pub struct ReglasPrivacidad {
    /// Un PDF por debajo de este tamano (MB) se avisa, salvo en carpetas de comics. 0 lo desactiva.
    #[serde(default = "umbral_defecto")]
    pub umbral_pdf_mb: f64,
    /// Palabras del nombre de archivo que sugieren un documento personal.
    /// Las de 4 letras o menos solo cuentan como palabra suelta.
    #[serde(default = "palabras_defecto")]
    pub palabras_sensibles: Vec<String>,
}

fn umbral_defecto() -> f64 {
    3.0
}

fn palabras_defecto() -> Vec<String> {
    PALABRAS_DEFECTO.iter().map(|p| p.to_string()).collect()
}

/// Lee palabras_sensibles.json; si no existe lo crea con los valores de fabrica,
/// y si esta mal escrito usa los de fabrica sin tocar el archivo
pub fn cargar_reglas() -> ReglasPrivacidad {
    let defecto = ReglasPrivacidad {
        umbral_pdf_mb: umbral_defecto(),
        palabras_sensibles: palabras_defecto(),
    };
    REGLAS_INVALIDAS.store(false, Ordering::Relaxed);

    let Ok(texto) = fs::read_to_string(ARCHIVO_REGLAS) else {
        if let Ok(json) = serde_json::to_string_pretty(&defecto) {
            let _ = fs::write(ARCHIVO_REGLAS, json);
        }
        return defecto;
    };

    match serde_json::from_str::<ReglasPrivacidad>(texto.trim_start_matches('\u{FEFF}')) {
        Ok(mut reglas) => {
            reglas.palabras_sensibles = reglas
                .palabras_sensibles
                .iter()
                .map(|p| p.trim().to_lowercase())
                .filter(|p| !p.is_empty())
                .collect();
            reglas
        }
        Err(_) => {
            REGLAS_INVALIDAS.store(true, Ordering::Relaxed);
            defecto
        }
    }
}

pub fn reglas_de_fabrica() -> ReglasPrivacidad {
    ReglasPrivacidad {
        umbral_pdf_mb: umbral_defecto(),
        palabras_sensibles: palabras_defecto(),
    }
}

pub fn guardar_reglas(reglas: &ReglasPrivacidad) -> bool {
    serde_json::to_string_pretty(reglas)
        .ok()
        .map(|json| fs::write(ARCHIVO_REGLAS, json).is_ok())
        .unwrap_or(false)
}

/// true si palabras_sensibles.json existe pero no se pudo leer (se usan las de fabrica)
pub fn reglas_invalidas() -> bool {
    REGLAS_INVALIDAS.load(Ordering::Relaxed)
}

pub struct AvisoPrivacidad {
    pub ruta: String,
    pub motivo: String,
}

fn en_carpeta_de_comics(ruta: &str) -> bool {
    Path::new(ruta)
        .parent()
        .map(|p| {
            p.components().any(|c| {
                let nombre = c.as_os_str().to_string_lossy().to_lowercase();
                PALABRAS_COMIC.iter().any(|k| nombre.contains(k))
            })
        })
        .unwrap_or(false)
}

fn palabra_sensible(nombre: &str, palabras: &[String]) -> Option<String> {
    let minus = nombre.to_lowercase();
    let tokens: Vec<&str> = minus
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();
    palabras
        .iter()
        .find(|k| {
            if k.chars().count() <= 4 {
                tokens.contains(&k.as_str())
            } else {
                minus.contains(k.as_str())
            }
        })
        .cloned()
}

/// Documentos que quiza no deberian aparecer en las paginas web
pub fn detectar(items: &[VideoInfo]) -> Vec<AvisoPrivacidad> {
    let reglas = cargar_reglas();
    let mut avisos: Vec<AvisoPrivacidad> = Vec::new();

    for v in items {
        if v.categoria != "Documentos" {
            continue;
        }
        let ext = v.extension.to_lowercase();
        let mut motivos: Vec<String> = Vec::new();

        if ext == "pdf"
            && reglas.umbral_pdf_mb > 0.0
            && v.tamano_mb < reglas.umbral_pdf_mb
            && !en_carpeta_de_comics(&v.ruta)
        {
            motivos.push(format!(
                "PDF peque\u{F1}o ({:.2} MB): puede ser una factura, un contrato o similar",
                v.tamano_mb
            ));
        }
        if matches!(ext.as_str(), "pdf" | "doc" | "docx" | "odt" | "rtf") {
            if let Some(palabra) = palabra_sensible(&v.nombre, &reglas.palabras_sensibles) {
                motivos.push(format!("el nombre contiene \"{}\"", palabra));
            }
        }

        if !motivos.is_empty() {
            avisos.push(AvisoPrivacidad {
                ruta: v.ruta.clone(),
                motivo: motivos.join("; "),
            });
        }
    }

    avisos.sort_by(|a, b| a.ruta.to_lowercase().cmp(&b.ruta.to_lowercase()));
    avisos
}

/// Escribe avisos_privacidad.txt (fuera de la carpeta web, no se sube) y devuelve el total
pub fn guardar_avisos(por_disco: &[(String, Vec<AvisoPrivacidad>)]) -> usize {
    let total: usize = por_disco.iter().map(|(_, a)| a.len()).sum();
    if total == 0 {
        let _ = fs::remove_file(ARCHIVO_AVISOS);
        return 0;
    }

    let mut texto = String::new();
    texto.push_str("AVISOS DE PRIVACIDAD\r\n");
    texto.push_str("Documentos que quiz\u{E1} no deber\u{ED}an aparecer en las p\u{E1}ginas web.\r\n");
    texto.push_str("Su nombre y su ruta completa salen listados en los reportes que se suben al servidor.\r\n");
    texto.push_str("Para sacarlos, desmarca su carpeta en Ajustes > Discos y red o mu\u{E9}velos fuera de los discos escaneados.\r\n");
    texto.push_str("Las palabras y el umbral de tama\u{F1}o se editan en palabras_sensibles.json (carpeta de la app).\r\n");
    if REGLAS_INVALIDAS.load(Ordering::Relaxed) {
        texto.push_str("ATENCI\u{D3}N: palabras_sensibles.json no es un JSON v\u{E1}lido; se han usado las palabras de f\u{E1}brica.\r\n");
    }
    texto.push_str("\r\n");

    for (disco, avisos) in por_disco {
        texto.push_str(&format!("== {} ({} avisos) ==\r\n", disco, avisos.len()));
        for a in avisos {
            texto.push_str(&format!("[{}]\r\n    {}\r\n", a.motivo, a.ruta));
        }
        texto.push_str("\r\n");
    }

    let _ = fs::write(ARCHIVO_AVISOS, texto);
    total
}
