use html_escape::encode_text;
use indicatif::{ParallelProgressIterator, ProgressBar, ProgressStyle};
use rayon::prelude::*;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;
use sysinfo::Disks;
use walkdir::{DirEntry, WalkDir};

struct VideoInfo {
    ruta: String,
    nombre: String,
    extension: String,
    resolucion: String,
    pixeles_totales: u64,
    tamano_mb: f64,
}

fn es_carpeta_excluida(entry: &DirEntry) -> bool {
    if !entry.file_type().is_dir() {
        return false;
    }
    if let Some(nombre) = entry.file_name().to_str() {
        let nombre_lower = nombre.to_lowercase();
        let excluidas = [
            "windows",
            "program files",
            "program files (x86)",
            "programdata",
            "$recycle.bin",
            "system volume information",
            "appdata",
            "recovery",
            "perflogs",
            "msocache",
            "node_modules",
            ".git",
        ];
        return excluidas.contains(&nombre_lower.as_str());
    }
    false
}

fn es_video_valido(path: &Path) -> bool {
    if let Some(ext) = path.extension() {
        let ext_str = ext.to_string_lossy().to_lowercase();
        return matches!(ext_str.as_str(), "avi" | "mp4" | "mkv" | "ogm");
    }
    false
}

fn obtener_resolucion(path: &Path) -> (String, u64) {
    match ffprobe::ffprobe(path) {
        Ok(info) => {
            for stream in info.streams {
                if stream.codec_type.as_deref() == Some("video") {
                    if let (Some(w), Some(h)) = (stream.width, stream.height) {
                        let total = (w.max(0) as u64) * (h.max(0) as u64);
                        return (format!("{}x{}", w, h), total);
                    }
                }
            }
            ("Sin pista de vídeo".to_string(), 0)
        }
        Err(_) => ("Error / Sin ffprobe".to_string(), 0),
    }
}

