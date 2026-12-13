use crate::config::ConfiguracionApp;
use crate::ftp_sync::{ejecutar_subida_ftp, EstadoFtp};
use crate::models::{EstadoCompartido, ObjetivoEscaneo, ProgresoObjetivo};
use crate::scanner::ejecutar_escaneo;
use crate::tree::{EstadoCheck, NodoDirectorio};
use eframe::egui;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use sysinfo::Disks;

static SALIENDO: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct AjustesAuto {
    activo: bool,
    minutos: u32,
    al_iniciar: bool,
    auto_subir: bool,
    ftp_host: String,
    ftp_usuario: String,
    ftp_clave: String,
    ftp_carpeta: String,
    minimo_videos: usize,
    modo_php: bool,
    objetivos: Vec<ObjetivoEscaneo>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pestana {
    General,
    Discos,
    Indexado,
    Escaneo,
    Portadas,
    Subida,
    Privacidad,
    Acerca,
}

pub struct VideoScannerApp {
    nodos_discos: Vec<NodoDirectorio>,
    minimo_videos: usize,
    modo_php: bool,
    mostrar_ajustes: bool,
    pestana: Pestana,
    indexado: Vec<crate::models::ResumenDisco>,
    indexado_cargado: bool,
    indexado_confirmar: Option<String>,
    indexado_id_borrado: String,
    indexado_olvidar_cache: bool,
    indexado_mensaje: String,
    indexado_borrando: bool,
    indexado_resultado: Arc<Mutex<Option<(bool, String)>>>,
    portadas_pdf: bool,
    portadas_audio_web: bool,
    meta_video: bool,
    meta_fuente: String,
    meta_url: String,
    meta_clave: String,
    meta_idioma: String,
    meta_previews: bool,
    meta_max_previews: usize,
    reglas_priv: crate::scanner::privacidad::ReglasPrivacidad,
    nueva_palabra_priv: String,
    ftp_host: String,
    ftp_usuario: String,
    ftp_clave: String,
    ftp_carpeta: String,
    estado: Arc<Mutex<EstadoCompartido>>,
    estado_ftp: Arc<Mutex<EstadoFtp>>,
    bandeja: Option<tray_icon::TrayIcon>,
    cerrar_a_bandeja: bool,
    auto_escaneo: bool,
    auto_minutos: u32,
    auto_al_iniciar: bool,
    auto_subir: bool,
    hilos: usize,
    ajustes_auto: Arc<Mutex<AjustesAuto>>,
    escanear_videos: bool,
    escanear_musica: bool,
    escanear_documentos: bool,
    carpetas_red: Vec<String>,
    entrada_carpeta_red: String,
    mensaje_carpeta_red: String,
    resultado_red: Arc<Mutex<Option<(String, bool)>>>,
    comprobando_red: bool,
}

// ---------------------------------------------------------------------------
// Ventana: ocultar, restaurar y cerrar con la API de Windows (egui no corre frames con la ventana oculta)
// ---------------------------------------------------------------------------

fn hwnd_ventana() -> windows_sys::Win32::Foundation::HWND {
    let titulo: Vec<u16> = "Escaneador de V\u{ED}deos\0".encode_utf16().collect();
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW(std::ptr::null(), titulo.as_ptr())
    }
}

fn restaurar_ventana(ctx: &egui::Context) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };
    let hwnd = hwnd_ventana();
    if (hwnd as usize) != 0 {
        unsafe {
            ShowWindow(hwnd, SW_SHOW);
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        }
    }
    ctx.request_repaint();
}

fn ocultar_ventana() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
    let hwnd = hwnd_ventana();
    if (hwnd as usize) != 0 {
        unsafe {
            ShowWindow(hwnd, SW_HIDE);
        }
    }
}

fn cerrar_ventana() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
    SALIENDO.store(true, Ordering::SeqCst);
    let hwnd = hwnd_ventana();
    if (hwnd as usize) != 0 {
        unsafe {
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
        }
    }
    // Si la ventana no llega a cerrarse, se fuerza la salida para no dejar el proceso colgado
    thread::spawn(|| {
        thread::sleep(std::time::Duration::from_secs(5));
        std::process::exit(0);
    });
}

fn subir_si_procede(
    cambios_antes: usize,
    ajustes: &Arc<Mutex<AjustesAuto>>,
    modo_php: bool,
    estado_ftp: &Arc<Mutex<EstadoFtp>>,
    ctx: &egui::Context,
) {
    if crate::web::CAMBIOS_WEB.load(Ordering::SeqCst) <= cambios_antes {
        return;
    }
    let datos = ajustes.lock().ok().map(|aj| {
        (
            aj.auto_subir,
            aj.ftp_host.clone(),
            aj.ftp_usuario.clone(),
            aj.ftp_clave.clone(),
            aj.ftp_carpeta.clone(),
        )
    });
    if let Some((true, host, usuario, clave, carpeta)) = datos {
        if !host.trim().is_empty() && !usuario.trim().is_empty() {
            ejecutar_subida_ftp(
                host,
                usuario,
                clave,
                carpeta,
                modo_php,
                Arc::clone(estado_ftp),
                ctx.clone(),
            );
        }
    }
}

/// Unidades de red mapeadas (Z:, Y:...). sysinfo en Windows solo lista discos fijos y extraibles.
fn unidades_de_red() -> Vec<(PathBuf, String)> {
    use windows_sys::Win32::NetworkManagement::WNet::WNetGetConnectionW;
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};

    const DRIVE_REMOTE: u32 = 4;
    let mut lista = Vec::new();
    let mascara = unsafe { GetLogicalDrives() };

    for i in 0..26_u32 {
        if mascara & (1 << i) == 0 {
            continue;
        }
        let letra = u16::from(b'A') + i as u16;
        let raiz: [u16; 4] = [letra, u16::from(b':'), u16::from(b'\\'), 0];
        if unsafe { GetDriveTypeW(raiz.as_ptr()) } != DRIVE_REMOTE {
            continue;
        }

        let local: [u16; 3] = [letra, u16::from(b':'), 0];
        let mut buffer = [0_u16; 1024];
        let mut largo = buffer.len() as u32;
        let resultado =
            unsafe { WNetGetConnectionW(local.as_ptr(), buffer.as_mut_ptr(), &mut largo) };
        let remoto = if resultado == 0 {
            let fin = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
            String::from_utf16_lossy(&buffer[..fin])
        } else {
            String::new()
        };
        let nombre = remoto
            .trim_end_matches('\\')
            .rsplit('\\')
            .next()
            .unwrap_or("")
            .to_string();

        lista.push((
            PathBuf::from(format!("{}:\\", char::from(letra as u8))),
            nombre,
        ));
    }
    lista
}

/// Valida y normaliza una ruta de red del tipo \\servidor\recurso[\carpeta]
fn normalizar_ruta_red(texto: &str) -> Result<String, String> {
    let limpio = texto.trim().trim_matches('"').trim().replace('/', "\\");
    let limpio = limpio.trim_end_matches('\\').to_string();
    if !limpio.starts_with("\\\\") {
        return Err("La ruta debe empezar por \\\\ (por ejemplo \\\\servidor\\recurso).".to_string());
    }
    let partes = limpio
        .trim_start_matches('\\')
        .split('\\')
        .filter(|p| !p.is_empty())
        .count();
    if partes < 2 {
        return Err("Indica servidor y recurso: \\\\servidor\\recurso".to_string());
    }
    Ok(limpio)
}

