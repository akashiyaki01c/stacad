use eframe::egui;
use stacad_types::route::{RouteConflict, RouteEnd, RouteKind, TurnoutPosition, TurnoutSide};
use stacad_types::signal::SignalAspect;
use stacad_types::signal::SignalKind;
use stacad_types::topology::{NodeKind, PortOwnerKind};
use stacad_types::track_circuit::{
    TrackCircuitKind, TrackCircuitSegment, TrackRange, TurnoutPortSide, TurnoutRange,
};
use stacad_types::turnout::TurnoutPorts;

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

    if app.display.ui_mode == crate::model::display::UiMode::Standard
        && matches!(
            sel,
            Selection::Node { .. } | Selection::Edge { .. } | Selection::Port { .. }
        )
    {
        ui.label("この要素は詳細モードで編集できます（Node/Edge/Port は内部モデルです）。");
        if ui.button("詳細モードに切り替え").clicked() {
            app.display.ui_mode = crate::model::display::UiMode::Detail;
            app.display.show_nodes = true;
        }
        return;
    }

    match sel {
        Selection::Alignment { id } => {
            let Some(mut a) = resolve::alignment_by_id(&app.document.project, id).cloned() else {
                return;
            };
            let mut alignment_id = a.id;
            let mut name = a.name.clone().unwrap_or_default();
            ui.add(
                egui::DragValue::new(&mut alignment_id)
                    .prefix("id ")
                    .speed(1.0),
            );
            ui.horizontal(|ui| {
                ui.label("name");
                ui.text_edit_singleline(&mut name);
            });
            ui.add(
                egui::DragValue::new(&mut a.start_kp_m)
                    .prefix("start_kp_m ")
                    .speed(0.1),
            );
            if let Some(Ok(built)) = app
                .resolved
                .built_alignments
                .iter()
                .find(|(id, _)| *id == a.id)
                .map(|(_, b)| b)
            {
                ui.label(format!("total_length: {:.3} m", built.total_length_m));
            }
            ui.label(format!("points: {}", a.points.len()));
            if ui.button("適用").clicked() {
                app.apply_edit(EditCommand::SetAlignmentName {
                    id,
                    name: if name.is_empty() { None } else { Some(name) },
                });
                app.apply_edit(EditCommand::SetAlignmentStartKp {
                    id,
                    start_kp_m: a.start_kp_m,
                });
                app.apply_edit(EditCommand::SetAlignmentId { id, alignment_id });
                if alignment_id != id {
                    app.selection = Some(Selection::Alignment { id: alignment_id });
                }
            }
        }
        Selection::AlignmentPoint {
            alignment_id,
            point_id,
        } => {
            let Some(a) = resolve::alignment_by_id(&app.document.project, alignment_id).cloned()
            else {
                return;
            };
            let Some(mut p) = a.points.into_iter().find(|p| p.id == point_id) else {
                return;
            };
            let constraint = crate::domain::constraints::alignment_point_constraint_line(
                &app.document,
                alignment_id,
                point_id,
            );
            if constraint.is_some() {
                ui.colored_label(
                    egui::Color32::from_rgb(180, 90, 0),
                    "分岐器境界に拘束: X/Y を変更すると接線方向に沿って追従します",
                );
            }
            // 毎フレームcloneするため、変更はここで即時保存しないとDragValueの操作が蓄積されない。
            let mut changed = false;
            let mut x_changed = false;
            let mut y_changed = false;
            changed |= ui
                .add(egui::DragValue::new(&mut p.id).prefix("id ").speed(1.0))
                .changed();
            let x_resp = ui.add(egui::DragValue::new(&mut p.x_m).prefix("x_m ").speed(0.1));
            let y_resp = ui.add(egui::DragValue::new(&mut p.y_m).prefix("y_m ").speed(0.1));
            x_changed = x_resp.changed();
            y_changed = y_resp.changed();
            changed |= x_changed || y_changed;
            changed |= ui
                .add(
                    egui::DragValue::new(&mut p.radius_m)
                        .prefix("radius_m ")
                        .speed(1.0)
                        .range(0.0..=100000.0),
                )
                .changed();
            changed |= ui
                .add(
                    egui::DragValue::new(&mut p.transition_length_m)
                        .prefix("transition_m ")
                        .speed(1.0)
                        .range(0.0..=100000.0),
                )
                .changed();
            ui.label("変更は即時反映されます");
            if (x_changed || y_changed) && !(x_changed && y_changed) {
                if let Some((origin, dir)) = constraint {
                    let (nx, ny) = crate::domain::constraints::snap_to_constraint_line(
                        p.x_m, p.y_m, origin, dir, x_changed, y_changed,
                    );
                    p.x_m = nx;
                    p.y_m = ny;
                }
            }
            if changed {
                let new_id = p.id;
                app.apply_edit(EditCommand::SetPoint {
                    alignment_id,
                    point_id,
                    point: p,
                });
                if new_id != point_id {
                    app.selection = Some(Selection::AlignmentPoint {
                        alignment_id,
                        point_id: new_id,
                    });
                }
            }
        }
        Selection::Node { id } => {
            let Some(yard) = &app.document.project.yard else {
                return;
            };
            let Some(mut n) = yard.topology.nodes.iter().find(|n| n.id == id).cloned() else {
                return;
            };
            let mut name = n.name.clone().unwrap_or_default();
            // 毎フレームcloneするため、変更はここで即時保存しないとDragValueの操作が蓄積されない。
            let mut changed = false;
            changed |= ui
                .add(egui::DragValue::new(&mut n.id).prefix("id ").speed(1.0))
                .changed();
            ui.horizontal(|ui| {
                ui.label("kind");
                let prev = n.kind;
                egui::ComboBox::from_id_salt("node_kind")
                    .selected_text(format!("{:?}", n.kind))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut n.kind, NodeKind::Endpoint, "Endpoint");
                        ui.selectable_value(&mut n.kind, NodeKind::Junction, "Junction");
                        ui.selectable_value(&mut n.kind, NodeKind::Boundary, "Boundary");
                        ui.selectable_value(&mut n.kind, NodeKind::Virtual, "Virtual");
                    });
                changed |= prev != n.kind;
            });
            ui.horizontal(|ui| {
                ui.label("name");
                changed |= ui.text_edit_singleline(&mut name).changed();
            });
            let mut x = n
                .position
                .map(|p| p.x.get::<uom::si::length::meter>())
                .unwrap_or(0.0);
            let mut y = n
                .position
                .map(|p| p.y.get::<uom::si::length::meter>())
                .unwrap_or(0.0);
            let mut has_pos = n.position.is_some();
            changed |= ui.checkbox(&mut has_pos, "position").changed();
            changed |= ui
                .add(egui::DragValue::new(&mut x).prefix("x_m ").speed(0.1))
                .changed();
            changed |= ui
                .add(egui::DragValue::new(&mut y).prefix("y_m ").speed(0.1))
                .changed();
            ui.label("変更は即時反映されます");
            if changed {
                let new_id = n.id;
                n.name = if name.is_empty() { None } else { Some(name) };
                n.position = if has_pos {
                    Some(stacad_types::point::Point2::new(
                        uom::si::f64::Length::new::<uom::si::length::meter>(x),
                        uom::si::f64::Length::new::<uom::si::length::meter>(y),
                    ))
                } else {
                    None
                };
                app.apply_edit(EditCommand::SetNode { id, node: n });
                if new_id != id {
                    app.selection = Some(Selection::Node { id: new_id });
                }
            }
        }
        Selection::Edge { id } => {
            let Some(yard) = &app.document.project.yard else {
                return;
            };
            let Some(mut e) = yard.topology.edges.iter().find(|e| e.id == id).cloned() else {
                return;
            };
            let mut name = e.name.clone().unwrap_or_default();
            let mut changed = false;
            changed |= ui
                .add(egui::DragValue::new(&mut e.id).prefix("id ").speed(1.0))
                .changed();
            ui.horizontal(|ui| {
                ui.label("name");
                changed |= ui.text_edit_singleline(&mut name).changed();
            });
            changed |= ui
                .add(
                    egui::DragValue::new(&mut e.from_node)
                        .prefix("from_node ")
                        .speed(1.0),
                )
                .changed();
            changed |= ui
                .add(
                    egui::DragValue::new(&mut e.to_node)
                        .prefix("to_node ")
                        .speed(1.0),
                )
                .changed();
            let mut align = e.alignment_id.unwrap_or(0);
            changed |= ui
                .add(
                    egui::DragValue::new(&mut align)
                        .prefix("alignment_id(0=none) ")
                        .speed(1.0),
                )
                .changed();
            changed |= ui
                .add(
                    egui::DragValue::new(&mut e.start_kp_m)
                        .prefix("start_kp_m ")
                        .speed(0.1),
                )
                .changed();
            changed |= ui
                .add(
                    egui::DragValue::new(&mut e.end_kp_m)
                        .prefix("end_kp_m ")
                        .speed(0.1),
                )
                .changed();
            let mut has_length = e.length_m.is_some();
            let mut length = e.length_m.unwrap_or((e.end_kp_m - e.start_kp_m).abs());
            changed |= ui
                .checkbox(&mut has_length, "length_m (未指定なら kp差)")
                .changed();
            changed |= ui
                .add(
                    egui::DragValue::new(&mut length)
                        .prefix("length_m ")
                        .speed(0.1),
                )
                .changed();
            ui.label("変更は即時反映されます");
            if changed {
                let new_id = e.id;
                e.name = if name.is_empty() { None } else { Some(name) };
                e.alignment_id = if align == 0 { None } else { Some(align) };
                e.length_m = if has_length { Some(length) } else { None };
                app.apply_edit(EditCommand::SetEdge {
                    id,
                    edge: e.clone(),
                });
                if new_id != id {
                    app.selection = Some(Selection::Edge { id: new_id });
                }
            }
            ui.separator();
            ui.label("LRS（距離程）");
            ui.horizontal(|ui| {
                if ui.button("from_node起点で接続へ伝播").clicked() {
                    app.apply_edit(EditCommand::ApplyLrsChainage {
                        anchor_edge_id: id,
                        anchor_at_from_node: true,
                        start_s_m: e.start_kp_m,
                    });
                    app.status =
                        Some("LRS距離程を接続要素へ伝播しました（分岐器接続を含む）".to_string());
                }
                if ui.button("to_node起点で逆向き伝播").clicked() {
                    app.apply_edit(EditCommand::ApplyLrsChainage {
                        anchor_edge_id: id,
                        anchor_at_from_node: false,
                        start_s_m: e.end_kp_m,
                    });
                    app.status =
                        Some("LRS距離程を接続要素へ伝播しました（分岐器接続を含む）".to_string());
                }
            });
            ui.small("選択Edgeのstart/end_kp_mを起点に、接続Edgeへ累積距離程を設定します。分岐器ポートを通じた接続も辿り、分岐器内部長も加算します。");
        }
        Selection::Port { id } => {
            let Some(yard) = &app.document.project.yard else {
                return;
            };
            let Some(mut p) = yard.topology.ports.iter().find(|p| p.id == id).cloned() else {
                return;
            };
            ui.add(egui::DragValue::new(&mut p.id).prefix("id ").speed(1.0));
            ui.horizontal(|ui| {
                ui.label("owner");
                egui::ComboBox::from_id_salt("port_owner_kind")
                    .selected_text(format!("{:?}", p.owner_kind))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut p.owner_kind, PortOwnerKind::Turnout, "Turnout");
                        ui.selectable_value(&mut p.owner_kind, PortOwnerKind::Signal, "Signal");
                        ui.selectable_value(
                            &mut p.owner_kind,
                            PortOwnerKind::TrackCircuit,
                            "TrackCircuit",
                        );
                        ui.selectable_value(&mut p.owner_kind, PortOwnerKind::Boundary, "Boundary");
                        ui.selectable_value(&mut p.owner_kind, PortOwnerKind::Other, "Other");
                    });
            });
            ui.add(
                egui::DragValue::new(&mut p.owner_id)
                    .prefix("owner_id ")
                    .speed(1.0),
            );
            ui.horizontal(|ui| {
                ui.label("name");
                ui.text_edit_singleline(&mut p.name);
            });
            ui.add(
                egui::DragValue::new(&mut p.node_id)
                    .prefix("node_id ")
                    .speed(1.0),
            );
            if ui.button("適用").clicked() {
                let new_id = p.id;
                app.apply_edit(EditCommand::SetPort { id, port: p });
                if new_id != id {
                    app.selection = Some(Selection::Port { id: new_id });
                }
            }
        }
        Selection::Turnout { id } => {
            let Some(yard) = &app.document.project.yard else {
                return;
            };
            let Some(mut t) = yard.turnouts.iter().find(|t| t.id == id).cloned() else {
                return;
            };
            let geom =
                t.geometry_with_topology(&yard.topology, stacad_types::turnout::JAPANESE_GAUGE_M);
            let mut name = t.name.clone().unwrap_or_default();
            let mut x = t.position.x.get::<uom::si::length::meter>();
            let mut y = t.position.y.get::<uom::si::length::meter>();
            let mut normal_x = geom.normal.x.get::<uom::si::length::meter>();
            let mut normal_y = geom.normal.y.get::<uom::si::length::meter>();
            let mut reverse_x = geom.reverse.x.get::<uom::si::length::meter>();
            let mut reverse_y = geom.reverse.y.get::<uom::si::length::meter>();
            let mut common_port = t.ports.as_ref().map(|p| p.common).unwrap_or(0);
            let mut normal_port = t.ports.as_ref().map(|p| p.normal).unwrap_or(0);
            let mut reverse_port = t.ports.as_ref().map(|p| p.reverse).unwrap_or(0);
            let mut has_ports = t.ports.is_some();
            let mut changed = false;
            changed |= ui
                .add(egui::DragValue::new(&mut t.id).prefix("id ").speed(1.0))
                .changed();
            ui.horizontal(|ui| {
                ui.label("name");
                changed |= ui.text_edit_singleline(&mut name).changed();
            });

            ui.label("位置（どの端を指定しても連動して移動します）");
            let common_x_changed = ui
                .add(
                    egui::DragValue::new(&mut x)
                        .prefix("common x_m ")
                        .speed(0.1),
                )
                .changed();
            let common_y_changed = ui
                .add(
                    egui::DragValue::new(&mut y)
                        .prefix("common y_m ")
                        .speed(0.1),
                )
                .changed();
            let normal_x_changed = ui
                .add(
                    egui::DragValue::new(&mut normal_x)
                        .prefix("normal(直線側) x_m ")
                        .speed(0.1),
                )
                .changed();
            let normal_y_changed = ui
                .add(
                    egui::DragValue::new(&mut normal_y)
                        .prefix("normal(直線側) y_m ")
                        .speed(0.1),
                )
                .changed();
            let reverse_x_changed = ui
                .add(
                    egui::DragValue::new(&mut reverse_x)
                        .prefix("reverse(分岐側) x_m ")
                        .speed(0.1),
                )
                .changed();
            let reverse_y_changed = ui
                .add(
                    egui::DragValue::new(&mut reverse_y)
                        .prefix("reverse(分岐側) y_m ")
                        .speed(0.1),
                )
                .changed();
            changed |= common_x_changed
                || common_y_changed
                || normal_x_changed
                || normal_y_changed
                || reverse_x_changed
                || reverse_y_changed;

            // 端点座標の指定は分岐器全体の平行移動として扱う（角度・番数・比率は維持）
            if normal_x_changed || normal_y_changed {
                let dx = normal_x - geom.normal.x.get::<uom::si::length::meter>();
                let dy = normal_y - geom.normal.y.get::<uom::si::length::meter>();
                x += dx;
                y += dy;
            } else if reverse_x_changed || reverse_y_changed {
                let dx = reverse_x - geom.reverse.x.get::<uom::si::length::meter>();
                let dy = reverse_y - geom.reverse.y.get::<uom::si::length::meter>();
                x += dx;
                y += dy;
            }

            let mut angle_deg = t.angle.to_degrees();
            let angle_deg_changed = ui
                .add(
                    egui::DragValue::new(&mut angle_deg)
                        .prefix("angle_deg ")
                        .speed(0.1)
                        .suffix("°"),
                )
                .changed();
            if angle_deg_changed {
                t.angle = angle_deg.to_radians();
            }
            changed |= angle_deg_changed;
            ui.label(format!("angle_rad: {:.6}", t.angle));
            changed |= ui
                .add(
                    egui::DragValue::new(&mut t.number)
                        .prefix("number ")
                        .speed(0.1),
                )
                .changed();
            changed |= ui
                .add(
                    egui::DragValue::new(&mut t.branch_ratio)
                        .prefix("branch_ratio ")
                        .speed(0.01),
                )
                .changed();
            let mut side = t.branch_side.unwrap_or(1.0);
            changed |= ui
                .add(
                    egui::DragValue::new(&mut side)
                        .prefix("branch_side ")
                        .speed(1.0),
                )
                .changed();
            changed |= ui
                .checkbox(&mut has_ports, "ports (topology.port と同期)")
                .changed();
            if has_ports {
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut common_port)
                            .prefix("ports.common node ")
                            .speed(1.0),
                    )
                    .changed();
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut normal_port)
                            .prefix("ports.normal node ")
                            .speed(1.0),
                    )
                    .changed();
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut reverse_port)
                            .prefix("ports.reverse node ")
                            .speed(1.0),
                    )
                    .changed();
            }
            ui.label("変更は即時反映されます");
            if changed {
                let new_id = t.id;
                t.name = if name.trim().is_empty() {
                    None
                } else {
                    Some(name.clone())
                };
                t.position = stacad_types::point::Point2::new(
                    uom::si::f64::Length::new::<uom::si::length::meter>(x),
                    uom::si::f64::Length::new::<uom::si::length::meter>(y),
                );
                t.branch_side = Some(side);
                t.ports = if has_ports {
                    Some(TurnoutPorts {
                        common: common_port,
                        normal: normal_port,
                        reverse: reverse_port,
                    })
                } else {
                    None
                };
                app.apply_edit(EditCommand::SetTurnout { id, turnout: t });
                if new_id != id {
                    app.selection = Some(Selection::Turnout { id: new_id });
                }
            }
        }
        Selection::TrackCircuit { id } => {
            let Some(yard) = &app.document.project.yard else {
                return;
            };
            let Some(mut tc) = yard.track_circuits.iter().find(|t| t.id == id).cloned() else {
                return;
            };
            let mut name = tc.name.clone().unwrap_or_default();
            let mut changed = false;
            changed |= ui
                .add(egui::DragValue::new(&mut tc.id).prefix("id ").speed(1.0))
                .changed();
            ui.horizontal(|ui| {
                ui.label("name");
                changed |= ui.text_edit_singleline(&mut name).changed();
            });
            ui.horizontal(|ui| {
                ui.label("kind");
                let prev = tc.kind;
                egui::ComboBox::from_id_salt("tc_kind")
                    .selected_text(format!("{:?}", tc.kind))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut tc.kind, TrackCircuitKind::Berth, "Berth");
                        ui.selectable_value(&mut tc.kind, TrackCircuitKind::Approach, "Approach");
                        ui.selectable_value(&mut tc.kind, TrackCircuitKind::Block, "Block");
                        ui.selectable_value(&mut tc.kind, TrackCircuitKind::Other, "Other");
                    });
                changed |= prev != tc.kind;
            });
            ui.label("ranges (Edge / Turnout)");
            let mut remove = None;
            for (i, segment) in tc.ranges.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    match segment {
                        TrackCircuitSegment::Edge(r) => {
                            ui.label("Edge");
                            changed |= ui
                                .add(
                                    egui::DragValue::new(&mut r.edge_id)
                                        .prefix("edge ")
                                        .speed(1.0),
                                )
                                .changed();
                            changed |= ui
                                .add(
                                    egui::DragValue::new(&mut r.from_m)
                                        .prefix("from ")
                                        .speed(0.1),
                                )
                                .changed();
                            changed |= ui
                                .add(egui::DragValue::new(&mut r.to_m).prefix("to ").speed(0.1))
                                .changed();
                        }
                        TrackCircuitSegment::Turnout(r) => {
                            ui.label("分岐器");
                            changed |= ui
                                .add(
                                    egui::DragValue::new(&mut r.turnout_id)
                                        .prefix("turnout ")
                                        .speed(1.0),
                                )
                                .changed();
                            for (label, port) in
                                [("from", &mut r.from_port), ("to", &mut r.to_port)]
                            {
                                let id = format!("tc_{}_port_{}", i, label);
                                let prev = *port;
                                egui::ComboBox::from_id_salt(id)
                                    .selected_text(format!("{} {:?}", label, *port))
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(
                                            port,
                                            TurnoutPortSide::Common,
                                            "Common",
                                        );
                                        ui.selectable_value(
                                            port,
                                            TurnoutPortSide::Normal,
                                            "Normal",
                                        );
                                        ui.selectable_value(
                                            port,
                                            TurnoutPortSide::Reverse,
                                            "Reverse",
                                        );
                                    });
                                changed |= prev != *port;
                            }
                        }
                    }
                    if ui.button("x").clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                tc.ranges.remove(i);
                changed = true;
            }
            ui.horizontal(|ui| {
                if ui.button("Edge range追加").clicked() {
                    let edge_id = tc
                        .ranges
                        .iter()
                        .find_map(|r| match r {
                            TrackCircuitSegment::Edge(e) => Some(e.edge_id),
                            _ => None,
                        })
                        .or_else(|| yard.topology.edges.first().map(|e| e.id))
                        .unwrap_or(0);
                    tc.ranges.push(TrackCircuitSegment::Edge(TrackRange {
                        edge_id,
                        from_m: 0.0,
                        to_m: 10.0,
                    }));
                    changed = true;
                }
                if ui.button("分岐器range追加").clicked() {
                    let turnout_id = yard.turnouts.first().map(|t| t.id).unwrap_or(0);
                    tc.ranges.push(TrackCircuitSegment::Turnout(TurnoutRange {
                        turnout_id,
                        from_port: TurnoutPortSide::Common,
                        to_port: TurnoutPortSide::Normal,
                    }));
                    changed = true;
                }
            });
            ui.label("変更は即時反映されます");
            if changed {
                let new_id = tc.id;
                tc.name = if name.is_empty() { None } else { Some(name) };
                app.apply_edit(EditCommand::SetTrackCircuit { id, tc });
                if new_id != id {
                    app.selection = Some(Selection::TrackCircuit { id: new_id });
                }
            }
        }
        Selection::Signal { id } => {
            let Some(yard) = &app.document.project.yard else {
                return;
            };
            let Some(mut s) = yard.signals.iter().find(|s| s.id == id).cloned() else {
                return;
            };
            let mut name = s.name.clone().unwrap_or_default();
            let mut aspects_text = format_aspects(&s.aspects);
            ui.add(egui::DragValue::new(&mut s.id).prefix("id ").speed(1.0));
            ui.horizontal(|ui| {
                ui.label("name");
                ui.text_edit_singleline(&mut name);
            });
            ui.horizontal(|ui| {
                ui.label("kind");
                egui::ComboBox::from_id_salt("signal_kind")
                    .selected_text(format!("{:?}", s.kind))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut s.kind, SignalKind::Home, "Home");
                        ui.selectable_value(&mut s.kind, SignalKind::Departure, "Departure");
                        ui.selectable_value(&mut s.kind, SignalKind::Shunting, "Shunting");
                        ui.selectable_value(&mut s.kind, SignalKind::Block, "Block");
                        ui.selectable_value(&mut s.kind, SignalKind::Distant, "Distant");
                        ui.selectable_value(&mut s.kind, SignalKind::Repeater, "Repeater");
                    });
            });
            ui.add(
                egui::DragValue::new(&mut s.location.edge_id)
                    .prefix("edge_id ")
                    .speed(1.0),
            );
            ui.add(
                egui::DragValue::new(&mut s.location.offset_m)
                    .prefix("offset_m ")
                    .speed(0.1),
            );
            ui.horizontal(|ui| {
                ui.label("direction");
                ui.selectable_value(
                    &mut s.direction,
                    stacad_types::signal::Direction::Forward,
                    "Forward",
                );
                ui.selectable_value(
                    &mut s.direction,
                    stacad_types::signal::Direction::Reverse,
                    "Reverse",
                );
            });
            ui.horizontal(|ui| {
                ui.label("aspects");
                ui.text_edit_singleline(&mut aspects_text);
            });
            ui.label("aspect: G,YG,Y,YY,R または任意文字列");
            if ui.button("適用").clicked() {
                let new_id = s.id;
                s.name = if name.is_empty() { None } else { Some(name) };
                s.aspects = parse_aspects(&aspects_text);
                app.apply_edit(EditCommand::SetSignal { id, signal: s });
                if new_id != id {
                    app.selection = Some(Selection::Signal { id: new_id });
                }
            }
        }
        Selection::Route { id } => {
            let Some(yard) = &app.document.project.yard else {
                return;
            };
            let Some(mut r) = yard.routes.iter().find(|r| r.id == id).cloned() else {
                return;
            };
            ui.add(egui::DragValue::new(&mut r.id).prefix("id ").speed(1.0));
            ui.horizontal(|ui| {
                ui.label("name");
                ui.text_edit_singleline(&mut r.name);
            });
            ui.horizontal(|ui| {
                ui.label("kind");
                egui::ComboBox::from_id_salt("route_kind")
                    .selected_text(format!("{:?}", r.kind))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut r.kind, RouteKind::Home, "Home");
                        ui.selectable_value(&mut r.kind, RouteKind::Departure, "Departure");
                        ui.selectable_value(&mut r.kind, RouteKind::Shunting, "Shunting");
                        ui.selectable_value(&mut r.kind, RouteKind::Other, "Other");
                    });
            });
            ui.add(
                egui::DragValue::new(&mut r.start_signal)
                    .prefix("start_signal ")
                    .speed(1.0),
            );
            route_end_ui(ui, &mut r.end);

            ui.label("path edge ids (comma separated)");
            let mut path_text = format_ids(&r.path);
            if ui.text_edit_singleline(&mut path_text).changed() {
                r.path = parse_ids(&path_text);
            }
            ui.label(if route_path_ok(yard, &r.path) {
                "path: 連続性チェックOK(簡易)"
            } else {
                "path: 連続性に問題があります"
            });

            ui.separator();
            ui.label("turnout_positions");
            let mut remove_tp = None;
            for (i, tp) in r.turnout_positions.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::DragValue::new(&mut tp.turnout_id)
                            .prefix("turnout ")
                            .speed(1.0),
                    );
                    ui.selectable_value(&mut tp.position, TurnoutSide::Normal, "Normal");
                    ui.selectable_value(&mut tp.position, TurnoutSide::Reverse, "Reverse");
                    if ui.button("x").clicked() {
                        remove_tp = Some(i);
                    }
                });
            }
            if let Some(i) = remove_tp {
                r.turnout_positions.remove(i);
            }
            if ui.button("turnout_position追加").clicked() {
                r.turnout_positions.push(TurnoutPosition {
                    turnout_id: 0,
                    position: TurnoutSide::Normal,
                });
            }

            ui.separator();
            ui.label("signal_controls (track circuit ids)");
            let mut controls_text = format_ids(&r.signal_controls);
            if ui.text_edit_singleline(&mut controls_text).changed() {
                r.signal_controls = parse_ids(&controls_text);
            }

            ui.separator();
            ui.label("conflicts");
            let mut remove_conflict = None;
            for (i, c) in r.conflicts.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    match c {
                        RouteConflict::Route { route_id } => {
                            ui.label("route");
                            ui.add(egui::DragValue::new(route_id).speed(1.0));
                        }
                        RouteConflict::Turnout {
                            turnout_id,
                            position,
                        } => {
                            ui.label("turnout");
                            ui.add(egui::DragValue::new(turnout_id).speed(1.0));
                            ui.selectable_value(position, TurnoutSide::Normal, "Normal");
                            ui.selectable_value(position, TurnoutSide::Reverse, "Reverse");
                        }
                    }
                    if ui.button("x").clicked() {
                        remove_conflict = Some(i);
                    }
                });
            }
            if let Some(i) = remove_conflict {
                r.conflicts.remove(i);
            }
            ui.horizontal(|ui| {
                if ui.button("route conflict追加").clicked() {
                    r.conflicts.push(RouteConflict::Route { route_id: 0 });
                }
                if ui.button("turnout conflict追加").clicked() {
                    r.conflicts.push(RouteConflict::Turnout {
                        turnout_id: 0,
                        position: TurnoutSide::Normal,
                    });
                }
            });

            ui.separator();
            let mut has_lock = r.approach_lock.is_some();
            let mut lock_text = format_ids(
                &r.approach_lock
                    .as_ref()
                    .map(|l| l.track_circuits.clone())
                    .unwrap_or_default(),
            );
            ui.checkbox(&mut has_lock, "approach_lock");
            if has_lock && ui.text_edit_singleline(&mut lock_text).changed() {
                r.approach_lock = Some(stacad_types::route::ApproachLock {
                    track_circuits: parse_ids(&lock_text),
                });
            }
            if !has_lock {
                r.approach_lock = None;
            }

            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("適用").clicked() {
                    let new_id = r.id;
                    app.apply_edit(EditCommand::SetRoute {
                        id,
                        route: r.clone(),
                    });
                    if new_id != id {
                        app.selection = Some(Selection::Route { id: new_id });
                    }
                }
                if ui.button("末尾Edge削除").clicked() {
                    r.path.pop();
                    app.apply_edit(EditCommand::SetRoute {
                        id,
                        route: r.clone(),
                    });
                }
                if ui.button("pathクリア").clicked() {
                    r.path.clear();
                    app.apply_edit(EditCommand::SetRoute { id, route: r });
                }
            });
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RouteEndKind {
    Signal,
    Boundary,
    TrackEnd,
    CarStop,
}

