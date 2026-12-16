use eframe::egui;

use crate::app::StacadApp;
use crate::domain::edit::EditCommand;
use crate::domain::resolve;
use crate::model::selection::Selection;

pub fn show(ui: &mut egui::Ui, app: &mut StacadApp) {
    ui.heading("プロパティ");
    ui.separator();
    let Some(sel) = app.selection else {
        ui.label("要素を選択してください。");
        return;
    };
    ui.label(sel.label());
    ui.separator();

    match sel {
        Selection::Alignment { id } => {
            let Some(mut a) = resolve::alignment_by_id(&app.document.project, id).cloned() else { return; };
            let mut name = a.name.clone().unwrap_or_default();
            ui.horizontal(|ui| { ui.label("name"); ui.text_edit_singleline(&mut name); });
            ui.add(egui::DragValue::new(&mut a.start_kp_m).prefix("start_kp_m ").speed(0.1));
            if ui.button("適用").clicked() {
                app.apply_edit(EditCommand::SetAlignmentName { id, name: if name.is_empty() { None } else { Some(name) } });
                app.apply_edit(EditCommand::SetAlignmentStartKp { id, start_kp_m: a.start_kp_m });
            }
            ui.label(format!("points: {}", a.points.len()));
        }
        Selection::AlignmentPoint { alignment_id, point_id } => {
            let Some(a) = resolve::alignment_by_id(&app.document.project, alignment_id).cloned() else { return; };
            let Some(mut p) = a.points.into_iter().find(|p| p.id == point_id) else { return; };
            ui.add(egui::DragValue::new(&mut p.x_m).prefix("x_m ").speed(0.1));
            ui.add(egui::DragValue::new(&mut p.y_m).prefix("y_m ").speed(0.1));
            ui.add(egui::DragValue::new(&mut p.radius_m).prefix("radius_m ").speed(1.0).range(0.0..=100000.0));
            ui.add(egui::DragValue::new(&mut p.transition_length_m).prefix("transition_m ").speed(1.0).range(0.0..=100000.0));
            if ui.button("適用").clicked() {
                app.apply_edit(EditCommand::SetPoint { alignment_id, point: p });
            }
        }
        Selection::Node { id } => {
            let Some(yard) = &app.document.project.yard else { return; };
            let Some(mut n) = yard.topology.nodes.iter().find(|n| n.id == id).cloned() else { return; };
            let mut name = n.name.clone().unwrap_or_default();
            ui.horizontal(|ui| { ui.label("name"); ui.text_edit_singleline(&mut name); });
            let mut x = n.position.map(|p| p.x.get::<uom::si::length::meter>()).unwrap_or(0.0);
            let mut y = n.position.map(|p| p.y.get::<uom::si::length::meter>()).unwrap_or(0.0);
            let mut has_pos = n.position.is_some();
            ui.checkbox(&mut has_pos, "position");
            ui.add(egui::DragValue::new(&mut x).prefix("x_m ").speed(0.1));
            ui.add(egui::DragValue::new(&mut y).prefix("y_m ").speed(0.1));
            if ui.button("適用").clicked() {
                n.name = if name.is_empty() { None } else { Some(name) };
                n.position = if has_pos {
                    Some(stacad_types::point::Point2::new(uom::si::f64::Length::new::<uom::si::length::meter>(x), uom::si::f64::Length::new::<uom::si::length::meter>(y)))
                } else { None };
                app.apply_edit(EditCommand::SetNode(n));
            }
        }
        Selection::Edge { id } => {
            let Some(yard) = &app.document.project.yard else { return; };
            let Some(mut e) = yard.topology.edges.iter().find(|e| e.id == id).cloned() else { return; };
            let mut name = e.name.clone().unwrap_or_default();
            ui.horizontal(|ui| { ui.label("name"); ui.text_edit_singleline(&mut name); });
            ui.add(egui::DragValue::new(&mut e.from_node).prefix("from_node ").speed(1.0));
            ui.add(egui::DragValue::new(&mut e.to_node).prefix("to_node ").speed(1.0));
            let mut align = e.alignment_id.unwrap_or(0);
            ui.add(egui::DragValue::new(&mut align).prefix("alignment_id(0=none) ").speed(1.0));
            ui.add(egui::DragValue::new(&mut e.start_kp_m).prefix("start_kp_m ").speed(0.1));
            ui.add(egui::DragValue::new(&mut e.end_kp_m).prefix("end_kp_m ").speed(0.1));
            if ui.button("適用").clicked() {
                e.name = if name.is_empty() { None } else { Some(name) };
                e.alignment_id = if align == 0 { None } else { Some(align) };
                app.apply_edit(EditCommand::SetEdge(e));
            }
        }
        Selection::Turnout { id } => {
            let Some(yard) = &app.document.project.yard else { return; };
            let Some(mut t) = yard.turnouts.iter().find(|t| t.id == id).cloned() else { return; };
            let mut x = t.position.x.get::<uom::si::length::meter>();
            let mut y = t.position.y.get::<uom::si::length::meter>();
            ui.add(egui::DragValue::new(&mut x).prefix("x_m ").speed(0.1));
            ui.add(egui::DragValue::new(&mut y).prefix("y_m ").speed(0.1));
            ui.add(egui::DragValue::new(&mut t.angle).prefix("angle_rad ").speed(0.01));
            ui.label(format!("angle_deg: {:.3}", t.angle.to_degrees()));
            ui.add(egui::DragValue::new(&mut t.number).prefix("number ").speed(0.1));
            ui.add(egui::DragValue::new(&mut t.branch_ratio).prefix("branch_ratio ").speed(0.01));
            let mut side = t.branch_side.unwrap_or(1.0);
            ui.add(egui::DragValue::new(&mut side).prefix("branch_side ").speed(1.0));
            if ui.button("適用").clicked() {
                t.position = stacad_types::point::Point2::new(uom::si::f64::Length::new::<uom::si::length::meter>(x), uom::si::f64::Length::new::<uom::si::length::meter>(y));
                t.branch_side = Some(side);
                app.apply_edit(EditCommand::SetTurnout(t));
            }
        }
        Selection::TrackCircuit { id } => {
            let Some(yard) = &app.document.project.yard else { return; };
            let Some(mut tc) = yard.track_circuits.iter().find(|t| t.id == id).cloned() else { return; };
            let mut name = tc.name.clone().unwrap_or_default();
            ui.horizontal(|ui| { ui.label("name"); ui.text_edit_singleline(&mut name); });
            ui.label("ranges (edge_id, from_m, to_m)");
            let mut remove = None;
            for (i, r) in tc.ranges.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut r.edge_id).prefix("edge ").speed(1.0));
                    ui.add(egui::DragValue::new(&mut r.from_m).prefix("from ").speed(0.1));
                    ui.add(egui::DragValue::new(&mut r.to_m).prefix("to ").speed(0.1));
                    if ui.button("x").clicked() { remove = Some(i); }
                });
            }
            if let Some(i) = remove { tc.ranges.remove(i); }
            if ui.button("range追加").clicked() {
                let edge_id = tc.ranges.last().map(|r| r.edge_id).or_else(|| yard.topology.edges.first().map(|e| e.id)).unwrap_or(0);
                tc.ranges.push(stacad_types::track_circuit::TrackRange { edge_id, from_m: 0.0, to_m: 10.0 });
            }
            if ui.button("適用").clicked() {
                tc.name = if name.is_empty() { None } else { Some(name) };
                app.apply_edit(EditCommand::SetTrackCircuit(tc));
            }
        }
        Selection::Signal { id } => {
            let Some(yard) = &app.document.project.yard else { return; };
            let Some(mut s) = yard.signals.iter().find(|s| s.id == id).cloned() else { return; };
            let mut name = s.name.clone().unwrap_or_default();
            ui.horizontal(|ui| { ui.label("name"); ui.text_edit_singleline(&mut name); });
            ui.add(egui::DragValue::new(&mut s.location.edge_id).prefix("edge_id ").speed(1.0));
            ui.add(egui::DragValue::new(&mut s.location.offset_m).prefix("offset_m ").speed(0.1));
            ui.horizontal(|ui| {
                ui.label("direction");
                ui.selectable_value(&mut s.direction, stacad_types::signal::Direction::Forward, "Forward");
                ui.selectable_value(&mut s.direction, stacad_types::signal::Direction::Reverse, "Reverse");
            });
            if ui.button("適用").clicked() {
                s.name = if name.is_empty() { None } else { Some(name) };
                app.apply_edit(EditCommand::SetSignal(s));
            }
        }
        Selection::Port { id } => {
            if let Some(yard) = &app.document.project.yard {
                if let Some(p) = yard.topology.ports.iter().find(|p| p.id == id) {
                    ui.label(format!("owner: {:?} #{}", p.owner_kind, p.owner_id));
                    ui.label(format!("name: {}", p.name));
                    ui.label(format!("node_id: {}", p.node_id));
                }
            }
        }
        Selection::Route { id } => {
            let Some(yard) = &app.document.project.yard else { return; };
            let Some(mut r) = yard.routes.iter().find(|r| r.id == id).cloned() else { return; };
            ui.horizontal(|ui| { ui.label("name"); ui.text_edit_singleline(&mut r.name); });
            ui.add(egui::DragValue::new(&mut r.start_signal).prefix("start_signal ").speed(1.0));
            ui.label("path edge ids (comma separated)");
            let mut path_text = r.path.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",");
            if ui.text_edit_singleline(&mut path_text).changed() {
                r.path = path_text
                    .split(',')
                    .filter_map(|s| s.trim().parse::<u32>().ok())
                    .collect();
            }
            // quick continuity check
            let mut prev_to = None;
            let mut ok = true;
            for edge_id in &r.path {
                let Some(e) = yard.topology.edge(*edge_id) else { ok = false; break; };
                if let Some(prev) = prev_to {
                    if prev != e.from_node && prev != e.to_node { ok = false; break; }
                }
                prev_to = Some(if prev_to == Some(e.from_node) { e.to_node } else { e.to_node });
            }
            ui.label(if ok { "path: 連続性チェックOK(簡易)" } else { "path: 連続性に問題があります" });
            ui.horizontal(|ui| {
                if ui.button("適用").clicked() {
                    app.apply_edit(EditCommand::SetRoute(r.clone()));
                }
                if ui.button("末尾Edge削除").clicked() {
                    r.path.pop();
                    app.apply_edit(EditCommand::SetRoute(r.clone()));
                }
                if ui.button("pathクリア").clicked() {
                    r.path.clear();
                    app.apply_edit(EditCommand::SetRoute(r));
                }
            });
        }
    }
}
