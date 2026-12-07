use crate::scanner::es_carpeta_sistema;
use eframe::egui;
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EstadoCheck {
    Marcado,
    Desmarcado,
    Parcial,
}

pub struct NodoDirectorio {
    pub clave_unica: String,
    pub id_disco: String,
    pub titulo_disco: String,
    pub etiqueta_volumen: String,
    pub etiqueta_usuario: String,
    pub es_peliculas: bool,
    pub nombre_mostrar: String,
    pub ruta: PathBuf,
    pub estado: EstadoCheck,
    pub expandido: bool,
    pub hijos_cargados: bool,
    pub hijos: Vec<NodoDirectorio>,
    pub excluidas_guardadas: HashSet<PathBuf>,
}

impl NodoDirectorio {
    pub fn nuevo_disco(
        clave_unica: String,
        id_disco: String,
        titulo_disco: String,
        etiqueta_volumen: String,
        etiqueta_usuario: String,
        es_peliculas: bool,
        ruta: PathBuf,
        marcada: bool,
        excluidas_guardadas: HashSet<PathBuf>,
    ) -> Self {
        let nombre_mostrar = if etiqueta_volumen.is_empty() {
            titulo_disco.clone()
        } else {
            format!("{} ({})", etiqueta_volumen, titulo_disco)
        };

        let tiene_exclusiones_internas = marcada
            && excluidas_guardadas
                .iter()
                .any(|p| p.starts_with(&ruta) && p != &ruta);

        let estado_inicial = if !marcada {
            EstadoCheck::Desmarcado
        } else if tiene_exclusiones_internas {
            EstadoCheck::Parcial
        } else {
            EstadoCheck::Marcado
        };

        Self {
            clave_unica,
            id_disco,
            titulo_disco,
            etiqueta_volumen,
            etiqueta_usuario,
            es_peliculas,
            nombre_mostrar,
            ruta,
            estado: estado_inicial,
            expandido: false,
            hijos_cargados: false,
            hijos: Vec::new(),
            excluidas_guardadas,
        }
    }

    pub fn etiqueta_efectiva(&self) -> String {
        let limpia = self.etiqueta_usuario.trim();
        if !limpia.is_empty() {
            limpia.to_string()
        } else {
            self.etiqueta_volumen.clone()
        }
    }

    pub fn cargar_hijos(&mut self) {
        if self.hijos_cargados {
            return;
        }
        self.hijos_cargados = true;

        if let Ok(entradas) = fs::read_dir(&self.ruta) {
            let mut subcarpetas: Vec<(String, PathBuf)> = entradas
                .filter_map(|e| e.ok())
                .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
                .filter_map(|e| {
                    let nombre = e.file_name().to_string_lossy().to_string();
                    if es_carpeta_sistema(&nombre) {
                        None
                    } else {
                        Some((nombre, e.path()))
                    }
                })
                .collect();

            subcarpetas.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));

