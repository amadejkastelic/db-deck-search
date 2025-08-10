mod api;
mod cache;
mod duelingbook;
mod models;
mod ui;
mod ygopro;

use ui::DeckSearchApp;

fn main() -> eframe::Result {
    // Initialize logger
    env_logger::Builder::from_default_env().init();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([900.0, 700.0])
            .with_min_inner_size([700.0, 500.0]),
        ..Default::default()
    };

    eframe::run_native(
        "DuelingBook Deck Search",
        options,
        Box::new(|_cc| Ok(Box::new(DeckSearchApp::default()))),
    )
}
