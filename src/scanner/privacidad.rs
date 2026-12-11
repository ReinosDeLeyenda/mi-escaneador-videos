use crate::models::VideoInfo;
use std::fs;
use std::path::Path;

const ARCHIVO_AVISOS: &str = "avisos_privacidad.txt";

/// Un PDF por debajo de este tamano (MB) puede ser una factura, un contrato, un recibo...
const UMBRAL_PDF_MB: f64 = 3.0;

/// Las carpetas de comics se consideran contenido publico: sus PDF pequenos no se avisan
const PALABRAS_COMIC: [&str; 5] = ["comic", "c\u{F3}mic", "manga", "historiet", "tebeo"];

/// Palabras que sugieren un documento personal. Las de 4 letras o menos solo cuentan como palabra suelta.
const PALABRAS_SENSIBLES: [&str; 62] = [
    "factura", "facturas", "invoice", "contrato", "contratos", "contract", "n\u{F3}mina", "nomina",
    "nominas", "payslip", "recibo", "recibos", "receipt", "dni", "nie", "pasaporte", "passport",
    "hacienda", "irpf", "declaraci\u{F3}n", "declaracion", "renta", "extracto", "iban", "banco",
    "bank", "statement", "seguro", "p\u{F3}liza", "poliza", "hipoteca", "escritura", "certificado",
    "informe m\u{E9}dico", "informe medico", "anal\u{ED}tica", "analitica", "receta", "curr\u{ED}culum",
    "curriculum", "cv", "presupuesto", "albar\u{E1}n", "albaran", "multa", "sentencia", "demanda",
    "testamento", "divorcio", "empadronamiento", "vida laboral", "contrase\u{F1}a", "contrasena",
    "password", "tarjeta", "pin", "carnet", "matr\u{ED}cula", "matricula", "tax", "tasa",
];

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

fn palabra_sensible(nombre: &str) -> Option<&'static str> {
    let minus = nombre.to_lowercase();
    let tokens: Vec<&str> = minus
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();
    PALABRAS_SENSIBLES.iter().copied().find(|k| {
        if k.chars().count() <= 4 {
            tokens.contains(k)
        } else {
            minus.contains(*k)
        }
    })
}

/// Documentos que quiza no deberian aparecer en las paginas web
pub fn detectar(items: &[VideoInfo]) -> Vec<AvisoPrivacidad> {
    let mut avisos: Vec<AvisoPrivacidad> = Vec::new();

    for v in items {
        if v.categoria != "Documentos" {
            continue;
        }
        let ext = v.extension.to_lowercase();
        let mut motivos: Vec<String> = Vec::new();

        if ext == "pdf" && v.tamano_mb < UMBRAL_PDF_MB && !en_carpeta_de_comics(&v.ruta) {
            motivos.push(format!(
                "PDF peque\u{F1}o ({:.2} MB): puede ser una factura, un contrato o similar",
                v.tamano_mb
            ));
        }
        if matches!(ext.as_str(), "pdf" | "doc" | "docx" | "odt" | "rtf") {
            if let Some(palabra) = palabra_sensible(&v.nombre) {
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
    texto.push_str("Para sacarlos, desmarca su carpeta en Ajustes > Discos y red o mu\u{E9}velos fuera de los discos escaneados.\r\n\r\n");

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
