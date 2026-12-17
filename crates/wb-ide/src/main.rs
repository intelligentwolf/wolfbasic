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

use std::path::PathBuf;

fn main() -> eframe::Result<()> {
    let initial_vbp = std::env::args().nth(1).map(PathBuf::from);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Wolf Basic Studio")
            .with_inner_size([1280.0, 820.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Wolf Basic Studio",
        options,
        Box::new(move |_cc| Ok(Box::new(app::WolfBasicIdeApp::new(initial_vbp)))),
    )
}