            for (nombre, path) in subcarpetas {
                let estado_hijo = if self.estado == EstadoCheck::Desmarcado
                    || self.excluidas_guardadas.contains(&path)
                {
                    EstadoCheck::Desmarcado
                } else if self
                    .excluidas_guardadas
                    .iter()
                    .any(|p| p.starts_with(&path) && p != &path)
                {
                    EstadoCheck::Parcial
                } else {
                    EstadoCheck::Marcado
                };

                self.hijos.push(NodoDirectorio {
                    clave_unica: self.clave_unica.clone(),
                    id_disco: self.id_disco.clone(),
                    titulo_disco: self.titulo_disco.clone(),
                    etiqueta_volumen: self.etiqueta_volumen.clone(),
                    etiqueta_usuario: String::new(),
                    es_peliculas: self.es_peliculas,
                    nombre_mostrar: nombre,
                    ruta: path,
                    estado: estado_hijo,
                    expandido: false,
                    hijos_cargados: false,
                    hijos: Vec::new(),
                    excluidas_guardadas: self.excluidas_guardadas.clone(),
                });
            }
        }
    }

    pub fn establecer_estado_recursivo(&mut self, nuevo_estado: EstadoCheck) {
        self.estado = nuevo_estado;
        if nuevo_estado == EstadoCheck::Marcado {
            self.excluidas_guardadas.retain(|p| !p.starts_with(&self.ruta));
        }
        for hijo in &mut self.hijos {
            hijo.establecer_estado_recursivo(nuevo_estado);
        }
    }

    pub fn recalcular_estado_desde_hijos(&mut self) {
        if self.hijos.is_empty() {
            return;
        }
        let todos_marcados = self.hijos.iter().all(|h| h.estado == EstadoCheck::Marcado);
        let todos_desmarcados = self
            .hijos
            .iter()
            .all(|h| h.estado == EstadoCheck::Desmarcado);

        self.estado = if todos_marcados {
            EstadoCheck::Marcado
        } else if todos_desmarcados {
            EstadoCheck::Desmarcado
        } else {
            EstadoCheck::Parcial
        };
    }

    pub fn recopilar_excluidas(&self, excluidas: &mut HashSet<PathBuf>) {
        if self.estado == EstadoCheck::Desmarcado {
            excluidas.insert(self.ruta.clone());
            return;
        }
        if self.estado == EstadoCheck::Parcial {
            if !self.hijos_cargados {
                for p in &self.excluidas_guardadas {
                    if p.starts_with(&self.ruta) && p != &self.ruta {
                        excluidas.insert(p.clone());
                    }
                }
            } else {
                for hijo in &self.hijos {
                    hijo.recopilar_excluidas(excluidas);
                }
            }
        }
    }

    pub fn renderizar(&mut self, ui: &mut egui::Ui, habilitado: bool, es_raiz: bool) -> bool {
        let mut cambio = false;

        ui.horizontal(|ui| {
            let texto_flecha = if self.hijos_cargados && self.hijos.is_empty() {
                "   "
            } else if self.expandido {
                "▼"
            } else {
                "▶"
            };

            if ui
                .add(egui::Button::new(texto_flecha).frame(false))
                .clicked()
            {
                if !self.hijos_cargados {
                    self.cargar_hijos();
                }
                if !self.hijos.is_empty() {
                    self.expandido = !self.expandido;
                }
            }

            let mut marcado_bool = self.estado == EstadoCheck::Marcado;
            let indeterminado = self.estado == EstadoCheck::Parcial;

            ui.add_enabled_ui(habilitado, |ui| {
                let resp = ui.add(
                    egui::Checkbox::without_text(&mut marcado_bool).indeterminate(indeterminado),
                );
                if resp.changed() {
                    let destino = if marcado_bool {
                        EstadoCheck::Marcado
                    } else {
                        EstadoCheck::Desmarcado
                    };
                    self.establecer_estado_recursivo(destino);
                    cambio = true;
                }
            });

            let icono = if es_raiz { "💽" } else { "📁" };
            let mut texto = egui::RichText::new(format!("{} {}", icono, self.nombre_mostrar));
            if es_raiz || self.estado != EstadoCheck::Desmarcado {
                texto = texto.strong();
            } else {
                texto = texto.color(egui::Color32::GRAY);
            }

            if ui
                .add(egui::Label::new(texto).sense(egui::Sense::click()))
                .clicked()
            {
                if !self.hijos_cargados {
                    self.cargar_hijos();
                }
                if !self.hijos.is_empty() {
                    self.expandido = !self.expandido;
                }
            }

            if es_raiz {
                ui.add_space(6.0);
                ui.add_enabled_ui(habilitado, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.etiqueta_usuario)
                            .hint_text("🏷 Etiqueta...")
                            .desired_width(175.0),
                    );

                    let (texto_modo, color_fondo) = if self.es_peliculas {
                        ("🎬 Películas (sin agrupar)", egui::Color32::from_rgb(219, 234, 254))
                    } else {
                        ("📺 Series (agrupar)", egui::Color32::from_rgb(241, 245, 249))
                    };

                    let btn_modo = egui::Button::new(
                        egui::RichText::new(texto_modo)
                            .size(12.0)
                            .color(egui::Color32::from_rgb(15, 23, 42)),
                    )
                    .fill(color_fondo);

                    if ui
                        .add(btn_modo)
                        .on_hover_text("Alterna entre modo Series (agrupa capítulos) y modo Películas (lista cada archivo suelto, agrupando solo Multilogías)")
                        .clicked()
                    {
                        self.es_peliculas = !self.es_peliculas;
                    }
                });
            }
        });

        if self.expandido && !self.hijos.is_empty() {
            ui.indent(&self.ruta, |ui| {
                for hijo in &mut self.hijos {
                    if hijo.renderizar(ui, habilitado, false) {
                        cambio = true;
                    }
                }
            });
            if cambio {
                self.recalcular_estado_desde_hijos();
            }
        }

        cambio
    }
}
