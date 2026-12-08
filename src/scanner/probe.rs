use std::collections::BTreeSet;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x08000000;

fn clasificar_canales(num_canales: u64) -> &'static str {
    match num_canales {
        1 => "Mono",
        2 => "Stereo",
        6 => "5.1",
        0 => "Otros",
        _ => "Otros",
    }
}

fn parsear_salida_ffprobe(texto: &str) -> Option<(String, u64, u64, u64, String, String)> {
    let mut resolucion = String::new();
    let mut pixeles = 0_u64;
    let mut ancho = 0_u64;
    let mut alto = 0_u64;
    let mut video_encontrado = false;
    let mut lista_audios: Vec<String> = Vec::new();
    let mut set_canales: BTreeSet<&'static str> = BTreeSet::new();

    for linea in texto.lines() {
        let partes: Vec<&str> = linea.trim().split('|').collect();
        if partes.is_empty() {
            continue;
        }
        match partes[0] {
            "video" if !video_encontrado => {
                if partes.len() >= 3 {
                    if let (Ok(w), Ok(h)) = (partes[1].parse::<u64>(), partes[2].parse::<u64>()) {
                        if w > 0 && h > 0 {
                            resolucion = format!("{}x{}", w, h);
                            pixeles = w * h;
                            ancho = w;
                            alto = h;
                            video_encontrado = true;
                        }
                    }
                }
            }
            "audio" => {
                let ch_num = partes
                    .get(1)
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(0);
                set_canales.insert(clasificar_canales(ch_num));

                let lang_raw = partes.get(2).copied().unwrap_or("");
                let title_raw = partes.get(3).copied().unwrap_or("");
                let mut idioma = crate::lang_detector::normalizar_codigo_idioma(lang_raw);
                if idioma == "Sin idioma" {
                    if let Some(desde_titulo) =
                        crate::lang_detector::deducir_desde_titulo_pista(title_raw)
                    {
                        idioma = desde_titulo;
                    }
                }
                lista_audios.push(idioma);
            }
            _ => {}
        }
    }

    if video_encontrado || !lista_audios.is_empty() {
        let res_final = if video_encontrado {
            resolucion
        } else {
            "Sin pista de vídeo".to_string()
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
    let salida = Command::new("ffprobe.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-v",
            "quiet",
            "-err_detect",
            "ignore_err",
            "-show_entries",
            "stream=codec_type,width,height,channels:stream_tags=language,title",
            "-of",
            "csv=p=0:s=|",
        ])
        .arg(path)
        .output();

    if let Ok(out) = &salida {
        let texto = String::from_utf8_lossy(&out.stdout);
        if let Some(datos) = parsear_salida_ffprobe(&texto) {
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
            "stream=codec_type,width,height,channels:stream_tags=language,title",
            "-of",
            "csv=p=0:s=|",
        ])
        .arg(path)
        .output();

    match salida_rescate {
        Ok(out) => {
            let texto = String::from_utf8_lossy(&out.stdout);
            if let Some(datos) = parsear_salida_ffprobe(&texto) {
                return datos;
            }

            let err_msg = String::from_utf8_lossy(&out.stderr);
            let motivo = err_msg
                .lines()
                .next()
                .unwrap_or("Archivo dañado o ilegible")
                .trim();
            let resumen_err = if motivo.is_empty() {
                "Archivo dañado o ilegible".to_string()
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
