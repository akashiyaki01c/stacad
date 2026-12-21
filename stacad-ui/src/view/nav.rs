use eframe::egui;

use crate::app::StacadApp;
use crate::model::display::UiMode;
use crate::model::selection::Selection;

pub fn show(ui: &mut egui::Ui, app: &mut StacadApp) {
    ui.heading("要素");
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        if ui.button("線形追加").clicked() {
            app.add_alignment();
        }
        if ui.button("IP追加").clicked() {
            app.add_point_to_selected_alignment();
        }
        if app.display.ui_mode == UiMode::Detail {
            if ui.button("Node追加").clicked() {
                app.add_node();
            }
            if ui.button("Edge追加").clicked() {
                app.add_edge();
            }
        }
        if ui.button("分岐器追加").clicked() {
            app.add_turnout();
        }
        if ui.button("Signal追加").clicked() {
            app.add_signal();
        }
        if ui.button("TrackCircuit追加").clicked() {
            app.add_track_circuit();
        }
        if ui.button("Route追加").clicked() {
            app.add_route();
        }
        if ui.button("削除").clicked() {
            app.request_delete_selection();
        }
    });
    ui.label(match app.display.ui_mode {
        UiMode::Standard => "標準モード: Node/Edge/Port は非表示（詳細モードで表示）",
        UiMode::Detail => "詳細モード: Node/Edge/Port を直接編集できます",
    });
    ui.separator();
    egui::ScrollArea::vertical().show(ui, |ui| {
        let alignments = if let Some(yard) = &app.document.project.yard {
            yard.alignments.clone()
        } else {
            app.document.project.alignments.clone()
        };
        egui::CollapsingHeader::new("線形 (Alignments)")
            .default_open(true)
            .show(ui, |ui| {
                for a in &alignments {
                    let sel = Selection::Alignment { id: a.id };
                    let label = format!(
                        "#{} {}",
                        a.id,
                        a.name.clone().unwrap_or_else(|| "線形".into())
                    );
                    if ui
                        .selectable_label(app.selection == Some(sel), label)
                        .clicked()
                    {
                        app.selection = Some(sel);
                    }
                    for p in &a.points {
                        let psel = Selection::AlignmentPoint {
                            alignment_id: a.id,
                            point_id: p.id,
                        };
                        let label = format!(
                            "  └ IP #{} ({:.1}, {:.1}) R={:.0}",
                            p.id, p.x_m, p.y_m, p.radius_m
                        );
                        if ui
                            .selectable_label(app.selection == Some(psel), label)
                            .clicked()
                        {
                            app.selection = Some(psel);
                        }
                    }
                }
            });

        if let Some(yard) = &app.document.project.yard {
            egui::CollapsingHeader::new("分岐器 (Turnouts)")
                .default_open(true)
                .show(ui, |ui| {
                    for t in &yard.turnouts {
                        let sel = Selection::Turnout { id: t.id };
                        let name = t.name.clone().unwrap_or_default();
                        let label = if name.is_empty() {
                            format!("#{} {}番", t.id, t.number)
                        } else {
                            format!("#{} {} ({}番)", t.id, name, t.number)
                        };
                        if ui
                            .selectable_label(app.selection == Some(sel), label)
                            .clicked()
                        {
                            app.selection = Some(sel);
                        }
                    }
                });
            egui::CollapsingHeader::new("軌道回路 (TrackCircuits)")
                .default_open(false)
                .show(ui, |ui| {
                    for tc in &yard.track_circuits {
                        let sel = Selection::TrackCircuit { id: tc.id };
                        let label = format!("#{} {}", tc.id, tc.name.clone().unwrap_or_default());
                        if ui
                            .selectable_label(app.selection == Some(sel), label)
                            .clicked()
                        {
                            app.selection = Some(sel);
                        }
                    }
                });
            egui::CollapsingHeader::new("信号機 (Signals)")
                .default_open(false)
                .show(ui, |ui| {
                    for s in &yard.signals {
                        let sel = Selection::Signal { id: s.id };
                        let label = format!("#{} {}", s.id, s.name.clone().unwrap_or_default());
                        if ui
                            .selectable_label(app.selection == Some(sel), label)
                            .clicked()
                        {
                            app.selection = Some(sel);
                        }
                    }
                });
            egui::CollapsingHeader::new("進路 (Routes)")
                .default_open(false)
                .show(ui, |ui| {
                    for r in &yard.routes {
                        let sel = Selection::Route { id: r.id };
                        let label = format!("#{} {}", r.id, r.name);
                        if ui
                            .selectable_label(app.selection == Some(sel), label)
                            .clicked()
                        {
                            app.selection = Some(sel);
                        }
                    }
                });

            if app.display.ui_mode == UiMode::Detail {
                ui.separator();
                ui.label("詳細（内部モデル）");
                egui::CollapsingHeader::new("Nodes")
                    .default_open(false)
                    .show(ui, |ui| {
                        for n in &yard.topology.nodes {
                            let sel = Selection::Node { id: n.id };
                            let label = format!("#{} {:?}", n.id, n.kind);
                            if ui
                                .selectable_label(app.selection == Some(sel), label)
                                .clicked()
                            {
                                app.selection = Some(sel);
                            }
                        }
                    });
                egui::CollapsingHeader::new("Edges")
                    .default_open(false)
                    .show(ui, |ui| {
                        for e in &yard.topology.edges {
                            let sel = Selection::Edge { id: e.id };
                            let label = format!(
                                "#{} {}->{} (align {:?})",
                                e.id, e.from_node, e.to_node, e.alignment_id
                            );
                            if ui
                                .selectable_label(app.selection == Some(sel), label)
                                .clicked()
                            {
                                app.selection = Some(sel);
                            }
                        }
                    });
                egui::CollapsingHeader::new("Ports")
                    .default_open(false)
                    .show(ui, |ui| {
                        for p in &yard.topology.ports {
                            let sel = Selection::Port { id: p.id };
                            let label =
                                format!("#{} {} ({:?} {})", p.id, p.name, p.owner_kind, p.owner_id);
                            if ui
                                .selectable_label(app.selection == Some(sel), label)
                                .clicked()
                            {
                                app.selection = Some(sel);
                            }
                        }
                    });
            }
        }
    });
}
