#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod core;
mod ui;

use app::PulseDiskApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 840.0])
            .with_min_inner_size([960.0, 600.0])
            .with_title("PulseDisk — Enterprise Windows Disk Analyzer & System Cleaner"),
        ..Default::default()
    };

    eframe::run_native(
        "PulseDisk",
        options,
        Box::new(|cc| Box::new(PulseDiskApp::new(cc))),
    )
}
