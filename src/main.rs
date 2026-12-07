#![windows_subsystem = "windows"]

use eframe::egui;
use html_escape::encode_text;
use rayon::prelude::*;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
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

#[derive(Clone)]
struct ResumenDisco {
    letra_limpia: String,
    etiqueta: String,
    archivo_html: String,
    total_videos: usize,
    tamano_total_mb: f64,
}

#[derive(Clone)]
struct ObjetivoEscaneo {
    id_limpio: String,
    titulo: String,
    etiqueta: String,
    ruta: PathBuf,
    seleccionado: bool,
    es_carpeta_manual: bool,
}

#[derive(Clone)]
struct ProgresoObjetivo {
    titulo: String,
    estado: String,
    actual: usize,
    total: usize,
    terminado: bool,
}

struct EstadoCompartido {
    en_ejecucion: bool,
    progresos: Vec<ProgresoObjetivo>,
    mensaje_final: Option<String>,
    indice_generado: bool,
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

fn formatear_tamano(mb: f64) -> String {
    if mb >= 1024.0 {
        format!("{:.2} GB", mb / 1024.0)
    } else {
        format!("{:.2} MB", mb)
    }
}

fn generar_html_disco(
    resumen: &ResumenDisco,
    videos: &[VideoInfo],
    archivo_indice: &str,
) -> io::Result<()> {
    let mut html = String::from(
        r##"<!DOCTYPE html>
<html lang="es">
<head>
    <meta charset="UTF-8">
    <title>Vídeos en "##,
    );

    html.push_str(&encode_text(&resumen.letra_limpia));
    html.push_str(
        r##"</title>
    <style>
        body { font-family: 'Segoe UI', system-ui, sans-serif; margin: 2rem; background: #f8fafc; color: #1e293b; }
        .top-bar { display: flex; justify-content: space-between; align-items: center; margin-bottom: 1rem; }
        .btn-volver { display: inline-block; padding: 0.6rem 1.1rem; background: #0f172a; color: white; text-decoration: none; border-radius: 6px; font-weight: 600; font-size: 0.9rem; }
        .btn-volver:hover { background: #334155; }
        h1 { color: #0f172a; margin: 0.2rem 0; }
        .stats { margin-bottom: 1.5rem; font-size: 1.05rem; color: #475569; }
        input { padding: 0.6rem 1rem; width: 380px; margin-bottom: 1.2rem; border: 1px solid #cbd5e1; border-radius: 6px; font-size: 0.95rem; }
        table { width: 100%; border-collapse: collapse; background: white; box-shadow: 0 2px 6px rgba(0,0,0,0.06); border-radius: 8px; overflow: hidden; }
        th, td { padding: 0.85rem 1rem; text-align: left; border-bottom: 1px solid #e2e8f0; }
        th { background: #0f172a; color: white; cursor: pointer; user-select: none; }
        th:hover { background: #1e293b; }
        th::after { content: ' ⇅'; font-size: 0.8em; opacity: 0.6; }
        tr:hover { background: #f1f5f9; }
        .badge { padding: 0.25rem 0.6rem; border-radius: 4px; font-size: 0.8em; font-weight: 600; background: #e2e8f0; color: #334155; }
        .ruta { font-size: 0.85rem; color: #64748b; word-break: break-all; }
    </style>
</head>
<body>
    <div class="top-bar">
        <div>
            <h1>"##,
    );

    html.push_str(&encode_text(&resumen.letra_limpia));
    if !resumen.etiqueta.is_empty() {
        html.push_str(&format!(" ({})", encode_text(&resumen.etiqueta)));
    }
    html.push_str(&format!(
        r##"</h1>
            <div class="stats">Vídeos encontrados: <strong>{}</strong> | Espacio total: <strong>{}</strong></div>
        </div>
        <a href="{}" class="btn-volver">← Volver al Índice</a>
    </div>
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
        resumen.total_videos,
        formatear_tamano(resumen.tamano_total_mb),
        encode_text(archivo_indice)
    ));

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

    fs::write(&resumen.archivo_html, html)?;
    Ok(())
}

fn generar_indice(resumenes: &[ResumenDisco], archivo_indice: &str) -> io::Result<()> {
    let total_global_videos: usize = resumenes.iter().map(|r| r.total_videos).sum();
    let total_global_mb: f64 = resumenes.iter().map(|r| r.tamano_total_mb).sum();

    let mut html = format!(
        r##"<!DOCTYPE html>
<html lang="es">
<head>
    <meta charset="UTF-8">
    <title>Índice General de Vídeos</title>
    <style>
        body {{ font-family: 'Segoe UI', system-ui, sans-serif; margin: 2rem; background: #f8fafc; color: #1e293b; max-width: 1000px; }}
        h1 {{ color: #0f172a; margin-bottom: 0.4rem; }}
        .resumen-global {{ background: #0f172a; color: white; padding: 1.2rem 1.5rem; border-radius: 8px; margin-bottom: 2rem; display: flex; gap: 3rem; }}
        .resumen-item span {{ display: block; font-size: 0.85rem; color: #94a3b8; }}
        .resumen-item strong {{ font-size: 1.5rem; }}
        .grid {{ display: grid; grid-template-columns: repeat(auto-fill, minmax(280px, 1fr)); gap: 1.2rem; }}
        .card {{ background: white; border: 1px solid #e2e8f0; border-radius: 8px; padding: 1.4rem; box-shadow: 0 2px 5px rgba(0,0,0,0.04); text-decoration: none; color: inherit; display: block; }}
        .card:hover {{ border-color: #0f172a; box-shadow: 0 6px 14px rgba(0,0,0,0.08); }}
        .disco-titulo {{ font-size: 1.25rem; font-weight: 700; color: #0f172a; margin-bottom: 0.3rem; }}
        .disco-etiqueta {{ font-size: 0.9rem; color: #64748b; margin-bottom: 1rem; }}
        .disco-datos {{ display: flex; justify-content: space-between; border-top: 1px solid #f1f5f9; padding-top: 0.8rem; font-size: 0.95rem; }}
    </style>
</head>
<body>
    <h1>Inventario General de Vídeos</h1>
    <div class="resumen-global">
        <div class="resumen-item">
            <span>Ubicaciones Analizadas</span>
            <strong>{}</strong>
        </div>
        <div class="resumen-item">
            <span>Total de Vídeos</span>
            <strong>{}</strong>
        </div>
        <div class="resumen-item">
            <span>Espacio Total en Vídeos</span>
            <strong>{}</strong>
        </div>
    </div>
    <div class="grid">
"##,
        resumenes.len(),
        total_global_videos,
        formatear_tamano(total_global_mb)
    );

    for r in resumenes {
        let etiqueta_texto = if r.etiqueta.is_empty() {
            "Sin etiqueta".to_string()
        } else {
            r.etiqueta.clone()
        };

        html.push_str(&format!(
            "<a href=\"{}\" class=\"card\">\n",
            encode_text(&r.archivo_html)
        ));
        html.push_str(&format!(
            "<div class=\"disco-titulo\">{}</div>\n",
            encode_text(&r.letra_limpia)
        ));
        html.push_str(&format!(
            "<div class=\"disco-etiqueta\">{}</div>\n",
            encode_text(&etiqueta_texto)
        ));
        html.push_str(&format!(
            "<div class=\"disco-datos\"><span><strong>{}</strong> vídeos</span><span><strong>{}</strong></span></div>\n",
            r.total_videos,
            formatear_tamano(r.tamano_total_mb)
        ));
        html.push_str("</a>\n");
    }

    html.push_str("    </div>\n</body>\n</html>");

    fs::write(archivo_indice, html)?;
    Ok(())
}

fn ejecutar_escaneo(
    objetivos: Vec<ObjetivoEscaneo>,
    minimo_videos: usize,
    estado: Arc<Mutex<EstadoCompartido>>,
    ctx: egui::Context,
) {
    let archivo_indice = "index_videos.html";
    let mut resumenes: Vec<ResumenDisco> = Vec::new();

    for (idx, obj) in objetivos.iter().enumerate() {
        {
            let mut st = estado.lock().unwrap();
            st.progresos[idx].estado = "Buscando archivos de vídeo...".to_string();
        }
        ctx.request_repaint();

        let mut rutas_videos: Vec<PathBuf> = Vec::new();
        let walker = WalkDir::new(&obj.ruta)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| !es_carpeta_excluida(e));

        for entry in walker.filter_map(|e| e.ok()) {
            let path = entry.path();
            if path.is_file() && es_video_valido(path) {
                rutas_videos.push(path.to_path_buf());
                if rutas_videos.len() % 30 == 0 {
                    let mut st = estado.lock().unwrap();
                    st.progresos[idx].estado =
                        format!("Buscando... ({} encontrados)", rutas_videos.len());
                    ctx.request_repaint();
                }
            }
        }

        if rutas_videos.len() < minimo_videos {
            let mut st = estado.lock().unwrap();
            st.progresos[idx].estado = format!(
                "Omitido ({} vídeos encontrados, mínimo: {})",
                rutas_videos.len(),
                minimo_videos
            );
            st.progresos[idx].terminado = true;
            ctx.request_repaint();
            continue;
        }

        let total = rutas_videos.len();
        {
            let mut st = estado.lock().unwrap();
            st.progresos[idx].total = total;
            st.progresos[idx].estado = "Analizando resoluciones...".to_string();
        }
        ctx.request_repaint();

        let contador = AtomicUsize::new(0);
        let videos_encontrados: Vec<VideoInfo> = rutas_videos
            .par_iter()
            .map(|path| {
                let nombre = path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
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

                let procesados = contador.fetch_add(1, Ordering::Relaxed) + 1;
                if procesados % 5 == 0 || procesados == total {
                    let mut st = estado.lock().unwrap();
                    st.progresos[idx].actual = procesados;
                    st.progresos[idx].estado = format!("Analizando: {}", nombre);
                    ctx.request_repaint();
                }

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

        let tamano_total_mb: f64 = videos_encontrados.iter().map(|v| v.tamano_mb).sum();
        let archivo_html = format!("reporte_{}.html", obj.id_limpio);

        let resumen = ResumenDisco {
            letra_limpia: obj.titulo.clone(),
            etiqueta: obj.etiqueta.clone(),
            archivo_html: archivo_html.clone(),
            total_videos: videos_encontrados.len(),
            tamano_total_mb,
        };

        let estado_final = match generar_html_disco(&resumen, &videos_encontrados, archivo_indice) {
            Ok(_) => format!(
                "Completado: {} vídeos ({}) -> {}",
                resumen.total_videos,
                formatear_tamano(tamano_total_mb),
                archivo_html
            ),
            Err(e) => format!("Error al guardar HTML: {}", e),
        };

        {
            let mut st = estado.lock().unwrap();
            st.progresos[idx].actual = total;
            st.progresos[idx].estado = estado_final;
            st.progresos[idx].terminado = true;
        }
        ctx.request_repaint();

        resumenes.push(resumen);
    }

    let mut st = estado.lock().unwrap();
    st.en_ejecucion = false;
    if resumenes.is_empty() {
        st.mensaje_final = Some(
            "Ninguna ubicación alcanzó el mínimo de vídeos requerido. No se generó índice."
                .to_string(),
        );
        st.indice_generado = false;
    } else {
        match generar_indice(&resumenes, archivo_indice) {
            Ok(_) => {
                st.mensaje_final = Some(format!(
                    "¡Proceso finalizado! Índice maestro guardado en '{}'.",
                    archivo_indice
                ));
                st.indice_generado = true;
            }
            Err(e) => {
                st.mensaje_final = Some(format!("Error al generar el índice maestro: {}", e));
                st.indice_generado = false;
            }
        }
    }
    ctx.request_repaint();
}

struct VideoScannerApp {
    objetivos: Vec<ObjetivoEscaneo>,
    minimo_videos: usize,
    estado: Arc<Mutex<EstadoCompartido>>,
}

impl VideoScannerApp {
    fn new() -> Self {
        let mut objetivos = Vec::new();
        let disks = Disks::new_with_refreshed_list();

        for disk in &disks {
            let punto = disk.mount_point().to_path_buf();
            let letra = punto.to_string_lossy().replace([':', '\\', '/'], "");
            let id_limpio = if letra.is_empty() {
                "raiz".to_string()
            } else {
                format!("disco_{}", letra)
            };
            let titulo = if letra.is_empty() {
                "Unidad Raíz".to_string()
            } else {
                format!("Unidad {}:", letra)
            };
            let etiqueta = disk.name().to_string_lossy().to_string();
            let es_c = letra.eq_ignore_ascii_case("c");

            objetivos.push(ObjetivoEscaneo {
                id_limpio,
                titulo,
                etiqueta,
                ruta: punto,
                seleccionado: !es_c,
                es_carpeta_manual: false,
            });
        }

        Self {
            objetivos,
            minimo_videos: 10,
            estado: Arc::new(Mutex::new(EstadoCompartido {
                en_ejecucion: false,
                progresos: Vec::new(),
                mensaje_final: None,
                indice_generado: false,
            })),
        }
    }

    fn refrescar_discos(&mut self) {
        self.objetivos.retain(|o| o.es_carpeta_manual);
        let disks = Disks::new_with_refreshed_list();
        let mut nuevos_discos = Vec::new();

        for disk in &disks {
            let punto = disk.mount_point().to_path_buf();
            let letra = punto.to_string_lossy().replace([':', '\\', '/'], "");
            let id_limpio = if letra.is_empty() {
                "raiz".to_string()
            } else {
                format!("disco_{}", letra)
            };
            let titulo = if letra.is_empty() {
                "Unidad Raíz".to_string()
            } else {
                format!("Unidad {}:", letra)
            };
            let etiqueta = disk.name().to_string_lossy().to_string();
            let es_c = letra.eq_ignore_ascii_case("c");

            nuevos_discos.push(ObjetivoEscaneo {
                id_limpio,
                titulo,
                etiqueta,
                ruta: punto,
                seleccionado: !es_c,
                es_carpeta_manual: false,
            });
        }

        nuevos_discos.extend(self.objetivos.clone());
        self.objetivos = nuevos_discos;
    }
}

impl eframe::App for VideoScannerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let en_ejecucion = self.estado.lock().unwrap().en_ejecucion;

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Escaneador de Vídeos (AVI / MP4 / MKV / OGM)");
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                ui.add_enabled_ui(!en_ejecucion, |ui| {
                    if ui.button("➕ Añadir carpeta...").clicked() {
                        if let Some(carpeta) = rfd::FileDialog::new().pick_folder() {
                            let nombre_carpeta = carpeta
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .to_string();
                            let id_seguro: String = nombre_carpeta
                                .chars()
                                .map(|c| if c.is_alphanumeric() { c } else { '_' })
                                .collect();
                            let id_limpio = format!("carpeta_{}_{}", id_seguro, self.objetivos.len());

                            self.objetivos.push(ObjetivoEscaneo {
                                id_limpio,
                                titulo: format!("Carpeta: {}", nombre_carpeta),
                                etiqueta: carpeta.to_string_lossy().to_string(),
                                ruta: carpeta,
                                seleccionado: true,
                                es_carpeta_manual: true,
                            });
                        }
                    }

                    if ui.button("🔄 Actualizar discos").clicked() {
                        self.refrescar_discos();
                    }

                    ui.separator();
                    ui.label("Mínimo de vídeos:");
                    ui.add(egui::DragValue::new(&mut self.minimo_videos).range(1..=1000));
                });
            });

            ui.add_space(8.0);
            ui.separator();
            ui.label(egui::RichText::new("Selecciona los discos y directorios a analizar:").strong());
            ui.add_space(4.0);

            let mut indice_a_borrar: Option<usize> = None;
            egui::ScrollArea::vertical()
                .id_salt("lista_objetivos")
                .max_height(200.0)
                .show(ui, |ui| {
                    for (i, obj) in self.objetivos.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.add_enabled_ui(!en_ejecucion, |ui| {
                                ui.checkbox(&mut obj.seleccionado, "");
                            });
                            ui.label(egui::RichText::new(&obj.titulo).strong());
                            if !obj.etiqueta.is_empty() {
                                ui.label(
                                    egui::RichText::new(format!("({})", obj.etiqueta))
                                        .color(egui::Color32::GRAY),
                                );
                            }
                            if obj.es_carpeta_manual && !en_ejecucion {
                                if ui.small_button("❌").clicked() {
                                    indice_a_borrar = Some(i);
                                }
                            }
                        });
                    }
                });

            if let Some(i) = indice_a_borrar {
                self.objetivos.remove(i);
            }

            ui.add_space(10.0);

            let seleccionados: Vec<ObjetivoEscaneo> = self
                .objetivos
                .iter()
                .filter(|o| o.seleccionado)
                .cloned()
                .collect();

            ui.horizontal(|ui| {
                ui.add_enabled_ui(!en_ejecucion && !seleccionados.is_empty(), |ui| {
                    let btn = egui::Button::new(
                        egui::RichText::new("▶ Iniciar Escaneo")
                            .size(15.0)
                            .strong(),
                    )
                    .min_size(egui::vec2(160.0, 34.0));

                    if ui.add(btn).clicked() {
                        let progresos_iniciales: Vec<ProgresoObjetivo> = seleccionados
                            .iter()
                            .map(|o| ProgresoObjetivo {
                                titulo: o.titulo.clone(),
                                estado: "En cola...".to_string(),
                                actual: 0,
                                total: 0,
                                terminado: false,
                            })
                            .collect();

                        {
                            let mut st = self.estado.lock().unwrap();
                            st.en_ejecucion = true;
                            st.progresos = progresos_iniciales;
                            st.mensaje_final = None;
                            st.indice_generado = false;
                        }

                        let estado_clon = Arc::clone(&self.estado);
                        let ctx_clon = ctx.clone();
                        let min_vid = self.minimo_videos;

                        thread::spawn(move || {
                            ejecutar_escaneo(seleccionados, min_vid, estado_clon, ctx_clon);
                        });
                    }
                });

                if !Path::new("ffprobe.exe").exists() {
                    ui.label(
                        egui::RichText::new("⚠ No se detecta ffprobe.exe en esta carpeta")
                            .color(egui::Color32::from_rgb(217, 119, 6)),
                    );
                }
            });

            ui.add_space(10.0);
            ui.separator();

            let st = self.estado.lock().unwrap();
            if !st.progresos.is_empty() {
                ui.label(egui::RichText::new("Progreso por ubicación:").strong());
                ui.add_space(4.0);

                egui::ScrollArea::vertical()
                    .id_salt("lista_progresos")
                    .max_height(210.0)
                    .show(ui, |ui| {
                        for prog in &st.progresos {
                            ui.group(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(&prog.titulo).strong());
                                    if prog.total > 0 {
                                        ui.label(format!("({} / {})", prog.actual, prog.total));
                                    }
                                });

                                let fraccion = if prog.total > 0 {
                                    prog.actual as f32 / prog.total as f32
                                } else if prog.terminado {
                                    1.0
                                } else {
                                    0.0
                                };

                                ui.add(
                                    egui::ProgressBar::new(fraccion)
                                        .show_percentage()
                                        .animate(!prog.terminado && prog.total == 0),
                                );
                                ui.label(
                                    egui::RichText::new(&prog.estado)
                                        .size(12.0)
                                        .color(egui::Color32::DARK_GRAY),
                                );
                            });
                            ui.add_space(4.0);
                        }
                    });
            }

            if let Some(msg) = &st.mensaje_final {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(msg)
                            .strong()
                            .color(egui::Color32::from_rgb(22, 101, 52)),
                    );
                    if st.indice_generado {
                        if ui.button("🌐 Abrir Índice HTML").clicked() {
                            let _ = std::process::Command::new("cmd")
                                .args(["/C", "start", "", "index_videos.html"])
                                .spawn();
                        }
                    }
                });
            }
        });
    }
}

fn main() -> eframe::Result<()> {
    let opciones = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([680.0, 580.0])
            .with_min_inner_size([520.0, 450.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Escaneador de Vídeos",
        opciones,
        Box::new(|_cc| Ok(Box::new(VideoScannerApp::new()))),
    )
}
