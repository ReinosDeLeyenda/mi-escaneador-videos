use crate::scanner::portadas::{guardar_miniatura, hash_texto};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Portadas de PDF (solo carpetas de comics). Activada por defecto. La fija la interfaz.
pub static PORTADAS_PDF: AtomicBool = AtomicBool::new(true);

/// Buscar en internet las caratulas de musica que falten (MusicBrainz + Cover Art Archive).
/// Desactivada por defecto. La fija la interfaz.
pub static PORTADAS_AUDIO_WEB: AtomicBool = AtomicBool::new(false);

const ARCHIVO_CACHE_WEB: &str = "cache_portadas_web.json";
const MAX_BUSQUEDAS_WEB: usize = 400;
const REINTENTO_SEG: u64 = 30 * 24 * 3600;
const MAX_BYTES_WEB: u64 = 8 * 1024 * 1024;
const MAX_BYTES_INCRUSTADA: usize = 40 * 1024 * 1024;
const ESPERA_MUSICBRAINZ: Duration = Duration::from_millis(1100);
const AGENTE: &str = concat!("EscaneadorDeVideos/", env!("CARGO_PKG_VERSION"), " (uso personal)");

// ---------------------------------------------------------------------------
// Caratula incrustada en las etiquetas de los archivos de audio
// ---------------------------------------------------------------------------

fn extraer_incrustada(path: &Path) -> Option<Vec<u8>> {
    use lofty::file::TaggedFileExt;
    use lofty::picture::PictureType;

    let archivo = lofty::read_from_path(path).ok()?;
    let tag = archivo.primary_tag().or_else(|| archivo.first_tag())?;
    let imagenes = tag.pictures();
    let elegida = imagenes
        .iter()
        .find(|p| p.pic_type() == PictureType::CoverFront)
        .or_else(|| imagenes.first())?;
    let datos = elegida.data();
    if datos.is_empty() || datos.len() > MAX_BYTES_INCRUSTADA {
        return None;
    }
    Some(datos.to_vec())
}

/// Portada de un album a partir de la caratula incrustada en sus archivos (hasta 6 pistas).
/// Deja una marca .none cuando no hay ninguna para no volver a leer las etiquetas en cada escaneo.
pub fn portada_incrustada_dir(dir: &Path, archivos: &[PathBuf], destino: &Path) -> String {
    let Some(primero) = archivos.iter().min() else {
        return String::new();
    };
    let (tamano, modificado) = crate::cache::CacheVideos::obtener_metadatos_archivo(primero);
    let clave = format!(
        "{}|{}|{}",
        dir.to_string_lossy().to_lowercase(),
        tamano,
        modificado
    );
    let base = format!("aud_{:016x}", hash_texto(&clave));
    let jpg = destino.join(format!("{}.jpg", base));
    let marca = destino.join(format!("{}.none", base));

    if jpg.exists() {
        return format!("portadas/{}.jpg", base);
    }
    if marca.exists() {
        return String::new();
    }

    let mut ordenados: Vec<&PathBuf> = archivos.iter().collect();
    ordenados.sort();
    for archivo in ordenados.into_iter().take(6) {
        if let Some(bytes) = extraer_incrustada(archivo) {
            if guardar_miniatura(&bytes, &jpg) {
                return format!("portadas/{}.jpg", base);
            }
        }
    }
    let _ = fs::write(&marca, b"");
    String::new()
}

// ---------------------------------------------------------------------------
// Caratulas de internet: MusicBrainz (buscar el album) + Cover Art Archive (la imagen)
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Default)]
struct EntradaWeb {
    /// Nombre de la miniatura; vacio = no encontrada
    archivo: String,
    fecha: u64,
}

#[derive(Serialize, Deserialize, Default)]
struct CacheWeb {
    entradas: HashMap<String, EntradaWeb>,
}