fn route_end_kind(end: &RouteEnd) -> RouteEndKind {
    match end {
        RouteEnd::Signal { .. } => RouteEndKind::Signal,
        RouteEnd::Boundary { .. } => RouteEndKind::Boundary,
        RouteEnd::TrackEnd { .. } => RouteEndKind::TrackEnd,
        RouteEnd::CarStop { .. } => RouteEndKind::CarStop,
    }
}

fn route_end_with_kind(end: &RouteEnd, kind: RouteEndKind) -> RouteEnd {
    match kind {
        RouteEndKind::Signal => RouteEnd::Signal {
            signal_id: match end {
                RouteEnd::Signal { signal_id } => *signal_id,
                _ => 0,
            },
        },
        RouteEndKind::Boundary => RouteEnd::Boundary {
            boundary_id: match end {
                RouteEnd::Boundary { boundary_id } => *boundary_id,
                _ => 0,
            },
        },
        RouteEndKind::TrackEnd => RouteEnd::TrackEnd {
            node_id: match end {
                RouteEnd::TrackEnd { node_id } => *node_id,
                _ => 0,
            },
        },
        RouteEndKind::CarStop => RouteEnd::CarStop {
            name: match end {
                RouteEnd::CarStop { name } => name.clone(),
                _ => String::new(),
            },
        },
    }
}

