use serde_json::Value;
use std::collections::BTreeSet;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x08000000;
const CAMPOS_FFPROBE: &str = "stream=codec_type,codec_name,profile,width,height,channels,channel_layout:stream_tags=language,title";

fn menciona_atmos(texto: &str) -> bool {
    texto.to_lowercase().contains("atmos")
}

fn menciona_dtsx(texto: &str) -> bool {
    let t = texto.to_lowercase();
    if t.contains("dts:x") || t.contains("dtsx") {
        return true;
    }
    for patron in ["dts-x", "dts.x", "dts x", "dts_x"] {
        let mut resto = t.as_str();
        while let Some(pos) = resto.find(patron) {
            let despues = &resto[pos + patron.len()..];
            match despues.chars().next() {
                Some(c) if c.is_ascii_alphanumeric() => {}
                _ => return true,
            }
            resto = despues;
        }
    }
    false
}

fn menciona_auro(texto: &str) -> bool {
    let t = texto.to_lowercase();
    t.contains("auro-3d") || t.contains("auro3d") || t.contains("auro 3d")
}

/// Etiquetas de una pista de audio: la distribucion de canales y, si procede, el formato de objetos
fn clasificar_pista(
    canales: u64,
    layout: &str,
    codec: &str,
    perfil: &str,
    titulo: &str,
) -> Vec<&'static str> {
    let layout_l = layout.to_lowercase();
    let base = match canales {
        1 => "Mono",
        2 => "Stereo",
        3 if layout_l.contains("lfe") || layout_l == "2.1" => "2.1",
        6 => "5.1",
        8 if layout_l.starts_with("5.1.") => "Inmersivo",
        8 => "7.1",
        n if n >= 9 => "Inmersivo",
        _ => "Otros",
    };
    let mut etiquetas = vec![base];

    let perfil_l = perfil.to_lowercase();
    if perfil_l.contains("atmos") || menciona_atmos(titulo) {
        etiquetas.push("Atmos");
    }
    if perfil_l.contains("dts:x") || menciona_dtsx(titulo) {
        etiquetas.push("DTS:X");
    }
    if (codec.to_lowercase().contains("mpegh") || menciona_auro(titulo))
        && !etiquetas.contains(&"Inmersivo")
    {
        etiquetas.push("Inmersivo");
    }
    etiquetas
}

fn texto_de(stream: &Value, clave: &str) -> String {
    stream
        .get(clave)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

fn numero_de(stream: &Value, clave: &str) -> u64 {
    stream.get(clave).and_then(|v| v.as_u64()).unwrap_or(0)
}

fn tag_de(stream: &Value, nombre: &str) -> String {
    stream
        .get("tags")
        .and_then(|t| t.as_object())
        .and_then(|obj| {
            obj.iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(nombre))
                .and_then(|(_, v)| v.as_str())
                .map(|s| s.to_string())
        })
        .unwrap_or_default()
}

