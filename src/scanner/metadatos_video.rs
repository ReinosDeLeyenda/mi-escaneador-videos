use crate::cache::CacheVideos;
use crate::models::{EstadoCompartido, ObjetivoEscaneo, VideoInfo};
use crate::scanner::portadas::{dir_portadas, guardar_miniatura, hash_texto};
use crate::web::grouper::{agrupar_videos, ElementoTabla};
use eframe::egui;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const CREATE_NO_WINDOW: u32 = 0x08000000;
const ARCHIVO_CACHE_TMDB: &str = "cache_metadatos.json";
const AGENTE: &str = concat!("EscaneadorDeVideos/", env!("CARGO_PKG_VERSION"), " (uso personal)");
const MAX_BYTES_IMAGEN: u64 = 12 * 1024 * 1024;
const MAX_DESCARGAS_PORTADAS: usize = 4000;
const MAX_CONSULTAS_TMDB: usize = 1500;
const REINTENTO_SEG: u64 = 30 * 24 * 3600;
const REINTENTO_MARCA_SEG: u64 = 7 * 24 * 3600;
const VIDA_INDICE_SEG: u64 = 600;

/// Palabras que marcan el final del titulo en el nombre de un archivo
const ETIQUETAS: &[&str] = &[
    "1080p", "720p", "2160p", "480p", "576p", "4k", "uhd", "bluray", "blu", "brrip", "bdrip",
    "webrip", "webdl", "web", "dvdrip", "dvd", "hdtv", "x264", "x265", "h264", "h265", "hevc",
    "avc", "dual", "castellano", "spanish", "latino", "multi", "remux", "hdr", "hdr10", "ac3",
    "dts", "aac", "subs", "vose", "vo", "mkv", "avi", "mp4",
];

#[derive(Clone)]
pub struct AjustesMeta {
    pub activo: bool,
    /// "Emby", "Jellyfin", "Plex" o "TMDB"
    pub fuente: String,
    pub url: String,
    pub clave: String,
    pub idioma: String,
    pub previews: bool,
    pub max_previews: usize,
}

/// Los fija la interfaz en cada fotograma
pub static AJUSTES: Mutex<AjustesMeta> = Mutex::new(AjustesMeta {
    activo: false,
    fuente: String::new(),
    url: String::new(),
    clave: String::new(),
    idioma: String::new(),
    previews: false,
    max_previews: 300,
});

/// Ultimo problema (clave incorrecta, servidor inaccesible...) para mostrarlo en Ajustes
pub static ULTIMO_AVISO: Mutex<String> = Mutex::new(String::new());

static INDICE: Mutex<Option<(Instant, String, Arc<IndiceServidor>)>> = Mutex::new(None);

fn ajustes() -> AjustesMeta {
    match AJUSTES.lock() {
        Ok(a) => a.clone(),
        Err(e) => e.into_inner().clone(),
    }
}

fn fijar_aviso(texto: &str) {
    if let Ok(mut a) = ULTIMO_AVISO.lock() {
        *a = texto.to_string();
    }
}

#[derive(Clone)]
struct Imagen {
    url: String,
    clave: String,
}

struct Meta {
    sinopsis: String,
    portada: Option<Imagen>,
}

#[derive(Default)]
struct IndiceServidor {
    /// clave_corta(archivo) -> pelicula
    peliculas: HashMap<String, Arc<Meta>>,
    /// id de la serie -> serie
    series: HashMap<String, Arc<Meta>>,
    /// carpeta (o titulo) de la serie en minusculas -> id de la serie
    series_por_nombre: HashMap<String, String>,
    /// clave_corta(archivo) -> (id de la serie, imagen del capitulo)
    episodios: HashMap<String, (String, Option<Imagen>)>,
}

// ---------------------------------------------------------------------------
// Utilidades
// ---------------------------------------------------------------------------

fn ahora_seg() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn txt(v: &Value, clave: &str) -> String {
    v.get(clave)
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string()
}

fn id_de(v: &Value, clave: &str) -> String {
    match v.get(clave) {
        Some(Value::String(t)) => t.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn codificar(texto: &str) -> String {
    let mut salida = String::new();
    for b in texto.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            salida.push(b as char);
        } else {
            salida.push_str(&format!("%{:02X}", b));
        }
    }
    salida
}

