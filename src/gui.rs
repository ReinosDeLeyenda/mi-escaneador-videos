use crate::config::ConfiguracionApp;
use crate::ftp_sync::{ejecutar_subida_ftp, EstadoFtp};
use crate::models::{EstadoCompartido, ObjetivoEscaneo, ProgresoObjetivo};
use crate::scanner::ejecutar_escaneo;
use crate::tree::{EstadoCheck, NodoDirectorio};
use eframe::egui;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use sysinfo::Disks;

pub struct VideoScannerApp {
    nodos_discos: Vec<NodoDirectorio>,
    minimo_videos: usize,
    modo_php: bool,
    mostrar_panel_ftp: bool,
    ftp_host: String,
    ftp_usuario: String,
    ftp_clave: String,
    ftp_carpeta: String,
    estado: Arc<Mutex<EstadoCompartido>>,
    estado_ftp: Arc<Mutex<EstadoFtp>>,
}

fn sanitizar_id(texto: &str) -> String {
    texto
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect::<String>()
        .trim_matches('_')
        .to_lowercase()
}

impl VideoScannerApp {
    pub fn new() -> Self {
        let config_guardada = ConfiguracionApp::cargar();
        let minimo = config_guardada
            .as_ref()
            .map(|c| c.minimo_videos)
            .unwrap_or(10);
        let modo_php = config_guardada
            .as_ref()
            .map(|c| c.modo_hosting_php)
            .unwrap_or(false);
        let (ftp_host, ftp_usuario, ftp_clave, ftp_carpeta) = if let Some(cfg) = &config_guardada {
            (
                cfg.ftp_host.clone(),
                cfg.ftp_usuario.clone(),
                cfg.ftp_clave.clone(),
                cfg.ftp_carpeta.clone(),
            )
        } else {
            (String::new(), String::new(), String::new(), String::new())
        };

        Self {
            nodos_discos: Self::cargar_discos(config_guardada.as_ref()),
            minimo_videos: minimo,
            modo_php,
            mostrar_panel_ftp: false,
            ftp_host,
            ftp_usuario,
            ftp_clave,
            ftp_carpeta,
            estado: Arc::new(Mutex::new(EstadoCompartido {
                en_ejecucion: false,
                progresos: Vec::new(),
                mensaje_final: None,
                indice_generado: false,
            })),
            estado_ftp: Arc::new(Mutex::new(EstadoFtp::default())),
        }
    }

    fn cargar_discos(config: Option<&ConfiguracionApp>) -> Vec<NodoDirectorio> {
        let mut nodos = Vec::new();
        let disks = Disks::new_with_refreshed_list();

        for disk in &disks {
            let punto = disk.mount_point().to_path_buf();
            let letra = punto.to_string_lossy().replace([':', '\\', '/'], "");
            let id_disco = if letra.is_empty() {
                "raiz".to_string()
            } else {
                format!("disco_{}", letra)
            };
            let titulo = if letra.is_empty() {
                "Unidad Raíz".to_string()
            } else {
                format!("{}:", letra)
            };
            let etiqueta_vol = disk.name().to_string_lossy().to_string();
            let clave_unica = format!("{}_{}", id_disco, sanitizar_id(&etiqueta_vol));
            let es_c = letra.eq_ignore_ascii_case("c");

            let (marcada, excluidas, etiqueta_user, es_pelis) = if let Some(cfg) = config {
                let et = cfg
                    .etiquetas_personalizadas
                    .get(&clave_unica)
                    .cloned()
                    .unwrap_or_default();
                let pelis = cfg.discos_peliculas.contains(&clave_unica);
                (
                    cfg.discos_activos.contains(&clave_unica),
                    cfg.carpetas_excluidas.clone(),
                    et,
                    pelis,
                )
            } else {
                let auto_pelis = etiqueta_vol.to_lowercase().contains("peli");
                (!es_c, HashSet::new(), String::new(), auto_pelis)
            };

            nodos.push(NodoDirectorio::nuevo_disco(
                clave_unica,
                id_disco,
                titulo,
                etiqueta_vol,
                etiqueta_user,
                es_pelis,
                punto,
                marcada,
                excluidas,
            ));
        }

        nodos
    }

