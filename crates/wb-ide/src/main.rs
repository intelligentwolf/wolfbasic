#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod autocomplete;
mod code_editor;
mod console_runner;
mod designer;
mod help;
mod immediate;
mod project;
mod properties;
mod recent;
mod splash;

use std::path::PathBuf;
use std::sync::Arc;

fn main() -> eframe::Result<()> {
    let initial_vbp = std::env::args().nth(1).map(PathBuf::from);
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Wolf Basic Studio")
        .with_inner_size([1280.0, 820.0]);
    if let Some(icon) = splash::load_window_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Wolf Basic Studio",
        options,
        Box::new(move |_cc| Ok(Box::new(app::WolfBasicIdeApp::new(initial_vbp)))),
    )
}
