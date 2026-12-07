use crate::models::{EstadoCompartido, ObjetivoEscaneo, ProgresoObjetivo};
use crate::scanner::ejecutar_escaneo;
use eframe::egui;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use sysinfo::Disks;

pub struct VideoScannerApp {
    objetivos: Vec<ObjetivoEscaneo>,
    minimo_videos: usize,
    estado: Arc<Mutex<EstadoCompartido>>,
}

impl VideoScannerApp {
    pub fn new() -> Self {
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

            let tiene_progresos = !self.estado.lock().unwrap().progresos.is_empty();
            let alto_disponible = ui.available_height();
            let alto_selector = if tiene_progresos {
                (alto_disponible * 0.35).max(110.0)
            } else {
                (alto_disponible - 90.0).max(150.0)
            };

            let mut indice_a_borrar: Option<usize> = None;
            egui::ScrollArea::vertical()
                .id_salt("lista_objetivos")
                .max_height(alto_selector)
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

                let reserva_banner = if st.mensaje_final.is_some() { 45.0 } else { 10.0 };
                let alto_progreso = (ui.available_height() - reserva_banner).max(120.0);

                egui::ScrollArea::vertical()
                    .id_salt("lista_progresos")
                    .max_height(alto_progreso)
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