fn generar_html(videos: &[VideoInfo], archivo_salida: &str) -> io::Result<()> {
    let mut html = String::from(
        r##"<!DOCTYPE html>
<html lang="es">
<head>
    <meta charset="UTF-8">
    <title>Inventario de Vídeos - Windows 11</title>
    <style>
        body { font-family: 'Segoe UI', system-ui, sans-serif; margin: 2rem; background: #f8fafc; color: #1e293b; }
        h1 { color: #0f172a; margin-bottom: 0.5rem; }
        .stats { margin-bottom: 1.5rem; font-size: 1.05rem; color: #475569; }
        input { padding: 0.6rem 1rem; width: 350px; margin-bottom: 1.2rem; border: 1px solid #cbd5e1; border-radius: 6px; font-size: 0.95rem; }
        table { width: 100%; border-collapse: collapse; background: white; box-shadow: 0 2px 6px rgba(0,0,0,0.06); border-radius: 8px; overflow: hidden; }
        th, td { padding: 0.85rem 1rem; text-align: left; border-bottom: 1px solid #e2e8f0; }
        th { background: #0f172a; color: white; cursor: pointer; user-select: none; position: relative; }
        th:hover { background: #1e293b; }
        th::after { content: ' ⇅'; font-size: 0.8em; opacity: 0.6; }
        tr:hover { background: #f1f5f9; }
        .badge { padding: 0.25rem 0.6rem; border-radius: 4px; font-size: 0.8em; font-weight: 600; background: #e2e8f0; color: #334155; }
        .ruta { font-size: 0.85rem; color: #64748b; word-break: break-all; }
    </style>
</head>
<body>
    <h1>Inventario de Archivos de Vídeo</h1>
    <div class="stats">Total de archivos encontrados: <strong>"##,
    );

    html.push_str(&videos.len().to_string());
    html.push_str(
        r##"</strong></div>
    <input type="text" id="buscador" onkeyup="filtrar()" placeholder="Filtrar por nombre, formato, resolución o ruta...">
    <table id="tabla">
        <thead>
            <tr>
                <th onclick="ordenarTabla(0, 'texto')">Nombre</th>
                <th onclick="ordenarTabla(1, 'texto')">Formato</th>
                <th onclick="ordenarTabla(2, 'numero')">Resolución</th>
                <th onclick="ordenarTabla(3, 'numero')">Tamaño (MB)</th>
                <th onclick="ordenarTabla(4, 'texto')">Ruta Completa</th>
            </tr>
        </thead>
        <tbody>
"##,
    );

    for v in videos {
        html.push_str(&format!(
            "<tr>
                <td><strong>{}</strong></td>
                <td><span class=\"badge\">{}</span></td>
                <td data-valor=\"{}\">{}</td>
                <td data-valor=\"{:.4}\">{:.2} MB</td>
                <td class=\"ruta\">{}</td>
            </tr>\n",
            encode_text(&v.nombre),
            encode_text(&v.extension.to_uppercase()),
            v.pixeles_totales,
            encode_text(&v.resolucion),
            v.tamano_mb,
            v.tamano_mb,
            encode_text(&v.ruta)
        ));
    }

    html.push_str(
        r##"        </tbody>
    </table>
    <script>
        function filtrar() {
            const filtro = document.getElementById("buscador").value.toLowerCase();
            const filas = document.querySelectorAll("#tabla tbody tr");
            filas.forEach(fila => {
                const texto = fila.innerText.toLowerCase();
                fila.style.display = texto.includes(filtro) ? "" : "none";
            });
        }

        let ordenAscendente = true;
        function ordenarTabla(columna, tipo) {
            const tabla = document.getElementById("tabla");
            const tbody = tabla.querySelector("tbody");
            const filas = Array.from(tbody.querySelectorAll("tr"));

            filas.sort((a, b) => {
                const celdaA = a.children[columna];
                const celdaB = b.children[columna];

                let valA = tipo === 'numero' ? parseFloat(celdaA.getAttribute('data-valor')) || 0 : celdaA.innerText.toLowerCase();
                let valB = tipo === 'numero' ? parseFloat(celdaB.getAttribute('data-valor')) || 0 : celdaB.innerText.toLowerCase();

                if (valA < valB) return ordenAscendente ? -1 : 1;
                if (valA > valB) return ordenAscendente ? 1 : -1;
                return 0;
            });

            ordenAscendente = !ordenAscendente;
            filas.forEach(fila => tbody.appendChild(fila));
        }
    </script>
</body>
</html>"##,
    );

    fs::write(archivo_salida, html)?;
    Ok(())
}

fn main() {
    println!("=== Escaneador de Vídeos para Windows 11 ===\n");

    let disks = Disks::new_with_refreshed_list();
    let mut rutas_videos: Vec<PathBuf> = Vec::new();

    let spinner = ProgressBar::new_spinner();
    spinner.set_style(
        ProgressStyle::default_spinner()
            .tick_chars("⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏ ")
            .template("{spinner:.cyan} {msg}")
            .unwrap(),
    );
    spinner.enable_steady_tick(Duration::from_millis(80));

    for disk in &disks {
        let punto_montaje = disk.mount_point();
        spinner.set_message(format!(
            "Buscando en unidad {:?} ({} vídeos encontrados)...",
            punto_montaje,
            rutas_videos.len()
        ));

        let walker = WalkDir::new(punto_montaje)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| !es_carpeta_excluida(e));

        for entry in walker.filter_map(|e| e.ok()) {
            let path = entry.path();
            if path.is_file() && es_video_valido(path) {
                rutas_videos.push(path.to_path_buf());
                if rutas_videos.len() % 10 == 0 {
                    spinner.set_message(format!(
                        "Buscando en unidad {:?} ({} vídeos encontrados)...",
                        punto_montaje,
                        rutas_videos.len()
                    ));
                }
            }
        }
    }

    spinner.finish_with_message(format!(
        "Búsqueda finalizada: {} vídeos encontrados.",
        rutas_videos.len()
    ));

    if rutas_videos.is_empty() {
        println!("\nNo se encontraron archivos de vídeo en los discos.");
        println!("Presiona ENTER para salir...");
        let _ = io::stdin().read_line(&mut String::new());
        return;
    }

    println!("\nAnalizando resoluciones:");
    let barra = ProgressBar::new(rutas_videos.len() as u64);
    barra.set_style(
        ProgressStyle::default_bar()
            .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({percent}%) | Restante: {eta}\n  └─ {wide_msg}")
            .unwrap()
            .progress_chars("█▓░"),
    );

    let videos_encontrados: Vec<VideoInfo> = rutas_videos
        .par_iter()
        .progress_with(barra.clone())
        .map(|path| {
            let nombre = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();

            barra.set_message(nombre.clone());

            let extension = path
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let ruta = path.to_string_lossy().to_string();
            let tamano_mb = path
                .metadata()
                .map(|m| m.len() as f64 / (1024.0 * 1024.0))
                .unwrap_or(0.0);

            let (resolucion, pixeles_totales) = obtener_resolucion(path);

            VideoInfo {
                ruta,
                nombre,
                extension,
                resolucion,
                pixeles_totales,
                tamano_mb,
            }
        })
        .collect();

    barra.finish_with_message("¡Análisis completado!");

    let salida = "reporte_videos.html";
    match generar_html(&videos_encontrados, salida) {
        Ok(_) => println!(
            "\n[OK] Proceso completado. Reporte guardado en: {}",
            salida
        ),
        Err(e) => eprintln!("\n[ERROR] No se pudo guardar el HTML: {}", e),
    }

    println!("\nPresiona ENTER para salir...");
    let _ = io::stdin().read_line(&mut String::new());
}