fn sanitizar_id(texto: &str) -> String {
    texto
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect::<String>()
        .trim_matches('_')
        .to_lowercase()
}

fn titulo_pestana(ui: &mut egui::Ui, texto: &str) {
    ui.label(egui::RichText::new(texto).size(20.0).strong());
    ui.add_space(4.0);
    ui.separator();
    ui.add_space(8.0);
}

fn subtitulo(ui: &mut egui::Ui, texto: &str) {
    ui.add_space(8.0);
    ui.label(egui::RichText::new(texto).size(14.5).strong());
    ui.add_space(4.0);
}

fn nota(ui: &mut egui::Ui, texto: &str) {
    ui.label(
        egui::RichText::new(texto)
            .size(12.0)
            .color(egui::Color32::GRAY),
    );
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
        let cerrar_a_bandeja = config_guardada
            .as_ref()
            .map(|c| c.cerrar_a_bandeja)
            .unwrap_or(true);

        Self {
            nodos_discos: Self::cargar_discos(config_guardada.as_ref()),
            minimo_videos: minimo,
            modo_php,
            mostrar_ajustes: false,
            pestana: Pestana::Discos,
            indexado: Vec::new(),
            indexado_cargado: false,
            indexado_confirmar: None,
            indexado_id_borrado: String::new(),
            indexado_olvidar_cache: true,
            indexado_mensaje: String::new(),
            indexado_borrando: false,
            indexado_resultado: Arc::new(Mutex::new(None)),
            portadas_pdf: config_guardada.as_ref().map(|c| c.portadas_pdf).unwrap_or(true),
            portadas_audio_web: config_guardada.as_ref().map(|c| c.portadas_audio_web).unwrap_or(false),
            meta_video: config_guardada.as_ref().map(|c| c.meta_video).unwrap_or(false),
            meta_fuente: config_guardada
                .as_ref()
                .map(|c| c.meta_fuente.clone())
                .filter(|f| !f.is_empty())
                .unwrap_or_else(|| "Emby".to_string()),
            meta_url: config_guardada
                .as_ref()
                .map(|c| c.meta_url.clone())
                .unwrap_or_default(),
            meta_clave: config_guardada
                .as_ref()
                .map(|c| c.meta_clave.clone())
                .unwrap_or_default(),
            meta_idioma: config_guardada
                .as_ref()
                .map(|c| c.meta_idioma.clone())
                .filter(|f| !f.is_empty())
                .unwrap_or_else(|| "es-ES".to_string()),
            meta_previews: config_guardada
                .as_ref()
                .map(|c| c.meta_previews)
                .unwrap_or(false),
            meta_max_previews: config_guardada
                .as_ref()
                .map(|c| c.meta_max_previews)
                .filter(|m| *m > 0)
                .unwrap_or(300),
            reglas_priv: crate::scanner::privacidad::cargar_reglas(),
            nueva_palabra_priv: String::new(),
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
            bandeja: None,
            cerrar_a_bandeja,
            auto_escaneo: config_guardada
                .as_ref()
                .map(|c| c.auto_escaneo)
                .unwrap_or(false),
            auto_minutos: config_guardada
                .as_ref()
                .map(|c| c.auto_minutos)
                .filter(|m| *m >= 5)
                .unwrap_or(360),
            auto_al_iniciar: config_guardada
                .as_ref()
                .map(|c| c.auto_al_iniciar)
                .unwrap_or(false),
            auto_subir: config_guardada
                .as_ref()
                .map(|c| c.auto_subir)
                .unwrap_or(false),
            hilos: config_guardada.as_ref().map(|c| c.hilos).unwrap_or(4),
            ajustes_auto: Arc::new(Mutex::new(AjustesAuto::default())),
            escanear_videos: config_guardada
                .as_ref()
                .map(|c| c.escanear_videos)
                .unwrap_or(true),
            escanear_musica: config_guardada
                .as_ref()
                .map(|c| c.escanear_musica)
                .unwrap_or(false),
            escanear_documentos: config_guardada
                .as_ref()
                .map(|c| c.escanear_documentos)
                .unwrap_or(false),
            carpetas_red: config_guardada
                .as_ref()
                .map(|c| c.carpetas_red.clone())
                .unwrap_or_default(),
            entrada_carpeta_red: String::new(),
            mensaje_carpeta_red: String::new(),
            resultado_red: Arc::new(Mutex::new(None)),
            comprobando_red: false,
        }
    }

    pub fn crear_bandeja(&mut self, ctx: &egui::Context) {
        let icono = crate::icon::generar_icono_claqueta();
        let Ok(icono_bandeja) = tray_icon::Icon::from_rgba(icono.rgba, icono.width, icono.height)
        else {
            return;
        };

        let menu = tray_icon::menu::Menu::new();
        let item_mostrar = tray_icon::menu::MenuItem::new("Mostrar", true, None);
        let item_salir = tray_icon::menu::MenuItem::new("Salir", true, None);
        if menu.append(&item_mostrar).is_err() || menu.append(&item_salir).is_err() {
            return;
        }
        let id_mostrar = item_mostrar.id().clone();
        let id_salir = item_salir.id().clone();

        let Ok(bandeja) = tray_icon::TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip("Escaneador de V\u{ED}deos")
            .with_icon(icono_bandeja)
            .build()
        else {
            return;
        };

        let ctx_hilo = ctx.clone();
        thread::spawn(move || {
            let eventos_menu = tray_icon::menu::MenuEvent::receiver();
            let eventos_icono = tray_icon::TrayIconEvent::receiver();
            loop {
                while let Ok(ev) = eventos_menu.try_recv() {
                    if ev.id == id_mostrar {
                        restaurar_ventana(&ctx_hilo);
                    } else if ev.id == id_salir {
                        restaurar_ventana(&ctx_hilo);
                        cerrar_ventana();
                    }
                }
                while let Ok(ev) = eventos_icono.try_recv() {
                    if let tray_icon::TrayIconEvent::DoubleClick { .. } = ev {
                        restaurar_ventana(&ctx_hilo);
                    }
                }
                thread::sleep(std::time::Duration::from_millis(100));
            }
        });

        self.bandeja = Some(bandeja);
    }

    pub fn iniciar_auto_escaneo(&self, ctx: &egui::Context) {
        let ajustes = Arc::clone(&self.ajustes_auto);
        let estado = Arc::clone(&self.estado);
        let estado_ftp = Arc::clone(&self.estado_ftp);
        let ctx_hilo = ctx.clone();

        thread::spawn(move || {
            let mut proximo: Option<std::time::Instant> = None;
            let mut minutos_previos = 0_u32;
            let mut primera_vez = true;

            loop {
                thread::sleep(std::time::Duration::from_secs(15));

                let (activo, minutos, al_iniciar, minimo, modo_php, objetivos) = {
                    let Ok(aj) = ajustes.lock() else {
                        continue;
                    };
                    (
                        aj.activo,
                        aj.minutos,
                        aj.al_iniciar,
                        aj.minimo_videos,
                        aj.modo_php,
                        aj.objetivos.clone(),
                    )
                };

                let ahora = std::time::Instant::now();

                if primera_vez {
                    primera_vez = false;
                    if activo && al_iniciar && minutos > 0 {
                        minutos_previos = minutos;
                        proximo = Some(ahora);
                    }
                }

                if !activo || minutos == 0 {
                    proximo = None;
                    continue;
                }

                let intervalo = std::time::Duration::from_secs(u64::from(minutos) * 60);

                let Some(momento) = proximo.filter(|_| minutos == minutos_previos) else {
                    minutos_previos = minutos;
                    proximo = Some(ahora + intervalo);
                    continue;
                };

                if ahora < momento {
                    continue;
                }
                if objetivos.is_empty() {
                    proximo = Some(ahora + intervalo);
                    continue;
                }
                if estado_ftp.lock().map(|s| s.subiendo).unwrap_or(false) {
                    continue;
                }

                {
                    let mut st = estado.lock().unwrap();
                    if st.en_ejecucion {
                        continue;
                    }
                    st.en_ejecucion = true;
                    st.progresos = objetivos
                        .iter()
                        .map(|o| ProgresoObjetivo {
                            titulo: o.titulo.clone(),
                            estado: "En cola (escaneo autom\u{E1}tico)...".to_string(),
                            actual: 0,
                            total: 0,
                            terminado: false,
                        })
                        .collect();
                    st.mensaje_final = None;
                    st.indice_generado = false;
                }
                ctx_hilo.request_repaint();

                let cambios_antes = crate::web::CAMBIOS_WEB.load(Ordering::SeqCst);
                ejecutar_escaneo(objetivos, minimo, modo_php, Arc::clone(&estado), ctx_hilo.clone());
                subir_si_procede(cambios_antes, &ajustes, modo_php, &estado_ftp, &ctx_hilo);

                proximo = Some(std::time::Instant::now() + intervalo);
            }
        });
    }

    fn nodo_carpeta_red(ruta_red: &str, config: Option<&ConfiguracionApp>) -> NodoDirectorio {
        let id_disco = format!("red_{}", sanitizar_id(ruta_red));
        let clave_unica = format!("{}_", id_disco);
        let heuristica_pelis = ruta_red.to_lowercase().contains("peli");

        let (marcada, excluidas, etiqueta_user, es_pelis) = if let Some(cfg) = config {
            let et = cfg
                .etiquetas_personalizadas
                .get(&clave_unica)
                .cloned()
                .unwrap_or_default();
            let conocida = cfg.discos_activos.contains(&clave_unica)
                || cfg.discos_peliculas.contains(&clave_unica);
            let pelis = if conocida {
                cfg.discos_peliculas.contains(&clave_unica)
            } else {
                heuristica_pelis
            };
            (
                cfg.discos_activos.contains(&clave_unica),
                cfg.carpetas_excluidas.clone(),
                et,
                pelis,
            )
        } else {
            (false, HashSet::new(), String::new(), heuristica_pelis)
        };

        NodoDirectorio::nuevo_disco(
            clave_unica,
            id_disco,
            ruta_red.to_string(),
            String::new(),
            etiqueta_user,
            es_pelis,
            PathBuf::from(ruta_red),
            marcada,
            excluidas,
        )
    }

    fn categorias_ordenadas(nodo: &NodoDirectorio) -> Vec<(PathBuf, String)> {
        let mut mapa: HashMap<PathBuf, String> = HashMap::new();
        nodo.recopilar_categorias(&mut mapa);
        let mut lista: Vec<(PathBuf, String)> = mapa.into_iter().collect();
        lista.sort_by(|a, b| b.0.components().count().cmp(&a.0.components().count()));
        lista
    }

    fn cargar_discos(config: Option<&ConfiguracionApp>) -> Vec<NodoDirectorio> {
        let mut nodos = Vec::new();
        let disks = Disks::new_with_refreshed_list();

        let mut unidades: Vec<(PathBuf, String)> = disks
            .list()
            .iter()
            .map(|d| {
                (
                    d.mount_point().to_path_buf(),
                    d.name().to_string_lossy().to_string(),
                )
            })
            .collect();
        for (punto_red, nombre_red) in unidades_de_red() {
            let ya_listada = unidades.iter().any(|(p, _)| {
                p.to_string_lossy()
                    .eq_ignore_ascii_case(&punto_red.to_string_lossy())
            });
            if !ya_listada {
                unidades.push((punto_red, nombre_red));
            }
        }

        for (punto, etiqueta_vol) in unidades {
            let letra = punto.to_string_lossy().replace([':', '\\', '/'], "");
            let id_disco = if letra.is_empty() {
                "raiz".to_string()
            } else {
                format!("disco_{}", letra)
            };
            let titulo = if letra.is_empty() {
                "Unidad Ra\u{ED}z".to_string()
            } else {
                format!("{}:", letra)
            };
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

            let mut nodo = NodoDirectorio::nuevo_disco(
                clave_unica,
                id_disco,
                titulo,
                etiqueta_vol,
                etiqueta_user,
                es_pelis,
                punto,
                marcada,
                excluidas,
            );
            let categorias_cfg = config
                .map(|c| c.categorias_carpetas.clone())
                .unwrap_or_default();
            let categoria_defecto = if nodo.es_peliculas {
                "Peliculas"
            } else {
                "Series"
            };
            nodo.aplicar_categorias_raiz(&categorias_cfg, categoria_defecto);
            nodos.push(nodo);
        }

        if let Some(cfg) = config {
            for ruta_red in &cfg.carpetas_red {
                let mut nodo_red = Self::nodo_carpeta_red(ruta_red, Some(cfg));
                let cat_defecto_red = if nodo_red.es_peliculas {
                    "Peliculas"
                } else {
                    "Series"
                };
                nodo_red.aplicar_categorias_raiz(&cfg.categorias_carpetas, cat_defecto_red);
                nodos.push(nodo_red);
            }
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

        let mut categorias_carpetas: HashMap<PathBuf, String> = ConfiguracionApp::cargar()
            .map(|c| c.categorias_carpetas)
            .unwrap_or_default();
        for nodo in &self.nodos_discos {
            categorias_carpetas.retain(|p, _| !p.starts_with(&nodo.ruta));
            nodo.recopilar_categorias(&mut categorias_carpetas);
        }

        let cfg = ConfiguracionApp {
            minimo_videos: self.minimo_videos,
            discos_activos,
            carpetas_excluidas,
            etiquetas_personalizadas,
            discos_peliculas,
            modo_hosting_php: self.modo_php,
            cerrar_a_bandeja: self.cerrar_a_bandeja,
            auto_escaneo: self.auto_escaneo,
            auto_minutos: self.auto_minutos,
            auto_al_iniciar: self.auto_al_iniciar,
            auto_subir: self.auto_subir,
            hilos: self.hilos,
            carpetas_red: self.carpetas_red.clone(),
            categorias_carpetas,
            escanear_videos: self.escanear_videos,
            escanear_musica: self.escanear_musica,
            escanear_documentos: self.escanear_documentos,
            portadas_pdf: self.portadas_pdf,
            portadas_audio_web: self.portadas_audio_web,
            meta_video: self.meta_video,
            meta_fuente: self.meta_fuente.clone(),
            meta_url: self.meta_url.clone(),
            meta_clave: self.meta_clave.clone(),
            meta_idioma: self.meta_idioma.clone(),
            meta_previews: self.meta_previews,
            meta_max_previews: self.meta_max_previews,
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
                categorias: Self::categorias_ordenadas(nodo),
            });
        }
        objetivos
    }

    // -----------------------------------------------------------------------
    // Ventana de Ajustes (estilo RustDesk: menu a la izquierda, contenido a la derecha)
    // -----------------------------------------------------------------------

    fn dibujar_ajustes(&mut self, ctx: &egui::Context, ocupado: bool) {
        if !self.mostrar_ajustes {
            return;
        }
        let id = egui::ViewportId::from_hash_of("ventana_ajustes");
        let constructor = egui::ViewportBuilder::default()
            .with_title("Ajustes")
            .with_inner_size([1120.0, 680.0])
            .with_min_inner_size([700.0, 480.0])
            .with_icon(Arc::new(crate::icon::generar_icono_claqueta()));

        ctx.show_viewport_immediate(id, constructor, |ctx, clase| {
            if clase == egui::ViewportClass::Embedded {
                let mut abierta = true;
                egui::Window::new("Ajustes")
                    .open(&mut abierta)
                    .default_size([820.0, 560.0])
                    .show(ctx, |ui| {
                        self.contenido_ajustes(ui, ocupado);
                    });
                if !abierta {
                    self.mostrar_ajustes = false;
                    self.guardar_seleccion_actual();
                }
            } else {
                egui::CentralPanel::default()
                    .frame(egui::Frame::none())
                    .show(ctx, |ui| {
                        self.contenido_ajustes(ui, ocupado);
                    });
                if ctx.input(|i| i.viewport().close_requested()) {
                    self.mostrar_ajustes = false;
                    self.guardar_seleccion_actual();
                }
            }
        });
    }

    fn contenido_ajustes(&mut self, ui: &mut egui::Ui, ocupado: bool) {
        egui::SidePanel::left("menu_ajustes")
            .resizable(false)
            .exact_width(190.0)
            .show_inside(ui, |ui| {
                ui.add_space(12.0);
                for (pestana, texto) in [
                    (Pestana::General, "General"),
                    (Pestana::Discos, "Discos y red"),
                    (Pestana::Indexado, "Indexado"),
                    (Pestana::Escaneo, "Escaneo"),
                    (Pestana::Portadas, "Portadas"),
                    (Pestana::Subida, "Subida"),
                    (Pestana::Privacidad, "Privacidad"),
                    (Pestana::Acerca, "Acerca de"),
                ] {
                    let marcada = self.pestana == pestana;
                    let entrada =
                        egui::SelectableLabel::new(marcada, egui::RichText::new(texto).size(15.0));
                    if ui.add_sized([ui.available_width(), 34.0], entrada).clicked() {
                        self.pestana = pestana;
                        self.indexado_cargado = false;
                    }
                }
            });

        egui::CentralPanel::default().show_inside(ui, |ui| {
            egui::ScrollArea::both()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_space(8.0);
                    match self.pestana {
                        Pestana::General => self.pestana_general(ui),
                        Pestana::Discos => self.pestana_discos(ui, ocupado),
                        Pestana::Indexado => self.pestana_indexado(ui, ocupado),
                        Pestana::Escaneo => self.pestana_escaneo(ui),
                        Pestana::Portadas => self.pestana_portadas(ui),
                        Pestana::Subida => self.pestana_subida(ui),
                        Pestana::Privacidad => self.pestana_privacidad(ui),
                        Pestana::Acerca => self.pestana_acerca(ui),
                    }
                });
        });
    }

    fn pestana_general(&mut self, ui: &mut egui::Ui) {
        titulo_pestana(ui, "General");

        subtitulo(ui, "Ventana");
        ui.checkbox(
            &mut self.cerrar_a_bandeja,
            "Al pulsar la X, minimizar a la bandeja en lugar de cerrar",
        )
        .on_hover_text("Para cerrar del todo usa Salir en el men\u{FA} del icono de la bandeja");

        subtitulo(ui, "Salida");
        ui.checkbox(
            &mut self.modo_php,
            "Modo hosting PHP (PHP + TXT + JS en lugar de HTML + JS)",
        )
        .on_hover_text("Para hostings que limitan los archivos HTML/PHP a 1 MB");
        nota(ui, "Se aplica al siguiente escaneo.");
    }

    fn pestana_discos(&mut self, ui: &mut egui::Ui, ocupado: bool) {
        titulo_pestana(ui, "Discos y unidades de red");

        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(!ocupado, |ui| {
                if ui.button("\u{1F504} Actualizar discos").clicked() {
                    self.guardar_seleccion_actual();
                    let cfg = ConfiguracionApp::cargar();
                    self.nodos_discos = Self::cargar_discos(cfg.as_ref());
                }
                if ui.button("\u{2611} Marcar todos (excepto C:)").clicked() {
                    for n in &mut self.nodos_discos {
                        let es_c = n.id_disco.eq_ignore_ascii_case("disco_c");
                        n.establecer_estado_recursivo(if es_c {
                            EstadoCheck::Desmarcado
                        } else {
                            EstadoCheck::Marcado
                        });
                    }
                }
                if ui.button("\u{2610} Desmarcar todos").clicked() {
                    for n in &mut self.nodos_discos {
                        n.establecer_estado_recursivo(EstadoCheck::Desmarcado);
                    }
                }
            });
        });

        subtitulo(ui, "Carpetas de red");
        nota(
            ui,
            "Escribe la ruta completa, por ejemplo \\\\servidor\\recurso o \\\\servidor\\recurso\\Videos. No hace falta mapearla como unidad.",
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.entrada_carpeta_red)
                    .hint_text("\\\\servidor\\recurso")
                    .desired_width(380.0),
            );
            let puede = !ocupado
                && !self.comprobando_red
                && !self.entrada_carpeta_red.trim().is_empty();
            if ui
                .add_enabled(puede, egui::Button::new("A\u{F1}adir"))
                .clicked()
            {
                match normalizar_ruta_red(&self.entrada_carpeta_red) {
                    Err(e) => self.mensaje_carpeta_red = e,
                    Ok(ruta) => {
                        self.comprobando_red = true;
                        self.mensaje_carpeta_red = format!("Comprobando {}...", ruta);
                        let resultado = Arc::clone(&self.resultado_red);
                        let ctx_hilo = ui.ctx().clone();
                        thread::spawn(move || {
                            let existe = Path::new(&ruta).is_dir();
                            if let Ok(mut r) = resultado.lock() {
                                *r = Some((ruta, existe));
                            }
                            ctx_hilo.request_repaint();
                        });
                    }
                }
            }
            if self.comprobando_red {
                ui.spinner();
            }
        });
        if !self.mensaje_carpeta_red.is_empty() {
            nota(ui, &self.mensaje_carpeta_red);
        }

        let mut quitar: Option<usize> = None;
        for (i, ruta) in self.carpetas_red.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(ruta.as_str());
                if ui
                    .add_enabled(!ocupado, egui::Button::new("Quitar"))
                    .clicked()
                {
                    quitar = Some(i);
                }
            });
        }
        if let Some(i) = quitar {
            self.carpetas_red.remove(i);
            self.mensaje_carpeta_red = String::new();
            self.guardar_seleccion_actual();
            let cfg = ConfiguracionApp::cargar();
            self.nodos_discos = Self::cargar_discos(cfg.as_ref());
        }

        ui.add_space(8.0);
        ui.separator();
        subtitulo(ui, "Unidades y carpetas");
        nota(
            ui,
            "Despliega los discos para elegir carpetas, ponerles etiqueta o asignar su categor\u{ED}a (series, pel\u{ED}culas, multilog\u{ED}as, documentales).",
        );
        ui.add_space(4.0);
        ui.scope(|ui| {
            crate::tree::aplicar_estilo_arbol(ui);
            for nodo in &mut self.nodos_discos {
                nodo.renderizar(ui, !ocupado, true);
            }
        });
    }

    fn pestana_indexado(&mut self, ui: &mut egui::Ui, ocupado: bool) {
        struct FilaIndexado {
            id: String,
            titulo: String,
            conectado: bool,
            videos: usize,
            tamano: f64,
            musica: usize,
            documentos: usize,
            archivo: String,
        }

        titulo_pestana(ui, "Indexado");
        nota(
            ui,
            "Discos, unidades de red y carpetas que figuran ahora en el \u{ED}ndice web. Si escaneaste alguno por error, b\u{F3}rralo aqu\u{ED}: desaparece del \u{ED}ndice y se eliminan sus p\u{E1}ginas. Sus archivos originales no se tocan.",
        );

        // Resultado de un borrado hecho en segundo plano
        let terminado = self
            .indexado_resultado
            .lock()
            .ok()
            .and_then(|mut r| r.take());
        if let Some((correcto, texto)) = terminado {
            self.indexado_borrando = false;
            self.indexado_mensaje = texto;
            let id_borrado = std::mem::take(&mut self.indexado_id_borrado);
            if correcto && !id_borrado.is_empty() {
                let mut desmarcado = false;
                for nodo in &mut self.nodos_discos {
                    let sufijo = sanitizar_id(&nodo.etiqueta_efectiva());
                    let id_nodo = if sufijo.is_empty() {
                        nodo.id_disco.clone()
                    } else {
                        format!("{}_{}", nodo.id_disco, sufijo)
                    };
                    if id_nodo == id_borrado && nodo.estado != EstadoCheck::Desmarcado {
                        nodo.establecer_estado_recursivo(EstadoCheck::Desmarcado);
                        desmarcado = true;
                    }
                }
                if desmarcado {
                    self.guardar_seleccion_actual();
                    self.indexado_mensaje.push_str(
                        " Se ha desmarcado en Discos y red para que no vuelva a indexarse.",
                    );
                }
            }
            self.indexado_cargado = false;
        }

        if !self.indexado_cargado {
            let mut lista: Vec<crate::models::ResumenDisco> =
                crate::config::cargar_historial_discos()
                    .into_values()
                    .collect();
            lista.sort_by(|a, b| {
                b.conectado.cmp(&a.conectado).then_with(|| {
                    a.letra_limpia
                        .to_lowercase()
                        .cmp(&b.letra_limpia.to_lowercase())
                })
            });
            self.indexado = lista;
            self.indexado_cargado = true;
        }

        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Actualizar lista").clicked() {
                self.indexado_cargado = false;
            }
            ui.checkbox(
                &mut self.indexado_olvidar_cache,
                "Olvidar tambi\u{E9}n su cach\u{E9} de an\u{E1}lisis (si lo vuelves a escanear, tardar\u{E1} de nuevo)",
            );
        });

        if self.indexado_borrando {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Borrando...");
            });
        } else if !self.indexado_mensaje.is_empty() {
            ui.add_space(4.0);
            nota(ui, &self.indexado_mensaje);
        }
        ui.add_space(8.0);

        if self.indexado.is_empty() {
            ui.label("El indexado est\u{E1} vac\u{ED}o.");
            return;
        }

        let puede = !ocupado && !self.indexado_borrando;
        let confirmando = self.indexado_confirmar.clone();
        let filas: Vec<FilaIndexado> = self
            .indexado
            .iter()
            .map(|r| FilaIndexado {
                id: r.id_disco.clone(),
                titulo: r.letra_limpia.clone(),
                conectado: r.conectado,
                videos: r.total_videos,
                tamano: r.tamano_total_mb,
                musica: r.total_musica,
                documentos: r.total_documentos,
                archivo: r.archivo_html.clone(),
            })
            .collect();

        let mut pedir: Option<Option<String>> = None;
        let mut iniciar: Option<String> = None;

        for f in &filas {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(&f.titulo).strong().size(16.0));
                        let mut detalle = format!(
                            "{} v\u{ED}deos \u{B7} {}",
                            f.videos,
                            crate::web::disco_page::formatear_tamano(f.tamano)
                        );
                        if f.musica > 0 {
                            detalle.push_str(&format!(" \u{B7} {} audios", f.musica));
                        }
                        if f.documentos > 0 {
                            detalle.push_str(&format!(" \u{B7} {} documentos", f.documentos));
                        }
                        let estado = if f.conectado {
                            "Conectado en el \u{FA}ltimo escaneo"
                        } else {
                            "Desconectado (no estaba en el \u{FA}ltimo escaneo)"
                        };
                        ui.label(
                            egui::RichText::new(format!("{} \u{B7} {}", detalle, estado))
                                .size(12.0)
                                .color(egui::Color32::GRAY),
                        );
                        ui.label(
                            egui::RichText::new(format!("P\u{E1}gina: {}", f.archivo))
                                .size(12.0)
                                .color(egui::Color32::GRAY),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if confirmando.as_deref() == Some(f.id.as_str()) {
                            if ui
                                .add_enabled(puede, egui::Button::new("S\u{ED}, borrar"))
                                .clicked()
                            {
                                iniciar = Some(f.id.clone());
                            }
                            if ui.button("Cancelar").clicked() {
                                pedir = Some(None);
                            }
                            ui.label("\u{BF}Seguro?");
                        } else if ui
                            .add_enabled(puede, egui::Button::new("Borrar"))
                            .on_hover_text("Borra este contenido del indexado")
                            .on_disabled_hover_text("Espera a que termine el escaneo o la subida")
                            .clicked()
                        {
                            pedir = Some(Some(f.id.clone()));
                        }
                    });
                });
            });
            ui.add_space(4.0);
        }

        if let Some(nuevo) = pedir {
            self.indexado_confirmar = nuevo;
        }
        if let Some(id) = iniciar {
            self.indexado_borrando = true;
            self.indexado_confirmar = None;
            self.indexado_id_borrado = id.clone();
            self.indexado_mensaje = "Borrando...".to_string();
            let resultado = Arc::clone(&self.indexado_resultado);
            let ctx_hilo = ui.ctx().clone();
            let php = self.modo_php;
            let olvidar = self.indexado_olvidar_cache;
            thread::spawn(move || {
                let texto = match crate::scanner::indexado::borrar(&id, php, olvidar) {
                    Ok(t) => (true, t),
                    Err(e) => (false, format!("Error: {}", e)),
                };
                if let Ok(mut r) = resultado.lock() {
                    *r = Some(texto);
                }
                ctx_hilo.request_repaint();
            });
        }
    }

    fn pestana_escaneo(&mut self, ui: &mut egui::Ui) {
        titulo_pestana(ui, "Escaneo");

        subtitulo(ui, "Contenido a escanear");
        ui.checkbox(&mut self.escanear_videos, "V\u{ED}deos");
        ui.checkbox(
            &mut self.escanear_musica,
            "M\u{FA}sica (mp3, flac, m4a, wav, ogg...)",
        );
        ui.checkbox(
            &mut self.escanear_documentos,
            "Documentos / c\u{F3}mics (pdf, epub, cbz, cbr, docx...)",
        );
        if !self.escanear_videos && !self.escanear_musica && !self.escanear_documentos {
            ui.label(
                egui::RichText::new("Sin tipos marcados: solo se escanear\u{E1}n las carpetas marcadas como M\u{FA}sica o Documentos.")
                    .size(12.0)
                    .color(egui::Color32::from_rgb(217, 119, 6)),
            );
        }
        nota(
            ui,
            "La m\u{FA}sica y los documentos solo se listan (sin analizar con ffprobe), agrupados por carpeta. Las carpetas marcadas como M\u{FA}sica o Documentos / c\u{F3}mics se escanean siempre, aunque su casilla est\u{E9} desactivada. Se aplica al siguiente escaneo.",
        );

        subtitulo(ui, "Rendimiento");
        ui.horizontal(|ui| {
            ui.label("M\u{ED}n. v\u{ED}deos por disco:");
            ui.add(egui::DragValue::new(&mut self.minimo_videos).range(1..=1000));
        });
        ui.horizontal(|ui| {
            ui.label("Hilos de an\u{E1}lisis:");
            let nucleos = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4);
            let texto_actual = if self.hilos == 0 {
                format!("Auto ({} n\u{FA}cleos)", nucleos)
            } else {
                self.hilos.to_string()
            };
            egui::ComboBox::from_id_salt("combo_hilos")
                .selected_text(texto_actual)
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.hilos,
                        0,
                        format!("Auto ({} n\u{FA}cleos)", nucleos),
                    );
                    for n in [1_usize, 2, 3, 4, 5, 6, 8, 10, 12, 16, 20, 24, 32] {
                        ui.selectable_value(&mut self.hilos, n, n.to_string());
                    }
                });
        });
        nota(
            ui,
            "M\u{E1}s hilos aceleran el an\u{E1}lisis con ffprobe; en discos duros mec\u{E1}nicos o de red, demasiados pueden ir m\u{E1}s lento. Se aplica al siguiente escaneo.",
        );

        subtitulo(ui, "Escaneo autom\u{E1}tico");
        ui.checkbox(
            &mut self.auto_escaneo,
            "Buscar v\u{ED}deos nuevos autom\u{E1}ticamente (tambi\u{E9}n con la app en la bandeja)",
        );
        ui.horizontal(|ui| {
            ui.label("Cada:");
            ui.add(
                egui::DragValue::new(&mut self.auto_minutos)
                    .range(5..=10080)
                    .suffix(" min"),
            );
            ui.checkbox(&mut self.auto_al_iniciar, "Tambi\u{E9}n al abrir la app");
        });

        subtitulo(ui, "Novedades");
        ui.checkbox(
            &mut self.auto_subir,
            "Subir al servidor autom\u{E1}ticamente si hay novedades",
        )
        .on_hover_text("Tras un escaneo con cambios (autom\u{E1}tico o manual) sube solo las p\u{E1}ginas modificadas. Usa los datos de la secci\u{F3}n Subida.");
    }

    fn pestana_portadas(&mut self, ui: &mut egui::Ui) {
        titulo_pestana(ui, "Portadas");

        subtitulo(ui, "Portadas de audio");
        nota(
            ui,
            "Al escanear m\u{FA}sica, la portada de cada \u{E1}lbum sale de una imagen de su carpeta (cover, folder, front...) o, si no hay, de la car\u{E1}tula incrustada en las etiquetas de los archivos (MP3, FLAC, M4A, OGG...). Esto siempre est\u{E1} activo.",
        );
        ui.add_space(4.0);
        ui.checkbox(
            &mut self.portadas_audio_web,
            "Buscar en internet las car\u{E1}tulas que falten (MusicBrainz y Cover Art Archive)",
        );
        nota(
            ui,
            "Desactivado por defecto. Env\u{ED}a a internet el artista y el \u{E1}lbum (de las etiquetas o del nombre de la carpeta). Hace una consulta por segundo, hasta 400 por escaneo; las que no se encuentran se reintentan pasados 30 d\u{ED}as. Si la red falla, se detiene sola.",
        );

        subtitulo(ui, "Portadas de PDF");
        ui.checkbox(
            &mut self.portadas_pdf,
            "Generar la portada de los PDF de carpetas de c\u{F3}mics",
        );
        nota(
            ui,
            "Activado por defecto. Necesita pdfium.dll junto al .exe. Los PDF fuera de carpetas de c\u{F3}mics nunca reciben portada.",
        );
        self.seccion_meta_video(ui);
    }

    fn seccion_meta_video(&mut self, ui: &mut egui::Ui) {
        subtitulo(ui, "V\u{ED}deos: portada y sinopsis");
        ui.checkbox(
            &mut self.meta_video,
            "Buscar la portada y la sinopsis de pel\u{ED}culas y series",
        );
        nota(
            ui,
            "Desactivado por defecto. En series se usa la portada y la sinopsis de la serie; en pel\u{ED}culas, las de cada una. Se importan de tu servidor (Emby, Jellyfin o Plex) o se buscan en TMDB.",
        );
        if !self.meta_video {
            return;
        }

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label("Fuente:");
            egui::ComboBox::from_id_salt("combo_fuente_meta")
                .selected_text(self.meta_fuente.clone())
                .show_ui(ui, |ui| {
                    for f in ["Emby", "Jellyfin", "Plex", "TMDB"] {
                        ui.selectable_value(&mut self.meta_fuente, f.to_string(), f);
                    }
                });
        });

        let fuente = self.meta_fuente.clone();
        let es_tmdb = fuente == "TMDB";
        egui::Grid::new("rejilla_meta_video")
            .num_columns(2)
            .spacing([10.0, 8.0])
            .show(ui, |ui| {
                if !es_tmdb {
                    ui.label("URL del servidor:");
                    let ejemplo = if fuente == "Plex" {
                        "http://192.168.1.10:32400"
                    } else {
                        "http://192.168.1.10:8096"
                    };
                    ui.add(
                        egui::TextEdit::singleline(&mut self.meta_url)
                            .hint_text(ejemplo)
                            .desired_width(320.0),
                    );
                    ui.end_row();
                }
                ui.label(match fuente.as_str() {
                    "Plex" => "Token de Plex:",
                    "TMDB" => "Clave de API (v3 o token):",
                    _ => "Clave de API:",
                });
                ui.add(
                    egui::TextEdit::singleline(&mut self.meta_clave)
                        .password(true)
                        .desired_width(320.0),
                );
                ui.end_row();
                if es_tmdb {
                    ui.label("Idioma:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.meta_idioma)
                            .hint_text("es-ES")
                            .desired_width(120.0),
                    );
                    ui.end_row();
                }
            });

        nota(
            ui,
            match fuente.as_str() {
                "Plex" => "Token: en Plex Web abre un elemento, \u{22EE} \u{25B8} Obtener informaci\u{F3}n \u{25B8} Ver XML, y copia el valor de X-Plex-Token de la URL. Solo se conecta a tu servidor.",
                "Jellyfin" => "Clave: Panel de control \u{25B8} Avanzado \u{25B8} Claves de API. Solo se conecta a tu servidor. Los v\u{ED}deos se emparejan por carpeta y nombre de archivo.",
                "TMDB" => "Clave gratuita en themoviedb.org (Ajustes \u{25B8} API). Env\u{ED}a a internet el t\u{ED}tulo y el a\u{F1}o de tus v\u{ED}deos.",
                _ => "Clave: Panel de control \u{25B8} Avanzado \u{25B8} Claves de API. Solo se conecta a tu servidor. Los v\u{ED}deos se emparejan por carpeta y nombre de archivo.",
            },
        );

        ui.add_space(8.0);
        ui.checkbox(
            &mut self.meta_previews,
            "Generar una vista previa de cada cap\u{ED}tulo de las series",
        );
        ui.horizontal(|ui| {
            ui.label("M\u{E1}ximo de vistas previas nuevas por escaneo:");
            ui.add(egui::DragValue::new(&mut self.meta_max_previews).range(10..=5000));
        });
        nota(
            ui,
            "Desactivado por defecto. Usa la imagen del servidor si la tiene y, si no, extrae un fotograma con ffmpeg.exe (debe estar junto al .exe). Cada vista previa es un archivo m\u{E1}s en el hosting: con muchos cap\u{ED}tulos se completa poco a poco, escaneo a escaneo.",
        );

        let aviso = crate::scanner::metadatos_video::ULTIMO_AVISO
            .lock()
            .map(|a| a.clone())
            .unwrap_or_default();
        if !aviso.is_empty() {
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(format!("\u{26A0} {}", aviso))
                    .size(12.0)
                    .color(egui::Color32::from_rgb(217, 119, 6)),
            );
        }
    }

    fn pestana_subida(&mut self, ui: &mut egui::Ui) {
        titulo_pestana(ui, "Subida al servidor");

        egui::Grid::new("rejilla_ajustes_ftp")
            .num_columns(2)
            .spacing([10.0, 8.0])
            .show(ui, |ui| {
                ui.label("Host:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.ftp_host)
                        .hint_text("sftp://servidor:22")
                        .desired_width(320.0),
                );
                ui.end_row();

                ui.label("Usuario:");
                ui.add(egui::TextEdit::singleline(&mut self.ftp_usuario).desired_width(320.0));
                ui.end_row();

                ui.label("Clave:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.ftp_clave)
                        .password(true)
                        .desired_width(320.0),
                );
                ui.end_row();

                ui.label("Carpeta remota:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.ftp_carpeta)
                        .hint_text("public_html")
                        .desired_width(320.0),
                );
                ui.end_row();
            });

        ui.add_space(6.0);
        nota(
            ui,
            "Prefijos del host: sftp:// (SSH), ftpes:// (FTP con TLS), ftps:// (TLS impl\u{ED}cito). Sin prefijo es FTP normal.",
        );
        ui.add_space(10.0);
        if ui.button("\u{1F4BE} Guardar").clicked() {
            self.guardar_seleccion_actual();
        }
    }

    fn pestana_privacidad(&mut self, ui: &mut egui::Ui) {
        use crate::scanner::privacidad::{
            cargar_reglas, guardar_reglas, reglas_de_fabrica, reglas_invalidas,
        };

        titulo_pestana(ui, "Privacidad");
        nota(
            ui,
            "Avisa de documentos que quiz\u{E1} no deber\u{ED}an aparecer en las p\u{E1}ginas web que subes. El aviso queda en avisos_privacidad.txt (fuera de la carpeta web) tras cada escaneo. Los cambios se guardan al momento y se aplican al siguiente escaneo.",
        );

        if reglas_invalidas() {
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(
                    "palabras_sensibles.json no es un JSON v\u{E1}lido: se muestran las palabras de f\u{E1}brica. Al editar se sobrescribir\u{E1} el archivo.",
                )
                .size(12.0)
                .color(egui::Color32::from_rgb(217, 119, 6)),
            );
        }

        let mut guardar = false;

        subtitulo(ui, "Tama\u{F1}o de PDF sospechoso");
        ui.horizontal(|ui| {
            ui.label("Avisar de los PDF de menos de");
            if ui
                .add(
                    egui::DragValue::new(&mut self.reglas_priv.umbral_pdf_mb)
                        .range(0.0..=500.0)
                        .speed(0.1)
                        .fixed_decimals(1)
                        .suffix(" MB"),
                )
                .changed()
            {
                guardar = true;
            }
        });
        nota(
            ui,
            "0 desactiva el aviso por tama\u{F1}o. Los PDF dentro de carpetas de c\u{F3}mics no se avisan por tama\u{F1}o.",
        );

        subtitulo(ui, "Palabras clave en el nombre del archivo");
        nota(
            ui,
            "Se avisa de los PDF, DOC, DOCX, ODT y RTF cuyo nombre contenga alguna de estas palabras. Las de 4 letras o menos solo cuentan como palabra suelta.",
        );
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            let respuesta = ui.add(
                egui::TextEdit::singleline(&mut self.nueva_palabra_priv)
                    .hint_text("Nueva palabra...")
                    .desired_width(260.0),
            );
            let con_enter =
                respuesta.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let con_boton = ui.button("A\u{F1}adir").clicked();
            if con_enter || con_boton {
                let palabra = self.nueva_palabra_priv.trim().to_lowercase();
                if palabra.chars().count() >= 2
                    && !self.reglas_priv.palabras_sensibles.contains(&palabra)
                {
                    self.reglas_priv.palabras_sensibles.push(palabra);
                    self.reglas_priv.palabras_sensibles.sort();
                    guardar = true;
                }
                self.nueva_palabra_priv.clear();
            }
        });
        ui.add_space(6.0);

        let mut quitar: Option<usize> = None;
        ui.horizontal_wrapped(|ui| {
            for (i, palabra) in self.reglas_priv.palabras_sensibles.iter().enumerate() {
                if ui
                    .button(format!("{} \u{D7}", palabra))
                    .on_hover_text("Quitar esta palabra")
                    .clicked()
                {
                    quitar = Some(i);
                }
            }
        });
        if let Some(i) = quitar {
            self.reglas_priv.palabras_sensibles.remove(i);
            guardar = true;
        }

        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Restaurar palabras y tama\u{F1}o de f\u{E1}brica")
                .clicked()
            {
                self.reglas_priv = reglas_de_fabrica();
                guardar = true;
            }
            if ui
                .button("Recargar del archivo")
                .on_hover_text("Vuelve a leer palabras_sensibles.json, por si lo has editado a mano")
                .clicked()
            {
                self.reglas_priv = cargar_reglas();
            }
            if ui.button("Abrir palabras_sensibles.json").clicked() {
                let _ = std::process::Command::new("cmd")
                    .args(["/C", "start", "", "palabras_sensibles.json"])
                    .spawn();
            }
        });

        if guardar {
            let _ = guardar_reglas(&self.reglas_priv);
        }

        ui.add_space(6.0);
        nota(
            ui,
            &format!(
                "{} palabras. Archivo: palabras_sensibles.json (carpeta de la app).",
                self.reglas_priv.palabras_sensibles.len()
            ),
        );
    }

    fn pestana_acerca(&mut self, ui: &mut egui::Ui) {
        titulo_pestana(ui, "Acerca de");
        ui.label(
            egui::RichText::new("Escaneador de V\u{ED}deos")
                .size(18.0)
                .strong(),
        );
        ui.label(format!("Versi\u{F3}n {}", env!("CARGO_PKG_VERSION")));
        ui.add_space(8.0);
        if Path::new("ffprobe.exe").exists() {
            ui.label("ffprobe.exe: detectado");
        } else {
            ui.label(
                egui::RichText::new("ffprobe.exe: no se detecta en esta carpeta")
                    .color(egui::Color32::from_rgb(217, 119, 6)),
            );
        }
        if let Ok(dir) = std::env::current_dir() {
            ui.add_space(4.0);
            nota(ui, &format!("Carpeta de trabajo: {}", dir.display()));
        }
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
        crate::scanner::HILOS_ESCANEO.store(self.hilos, Ordering::Relaxed);
        crate::scanner::metadatos::PORTADAS_PDF.store(self.portadas_pdf, Ordering::Relaxed);
        crate::scanner::metadatos::PORTADAS_AUDIO_WEB.store(self.portadas_audio_web, Ordering::Relaxed);
        if let Ok(mut a) = crate::scanner::metadatos_video::AJUSTES.lock() {
            a.activo = self.meta_video;
            a.fuente = self.meta_fuente.clone();
            a.url = self.meta_url.clone();
            a.clave = self.meta_clave.clone();
            a.idioma = self.meta_idioma.clone();
            a.previews = self.meta_previews;
            a.max_previews = self.meta_max_previews;
        }
        crate::scanner::TIPOS_ESCANEO.store(
            u8::from(self.escanear_videos)
                | (u8::from(self.escanear_musica) << 1)
                | (u8::from(self.escanear_documentos) << 2),
            Ordering::Relaxed,
        );

        if ctx.input(|i| i.viewport().close_requested())
            && self.cerrar_a_bandeja
            && self.bandeja.is_some()
            && !SALIENDO.load(Ordering::SeqCst)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.mostrar_ajustes = false;
            self.guardar_seleccion_actual();
            ocultar_ventana();
        }

        let resultado_red = self.resultado_red.lock().ok().and_then(|mut r| r.take());
        if let Some((ruta, existe)) = resultado_red {
            self.comprobando_red = false;
            if existe {
                if !self.carpetas_red.iter().any(|c| c.eq_ignore_ascii_case(&ruta)) {
                    self.carpetas_red.push(ruta.clone());
                }
                self.entrada_carpeta_red.clear();
                self.mensaje_carpeta_red = format!("A\u{F1}adida: {}", ruta);
                self.guardar_seleccion_actual();
                let cfg = ConfiguracionApp::cargar();
                self.nodos_discos = Self::cargar_discos(cfg.as_ref());
                let nueva = PathBuf::from(&ruta);
                if let Some(n) = self.nodos_discos.iter_mut().find(|n| n.ruta == nueva) {
                    n.establecer_estado_recursivo(EstadoCheck::Marcado);
                }
            } else {
                self.mensaje_carpeta_red = format!(
                    "No se puede acceder a {} (comprueba la ruta y los permisos).",
                    ruta
                );
            }
        }

        let seleccionados = self.obtener_objetivos_seleccionados();
        if let Ok(mut aj) = self.ajustes_auto.lock() {
            aj.activo = self.auto_escaneo;
            aj.minutos = self.auto_minutos;
            aj.al_iniciar = self.auto_al_iniciar;
            aj.auto_subir = self.auto_subir;
            aj.ftp_host = self.ftp_host.clone();
            aj.ftp_usuario = self.ftp_usuario.clone();
            aj.ftp_clave = self.ftp_clave.clone();
            aj.ftp_carpeta = self.ftp_carpeta.clone();
            aj.minimo_videos = self.minimo_videos;
            aj.modo_php = self.modo_php;
            aj.objetivos = seleccionados.clone();
        }
        let n_sel = seleccionados.len();
        let hay_tipo = self.escanear_videos
            || self.escanear_musica
            || self.escanear_documentos
            || seleccionados.iter().any(|o| {
                o.categorias
                    .iter()
                    .any(|(_, c)| c == "Musica" || c == "Documentos")
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Escaneador de V\u{ED}deos");
            ui.add_space(6.0);

            ui.horizontal_wrapped(|ui| {
                if ui
                    .button("\u{2699} Ajustes")
                    .on_hover_text("Discos, unidades de red, escaneo, subida y opciones")
                    .clicked()
                {
                    self.mostrar_ajustes = !self.mostrar_ajustes;
                }

                if ui
                    .button("\u{DA}ltimas novedades")
                    .on_hover_text("Abre la p\u{E1}gina con las novedades acumuladas de todos los escaneos")
                    .clicked()
                    && Path::new("web\\novedades.html").exists()
                {
                    let _ = std::process::Command::new("cmd")
                        .args(["/C", "start", "", "web\\novedades.html"])
                        .spawn();
                }

                if ui
                    .button("Minimizar a la bandeja")
                    .on_hover_text("Oculta la ventana y deja un icono junto al reloj. El escaneo y la subida siguen en segundo plano.")
                    .clicked()
                {
                    if self.bandeja.is_some() {
                        self.mostrar_ajustes = false;
                        self.guardar_seleccion_actual();
                        ocultar_ventana();
                    } else {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    }
                }
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(format!(
                    "Seleccionado para escanear: {} unidad(es) o carpeta(s) de red",
                    n_sel
                ))
                .strong(),
            );
            ui.label(
                egui::RichText::new("Elige qu\u{E9} discos y carpetas se escanean en Ajustes \u{25B8} Discos y red.")
                    .size(12.0)
                    .color(egui::Color32::GRAY),
            );
            ui.add_space(8.0);

            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(!ocupado && n_sel > 0 && hay_tipo, |ui| {
                    let btn = egui::Button::new(
                        egui::RichText::new("\u{25B6} Iniciar Escaneo")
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
                        let ajustes_post = Arc::clone(&self.ajustes_auto);
                        let estado_ftp_post = Arc::clone(&self.estado_ftp);

                        thread::spawn(move || {
                            let cambios_antes = crate::web::CAMBIOS_WEB.load(Ordering::SeqCst);
                            ejecutar_escaneo(
                                seleccionados,
                                min_vid,
                                modo_php,
                                estado_clon,
                                ctx_clon.clone(),
                            );
                            subir_si_procede(
                                cambios_antes,
                                &ajustes_post,
                                modo_php,
                                &estado_ftp_post,
                                &ctx_clon,
                            );
                        });
                    }
                });

                let ftp_configurado =
                    !self.ftp_host.trim().is_empty() && !self.ftp_usuario.trim().is_empty();
                ui.add_enabled_ui(!ocupado, |ui| {
                    let btn_ftp = egui::Button::new(
                        egui::RichText::new("\u{2601} Subir por FTP")
                            .size(14.5)
                            .strong(),
                    )
                    .min_size(egui::vec2(145.0, 34.0));

                    if ui.add(btn_ftp).clicked() {
                        if !ftp_configurado {
                            self.mostrar_ajustes = true;
                            self.pestana = Pestana::Subida;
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
                        egui::RichText::new("\u{26A0} No se detecta ffprobe.exe en esta carpeta")
                            .color(egui::Color32::from_rgb(217, 119, 6)),
                    );
                }
            });

            if !hay_tipo {
                ui.label(
                    egui::RichText::new(
                        "Marca al menos un tipo de contenido en Ajustes \u{25B8} Escaneo.",
                    )
                    .size(12.0)
                    .color(egui::Color32::from_rgb(217, 119, 6)),
                );
            }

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
                        let nombre_indice = if self.modo_php {
                            "index.php"
                        } else {
                            "index_videos.html"
                        };
                        let archivo_abrir = format!("{}\\{}", crate::web::DIR_WEB, nombre_indice);
                        if ui.button("\u{1F310} Abrir \u{CD}ndice").clicked() {
                            let _ = std::process::Command::new("cmd")
                                .args(["/C", "start", "", &archivo_abrir])
                                .spawn();
                        }
                    }
                });
            }
        });

        self.dibujar_ajustes(ctx, ocupado);
    }
}
