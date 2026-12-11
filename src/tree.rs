use crate::scanner::es_carpeta_sistema;
use eframe::egui;
use crate::models::{etiqueta_categoria, CATEGORIAS_VIDEO};
use std::collections::{HashMap, HashSet};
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
    pub categoria: String,
    pub categoria_efectiva: String,
    pub categoria_heredada: String,
    pub categorias_guardadas: HashMap<PathBuf, String>,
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
            categoria: String::new(),
            categoria_efectiva: String::new(),
            categoria_heredada: String::new(),
            categorias_guardadas: HashMap::new(),
        }
    }

    fn propagar_categoria(&mut self, heredada: &str) {
        self.categoria_heredada = heredada.to_string();
        self.categoria_efectiva = if self.categoria.is_empty() {
            heredada.to_string()
        } else {
            self.categoria.clone()
        };
        self.es_peliculas = matches!(
            self.categoria_efectiva.as_str(),
            "Peliculas" | "Multilogias"
        );
        let efectiva = self.categoria_efectiva.clone();
        for hijo in &mut self.hijos {
            hijo.propagar_categoria(&efectiva);
        }
    }

    pub fn establecer_categoria(&mut self, nueva: String, heredada: &str) {
        self.categoria = nueva;
        self.propagar_categoria(heredada);
    }

    pub fn aplicar_categorias_raiz(&mut self, mapa: &HashMap<PathBuf, String>, por_defecto: &str) {
        self.categorias_guardadas = mapa.clone();
        self.categoria = mapa
            .get(&self.ruta)
            .cloned()
            .unwrap_or_else(|| por_defecto.to_string());
        self.propagar_categoria("");
    }

    pub fn recopilar_categorias(&self, mapa: &mut HashMap<PathBuf, String>) {
        if !self.categoria.is_empty() {
            mapa.insert(self.ruta.clone(), self.categoria.clone());
        }
        if !self.hijos_cargados {
            for (p, c) in &self.categorias_guardadas {
                if p.starts_with(&self.ruta) && p != &self.ruta {
                    mapa.insert(p.clone(), c.clone());
                }
            }
        } else {
            for hijo in &self.hijos {
                hijo.recopilar_categorias(mapa);
            }
        }
    }

    pub fn etiqueta_efectiva_placeholder_no_usar(&self) {}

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

                let cat_explicita = self
                    .categorias_guardadas
                    .get(&path)
                    .cloned()
                    .unwrap_or_default();
                let cat_efectiva = if cat_explicita.is_empty() {
                    self.categoria_efectiva.clone()
                } else {
                    cat_explicita.clone()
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
                    categoria: cat_explicita,
                    categoria_efectiva: cat_efectiva,
                    categoria_heredada: self.categoria_efectiva.clone(),
                    categorias_guardadas: self.categorias_guardadas.clone(),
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
                .add(egui::Button::new(egui::RichText::new(texto_flecha).size(ICONO_ARBOL * 0.8)).frame(false))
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
            let mut texto = egui::RichText::new(self.nombre_mostrar.clone());
            if es_raiz || self.estado != EstadoCheck::Desmarcado {
                texto = texto.strong();
            } else {
                texto = texto.color(egui::Color32::GRAY);
            }

            let clic_icono = ui
                .add(
                    egui::Label::new(egui::RichText::new(icono).size(ICONO_ARBOL))
                        .sense(egui::Sense::click()),
                )
                .clicked();
            let clic_nombre = ui
                .add(egui::Label::new(texto).sense(egui::Sense::click()))
                .clicked();
            if clic_icono || clic_nombre {
                if !self.hijos_cargados {
                    self.cargar_hijos();
                }
                if !self.hijos.is_empty() {
                    self.expandido = !self.expandido;
                }
            }

            ui.add_space(6.0);
            ui.add_enabled_ui(habilitado, |ui| {
                let heredada = self.categoria_heredada.clone();
                let texto_combo = if self.categoria.is_empty() {
                    format!("\u{21B3} {}", etiqueta_categoria(&self.categoria_efectiva))
                } else {
                    etiqueta_categoria(&self.categoria).to_string()
                };
                let mut elegida: Option<String> = None;
                egui::ComboBox::from_id_salt(("categoria", &self.ruta))
                    .selected_text(texto_combo)
                    .width(200.0)
                    .show_ui(ui, |ui| {
                        if !es_raiz
                            && ui
                                .selectable_label(
                                    self.categoria.is_empty(),
                                    format!("\u{21B3} Heredar ({})", etiqueta_categoria(&heredada)),
                                )
                                .clicked()
                        {
                            elegida = Some(String::new());
                        }
                        for (clave, texto) in CATEGORIAS_VIDEO {
                            if ui
                                .selectable_label(self.categoria == *clave, *texto)
                                .clicked()
                            {
                                elegida = Some((*clave).to_string());
                            }
                        }
                    })
                    .response
                    .on_hover_text("Qu\u{E9} guarda esta carpeta: v\u{ED}deos (series, pel\u{ED}culas...), m\u{FA}sica o documentos. Define qu\u{E9} se cataloga y c\u{F3}mo se agrupa. Las subcarpetas la heredan salvo que elijas otra.");
                if let Some(nueva) = elegida {
                    self.establecer_categoria(nueva, &heredada);
                }
            });
            if es_raiz {
                ui.add_space(6.0);
                ui.add_enabled_ui(habilitado, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.etiqueta_usuario)
                            .hint_text("🏷 Etiqueta...")
                            .desired_width(200.0),
                    );

                    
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

/// Tamano de la fuente y de los iconos del arbol de unidades y carpetas
pub const FUENTE_ARBOL: f32 = 18.0;
pub const ICONO_ARBOL: f32 = 28.0;

pub fn aplicar_estilo_arbol(ui: &mut egui::Ui) {
    let estilo = ui.style_mut();
    for clave in [egui::TextStyle::Body, egui::TextStyle::Button] {
        if let Some(fuente) = estilo.text_styles.get_mut(&clave) {
            fuente.size = FUENTE_ARBOL;
        }
    }
    estilo.spacing.icon_width = ICONO_ARBOL;
    estilo.spacing.icon_width_inner = ICONO_ARBOL * 0.57;
    estilo.spacing.icon_spacing = 8.0;
    estilo.spacing.interact_size.y = ICONO_ARBOL + 6.0;
    estilo.spacing.item_spacing = egui::vec2(8.0, 6.0);
}
