use eframe::egui;

use crate::app::StacadApp;

pub fn show(ui: &mut egui::Ui, app: &mut StacadApp) {
    let (err, warn) = app.validation_counts();
    ui.heading("検証");
    ui.label(format!("{err} error / {warn} warning"));
    ui.separator();
    egui::ScrollArea::vertical()
        .max_height(220.0)
        .show(ui, |ui| {
            let items = app.validation.items.clone();
            for (idx, item) in items.iter().enumerate() {
                let color = match item.severity {
                    stacad_types::validation::Severity::Error => {
                        egui::Color32::from_rgb(180, 40, 40)
                    }
                    stacad_types::validation::Severity::Warning => {
                        egui::Color32::from_rgb(160, 120, 20)
                    }
                };
                let label = format!("[{}] {}", item.code, item.message);
                let resp = ui.selectable_label(
                    app.selected_validation == Some(idx),
                    egui::RichText::new(label).color(color),
                );
                if resp.clicked() {
                    app.selected_validation = Some(idx);
                    if let Some(sel) = item.target {
                        app.selection = Some(sel);
                        app.focus_selection();
                    }
                }
            }
        });
}
