use eframe::egui;
use ssh2::{CheckResult, KnownHostFileKind, Session};
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

const CREATE_NO_WINDOW: u32 = 0x08000000;
const ARCHIVO_KNOWN_HOSTS: &str = "known_hosts_scanner.txt";
const ARCHIVO_MANIFIESTO: &str = "subidos_manifest.json";
const TAM_BUFFER_SFTP: usize = 512 * 1024;

#[derive(Clone, Default)]
pub struct EstadoFtp {
    pub subiendo: bool,
    pub mensaje: String,
    pub actual: usize,
    pub total: usize,
}

/// Nombre con el que se sube un archivo: las miniaturas van dentro de la subcarpeta "portadas"
fn nombre_remoto(archivo: &Path) -> String {
    let nombre = archivo
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_string();
    let en_portadas = archivo
        .parent()
        .and_then(|p| p.file_name())
        .map(|p| p == "portadas")
        .unwrap_or(false);
    if en_portadas {
        format!("portadas/{}", nombre)
    } else {
        nombre
    }
}

fn listar_archivos_web(modo_php: bool) -> Vec<PathBuf> {
    let mut archivos = Vec::new();
    let Ok(entradas) = fs::read_dir(crate::web::DIR_WEB) else {
        return archivos;
    };

    for entry in entradas.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(nombre) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };

        let es_valido = if modo_php {
            nombre == "index.php" || (nombre.starts_with("novedades") && nombre.ends_with(".html"))
                || (nombre.starts_with("recursos_") && nombre.ends_with(".txt"))
                || (nombre.starts_with("reporte_")
                    && (nombre.ends_with(".php") || nombre.ends_with(".txt")))
                || (nombre.starts_with("catalogo_")
                    && (nombre.ends_with(".js") || nombre.ends_with(".txt")))
        } else {
            nombre == "index_videos.html" || (nombre.starts_with("novedades") && nombre.ends_with(".html"))
                || (nombre.starts_with("reporte_") && nombre.ends_with(".html"))
                || (nombre.starts_with("catalogo_") && nombre.ends_with(".js"))
        };

        if es_valido {
            archivos.push(path);
        }
    }

    {
        let dir_portadas = Path::new(crate::web::DIR_WEB).join("portadas");
        if let Ok(entradas) = fs::read_dir(dir_portadas) {
            for entry in entradas.flatten() {
                let p = entry.path();
                let es_jpg = p
                    .extension()
                    .map(|e| e.eq_ignore_ascii_case("jpg"))
                    .unwrap_or(false);
                if p.is_file() && es_jpg {
                    archivos.push(p);
                }
            }
        }
    }
    archivos.sort();
    archivos
}

// ---------------------------------------------------------------------------
// Registro de lo ya subido: solo se suben los archivos que han cambiado
// ---------------------------------------------------------------------------

type Manifiesto = HashMap<String, String>;