/// "carpeta/archivo" en minusculas y con "/": sirve para emparejar rutas aunque el servidor
/// vea los discos con otra letra o montaje
fn clave_corta(ruta: &str) -> String {
    let normal = ruta.replace('\\', "/").to_lowercase();
    let partes: Vec<&str> = normal.split('/').filter(|p| !p.is_empty()).collect();
    match partes.len() {
        0 => String::new(),
        1 => partes[0].to_string(),
        k => format!("{}/{}", partes[k - 2], partes[k - 1]),
    }
}

fn ultimo_componente(ruta: &str) -> String {
    ruta.replace('\\', "/")
        .split('/')
        .filter(|p| !p.is_empty())
        .last()
        .unwrap_or("")
        .to_lowercase()
}

fn agente() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(30))
        .user_agent(AGENTE)
        .build()
}

fn normalizar_url(url: &str) -> String {
    let limpia = url.trim().trim_end_matches('/').to_string();
    if limpia.starts_with("http://") || limpia.starts_with("https://") {
        limpia
    } else {
        format!("http://{}", limpia)
    }
}

fn obtener_json(peticion: ureq::Request) -> Result<Value, String> {
    let respuesta = peticion.call().map_err(|e| match e {
        ureq::Error::Status(codigo, _) => {
            format!("el servidor respondi\u{F3} con el error {}", codigo)
        }
        otro => format!("sin conexi\u{F3}n ({})", otro),
    })?;
    let mut bytes = Vec::new();
    respuesta
        .into_reader()
        .take(96 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    serde_json::from_slice(&bytes).map_err(|e| format!("respuesta no v\u{E1}lida ({})", e))
}

fn descargar_bytes(ag: &ureq::Agent, url: &str) -> Option<Vec<u8>> {
    let respuesta = ag.get(url).call().ok()?;
    let mut bytes = Vec::new();
    respuesta
        .into_reader()
        .take(MAX_BYTES_IMAGEN)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.is_empty() {
        None
    } else {
        Some(bytes)
    }
}

fn marca_reciente(ruta: &Path) -> bool {
    fs::metadata(ruta)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.elapsed().ok())
        .map(|d| d.as_secs() < REINTENTO_MARCA_SEG)
        .unwrap_or(false)
}

fn guardar_previa(bytes: &[u8], destino: &Path) -> bool {
    let Ok(imagen) = image::load_from_memory(bytes) else {
        return false;
    };
    let mini = image::DynamicImage::ImageRgb8(imagen.thumbnail(320, 180).to_rgb8());
    let mut salida = std::io::Cursor::new(Vec::new());
    if mini
        .write_to(&mut salida, image::ImageFormat::Jpeg)
        .is_err()
    {
        return false;
    }
    fs::write(destino, salida.into_inner()).is_ok()
}

