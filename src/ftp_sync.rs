use eframe::egui;
use std::fs;
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};

const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Clone, Default)]
pub struct EstadoFtp {
    pub subiendo: bool,
    pub mensaje: String,
    pub actual: usize,
    pub total: usize,
}

fn listar_archivos_web(modo_php: bool) -> Vec<PathBuf> {
    let mut archivos = Vec::new();
    let Ok(entradas) = fs::read_dir(".") else {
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
            nombre == "index.php" || (nombre.starts_with("recursos_") && nombre.ends_with(".txt"))
                || (nombre.starts_with("reporte_") && (nombre.ends_with(".php") || nombre.ends_with(".txt")))
                || (nombre.starts_with("catalogo_") && nombre.ends_with(".js"))
        } else {
            nombre == "index_videos.html"
                || (nombre.starts_with("reporte_") && nombre.ends_with(".html"))
                || (nombre.starts_with("catalogo_") && nombre.ends_with(".js"))
        };

        if es_valido {
            archivos.push(path);
        }
    }

    archivos.sort();
    archivos
}

fn asegurar_huella_sftp(url_base: &str) -> Result<(), String> {
    let sin_esquema = url_base.trim_start_matches("sftp://");
    let (host, puerto) = match sin_esquema.rsplit_once(':') {
        Some((h, p)) if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => (h, p),
        _ => (sin_esquema, "22"),
    };
    let objetivo = if puerto == "22" {
        host.to_string()
    } else {
        format!("[{}]:{}", host, puerto)
    };

    let home = std::env::var("USERPROFILE")
        .map_err(|_| "No se pudo localizar la carpeta de usuario (USERPROFILE).".to_string())?;
    let dir_ssh = PathBuf::from(home).join(".ssh");
    let known_hosts = dir_ssh.join("known_hosts");

    if known_hosts.exists() {
        let ya = Command::new("ssh-keygen")
            .creation_flags(CREATE_NO_WINDOW)
            .arg("-F")
            .arg(&objetivo)
            .arg("-f")
            .arg(&known_hosts)
            .output();
        if let Ok(out) = ya {
            if out.status.success() && !out.stdout.is_empty() {
                return Ok(());
            }
        }
    }

    let out = Command::new("ssh-keyscan")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["-T", "10", "-p", puerto, host])
        .output()
        .map_err(|e| {
            format!(
                "No se pudo ejecutar ssh-keyscan (falta el cliente OpenSSH de Windows?): {}",
                e
            )
        })?;

    let claves: String = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");

    if claves.is_empty() {
        return Err(format!(
            "No se pudo obtener la huella de {}:{}. Comprueba host y puerto.",
            host, puerto
        ));
    }

    fs::create_dir_all(&dir_ssh).map_err(|e| e.to_string())?;
    let mut fichero = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&known_hosts)
        .map_err(|e| e.to_string())?;
    writeln!(fichero, "\n{}", claves).map_err(|e| e.to_string())?;
    Ok(())
}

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
        st.mensaje = "⚠ No se encontraron archivos web generados para subir.".to_string();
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
    let es_sftp = host_limpio.starts_with("sftp://");
    let es_ftpes = host_limpio.starts_with("ftpes://");
    let url_base = if es_ftpes {
        format!("ftp://{}", &host_limpio["ftpes://".len()..])
    } else if es_sftp || host_limpio.starts_with("ftp://") || host_limpio.starts_with("ftps://") {
        host_limpio.to_string()
    } else {
        format!("ftp://{}", host_limpio)
    };

    let dir_limpio = carpeta_remota.trim().trim_matches('/');
    let ruta_absoluta = carpeta_remota.trim().starts_with('/');
    let ruta_remota_base = if es_sftp && !ruta_absoluta {
        if dir_limpio.is_empty() {
            format!("{}/~/", url_base)
        } else {
            format!("{}/~/{}/", url_base, dir_limpio)
        }
    } else if dir_limpio.is_empty() {
        format!("{}/", url_base)
    } else {
        format!("{}/{}/", url_base, dir_limpio)
    };

    if es_sftp {
        if let Err(e) = asegurar_huella_sftp(host_limpio) {
            let mut st = estado_ftp.lock().unwrap();
            st.subiendo = false;
            st.mensaje = format!("❌ Huella SSH: {}", e);
            ctx.request_repaint();
            return;
        }
    }

    let credenciales = format!("{}:{}", usuario.trim(), clave);
    let mut subidos = 0_usize;

    for (idx, archivo) in archivos.iter().enumerate() {
        let nombre_archivo = archivo
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();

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
        if !es_sftp {
            cmd.arg("--ftp-pasv");
        }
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
                subidos += 1;
            }
            Ok(out) => {
                let err = String::from_utf8_lossy(&out.stderr);
                let detalle = err.lines().next().unwrap_or("Error FTP desconocido").trim();
                let mut st = estado_ftp.lock().unwrap();
                st.subiendo = false;
                st.mensaje = format!("❌ Error subiendo {}: {}", nombre_archivo, detalle);
                ctx.request_repaint();
                return;
            }
            Err(e) => {
                let mut st = estado_ftp.lock().unwrap();
                st.subiendo = false;
                st.mensaje = format!("❌ No se pudo ejecutar curl.exe: {}", e);
                ctx.request_repaint();
                return;
            }
        }
    }

    let mut st = estado_ftp.lock().unwrap();
    st.subiendo = false;
    st.mensaje = format!("✅ ¡Subida completada! {} archivos actualizados en el servidor.", subidos);
    ctx.request_repaint();
}
