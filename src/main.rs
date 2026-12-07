#![windows_subsystem = "windows"]

mod config;
mod gui;
mod html_gen;
mod models;
mod scanner;
mod tree;

use eframe::egui;
use gui::VideoScannerApp;

fn main() -> eframe::Result<()> {
    let _ = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build_global();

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