fn ffmpeg_disponible() -> bool {
    Command::new("ffmpeg.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .arg("-version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Un fotograma del video: a los 90 s, y mas cerca del principio si es corto
fn renderizar_fotograma(ruta: &Path, destino: &Path) -> bool {
    for segundos in ["90", "20", "3"] {
        let correcto = Command::new("ffmpeg.exe")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["-hide_banner", "-loglevel", "error", "-y", "-ss", segundos, "-i"])
            .arg(ruta)
            .args(["-frames:v", "1", "-vf", "scale=320:-2", "-q:v", "5"])
            .arg(destino)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        let con_datos = fs::metadata(destino).map(|m| m.len() > 0).unwrap_or(false);
        if correcto && con_datos {
            return true;
        }
    }
    let _ = fs::remove_file(destino);
    false
}

// ---------------------------------------------------------------------------
// Emby y Jellyfin (misma API)
// ---------------------------------------------------------------------------

fn peticion_emby(
    ag: &ureq::Agent,
    base: &str,
    ruta: &str,
    clave: &str,
    jellyfin: bool,
) -> ureq::Request {
    let mut r = ag
        .get(&format!("{}{}", base, ruta))
        .set("X-Emby-Token", clave)
        .query("api_key", clave);
    if jellyfin {
        r = r.set("Authorization", &format!("MediaBrowser Token=\"{}\"", clave));
    }
    r
}

fn url_imagen_emby(base: &str, id: &str, clave: &str, ancho: u32) -> String {
    format!(
        "{}/Items/{}/Images/Primary?maxWidth={}&quality=85&api_key={}",
        base,
        id,
        ancho,
        codificar(clave)
    )
}

#[allow(clippy::too_many_arguments)]
fn paginar_emby(
    ag: &ureq::Agent,
    base: &str,
    clave: &str,
    jellyfin: bool,
    tipos: &str,
    campos: &str,
    tam: usize,
    mut cada: impl FnMut(&Value),
) -> Result<(), String> {
    let mut inicio = 0_usize;
    loop {
        let peticion = peticion_emby(ag, base, "/Items", clave, jellyfin)
            .query("Recursive", "true")
            .query("IncludeItemTypes", tipos)
            .query("Fields", campos)
            .query("EnableImages", "false")
            .query("EnableUserData", "false")
            .query("StartIndex", &inicio.to_string())
            .query("Limit", &tam.to_string());
        let json = obtener_json(peticion)?;
        let items = match json.get("Items").and_then(|i| i.as_array()) {
            Some(i) if !i.is_empty() => i,
            Some(_) => break,
            None => {
                return Err(
                    "la respuesta no contiene la lista de elementos (\u{BF}clave de API correcta?)"
                        .to_string(),
                )
            }
        };
        for it in items {
            cada(it);
        }
        inicio += items.len();
        let total = json
            .get("TotalRecordCount")
            .and_then(|t| t.as_u64())
            .unwrap_or(0) as usize;
        if total > 0 && inicio >= total {
            break;
        }
    }
    Ok(())
}

fn construir_indice_emby(aj: &AjustesMeta, jellyfin: bool) -> Result<IndiceServidor, String> {
    let ag = agente();
    let base = normalizar_url(&aj.url);
    let mut ix = IndiceServidor::default();

    paginar_emby(
        &ag,
        &base,
        &aj.clave,
        jellyfin,
        "Movie,Series",
        "Path,Overview",
        1000,
        |it| {
            let tipo = txt(it, "Type");
            let id = txt(it, "Id");
            let ruta = txt(it, "Path");
            if id.is_empty() || ruta.is_empty() {
                return;
            }
            let meta = Arc::new(Meta {
                sinopsis: txt(it, "Overview"),
                portada: Some(Imagen {
                    url: url_imagen_emby(&base, &id, &aj.clave, 300),
                    clave: format!("emby|{}|{}", base, id),
                }),
            });
            if tipo == "Movie" {
                ix.peliculas.insert(clave_corta(&ruta), meta);
            } else if tipo == "Series" {
                ix.series_por_nombre
                    .insert(ultimo_componente(&ruta), id.clone());
                ix.series.insert(id, meta);
            }
        },
    )?;

    paginar_emby(
        &ag,
        &base,
        &aj.clave,
        jellyfin,
        "Episode",
        "Path,SeriesId",
        5000,
        |it| {
            let ruta = txt(it, "Path");
            let id = txt(it, "Id");
            let serie = txt(it, "SeriesId");
            if ruta.is_empty() || id.is_empty() {
                return;
            }
            let imagen = Imagen {
                url: url_imagen_emby(&base, &id, &aj.clave, 320),
                clave: format!("embyep|{}|{}", base, id),
            };
            ix.episodios
                .insert(clave_corta(&ruta), (serie, Some(imagen)));
        },
    )?;

    Ok(ix)
}

// ---------------------------------------------------------------------------
// Plex
// ---------------------------------------------------------------------------

fn plex_get(ag: &ureq::Agent, base: &str, token: &str, ruta: &str) -> ureq::Request {
    ag.get(&format!("{}{}", base, ruta))
        .set("Accept", "application/json")
        .set("X-Plex-Token", token)
}

fn miniatura_plex(
    base: &str,
    token: &str,
    thumb: &str,
    ancho: u32,
    alto: u32,
    clave: String,
) -> Option<Imagen> {
    if thumb.is_empty() {
        return None;
    }
    Some(Imagen {
        url: format!(
            "{}/photo/:/transcode?width={}&height={}&minSize=1&upscale=0&url={}&X-Plex-Token={}",
            base,
            ancho,
            alto,
            codificar(thumb),
            codificar(token)
        ),
        clave,
    })
}

fn archivos_plex(it: &Value) -> Vec<String> {
    let mut lista = Vec::new();
    if let Some(medios) = it.get("Media").and_then(|m| m.as_array()) {
        for medio in medios {
            if let Some(partes) = medio.get("Part").and_then(|p| p.as_array()) {
                for parte in partes {
                    let archivo = txt(parte, "file");
                    if !archivo.is_empty() {
                        lista.push(archivo);
                    }
                }
            }
        }
    }
    lista
}

fn paginar_plex(
    ag: &ureq::Agent,
    base: &str,
    token: &str,
    ruta: &str,
    extra: &[(&str, &str)],
    tam: usize,
    mut cada: impl FnMut(&Value),
) -> Result<(), String> {
    let mut inicio = 0_usize;
    loop {
        let mut peticion = plex_get(ag, base, token, ruta)
            .query("X-Plex-Container-Start", &inicio.to_string())
            .query("X-Plex-Container-Size", &tam.to_string());
        for (k, v) in extra {
            peticion = peticion.query(k, v);
        }
        let json = obtener_json(peticion)?;
        let contenedor = json
            .get("MediaContainer")
            .ok_or("la respuesta no contiene MediaContainer")?;
        let items = contenedor.get("Metadata").and_then(|m| m.as_array());
        let n = items.map(|i| i.len()).unwrap_or(0);
        if let Some(items) = items {
            for it in items {
                cada(it);
            }
        }
        inicio += n;
        let total = contenedor
            .get("totalSize")
            .and_then(|t| t.as_u64())
            .unwrap_or(0) as usize;
        if n == 0 || (total > 0 && inicio >= total) || (total == 0 && n < tam) {
            break;
        }
    }
    Ok(())
}

fn construir_indice_plex(aj: &AjustesMeta) -> Result<IndiceServidor, String> {
    let ag = agente();
    let base = normalizar_url(&aj.url);
    let token = aj.clave.trim().to_string();
    let mut ix = IndiceServidor::default();

    let secciones = obtener_json(plex_get(&ag, &base, &token, "/library/sections"))?;
    let directorios = secciones
        .get("MediaContainer")
        .and_then(|c| c.get("Directory"))
        .and_then(|d| d.as_array())
        .cloned()
        .unwrap_or_default();
    if directorios.is_empty() {
        return Err("Plex no devolvi\u{F3} ninguna biblioteca (\u{BF}token correcto?)".to_string());
    }

    for seccion in directorios {
        let clave_seccion = id_de(&seccion, "key");
        let tipo = txt(&seccion, "type");
        let ruta_todo = format!("/library/sections/{}/all", clave_seccion);

        if tipo == "movie" {
            paginar_plex(&ag, &base, &token, &ruta_todo, &[("type", "1")], 500, |it| {
                let rk = id_de(it, "ratingKey");
                let meta = Arc::new(Meta {
                    sinopsis: txt(it, "summary"),
                    portada: miniatura_plex(
                        &base,
                        &token,
                        &txt(it, "thumb"),
                        300,
                        450,
                        format!("plex|{}|{}", base, rk),
                    ),
                });
                for archivo in archivos_plex(it) {
                    ix.peliculas.insert(clave_corta(&archivo), meta.clone());
                }
            })?;
        } else if tipo == "show" {
            paginar_plex(&ag, &base, &token, &ruta_todo, &[("type", "2")], 500, |it| {
                let rk = id_de(it, "ratingKey");
                if rk.is_empty() {
                    return;
                }
                let meta = Arc::new(Meta {
                    sinopsis: txt(it, "summary"),
                    portada: miniatura_plex(
                        &base,
                        &token,
                        &txt(it, "thumb"),
                        300,
                        450,
                        format!("plex|{}|{}", base, rk),
                    ),
                });
                let carpeta = it
                    .get("Location")
                    .and_then(|l| l.as_array())
                    .and_then(|l| l.first())
                    .map(|l| txt(l, "path"))
                    .unwrap_or_default();
                if !carpeta.is_empty() {
                    ix.series_por_nombre
                        .insert(ultimo_componente(&carpeta), rk.clone());
                }
                ix.series_por_nombre
                    .insert(txt(it, "title").to_lowercase(), rk.clone());
                ix.series.insert(rk, meta);
            })?;

            paginar_plex(&ag, &base, &token, &ruta_todo, &[("type", "4")], 1000, |it| {
                let rk = id_de(it, "ratingKey");
                let serie = id_de(it, "grandparentRatingKey");
                let previa = miniatura_plex(
                    &base,
                    &token,
                    &txt(it, "thumb"),
                    320,
                    180,
                    format!("plexep|{}|{}", base, rk),
                );
                for archivo in archivos_plex(it) {
                    ix.episodios
                        .insert(clave_corta(&archivo), (serie.clone(), previa.clone()));
                }
            })?;
        }
    }
    Ok(ix)
}

// ---------------------------------------------------------------------------
// Indice del servidor (se descarga una vez por escaneo, no una por disco)
// ---------------------------------------------------------------------------

fn indice_servidor(aj: &AjustesMeta) -> Result<Arc<IndiceServidor>, String> {
    if aj.url.trim().is_empty() || aj.clave.trim().is_empty() {
        return Err(
            "falta la URL o la clave del servidor (Ajustes \u{25B8} Portadas)".to_string(),
        );
    }
    let clave = format!("{}|{}|{}", aj.fuente, normalizar_url(&aj.url), aj.clave);
    let mut guardia = INDICE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((cuando, k, ix)) = guardia.as_ref() {
        if *k == clave && cuando.elapsed().as_secs() < VIDA_INDICE_SEG {
            return Ok(ix.clone());
        }
    }
    let ix = Arc::new(match aj.fuente.as_str() {
        "Plex" => construir_indice_plex(aj)?,
        otra => construir_indice_emby(aj, otra == "Jellyfin")?,
    });
    *guardia = Some((Instant::now(), clave, ix.clone()));
    Ok(ix)
}

fn buscar_en_indice(
    ix: &IndiceServidor,
    v: &VideoInfo,
    grupo: Option<&(String, String)>,
) -> (Option<Arc<Meta>>, Option<Imagen>) {
    let clave = clave_corta(&v.ruta);
    if grupo.is_none() {
        if let Some(m) = ix.peliculas.get(&clave) {
            return (Some(m.clone()), None);
        }
    }
    let episodio = ix.episodios.get(&clave);
    let previa = episodio.and_then(|(_, img)| img.clone());
    let por_episodio = episodio.and_then(|(serie, _)| ix.series.get(serie));
    let serie = por_episodio.or_else(|| {
        grupo.and_then(|(nombre, carpeta)| {
            ix.series_por_nombre
                .get(&ultimo_componente(carpeta))
                .or_else(|| ix.series_por_nombre.get(&nombre.to_lowercase()))
                .and_then(|id| ix.series.get(id))
        })
    });
    (serie.cloned(), previa)
}

// ---------------------------------------------------------------------------
// TMDB
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Default, Clone)]
struct EntradaTmdb {
    sinopsis: String,
    poster: String,
    fecha: u64,
}

