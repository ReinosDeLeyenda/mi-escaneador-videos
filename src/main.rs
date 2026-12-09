#![windows_subsystem = "windows"]

mod cache;
mod config;
mod ftp_sync;
mod gui;
mod icon;
mod lang_detector;
mod models;
mod scanner;
mod tree;
mod web;

use eframe::egui;
use gui::VideoScannerApp;
use icon::generar_icono_claqueta;

fn main() -> eframe::Result<()> {
    let _ = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build_global();

    let icono = generar_icono_claqueta();

    let opciones = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([720.0, 680.0])
            .with_min_inner_size([540.0, 480.0])
            .with_icon(std::sync::Arc::new(icono)),
        ..Default::default()
    };

    eframe::run_native(
        "Escaneador de Vídeos",
        opciones,
        Box::new(|cc| {
            let mut app = VideoScannerApp::new();
            app.crear_bandeja(&cc.egui_ctx);
            app.iniciar_auto_escaneo(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
}