fn parsear_salida_ffprobe(
    texto_json: &str,
    nombre_archivo: &str,
) -> Option<(String, u64, u64, u64, String, String)> {
    let json: Value = serde_json::from_str(texto_json).ok()?;
    let streams = json.get("streams")?.as_array()?;

    let mut resolucion = String::new();
    let mut pixeles = 0_u64;
    let mut ancho = 0_u64;
    let mut alto = 0_u64;
    let mut video_encontrado = false;
    let mut lista_audios: Vec<String> = Vec::new();
    let mut set_canales: BTreeSet<&'static str> = BTreeSet::new();
    let mut max_canales = 0_u64;

    for s in streams {
        match s.get("codec_type").and_then(|v| v.as_str()).unwrap_or("") {
            "video" if !video_encontrado => {
                let w = numero_de(s, "width");
                let h = numero_de(s, "height");
                if w > 0 && h > 0 {
                    resolucion = format!("{}x{}", w, h);
                    pixeles = w * h;
                    ancho = w;
                    alto = h;
                    video_encontrado = true;
                }
            }
            "audio" => {
                let canales = numero_de(s, "channels");
                max_canales = max_canales.max(canales);
                let titulo = tag_de(s, "title");

                for etiqueta in clasificar_pista(
                    canales,
                    &texto_de(s, "channel_layout"),
                    &texto_de(s, "codec_name"),
                    &texto_de(s, "profile"),
                    &titulo,
                ) {
                    set_canales.insert(etiqueta);
                }

                let lang_raw = tag_de(s, "language");
                let mut idioma = crate::lang_detector::normalizar_codigo_idioma(&lang_raw);
                if idioma == "Sin idioma" {
                    if let Some(desde_titulo) =
                        crate::lang_detector::deducir_desde_titulo_pista(&titulo)
                    {
                        idioma = desde_titulo;
                    }
                }
                lista_audios.push(idioma);
            }
            _ => {}
        }
    }

    // Pista de apoyo: el nombre del archivo, solo si hay alguna pista envolvente
    if max_canales >= 6 {
        if nombre_archivo.contains("atmos") {
            set_canales.insert("Atmos");
        }
        if menciona_dtsx(nombre_archivo) {
            set_canales.insert("DTS:X");
        }
    }

    if video_encontrado || !lista_audios.is_empty() {
        let res_final = if video_encontrado {
            resolucion
        } else {
            "Sin pista de v\u{ED}deo".to_string()
        };
        let audios_texto = if lista_audios.is_empty() {
            "Sin audio".to_string()
        } else {
            lista_audios.join(" / ")
        };
        let canales_texto = if set_canales.is_empty() {
            "-".to_string()
        } else {
            set_canales.into_iter().collect::<Vec<_>>().join(" / ")
        };
        return Some((
            res_final,
            pixeles,
            ancho,
            alto,
            audios_texto,
            canales_texto,
        ));
    }

    None
}

pub fn obtener_metadatos_multimedia(path: &Path) -> (String, u64, u64, u64, String, String) {
    let nombre_archivo = path
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    let salida = Command::new("ffprobe.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-v",
            "quiet",
            "-err_detect",
            "ignore_err",
            "-show_entries",
            CAMPOS_FFPROBE,
            "-of",
            "json",
        ])
        .arg(path)
        .output();

    if let Ok(out) = &salida {
        let texto = String::from_utf8_lossy(&out.stdout);
        if let Some(datos) = parsear_salida_ffprobe(&texto, &nombre_archivo) {
            return datos;
        }
    }

    let salida_rescate = Command::new("ffprobe.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-v",
            "error",
            "-err_detect",
            "ignore_err",
            "-fflags",
            "+genpts+igndts+discardcorrupt",
            "-analyzeduration",
            "100M",
            "-probesize",
            "100M",
            "-show_entries",
            CAMPOS_FFPROBE,
            "-of",
            "json",
        ])
        .arg(path)
        .output();

    match salida_rescate {
        Ok(out) => {
            let texto = String::from_utf8_lossy(&out.stdout);
            if let Some(datos) = parsear_salida_ffprobe(&texto, &nombre_archivo) {
                return datos;
            }

            let err_msg = String::from_utf8_lossy(&out.stderr);
            let motivo = err_msg
                .lines()
                .next()
                .unwrap_or("Archivo da\u{F1}ado o ilegible")
                .trim();
            let resumen_err = if motivo.is_empty() {
                "Archivo da\u{F1}ado o ilegible".to_string()
            } else {
                format!("Error: {}", motivo.chars().take(45).collect::<String>())
            };

            (resumen_err, 0, 0, 0, "-".to_string(), "-".to_string())
        }
        Err(_) => (
            "Error / Sin ffprobe".to_string(),
            0,
            0,
            0,
            "-".to_string(),
            "-".to_string(),
        ),
    }
}