#[derive(Serialize, Deserialize, Default)]
struct CacheTmdb {
    entradas: HashMap<String, EntradaTmdb>,
}

impl CacheTmdb {
    fn cargar() -> Self {
        fs::read_to_string(ARCHIVO_CACHE_TMDB)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    fn guardar(&self) {
        if let Ok(json) = serde_json::to_string(self) {
            let _ = fs::write(ARCHIVO_CACHE_TMDB, json);
        }
    }
}

/// "Alien Convergence (2017) Blu Ray 1080p.mkv" -> ("Alien Convergence", Some(2017))
fn titulo_y_anio(nombre: &str) -> (String, Option<u32>) {
    let sin_extension = match nombre.rsplit_once('.') {
        Some((base, ext)) if ext.len() <= 4 && !ext.contains(' ') => base,
        _ => nombre,
    };
    let mut titulo: Vec<String> = Vec::new();
    let mut anio: Option<u32> = None;
    for token in sin_extension
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
    {
        let minus = token.to_lowercase();
        let es_anio = minus.len() == 4
            && minus.chars().all(|c| c.is_ascii_digit())
            && (minus.starts_with("19") || minus.starts_with("20"));
        if !titulo.is_empty() && es_anio {
            anio = minus.parse().ok();
            break;
        }
        if !titulo.is_empty() && ETIQUETAS.contains(&minus.as_str()) {
            break;
        }
        titulo.push(token.to_string());
    }
    (titulo.join(" "), anio)
}

fn buscar_tmdb(
    ag: &ureq::Agent,
    aj: &AjustesMeta,
    tipo: &str,
    titulo: &str,
    anio: Option<u32>,
) -> Result<Option<EntradaTmdb>, String> {
    let idioma = if aj.idioma.trim().is_empty() {
        "es-ES"
    } else {
        aj.idioma.trim()
    };
    let ruta = if tipo == "tv" {
        "/search/tv"
    } else {
        "/search/movie"
    };
    let mut peticion = ag
        .get(&format!("https://api.themoviedb.org/3{}", ruta))
        .query("query", titulo)
        .query("language", idioma)
        .query("include_adult", "false");
    if let Some(a) = anio {
        let parametro = if tipo == "tv" {
            "first_air_date_year"
        } else {
            "year"
        };
        peticion = peticion.query(parametro, &a.to_string());
    }
    let clave = aj.clave.trim();
    if clave.len() > 40 {
        peticion = peticion.set("Authorization", &format!("Bearer {}", clave));
    } else {
        peticion = peticion.query("api_key", clave);
    }

    let respuesta = match peticion.call() {
        Ok(r) => r,
        Err(ureq::Error::Status(401, _)) | Err(ureq::Error::Status(403, _)) => {
            return Err("la clave de TMDB no es v\u{E1}lida".to_string())
        }
        Err(ureq::Error::Status(429, _)) => {
            return Err(
                "TMDB limit\u{F3} las consultas; se reintentar\u{E1} en el siguiente escaneo"
                    .to_string(),
            )
        }
        Err(ureq::Error::Status(_, _)) => return Ok(None),
        Err(e) => return Err(format!("sin conexi\u{F3}n con TMDB ({})", e)),
    };
    let mut bytes = Vec::new();
    respuesta
        .into_reader()
        .take(4 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    let json: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;

    if let Some(lista) = json.get("results").and_then(|r| r.as_array()) {
        for r in lista.iter().take(3) {
            let sinopsis = txt(r, "overview");
            let poster = txt(r, "poster_path");
            if !sinopsis.is_empty() || !poster.is_empty() {
                return Ok(Some(EntradaTmdb {
                    sinopsis,
                    poster,
                    fecha: ahora_seg(),
                }));
            }
        }
    }
    Ok(None)
}

fn meta_de_entrada(e: &EntradaTmdb) -> Arc<Meta> {
    Arc::new(Meta {
        sinopsis: e.sinopsis.clone(),
        portada: if e.poster.is_empty() {
            None
        } else {
            Some(Imagen {
                url: format!("https://image.tmdb.org/t/p/w342{}", e.poster),
                clave: format!("tmdb|{}", e.poster),
            })
        },
    })
}

fn resolver_tmdb(
    aj: &AjustesMeta,
    videos: &[VideoInfo],
    grupo_de: &HashMap<String, (String, String)>,
) -> Result<Vec<Option<Arc<Meta>>>, String> {
    if aj.clave.trim().is_empty() {
        return Err("falta la clave de API de TMDB (Ajustes \u{25B8} Portadas)".to_string());
    }
    let ag = agente();
    let mut cache = CacheTmdb::cargar();
    let n = videos.len();
    let mut metas: Vec<Option<Arc<Meta>>> = (0..n).map(|_| None).collect();
    let mut por_clave: HashMap<String, Option<Arc<Meta>>> = HashMap::new();
    let mut consultas = 0_usize;
    let mut error: Option<String> = None;
    let ahora = ahora_seg();

    for i in 0..n {
        if error.is_some() {
            break;
        }
        let v = &videos[i];
        if v.categoria == "Musica" || v.categoria == "Documentos" {
            continue;
        }
        let es_pelicula = matches!(v.categoria.as_str(), "Peliculas" | "Multilogias");

        let (tipos, titulo, anio, clave_grupo): (Vec<&str>, String, Option<u32>, String) =
            match grupo_de.get(&v.ruta) {
                Some((nombre, carpeta)) => {
                    let (t, a) = titulo_y_anio(nombre);
                    (vec!["tv"], t, a, format!("g|{}", carpeta.to_lowercase()))
                }
                None => {
                    let (t, a) = titulo_y_anio(&v.nombre);
                    let tipos = if es_pelicula {
                        vec!["movie"]
                    } else {
                        vec!["movie", "tv"]
                    };
                    (tipos, t, a, format!("f|{}", v.ruta.to_lowercase()))
                }
            };
        if titulo.is_empty() {
            continue;
        }
        if let Some(m) = por_clave.get(&clave_grupo) {
            metas[i] = m.clone();
            continue;
        }

        let mut hallada: Option<Arc<Meta>> = None;
        for tipo in tipos {
            let clave = format!("{}|{}|{}", tipo, titulo.to_lowercase(), anio.unwrap_or(0));
            let entrada: Option<EntradaTmdb> = match cache.entradas.get(&clave) {
                Some(e) if !e.poster.is_empty() || !e.sinopsis.is_empty() => Some(e.clone()),
                Some(e) if ahora.saturating_sub(e.fecha) < REINTENTO_SEG => continue,
                _ => {
                    if consultas >= MAX_CONSULTAS_TMDB {
                        continue;
                    }
                    std::thread::sleep(Duration::from_millis(40));
                    consultas += 1;
                    match buscar_tmdb(&ag, aj, tipo, &titulo, anio) {
                        Ok(resultado) => {
                            let e = resultado.unwrap_or(EntradaTmdb {
                                sinopsis: String::new(),
                                poster: String::new(),
                                fecha: ahora,
                            });
                            cache.entradas.insert(clave.clone(), e.clone());
                            if e.poster.is_empty() && e.sinopsis.is_empty() {
                                None
                            } else {
                                Some(e)
                            }
                        }
                        Err(mensaje) => {
                            error = Some(mensaje);
                            break;
                        }
                    }
                }
            };
            if let Some(e) = entrada {
                hallada = Some(meta_de_entrada(&e));
                break;
            }
        }
        por_clave.insert(clave_grupo, hallada.clone());
        metas[i] = hallada;
    }

    cache.guardar();
    match error {
        Some(e) if metas.iter().all(|m| m.is_none()) => Err(e),
        Some(e) => {
            fijar_aviso(&format!("TMDB: {}", e));
            Ok(metas)
        }
        None => Ok(metas),
    }
}

// ---------------------------------------------------------------------------
// Punto de entrada: portada y sinopsis de los videos, y vista previa de los capitulos
// ---------------------------------------------------------------------------

pub fn completar(
    videos: &mut [VideoInfo],
    obj: &ObjetivoEscaneo,
    idx: usize,
    mecanico: bool,
    pool: &rayon::ThreadPool,
    estado: &Arc<Mutex<EstadoCompartido>>,
    ctx: &egui::Context,
) {
    let aj = ajustes();
    if !aj.activo {
        return;
    }
    if videos
        .iter()
        .all(|v| v.categoria == "Musica" || v.categoria == "Documentos")
    {
        return;
    }

    let progreso = |texto: String| {
        if let Ok(mut st) = estado.lock() {
            if let Some(p) = st.progresos.get_mut(idx) {
                p.estado = texto;
            }
        }
        ctx.request_repaint();
    };

    let destino = dir_portadas();
    let _ = fs::create_dir_all(&destino);
    let n = videos.len();
    let ag = agente();

    // Series agrupadas (las sagas de peliculas no cuentan: cada archivo es una pelicula)
    let mut grupo_de: HashMap<String, (String, String)> = HashMap::new();
    for elemento in agrupar_videos(&*videos, obj.es_peliculas) {
        if let ElementoTabla::SerieAgrupada {
            nombre_serie,
            ruta_carpeta,
            episodios,
        } = elemento
        {
            let es_pelis = matches!(
                episodios.first().map(|e| e.categoria.as_str()).unwrap_or(""),
                "Peliculas" | "Multilogias"
            );
            if es_pelis {
                continue;
            }
            for e in episodios {
                grupo_de.insert(e.ruta.clone(), (nombre_serie.clone(), ruta_carpeta.clone()));
            }
        }
    }

    // --- portada y sinopsis ---
    progreso("Buscando portadas y sinopsis de los v\u{ED}deos...".to_string());
    let mut previas: Vec<Option<Imagen>> = (0..n).map(|_| None).collect();
    let metas: Vec<Option<Arc<Meta>>> = match aj.fuente.as_str() {
        "TMDB" => match resolver_tmdb(&aj, &*videos, &grupo_de) {
            Ok(m) => {
                fijar_aviso("");
                m
            }
            Err(e) => {
                fijar_aviso(&format!("TMDB: {}", e));
                (0..n).map(|_| None).collect()
            }
        },
        "Emby" | "Jellyfin" | "Plex" => match indice_servidor(&aj) {
            Ok(ix) => {
                fijar_aviso("");
                let mut lista: Vec<Option<Arc<Meta>>> = Vec::with_capacity(n);
                for (i, v) in videos.iter().enumerate() {
                    if v.categoria == "Musica" || v.categoria == "Documentos" {
                        lista.push(None);
                        continue;
                    }
                    let (meta, previa) = buscar_en_indice(&ix, v, grupo_de.get(&v.ruta));
                    previas[i] = previa;
                    lista.push(meta);
                }
                lista
            }
            Err(e) => {
                fijar_aviso(&format!("{}: {}", aj.fuente, e));
                (0..n).map(|_| None).collect()
            }
        },
        _ => (0..n).map(|_| None).collect(),
    };

    let mut con_sinopsis: HashSet<String> = HashSet::new();
    let mut descargas = 0_usize;
    for i in 0..n {
        let Some(m) = metas[i].as_ref() else {
            continue;
        };
        let carpeta = grupo_de.get(&videos[i].ruta).map(|(_, c)| c.clone());
        let poner_sinopsis = match &carpeta {
            Some(c) => con_sinopsis.insert(c.clone()),
            None => true,
        };
        if poner_sinopsis && !m.sinopsis.trim().is_empty() {
            videos[i].sinopsis = m.sinopsis.trim().chars().take(800).collect();
        }

        let Some(img) = m.portada.as_ref() else {
            continue;
        };
        let nombre = format!("mp_{:016x}.jpg", hash_texto(&img.clave));
        let jpg = destino.join(&nombre);
        if jpg.exists() {
            videos[i].portada = format!("portadas/{}", nombre);
            continue;
        }
        let marca = jpg.with_extension("none");
        if marca_reciente(&marca) || descargas >= MAX_DESCARGAS_PORTADAS {
            continue;
        }
        descargas += 1;
        if descargas % 25 == 0 {
            progreso(format!(
                "Descargando portadas de v\u{ED}deos ({})...",
                descargas
            ));
        }
        let guardada = descargar_bytes(&ag, &img.url)
            .map(|bytes| guardar_miniatura(&bytes, &jpg))
            .unwrap_or(false);
        if guardada {
            videos[i].portada = format!("portadas/{}", nombre);
        } else {
            let _ = fs::write(&marca, b"");
        }
    }

    // --- vista previa de los capitulos ---
    if !aj.previews {
        return;
    }
    let hay_ffmpeg = ffmpeg_disponible();
    let tope = aj.max_previews.max(1);
    let mut tareas: Vec<(usize, String, PathBuf, Option<Imagen>)> = Vec::new();
    let mut sin_medio = 0_usize;

    for i in 0..n {
        let ruta = videos[i].ruta.clone();
        if !grupo_de.contains_key(&ruta) {
            continue;
        }
        let (tamano, modificado) = CacheVideos::obtener_metadatos_archivo(Path::new(&ruta));
        let nombre = format!(
            "pv_{:016x}.jpg",
            hash_texto(&format!("{}|{}|{}", ruta.to_lowercase(), tamano, modificado))
        );
        let jpg = destino.join(&nombre);
        if jpg.exists() {
            videos[i].vista_previa = format!("portadas/{}", nombre);
            continue;
        }
        if marca_reciente(&jpg.with_extension("none")) || tareas.len() >= tope {
            continue;
        }
        let imagen = previas[i].clone();
        if imagen.is_none() && !hay_ffmpeg {
            sin_medio += 1;
            continue;
        }
        tareas.push((i, ruta, jpg, imagen));
    }

    if sin_medio > 0 && !hay_ffmpeg {
        fijar_aviso(&format!(
            "vistas previas: falta ffmpeg.exe junto al .exe ({} cap\u{ED}tulos sin vista previa)",
            sin_medio
        ));
    }
    if tareas.is_empty() {
        return;
    }

    let total = tareas.len();
    let hechas = AtomicUsize::new(0);
    let trabajo = |t: &(usize, String, PathBuf, Option<Imagen>)| -> bool {
        let (_, ruta, jpg, imagen) = t;
        let mut correcto = false;
        if let Some(img) = imagen {
            if let Some(bytes) = descargar_bytes(&ag, &img.url) {
                correcto = guardar_previa(&bytes, jpg);
            }
        }
        if !correcto && hay_ffmpeg {
            correcto = renderizar_fotograma(Path::new(ruta), jpg);
        }
        let h = hechas.fetch_add(1, Ordering::Relaxed) + 1;
        if h % 10 == 0 || h == total {
            progreso(format!("Generando vistas previas ({}/{})...", h, total));
        }
        correcto
    };

    // En un disco mecanico se hace de una en una; en SSD, con todos los hilos
    let resultados: Vec<bool> = if mecanico {
        tareas.iter().map(&trabajo).collect()
    } else {
        pool.install(|| tareas.par_iter().map(&trabajo).collect())
    };

    for (t, correcto) in tareas.iter().zip(resultados) {
        let (i, _, jpg, _) = t;
        if correcto {
            let nombre = jpg
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            videos[*i].vista_previa = format!("portadas/{}", nombre);
        } else {
            let _ = fs::write(jpg.with_extension("none"), b"");
        }
    }
}