fn cargar_manifiesto() -> Manifiesto {
    fs::read_to_string(ARCHIVO_MANIFIESTO)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn guardar_manifiesto(m: &Manifiesto) {
    if let Ok(json) = serde_json::to_string_pretty(m) {
        let _ = fs::write(ARCHIVO_MANIFIESTO, json);
    }
}

fn huella_archivo(path: &Path) -> Option<String> {
    let datos = fs::read(path).ok()?;
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in &datos {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    Some(format!("{}:{:016x}", datos.len(), h))
}

fn clave_manifiesto(destino: &str, nombre: &str) -> String {
    format!("{}|{}", destino, nombre)
}

// ---------------------------------------------------------------------------
// SFTP integrado (libssh2). Sin curl.exe ni programas externos.
// ---------------------------------------------------------------------------

fn parsear_destino_sftp(
    host_url: &str,
    carpeta_remota: &str,
) -> Result<(String, u16, String), String> {
    let sin_esquema = host_url
        .trim()
        .trim_start_matches("sftp://")
        .trim_end_matches('/');

    let (host, puerto) = match sin_esquema.rsplit_once(':') {
        Some((h, p)) if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => {
            let num = p
                .parse::<u16>()
                .map_err(|_| format!("Puerto SFTP no valido: {}", p))?;
            (h.to_string(), num)
        }
        _ => (sin_esquema.to_string(), 22),
    };

    if host.is_empty() {
        return Err("El host SFTP esta vacio.".to_string());
    }

    let carpeta = carpeta_remota.trim();
    let absoluta = carpeta.starts_with('/');
    let limpia = carpeta.trim_matches('/');
    let ruta = if absoluta {
        format!("/{}", limpia)
    } else {
        limpia.to_string()
    };

    Ok((host, puerto, ruta))
}

fn unir_ruta(base: &str, nombre: &str) -> String {
    if base.is_empty() {
        nombre.to_string()
    } else if base.ends_with('/') {
        format!("{}{}", base, nombre)
    } else {
        format!("{}/{}", base, nombre)
    }
}

fn verificar_huella(sess: &Session, host: &str, puerto: u16) -> Result<(), String> {
    let mut kh = sess.known_hosts().map_err(|e| e.to_string())?;
    let ruta = Path::new(ARCHIVO_KNOWN_HOSTS);

    if ruta.exists() {
        kh.read_file(ruta, KnownHostFileKind::OpenSSH)
            .map_err(|e| format!("No se pudo leer {}: {}", ARCHIVO_KNOWN_HOSTS, e))?;
    }

    let (clave, tipo) = sess
        .host_key()
        .ok_or_else(|| "El servidor no presento ninguna clave de host.".to_string())?;

    match kh.check_port(host, puerto, clave) {
        CheckResult::Match => Ok(()),
        CheckResult::NotFound => {
            let nombre = if puerto == 22 {
                host.to_string()
            } else {
                format!("[{}]:{}", host, puerto)
            };
            kh.add(&nombre, clave, "", tipo.into())
                .map_err(|e| e.to_string())?;
            kh.write_file(ruta, KnownHostFileKind::OpenSSH)
                .map_err(|e| format!("No se pudo guardar {}: {}", ARCHIVO_KNOWN_HOSTS, e))?;
            Ok(())
        }
        CheckResult::Mismatch => Err(format!(
            "La huella SSH de {}:{} ha cambiado respecto a la guardada en {}. Si has reinstalado el servidor, borra su linea de ese archivo; si no, no subas nada: podria ser un ataque.",
            host, puerto, ARCHIVO_KNOWN_HOSTS
        )),
        CheckResult::Failure => Err("No se pudo comprobar la huella del servidor.".to_string()),
    }
}

fn conectar_sftp(host: &str, puerto: u16, usuario: &str, clave: &str) -> Result<Session, String> {
    let tcp = TcpStream::connect((host, puerto))
        .map_err(|e| format!("No se pudo conectar a {}:{} ({})", host, puerto, e))?;

    let mut sess = Session::new().map_err(|e| e.to_string())?;
    sess.set_tcp_stream(tcp);
    sess.set_timeout(30_000);
    // Compresion zlib del tunel SSH (si el servidor no la admite, se sube sin comprimir)
    sess.set_compress(true);
    sess.handshake()
        .map_err(|e| format!("Fallo en el handshake SSH: {}", e))?;

    verificar_huella(&sess, host, puerto)?;

    sess.userauth_password(usuario, clave)
        .map_err(|e| format!("Autenticacion rechazada: {}", e))?;
    if !sess.authenticated() {
        return Err("Autenticacion rechazada por el servidor.".to_string());
    }

    Ok(sess)
}

fn crear_directorios_remotos(sftp: &ssh2::Sftp, ruta: &str) -> Result<(), String> {
    if ruta.is_empty() || ruta == "/" {
        return Ok(());
    }

    let mut acumulada = String::new();
    if ruta.starts_with('/') {
        acumulada.push('/');
    }

    for parte in ruta.split('/').filter(|p| !p.is_empty()) {
        if !acumulada.is_empty() && !acumulada.ends_with('/') {
            acumulada.push('/');
        }
        acumulada.push_str(parte);

        if sftp.stat(Path::new(&acumulada)).is_err() {
            sftp.mkdir(Path::new(&acumulada), 0o755)
                .map_err(|e| format!("No se pudo crear la carpeta '{}': {}", acumulada, e))?;
        }
    }

    Ok(())
}

fn subir_archivo_sftp(sftp: &ssh2::Sftp, local: &Path, remoto: &str) -> Result<(), String> {
    let mut origen =
        fs::File::open(local).map_err(|e| format!("No se pudo abrir el archivo: {}", e))?;
    let mut destino = sftp
        .create(Path::new(remoto))
        .map_err(|e| format!("No se pudo crear {}: {}", remoto, e))?;

    let mut buffer = vec![0_u8; TAM_BUFFER_SFTP];
    loop {
        let leidos = origen
            .read(&mut buffer)
            .map_err(|e| format!("Fallo al leer el archivo: {}", e))?;
        if leidos == 0 {
            break;
        }
        destino
            .write_all(&buffer[..leidos])
            .map_err(|e| format!("Fallo al transferir: {}", e))?;
    }
    Ok(())
}

fn subir_por_sftp(
    host_url: &str,
    usuario: &str,
    clave: &str,
    carpeta_remota: &str,
    archivos: &[PathBuf],
    estado_ftp: &Arc<Mutex<EstadoFtp>>,
    ctx: &egui::Context,
) {
    let fallo = |mensaje: String| {
        let mut st = estado_ftp.lock().unwrap();
        st.subiendo = false;
        st.mensaje = format!("\u{274C} {}", mensaje);
        ctx.request_repaint();
    };

    let (host, puerto, carpeta) = match parsear_destino_sftp(host_url, carpeta_remota) {
        Ok(v) => v,
        Err(e) => {
            fallo(e);
            return;
        }
    };

    {
        let mut st = estado_ftp.lock().unwrap();
        st.mensaje = format!("Conectando por SFTP a {}:{}...", host, puerto);
    }
    ctx.request_repaint();

    let sess = match conectar_sftp(&host, puerto, usuario.trim(), clave) {
        Ok(s) => s,
        Err(e) => {
            fallo(e);
            return;
        }
    };

    let sftp = match sess.sftp() {
        Ok(s) => s,
        Err(e) => {
            fallo(format!("No se pudo abrir el canal SFTP: {}", e));
            return;
        }
    };

    if let Err(e) = crear_directorios_remotos(&sftp, &carpeta) {
        fallo(e);
        return;
    }
    if archivos
        .iter()
        .any(|a| nombre_remoto(a).starts_with("portadas/"))
    {
        if let Err(e) = crear_directorios_remotos(&sftp, &unir_ruta(&carpeta, "portadas")) {
            fallo(e);
            return;
        }
    }

    let destino_id = format!("sftp://{}:{}/{}", host, puerto, carpeta);
    let mut manifiesto = cargar_manifiesto();
    let total = archivos.len();
    let mut subidos = 0_usize;
    let mut omitidos = 0_usize;

    for (idx, archivo) in archivos.iter().enumerate() {
        let nombre_propio = nombre_remoto(archivo);
        let nombre = nombre_propio.as_str();

        {
            let mut st = estado_ftp.lock().unwrap();
            st.actual = idx + 1;
            st.mensaje = format!("Comprobando ({}/{}) {}...", idx + 1, total, nombre);
        }
        ctx.request_repaint();

        let remoto = unir_ruta(&carpeta, nombre);
        let huella = huella_archivo(archivo).unwrap_or_default();
        let clave_m = clave_manifiesto(&destino_id, nombre);
        let tam_local = fs::metadata(archivo).map(|m| m.len()).unwrap_or(0);
        let tam_remoto = sftp.stat(Path::new(&remoto)).ok().and_then(|s| s.size);

        if !huella.is_empty()
            && tam_remoto == Some(tam_local)
            && manifiesto.get(&clave_m) == Some(&huella)
        {
            omitidos += 1;
            continue;
        }

        {
            let mut st = estado_ftp.lock().unwrap();
            st.mensaje = format!("Subiendo ({}/{}) {}...", idx + 1, total, nombre);
        }
        ctx.request_repaint();

        if let Err(e) = subir_archivo_sftp(&sftp, archivo, &remoto) {
            guardar_manifiesto(&manifiesto);
            fallo(format!("Error subiendo {}: {}", nombre, e));
            return;
        }
        if !huella.is_empty() {
            manifiesto.insert(clave_m, huella);
        }
        subidos += 1;
    }

    guardar_manifiesto(&manifiesto);

    let mut st = estado_ftp.lock().unwrap();
    st.subiendo = false;
    st.mensaje = format!(
        "\u{2705} \u{00A1}Subida completada! {} subidos, {} sin cambios.",
        subidos, omitidos
    );
    ctx.request_repaint();
}

// ---------------------------------------------------------------------------
// FTP / FTPS / FTPES con curl.exe
// ---------------------------------------------------------------------------

pub fn ejecutar_subida_ftp(
    host: String,
    usuario: String,
    clave: String,
    carpeta_remota: String,
    modo_php: bool,
    estado_ftp: Arc<Mutex<EstadoFtp>>,
    ctx: egui::Context,
) {
    let archivos = listar_archivos_web(modo_php);
    if archivos.is_empty() {
        let mut st = estado_ftp.lock().unwrap();
        st.subiendo = false;
        st.mensaje = "\u{26A0} No se encontraron archivos web generados para subir.".to_string();
        ctx.request_repaint();
        return;
    }

    let total = archivos.len();
    {
        let mut st = estado_ftp.lock().unwrap();
        st.subiendo = true;
        st.actual = 0;
        st.total = total;
        st.mensaje = format!("Conectando a {}...", host);
    }
    ctx.request_repaint();

    let host_limpio = host.trim().trim_end_matches('/');

    if host_limpio.starts_with("sftp://") {
        subir_por_sftp(
            host_limpio,
            &usuario,
            &clave,
            &carpeta_remota,
            &archivos,
            &estado_ftp,
            &ctx,
        );
        return;
    }

    let es_ftpes = host_limpio.starts_with("ftpes://");
    let url_base = if es_ftpes {
        format!("ftp://{}", &host_limpio["ftpes://".len()..])
    } else if host_limpio.starts_with("ftp://") || host_limpio.starts_with("ftps://") {
        host_limpio.to_string()
    } else {
        format!("ftp://{}", host_limpio)
    };

    let dir_limpio = carpeta_remota.trim().trim_matches('/');
    let ruta_remota_base = if dir_limpio.is_empty() {
        format!("{}/", url_base)
    } else {
        format!("{}/{}/", url_base, dir_limpio)
    };

    let credenciales = format!("{}:{}", usuario.trim(), clave);
    let mut manifiesto = cargar_manifiesto();
    let mut subidos = 0_usize;
    let mut omitidos = 0_usize;

    for (idx, archivo) in archivos.iter().enumerate() {
        let nombre_archivo_propio = nombre_remoto(archivo);
        let nombre_archivo = nombre_archivo_propio.as_str();

        let huella = huella_archivo(archivo).unwrap_or_default();
        let clave_m = clave_manifiesto(&ruta_remota_base, nombre_archivo);

        if !huella.is_empty() && manifiesto.get(&clave_m) == Some(&huella) {
            omitidos += 1;
            let mut st = estado_ftp.lock().unwrap();
            st.actual = idx + 1;
            continue;
        }

        {
            let mut st = estado_ftp.lock().unwrap();
            st.actual = idx + 1;
            st.mensaje = format!("Subiendo ({}/{}) {}...", idx + 1, total, nombre_archivo);
        }
        ctx.request_repaint();

        let destino_url = format!("{}{}", ruta_remota_base, nombre_archivo);

        let mut cmd = Command::new("curl.exe");
        cmd.creation_flags(CREATE_NO_WINDOW).args([
            "-s",
            "-S",
            "--ftp-create-dirs",
            "--retry",
            "3",
            "--retry-delay",
            "2",
        ]);
        cmd.arg("--ftp-pasv");
        if es_ftpes {
            cmd.arg("--ssl-reqd");
        }
        let resultado = cmd
            .arg("-T")
            .arg(archivo)
            .args(["-u", &credenciales, &destino_url])
            .output();

        match resultado {
            Ok(out) if out.status.success() => {
                if !huella.is_empty() {
                    manifiesto.insert(clave_m, huella);
                }
                subidos += 1;
            }
            Ok(out) => {
                guardar_manifiesto(&manifiesto);
                let err = String::from_utf8_lossy(&out.stderr);
                let detalle = err.lines().next().unwrap_or("Error FTP desconocido").trim();
                let mut st = estado_ftp.lock().unwrap();
                st.subiendo = false;
                st.mensaje = format!("\u{274C} Error subiendo {}: {}", nombre_archivo, detalle);
                ctx.request_repaint();
                return;
            }
            Err(e) => {
                guardar_manifiesto(&manifiesto);
                let mut st = estado_ftp.lock().unwrap();
                st.subiendo = false;
                st.mensaje = format!("\u{274C} No se pudo ejecutar curl.exe: {}", e);
                ctx.request_repaint();
                return;
            }
        }
    }

    guardar_manifiesto(&manifiesto);

    let mut st = estado_ftp.lock().unwrap();
    st.subiendo = false;
    st.mensaje = format!(
        "\u{2705} \u{00A1}Subida completada! {} subidos, {} sin cambios.",
        subidos, omitidos
    );
    ctx.request_repaint();
}