impl CacheWeb {
    fn cargar() -> Self {
        fs::read_to_string(ARCHIVO_CACHE_WEB)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    fn guardar(&self) {
        if let Ok(json) = serde_json::to_string(self) {
            let _ = fs::write(ARCHIVO_CACHE_WEB, json);
        }
    }
}

enum Busqueda {
    Encontrada(Vec<u8>),
    NoEncontrada,
    ErrorRed,
}

fn ahora_seg() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn limpiar_nombre(texto: &str) -> String {
    let mut salida = String::new();
    let mut nivel = 0_i32;
    for c in texto.chars() {
        match c {
            '[' | '(' => nivel += 1,
            ']' | ')' => nivel = (nivel - 1).max(0),
            _ if nivel == 0 => salida.push(c),
            _ => {}
        }
    }
    salida
        .replace(['_', '.'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn es_nombre_de_disco(nombre: &str) -> bool {
    let n = nombre.trim().to_lowercase();
    (n.starts_with("cd") || n.starts_with("disc")) && n.chars().any(|c| c.is_ascii_digit())
}

/// Artista y album: de las etiquetas de las primeras pistas o, si faltan, de los nombres de carpeta
fn artista_album(dir: &Path, archivos: &[PathBuf]) -> Option<(String, String)> {
    use lofty::file::TaggedFileExt;
    use lofty::tag::Accessor;

    let mut ordenados: Vec<&PathBuf> = archivos.iter().collect();
    ordenados.sort();
    for archivo in ordenados.into_iter().take(3) {
        let Ok(tagged) = lofty::read_from_path(archivo) else {
            continue;
        };
        let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) else {
            continue;
        };
        let artista = tag.artist().map(|a| a.to_string()).unwrap_or_default();
        let album = tag.album().map(|a| a.to_string()).unwrap_or_default();
        if !artista.trim().is_empty() && !album.trim().is_empty() {
            return Some((artista.trim().to_string(), album.trim().to_string()));
        }
    }

    // Sin etiquetas: carpeta del album y carpeta del artista (se salta CD1, Disc 2...)
    let mut album_dir = dir;
    if album_dir
        .file_name()
        .map(|n| es_nombre_de_disco(&n.to_string_lossy()))
        .unwrap_or(false)
    {
        album_dir = album_dir.parent()?;
    }
    let album = limpiar_nombre(&album_dir.file_name()?.to_string_lossy());
    let artista = limpiar_nombre(&album_dir.parent()?.file_name()?.to_string_lossy());
    if album.is_empty() || artista.is_empty() {
        return None;
    }
    Some((artista, album))
}

fn agente() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .user_agent(AGENTE)
        .build()
}

fn buscar_caratula(agente: &ureq::Agent, artista: &str, album: &str) -> Busqueda {
    let consulta = format!(
        "releasegroup:\"{}\" AND artist:\"{}\"",
        album.replace('"', " "),
        artista.replace('"', " ")
    );
    let respuesta = agente
        .get("https://musicbrainz.org/ws/2/release-group/")
        .query("query", &consulta)
        .query("fmt", "json")
        .query("limit", "3")
        .call();
    let respuesta = match respuesta {
        Ok(r) => r,
        Err(ureq::Error::Status(codigo, _)) => {
            return if codigo == 503 || codigo == 429 {
                Busqueda::ErrorRed
            } else {
                Busqueda::NoEncontrada
            };
        }
        Err(_) => return Busqueda::ErrorRed,
    };

    let Ok(texto) = respuesta.into_string() else {
        return Busqueda::ErrorRed;
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&texto) else {
        return Busqueda::NoEncontrada;
    };
    let id = json
        .get("release-groups")
        .and_then(|g| g.as_array())
        .and_then(|grupos| {
            grupos
                .iter()
                .find(|g| g.get("score").and_then(|s| s.as_u64()).unwrap_or(0) >= 85)
        })
        .and_then(|g| g.get("id"))
        .and_then(|i| i.as_str())
        .map(|s| s.to_string());
    let Some(id) = id else {
        return Busqueda::NoEncontrada;
    };

    let url = format!(
        "https://coverartarchive.org/release-group/{}/front-250",
        id
    );
    match agente.get(&url).call() {
        Ok(r) => {
            let mut bytes = Vec::new();
            if r.into_reader()
                .take(MAX_BYTES_WEB)
                .read_to_end(&mut bytes)
                .is_ok()
                && !bytes.is_empty()
            {
                Busqueda::Encontrada(bytes)
            } else {
                Busqueda::ErrorRed
            }
        }
        Err(ureq::Error::Status(_, _)) => Busqueda::NoEncontrada,
        Err(_) => Busqueda::ErrorRed,
    }
}

/// Busca en internet la caratula de las carpetas de musica que siguen sin portada.
/// Una consulta por segundo (limite de MusicBrainz); devuelve carpeta -> miniatura encontrada.
pub fn completar_caratulas_web(
    pendientes: &[PathBuf],
    archivos: &HashMap<PathBuf, Vec<PathBuf>>,
    destino: &Path,
    progreso: &dyn Fn(usize, usize),
) -> HashMap<PathBuf, String> {
    let mut resultado: HashMap<PathBuf, String> = HashMap::new();
    let mut cache = CacheWeb::cargar();
    let agente = agente();
    let ahora = ahora_seg();
    let total = pendientes.len();
    let mut consultas = 0_usize;
    let mut errores_seguidos = 0_usize;
    let mut ultima: Option<Instant> = None;
    let mut cambio = false;

    for (i, dir) in pendientes.iter().enumerate() {
        progreso(i + 1, total);
        let lista = archivos.get(dir).map(|v| v.as_slice()).unwrap_or(&[]);
        let Some((artista, album)) = artista_album(dir, lista) else {
            continue;
        };
        let clave = format!("{}|{}", artista.to_lowercase(), album.to_lowercase());
        let nombre = format!("web_{:016x}.jpg", hash_texto(&clave));
        let destino_jpg = destino.join(&nombre);

        if let Some(e) = cache.entradas.get(&clave) {
            if !e.archivo.is_empty() && destino_jpg.exists() {
                resultado.insert(dir.clone(), format!("portadas/{}", e.archivo));
                continue;
            }
            if e.archivo.is_empty() && ahora.saturating_sub(e.fecha) < REINTENTO_SEG {
                continue;
            }
        }
        if consultas >= MAX_BUSQUEDAS_WEB || errores_seguidos >= 3 {
            break;
        }

        if let Some(t) = ultima {
            let pasado = t.elapsed();
            if pasado < ESPERA_MUSICBRAINZ {
                std::thread::sleep(ESPERA_MUSICBRAINZ - pasado);
            }
        }
        ultima = Some(Instant::now());
        consultas += 1;

        match buscar_caratula(&agente, &artista, &album) {
            Busqueda::Encontrada(bytes) => {
                errores_seguidos = 0;
                if guardar_miniatura(&bytes, &destino_jpg) {
                    cache.entradas.insert(
                        clave,
                        EntradaWeb {
                            archivo: nombre.clone(),
                            fecha: ahora,
                        },
                    );
                    resultado.insert(dir.clone(), format!("portadas/{}", nombre));
                } else {
                    cache.entradas.insert(
                        clave,
                        EntradaWeb {
                            archivo: String::new(),
                            fecha: ahora,
                        },
                    );
                }
                cambio = true;
            }
            Busqueda::NoEncontrada => {
                errores_seguidos = 0;
                cache.entradas.insert(
                    clave,
                    EntradaWeb {
                        archivo: String::new(),
                        fecha: ahora,
                    },
                );
                cambio = true;
            }
            Busqueda::ErrorRed => errores_seguidos += 1,
        }
        if cambio && consultas % 20 == 0 {
            cache.guardar();
        }
    }

    if cambio {
        cache.guardar();
    }
    resultado
}