fn route_end_ui(ui: &mut egui::Ui, end: &mut RouteEnd) {
    let mut kind = route_end_kind(end);
    ui.horizontal(|ui| {
        ui.label("end");
        egui::ComboBox::from_id_salt("route_end_kind")
            .selected_text(match kind {
                RouteEndKind::Signal => "Signal",
                RouteEndKind::Boundary => "Boundary",
                RouteEndKind::TrackEnd => "TrackEnd",
                RouteEndKind::CarStop => "CarStop",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut kind, RouteEndKind::Signal, "Signal");
                ui.selectable_value(&mut kind, RouteEndKind::Boundary, "Boundary");
                ui.selectable_value(&mut kind, RouteEndKind::TrackEnd, "TrackEnd");
                ui.selectable_value(&mut kind, RouteEndKind::CarStop, "CarStop");
            });
    });
    if kind != route_end_kind(end) {
        *end = route_end_with_kind(end, kind);
    }
    match end {
        RouteEnd::Signal { signal_id } => {
            ui.add(
                egui::DragValue::new(signal_id)
                    .prefix("end signal ")
                    .speed(1.0),
            );
        }
        RouteEnd::Boundary { boundary_id } => {
            ui.add(
                egui::DragValue::new(boundary_id)
                    .prefix("boundary ")
                    .speed(1.0),
            );
        }
        RouteEnd::TrackEnd { node_id } => {
            ui.add(egui::DragValue::new(node_id).prefix("node ").speed(1.0));
        }
        RouteEnd::CarStop { name } => {
            ui.horizontal(|ui| {
                ui.label("name");
                ui.text_edit_singleline(name);
            });
        }
    }
}

