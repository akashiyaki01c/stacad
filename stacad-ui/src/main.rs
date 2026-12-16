mod app;
mod domain;
mod io;
mod model;
mod view;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([1400.0, 900.0]),
        ..Default::default()
    };
    eframe::run_native(
        "stacad",
        options,
        Box::new(|_cc| Ok(Box::new(app::StacadApp::default()))),
    )
}
