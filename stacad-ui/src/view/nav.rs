use eframe::egui;

use crate::app::StacadApp;
use crate::model::selection::Selection;

pub fn show(ui: &mut egui::Ui, app: &mut StacadApp) {
    ui.heading("要素");
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        if ui.button("線形追加").clicked() { app.add_alignment(); }
        if ui.button("IP追加").clicked() { app.add_point_to_selected_alignment(); }
        if ui.button("Node追加").clicked() { app.add_node(); }
        if ui.button("Edge追加").clicked() { app.add_edge(); }
        if ui.button("Turnout追加").clicked() { app.add_turnout(); }
        if ui.button("Signal追加").clicked() { app.add_signal(); }
        if ui.button("TrackCircuit追加").clicked() { app.add_track_circuit(); }
        if ui.button("Route追加").clicked() { app.add_route(); }
        if ui.button("削除").clicked() { app.request_delete_selection(); }
    });
    ui.separator();
    egui::ScrollArea::vertical().show(ui, |ui| {
        let alignments = if let Some(yard) = &app.document.project.yard {
            yard.alignments.clone()
        } else {
            app.document.project.alignments.clone()
        };
        egui::CollapsingHeader::new("Alignments").default_open(true).show(ui, |ui| {
            for a in &alignments {
                let sel = Selection::Alignment { id: a.id };
                let label = format!("#{} {}", a.id, a.name.clone().unwrap_or_default());
                if ui.selectable_label(app.selection == Some(sel), label).clicked() {
                    app.selection = Some(sel);
                }
                for p in &a.points {
                    let psel = Selection::AlignmentPoint { alignment_id: a.id, point_id: p.id };
                    let label = format!("  └ IP #{} ({:.1}, {:.1})", p.id, p.x_m, p.y_m);
                    if ui.selectable_label(app.selection == Some(psel), label).clicked() {
                        app.selection = Some(psel);
                    }
                }
            }
        });

        if let Some(yard) = &app.document.project.yard {
            egui::CollapsingHeader::new("Nodes").default_open(false).show(ui, |ui| {
                for n in &yard.topology.nodes {
                    let sel = Selection::Node { id: n.id };
                    let label = format!("#{} {:?}", n.id, n.kind);
                    if ui.selectable_label(app.selection == Some(sel), label).clicked() {
                        app.selection = Some(sel);
                    }
                }
            });
            egui::CollapsingHeader::new("Edges").default_open(false).show(ui, |ui| {
                for e in &yard.topology.edges {
                    let sel = Selection::Edge { id: e.id };
                    let label = format!("#{} {}->{}", e.id, e.from_node, e.to_node);
                    if ui.selectable_label(app.selection == Some(sel), label).clicked() {
                        app.selection = Some(sel);
                    }
                }
            });
            egui::CollapsingHeader::new("Turnouts").default_open(true).show(ui, |ui| {
                for t in &yard.turnouts {
                    let sel = Selection::Turnout { id: t.id };
                    let label = format!("#{} {}番", t.id, t.number);
                    if ui.selectable_label(app.selection == Some(sel), label).clicked() {
                        app.selection = Some(sel);
                    }
                }
            });
            egui::CollapsingHeader::new("TrackCircuits").default_open(false).show(ui, |ui| {
                for tc in &yard.track_circuits {
                    let sel = Selection::TrackCircuit { id: tc.id };
                    let label = format!("#{} {}", tc.id, tc.name.clone().unwrap_or_default());
                    if ui.selectable_label(app.selection == Some(sel), label).clicked() {
                        app.selection = Some(sel);
                    }
                }
            });
            egui::CollapsingHeader::new("Signals").default_open(false).show(ui, |ui| {
                for s in &yard.signals {
                    let sel = Selection::Signal { id: s.id };
                    let label = format!("#{} {}", s.id, s.name.clone().unwrap_or_default());
                    if ui.selectable_label(app.selection == Some(sel), label).clicked() {
                        app.selection = Some(sel);
                    }
                }
            });
            egui::CollapsingHeader::new("Routes").default_open(false).show(ui, |ui| {
                for r in &yard.routes {
                    let sel = Selection::Route { id: r.id };
                    let label = format!("#{} {}", r.id, r.name);
                    if ui.selectable_label(app.selection == Some(sel), label).clicked() {
                        app.selection = Some(sel);
                    }
                }
            });
        }
    });
}
