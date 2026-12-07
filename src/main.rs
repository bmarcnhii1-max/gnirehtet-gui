#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod autostart;
mod conflicts;
mod devices;
mod diag;
mod kit;
mod lang;
mod settings;
mod single_instance;
mod tray;
mod tunnel;

use eframe::egui;

fn main() -> eframe::Result {
    let Some(_guard) = single_instance::acquire() else {
        return Ok(());
    };
    let start_in_tray = std::env::args().any(|a| a.eq_ignore_ascii_case("--tray"));
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([560.0, 700.0])
            .with_min_inner_size([480.0, 520.0])
            .with_title("Gnirehtet")
            .with_visible(!start_in_tray),
        ..Default::default()
    };
    eframe::run_native(
        "Gnirehtet",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