    fn guardar_seleccion_actual(&self) {
        let mut discos_activos = HashSet::new();
        let mut carpetas_excluidas = HashSet::new();
        let mut etiquetas_personalizadas = HashMap::new();
        let mut discos_peliculas = HashSet::new();

        if let Some(cfg_anterior) = ConfiguracionApp::cargar() {
            etiquetas_personalizadas = cfg_anterior.etiquetas_personalizadas;
            discos_peliculas = cfg_anterior.discos_peliculas;
        }

        for nodo in &self.nodos_discos {
            if !nodo.etiqueta_usuario.trim().is_empty() {
                etiquetas_personalizadas
                    .insert(nodo.clave_unica.clone(), nodo.etiqueta_usuario.trim().to_string());
            } else {
                etiquetas_personalizadas.remove(&nodo.clave_unica);
            }

            if nodo.es_peliculas {
                discos_peliculas.insert(nodo.clave_unica.clone());
            } else {
                discos_peliculas.remove(&nodo.clave_unica);
            }

            if nodo.estado != EstadoCheck::Desmarcado {
                discos_activos.insert(nodo.clave_unica.clone());
                nodo.recopilar_excluidas(&mut carpetas_excluidas);
            }
        }

        let cfg = ConfiguracionApp {
            minimo_videos: self.minimo_videos,
            discos_activos,
            carpetas_excluidas,
            etiquetas_personalizadas,
            discos_peliculas,
            modo_hosting_php: self.modo_php,
            ftp_host: self.ftp_host.clone(),
            ftp_usuario: self.ftp_usuario.clone(),
            ftp_clave: self.ftp_clave.clone(),
            ftp_carpeta: self.ftp_carpeta.clone(),
        };
        cfg.guardar();
    }

    fn obtener_objetivos_seleccionados(&self) -> Vec<ObjetivoEscaneo> {
        let mut objetivos = Vec::new();
        for nodo in &self.nodos_discos {
            if nodo.estado == EstadoCheck::Desmarcado {
                continue;
            }
            let mut excluidas = HashSet::new();
            nodo.recopilar_excluidas(&mut excluidas);

            let etiqueta_final = nodo.etiqueta_efectiva();
            let sufijo = sanitizar_id(&etiqueta_final);
            let id_limpio = if sufijo.is_empty() {
                nodo.id_disco.clone()
            } else {
                format!("{}_{}", nodo.id_disco, sufijo)
            };

            let titulo_con_etiqueta = if etiqueta_final.is_empty() {
                nodo.titulo_disco.clone()
            } else {
                format!("{} ({})", etiqueta_final, nodo.titulo_disco)
            };

            objetivos.push(ObjetivoEscaneo {
                id_limpio,
                titulo: titulo_con_etiqueta,
                etiqueta: etiqueta_final,
                ruta: nodo.ruta.clone(),
                carpetas_excluidas: excluidas,
                es_peliculas: nodo.es_peliculas,
            });
        }
        objetivos
    }
}