fn route_path_ok(yard: &stacad_types::station_yard::StationYard, path: &[u32]) -> bool {
    let mut prev_to = None;
    for edge_id in path {
        let Some(e) = yard.topology.edge(*edge_id) else {
            return false;
        };
        if let Some(prev) = prev_to {
            if prev != e.from_node && prev != e.to_node {
                return false;
            }
        }
        prev_to = Some(e.to_node);
    }
    true
}

fn format_ids(ids: &[u32]) -> String {
    ids.iter()
        .map(|id| id.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

fn parse_ids(text: &str) -> Vec<u32> {
    text.split(',')
        .filter_map(|s| s.trim().parse::<u32>().ok())
        .collect()
}

fn format_aspects(aspects: &[SignalAspect]) -> String {
    aspects
        .iter()
        .map(|a| match a {
            SignalAspect::G => "G".to_string(),
            SignalAspect::YG => "YG".to_string(),
            SignalAspect::Y => "Y".to_string(),
            SignalAspect::YY => "YY".to_string(),
            SignalAspect::R => "R".to_string(),
            SignalAspect::Other(s) => s.clone(),
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn parse_aspects(text: &str) -> Vec<SignalAspect> {
    text.split(',')
        .filter_map(|s| {
            let s = s.trim();
            if s.is_empty() {
                return None;
            }
            Some(match s {
                "G" => SignalAspect::G,
                "YG" => SignalAspect::YG,
                "Y" => SignalAspect::Y,
                "YY" => SignalAspect::YY,
                "R" => SignalAspect::R,
                other => SignalAspect::Other(other.to_string()),
            })
        })
        .collect()
}
