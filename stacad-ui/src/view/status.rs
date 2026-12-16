use eframe::egui;

use crate::app::StacadApp;

pub fn show(ui: &mut egui::Ui, app: &StacadApp, mouse_world: Option<(f64, f64)>) {
    ui.horizontal(|ui| {
        if let Some((x, y)) = mouse_world {
            ui.label(format!("x={:.3} m  y={:.3} m", x, y));
        } else {
            ui.label("x=---  y=---");
        }
        ui.separator();
        ui.label(format!("mode: {:?}", app.document.mode));
        ui.separator();
        ui.label(format!("schema: {}", app.document.project.schema_version));
        ui.separator();
        let (err, warn) = app.validation_counts();
        ui.label(format!("validation: {err} error / {warn} warning"));
        if let Some(msg) = &app.status {
            ui.separator();
            ui.label(msg);
        }
    });
}