impl eframe::App for VideoScannerApp {
    fn on_exit(&mut self) {
        self.guardar_seleccion_actual();
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let en_ejecucion = self.estado.lock().unwrap().en_ejecucion;
        let subiendo_ftp = self.estado_ftp.lock().unwrap().subiendo;
        let ocupado = en_ejecucion || subiendo_ftp;

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Escaneador de Vídeos (AVI / MP4 / MKV / OGM)");
            ui.add_space(6.0);

            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(!ocupado, |ui| {
                    if ui.button("🔄 Actualizar discos").clicked() {
                        self.guardar_seleccion_actual();
                        let cfg = ConfiguracionApp::cargar();
                        self.nodos_discos = Self::cargar_discos(cfg.as_ref());
                    }
                    if ui.button("☑ Marcar todos (excepto C:)").clicked() {
                        for n in &mut self.nodos_discos {
                            let es_c = n.id_disco.eq_ignore_ascii_case("disco_c");
                            n.establecer_estado_recursivo(if es_c {
                                EstadoCheck::Desmarcado
                            } else {
                                EstadoCheck::Marcado
                            });
                        }
                    }
                    if ui.button("☐ Desmarcar todos").clicked() {
                        for n in &mut self.nodos_discos {
                            n.establecer_estado_recursivo(EstadoCheck::Desmarcado);
                        }
                    }

                    ui.separator();
                    ui.label("Mín. vídeos:");
                    ui.add(egui::DragValue::new(&mut self.minimo_videos).range(1..=1000));

                    ui.separator();
                    let texto_salida = if self.modo_php {
                        "🐘 Salida: PHP + TXT + JS"
                    } else {
                        "🌐 Salida: HTML + JS"
                    };
                    if ui
                        .button(texto_salida)
                        .on_hover_text("Alterna entre HTML+JS normal y PHP+TXT+JS (para hostings que limitan archivos HTML/PHP a 1 MB)")
                        .clicked()
                    {
                        self.modo_php = !self.modo_php;
                    }

                    if ui.button("⚙ Datos FTP").clicked() {
                        self.mostrar_panel_ftp = !self.mostrar_panel_ftp;
                    }
                });
            });

            if self.mostrar_panel_ftp {
                ui.add_space(6.0);
                ui.group(|ui| {
                    ui.label(egui::RichText::new("Configuración de subida FTP:").strong());
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Host:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.ftp_host)
                                .hint_text("ftpupload.net")
                                .desired_width(140.0),
                        );
                        ui.label("Usuario:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.ftp_usuario)
                                .hint_text("epiz_12345")
                                .desired_width(110.0),
                        );
                        ui.label("Clave:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.ftp_clave)
                                .password(true)
                                .desired_width(100.0),
                        );
                        ui.label("Carpeta:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.ftp_carpeta)
                                .hint_text("htdocs")
                                .desired_width(90.0),
                        );
                        if ui.button("💾 Guardar").clicked() {
                            self.guardar_seleccion_actual();
                            self.mostrar_panel_ftp = false;
                        }
                    });
                });
            }

            ui.add_space(8.0);
            ui.separator();
            ui.label(
                egui::RichText::new(
                    "Despliega los discos (▶) para elegir carpetas, ponles etiqueta o elige si son Series o Películas:",
                )
                .strong(),
            );
            ui.add_space(4.0);

            let tiene_progresos = !self.estado.lock().unwrap().progresos.is_empty();
            let alto_disponible = ui.available_height();
            let alto_arbol = if tiene_progresos {
                (alto_disponible * 0.42).max(130.0)
            } else {
                (alto_disponible - 110.0).max(170.0)
            };

            egui::ScrollArea::vertical()
                .id_salt("arbol_directorios")
                .max_height(alto_arbol)
                .show(ui, |ui| {
                    for nodo in &mut self.nodos_discos {
                        nodo.renderizar(ui, !ocupado, true);
                    }
                });

            ui.add_space(10.0);
            let seleccionados = self.obtener_objetivos_seleccionados();

            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(!ocupado && !seleccionados.is_empty(), |ui| {
                    let btn = egui::Button::new(
                        egui::RichText::new("▶ Iniciar Escaneo")
                            .size(15.0)
                            .strong(),
                    )
                    .min_size(egui::vec2(155.0, 34.0));

                    if ui.add(btn).clicked() {
                        self.guardar_seleccion_actual();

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
                        let modo_php = self.modo_php;

                        thread::spawn(move || {
                            ejecutar_escaneo(
                                seleccionados,
                                min_vid,
                                modo_php,
                                estado_clon,
                                ctx_clon,
                            );
                        });
                    }
                });

                let ftp_configurado =
                    !self.ftp_host.trim().is_empty() && !self.ftp_usuario.trim().is_empty();
                ui.add_enabled_ui(!ocupado, |ui| {
                    let btn_ftp = egui::Button::new(
                        egui::RichText::new("☁ Subir por FTP")
                            .size(14.5)
                            .strong(),
                    )
                    .min_size(egui::vec2(145.0, 34.0));

                    if ui.add(btn_ftp).clicked() {
                        if !ftp_configurado {
                            self.mostrar_panel_ftp = true;
                        } else {
                            self.guardar_seleccion_actual();
                            let estado_ftp_clon = Arc::clone(&self.estado_ftp);
                            let ctx_clon = ctx.clone();
                            let host = self.ftp_host.clone();
                            let user = self.ftp_usuario.clone();
                            let pass = self.ftp_clave.clone();
                            let dir = self.ftp_carpeta.clone();
                            let modo_php = self.modo_php;

                            thread::spawn(move || {
                                ejecutar_subida_ftp(
                                    host,
                                    user,
                                    pass,
                                    dir,
                                    modo_php,
                                    estado_ftp_clon,
                                    ctx_clon,
                                );
                            });
                        }
                    }
                });

                if !Path::new("ffprobe.exe").exists() {
                    ui.label(
                        egui::RichText::new("⚠ No se detecta ffprobe.exe en esta carpeta")
                            .color(egui::Color32::from_rgb(217, 119, 6)),
                    );
                }
            });

            let st_ftp = self.estado_ftp.lock().unwrap().clone();
            if st_ftp.subiendo || !st_ftp.mensaje.is_empty() {
                ui.add_space(6.0);
                ui.group(|ui| {
                    if st_ftp.subiendo && st_ftp.total > 0 {
                        let frac = st_ftp.actual as f32 / st_ftp.total as f32;
                        ui.add(egui::ProgressBar::new(frac).show_percentage());
                    }
                    ui.label(egui::RichText::new(&st_ftp.mensaje).strong());
                });
            }

            ui.add_space(8.0);
            ui.separator();

            let st = self.estado.lock().unwrap();
            if !st.progresos.is_empty() {
                ui.label(egui::RichText::new("Progreso por disco:").strong());
                ui.add_space(4.0);

                let reserva_banner = if st.mensaje_final.is_some() { 45.0 } else { 10.0 };
                let alto_progreso = (ui.available_height() - reserva_banner).max(110.0);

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
                        let archivo_abrir = if self.modo_php {
                            "index.php"
                        } else {
                            "index_videos.html"
                        };
                        if ui.button("🌐 Abrir Índice").clicked() {
                            let _ = std::process::Command::new("cmd")
                                .args(["/C", "start", "", archivo_abrir])
                                .spawn();
                        }
                    }
                });
            }
        });
    }
}
