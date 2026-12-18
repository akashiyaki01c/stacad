use eframe::egui;
use stacad_types::alignment::AlignmentSegment;
use stacad_types::clearance;
use stacad_types::track_circuit::TrackCircuitSegment;

use crate::app::StacadApp;
use crate::domain::resolve;
use crate::model::selection::Selection;

pub fn show(ui: &mut egui::Ui, app: &mut StacadApp) {
    let (rect, response) =
        ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, egui::Color32::from_rgb(250, 250, 248));

    if app.needs_fit {
        if let Some((min_x, min_y, max_x, max_y)) = app
            .pending_fit
            .take()
            .or_else(|| resolve::compute_bounds(&app.document.project, &app.resolved))
        {
            app.viewport.fit_bounds(rect, min_x, min_y, max_x, max_y);
            app.needs_fit = false;
        }
    }

    // pan/zoom only when not dragging an object
    if response.dragged() && app.dragging.is_none() {
        app.viewport.pan_pixels(response.drag_delta());
    }
    if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y + i.raw_scroll_delta.y);
        if scroll.abs() > 0.0 {
            if let Some(pos) = response.hover_pos() {
                let factor = (1.0 + scroll as f64 * 0.002).clamp(0.8, 1.25);
                app.viewport.zoom_at(rect, pos, factor);
            }
        }
        if let Some(pos) = response.hover_pos() {
            app.mouse_world = Some(app.viewport.screen_to_world(rect, pos));
        }
    }

    // grid
    if app.display.show_grid {
        draw_grid(&painter, rect, app);
    }

    // edges (logical)
    if app.display.show_edges {
        if let Some(yard) = &app.document.project.yard {
            let selected_route_path: Vec<u32> = match app.selection {
                Some(Selection::Route { id }) => yard
                    .routes
                    .iter()
                    .find(|r| r.id == id)
                    .map(|r| r.path.clone())
                    .unwrap_or_default(),
                _ => Vec::new(),
            };
            for e in &yard.topology.edges {
                let p1 = app.resolved.node_positions.get(&e.from_node).copied();
                let p2 = app.resolved.node_positions.get(&e.to_node).copied();
                if let (Some(p1), Some(p2)) = (p1, p2) {
                    let a = app.viewport.world_point_to_screen(rect, p1);
                    let b = app.viewport.world_point_to_screen(rect, p2);
                    let in_route = selected_route_path.contains(&e.id);
                    let color = if in_route {
                        egui::Color32::from_rgb(0, 160, 220)
                    } else if e.alignment_id.is_some() {
                        egui::Color32::from_gray(180)
                    } else {
                        egui::Color32::from_rgb(120, 120, 120)
                    };
                    let width = if app.selection == Some(Selection::Edge { id: e.id }) {
                        3.0_f32
                    } else if in_route {
                        3.0_f32
                    } else {
                        1.0_f32
                    };
                    painter.line_segment([a, b], egui::Stroke::new(width, color));
                }
            }
        }
    }

    // alignments
    if app.display.show_alignments {
        for (i, (id, built)) in app.resolved.built_alignments.iter().enumerate() {
            let color = palette(i);
            if let Ok(built) = built {
                for seg in &built.segments {
                    let pts = sample_segment_points(built, seg);
                    let screen: Vec<egui::Pos2> = pts
                        .iter()
                        .map(|p| app.viewport.world_point_to_screen(rect, *p))
                        .collect();
                    if screen.len() >= 2 {
                        let stroke = if app.selection == Some(Selection::Alignment { id: *id }) {
                            3.0_f32
                        } else {
                            2.0_f32
                        };
                        painter.add(egui::Shape::line(screen, egui::Stroke::new(stroke, color)));
                    }
                }
            }
        }
    }

    // connect tool pending point
    if let Some(p) = app.pending_connect_from {
        let (x, y) = match p {
            crate::app::EndpointPick::Node(id) => app
                .resolved
                .node_positions
                .get(&id)
                .copied()
                .map(crate::domain::resolve::point_xy)
                .unwrap_or((app.viewport.center_x_m, app.viewport.center_y_m)),
            crate::app::EndpointPick::NewPoint { x_m, y_m } => (x_m, y_m),
        };
        let pos = app.viewport.world_to_screen(rect, x, y);
        painter.circle_stroke(
            pos,
            6.0,
            egui::Stroke::new(2.0, egui::Color32::from_rgb(200, 0, 120)),
        );
        painter.line_segment(
            [pos + egui::vec2(-8.0, 0.0), pos + egui::vec2(8.0, 0.0)],
            egui::Stroke::new(1.5, egui::Color32::from_rgb(200, 0, 120)),
        );
        painter.line_segment(
            [pos + egui::vec2(0.0, -8.0), pos + egui::vec2(0.0, 8.0)],
            egui::Stroke::new(1.5, egui::Color32::from_rgb(200, 0, 120)),
        );
    }

    // track circuits
    if app.display.show_track_circuits {
        if let Some(yard) = &app.document.project.yard {
            if yard.track_circuits.is_empty() {
                painter.text(
                    rect.min + egui::vec2(8.0, 8.0),
                    egui::Align2::LEFT_TOP,
                    "軌道回路なし: ツールバー「軌道回路」で Edge をクリックして追加",
                    egui::FontId::proportional(12.0),
                    egui::Color32::from_rgb(130, 130, 130),
                );
            }
            for tc in &yard.track_circuits {
                let selected = app.selection == Some(Selection::TrackCircuit { id: tc.id });
                let color = if selected {
                    egui::Color32::from_rgba_unmultiplied(255, 140, 0, 120)
                } else {
                    egui::Color32::from_rgba_unmultiplied(80, 160, 255, 70)
                };
                let boundary_color = if selected {
                    egui::Color32::from_rgb(180, 70, 0)
                } else {
                    egui::Color32::from_rgb(30, 90, 170)
                };

                let drawings: Vec<_> = tc
                    .ranges
                    .iter()
                    .filter_map(|seg| tc_segment_drawing(app, yard, tc.id, seg))
                    .collect();

                for d in &drawings {
                    let screen: Vec<_> = d
                        .points
                        .iter()
                        .map(|p| app.viewport.world_point_to_screen(rect, *p))
                        .collect();
                    if screen.len() >= 2 {
                        painter.add(egui::Shape::line(screen, egui::Stroke::new(6.0, color)));
                    }
                }

                // 軌道回路の境界: 複数 range が繋がる内部境界は描画しない。
                // 同一座標に端点が集まっているものは回路の内部接続とみなす。
                let mut boundaries: Vec<(
                    stacad_types::point::Point2,
                    stacad_types::point::Point2,
                    String,
                )> = Vec::new();
                for d in &drawings {
                    let n = d.points.len();
                    if n == 0 {
                        continue;
                    }
                    let (start, start_next) = (d.points[0], d.points[1.min(n - 1)]);
                    let (end, end_prev) = (d.points[n - 1], d.points[(n - 2).max(0)]);
                    boundaries.push((start, start_next, d.start_label.clone()));
                    boundaries.push((end, end_prev, d.end_label.clone()));
                }
                for (i, (point, neighbor, label)) in boundaries.iter().enumerate() {
                    if is_internal_boundary(*point, &boundaries, i) {
                        continue;
                    }
                    let p = app.viewport.world_point_to_screen(rect, *point);
                    let dir =
                        (app.viewport.world_point_to_screen(rect, *neighbor) - p).normalized();
                    let normal = if dir.length_sq() > 1e-6 {
                        egui::vec2(-dir.y, dir.x)
                    } else {
                        egui::vec2(0.0, 1.0)
                    };
                    painter.line_segment(
                        [p - normal * 9.0, p + normal * 9.0],
                        egui::Stroke::new(3.0, boundary_color),
                    );
                    painter.circle_filled(p, 3.5, boundary_color);
                    if app.display.show_labels {
                        painter.text(
                            p + normal * 12.0,
                            egui::Align2::CENTER_CENTER,
                            label.clone(),
                            egui::FontId::proportional(11.0),
                            boundary_color,
                        );
                    }
                }
            }
        }
    }

    // turnouts
    let clearance_marks = app
        .document
        .project
        .yard
        .as_ref()
        .map(|yard| clearance::clearance_marks(yard, clearance::VEHICLE_HALF_WIDTH_M))
        .unwrap_or_default();
    if app.display.show_turnouts {
        for (id, g) in &app.resolved.turnout_geometries {
            let selected = app.selection == Some(Selection::Turnout { id: *id });
            let color = egui::Color32::from_rgb(230, 120, 30);
            let w = if selected { 3.0_f32 } else { 2.0_f32 };
            let mut reverse_pts = Vec::new();
            for i in 0..=24 {
                reverse_pts.push(
                    app.viewport
                        .world_point_to_screen(rect, g.reverse_point_at(i as f64 / 24.0)),
                );
            }
            painter.add(egui::Shape::line(reverse_pts, egui::Stroke::new(w, color)));
            if g.normal_angle_rad.abs() <= 1e-12 {
                painter.line_segment(
                    [
                        app.viewport.world_point_to_screen(rect, g.common),
                        app.viewport.world_point_to_screen(rect, g.normal),
                    ],
                    egui::Stroke::new(w, color),
                );
            } else {
                let mut normal_pts = Vec::new();
                for i in 0..=24 {
                    normal_pts.push(
                        app.viewport
                            .world_point_to_screen(rect, g.normal_point_at(i as f64 / 24.0)),
                    );
                }
                painter.add(egui::Shape::line(normal_pts, egui::Stroke::new(w, color)));
            }
            for p in [g.common, g.normal, g.reverse] {
                painter.circle_filled(app.viewport.world_point_to_screen(rect, p), 3.0, color);
            }
        }

        // 車両限界位置: 分岐器内部ではなく、分岐器から伸びる Edge 側に表示する
        let c = egui::Color32::from_rgb(180, 0, 180);
        for mark in &clearance_marks {
            let pos = app.viewport.world_point_to_screen(rect, mark.point);
            painter.circle_stroke(pos, 5.0, egui::Stroke::new(2.0, c));
            painter.line_segment(
                [pos + egui::vec2(-4.0, -4.0), pos + egui::vec2(4.0, 4.0)],
                egui::Stroke::new(1.5, c),
            );
            painter.line_segment(
                [pos + egui::vec2(-4.0, 4.0), pos + egui::vec2(4.0, -4.0)],
                egui::Stroke::new(1.5, c),
            );
            if app.display.show_labels {
                let edge = match mark.edge_id {
                    Some(id) => format!(" E{id}"),
                    None => String::new(),
                };
                painter.text(
                    pos + egui::vec2(6.0, -6.0),
                    egui::Align2::LEFT_BOTTOM,
                    format!("CL{}{}", mark.turnout_id, edge),
                    egui::FontId::proportional(10.0),
                    c,
                );
            }
        }
    }

    // nodes
    if app.display.show_nodes {
        let node_positions: Vec<(u32, stacad_types::point::Point2)> = app
            .resolved
            .node_positions
            .iter()
            .map(|(id, p)| (*id, *p))
            .collect();
        for (id, p) in node_positions {
            let pos = app.viewport.world_point_to_screen(rect, p);
            let selected = app.selection == Some(Selection::Node { id });
            painter.circle_filled(
                pos,
                if selected { 4.5_f32 } else { 3.0_f32 },
                egui::Color32::from_rgb(60, 60, 60),
            );
            if app.display.show_labels {
                painter.text(
                    pos + egui::vec2(4.0, -4.0),
                    egui::Align2::LEFT_BOTTOM,
                    format!("N{id}"),
                    egui::FontId::proportional(10.0),
                    egui::Color32::DARK_GRAY,
                );
            }
        }
    }

    // signals
    if app.display.show_signals {
        let signal_positions: Vec<(u32, stacad_types::point::Point2)> = app
            .resolved
            .signal_positions
            .iter()
            .filter_map(|(id, p)| p.map(|p| (*id, p)))
            .collect();
        for (id, p) in signal_positions {
            let pos = app.viewport.world_point_to_screen(rect, p);
            let selected = app.selection == Some(Selection::Signal { id });
            painter.circle_stroke(
                pos,
                5.0,
                egui::Stroke::new(
                    if selected { 2.5_f32 } else { 1.5_f32 },
                    egui::Color32::from_rgb(180, 0, 0),
                ),
            );
            painter.line_segment(
                [pos + egui::vec2(-4.0, 0.0), pos + egui::vec2(4.0, 0.0)],
                egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(180, 0, 0)),
            );
            if app.display.show_labels {
                painter.text(
                    pos + egui::vec2(5.0, -5.0),
                    egui::Align2::LEFT_BOTTOM,
                    format!("S{id}"),
                    egui::FontId::proportional(10.0),
                    egui::Color32::from_rgb(150, 0, 0),
                );
            }
        }
    }

    // alignment points / labels
    if app.display.show_alignments {
        let alignments = if let Some(yard) = &app.document.project.yard {
            yard.alignments.clone()
        } else {
            app.document.project.alignments.clone()
        };
        for (idx, a) in alignments.iter().enumerate() {
            let color = palette(idx);
            for p in &a.points {
                let pos = app.viewport.world_to_screen(rect, p.x_m, p.y_m);
                let selected = app.selection
                    == Some(Selection::AlignmentPoint {
                        alignment_id: a.id,
                        point_id: p.id,
                    });
                painter.circle_filled(pos, if selected { 4.5_f32 } else { 3.0_f32 }, color);
                if app.display.show_labels {
                    painter.text(
                        pos + egui::vec2(4.0, 4.0),
                        egui::Align2::LEFT_TOP,
                        format!("IP{} ({:.1},{:.1})", p.id, p.x_m, p.y_m),
                        egui::FontId::proportional(10.0),
                        color,
                    );
                }
            }
            // START/END and curve markers from built
            if let Some(Ok(built)) = app
                .resolved
                .built_alignments
                .iter()
                .find(|(id, _)| *id == a.id)
                .map(|(_, b)| b)
            {
                if let (Some(first), Some(last)) = (built.segments.first(), built.segments.last()) {
                    let spts = sample_segment_points(built, first);
                    let epts = sample_segment_points(built, last);
                    if let (Some(sp), Some(ep)) = (spts.first(), epts.last()) {
                        for (label, p) in [("START", *sp), ("END", *ep)] {
                            let pos = app.viewport.world_point_to_screen(rect, p);
                            painter.circle_stroke(pos, 3.5_f32, egui::Stroke::new(1.5_f32, color));
                            if app.display.show_labels {
                                painter.text(
                                    pos + egui::vec2(4.0, -6.0),
                                    egui::Align2::LEFT_BOTTOM,
                                    label,
                                    egui::FontId::proportional(10.0),
                                    color,
                                );
                            }
                        }
                    }
                }

                // BCC/ECC (円曲線) / BTC/BCC/ECC/ETC (緩和曲線) - exportの表記に合わせる
                for seg in &built.segments {
                    match seg {
                        AlignmentSegment::Arc { ip_id, bc, ec, .. } => {
                            for (label, p, c) in [
                                ("BCC", *bc, egui::Color32::from_rgb(0, 0, 200)),
                                ("ECC", *ec, egui::Color32::from_rgb(0, 0, 200)),
                            ] {
                                let pos = app.viewport.world_point_to_screen(rect, p);
                                painter.circle_filled(pos, 2.5_f32, c);
                                if app.display.show_labels {
                                    painter.text(
                                        pos + egui::vec2(3.0, -3.0),
                                        egui::Align2::LEFT_BOTTOM,
                                        format!("{label}{ip_id}"),
                                        egui::FontId::proportional(9.0),
                                        c,
                                    );
                                }
                            }
                        }
                        AlignmentSegment::Transition(t) => {
                            let (s_name, e_name) = if t.decreasing {
                                // 円弧側 -> 直線側 (出口緩和曲線): ECC -> ETC
                                ("ECC", "ETC")
                            } else {
                                // 直線側 -> 円弧側 (入口緩和曲線): BTC -> BCC
                                ("BTC", "BCC")
                            };
                            let c = egui::Color32::from_rgb(0, 140, 120);
                            let s_pos = app.viewport.world_point_to_screen(rect, t.start);
                            let e_pos = app.viewport.world_point_to_screen(rect, t.end);
                            painter.circle_filled(s_pos, 2.5_f32, c);
                            painter.circle_filled(e_pos, 2.5_f32, c);
                            if app.display.show_labels {
                                painter.text(
                                    s_pos + egui::vec2(3.0, -3.0),
                                    egui::Align2::LEFT_BOTTOM,
                                    format!("{s_name}{}", t.ip_id),
                                    egui::FontId::proportional(9.0),
                                    c,
                                );
                                painter.text(
                                    e_pos + egui::vec2(3.0, 3.0),
                                    egui::Align2::LEFT_TOP,
                                    format!("{e_name}{}", t.ip_id),
                                    egui::FontId::proportional(9.0),
                                    c,
                                );
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    // interactions
    if response.drag_started() {
        if let Some(pointer) = response.interact_pointer_pos() {
            if let Some(sel) = hit_test(app, rect, pointer) {
                app.selection = Some(sel);
                if matches!(
                    sel,
                    Selection::AlignmentPoint { .. }
                        | Selection::Node { .. }
                        | Selection::Turnout { .. }
                ) {
                    app.dragging = Some(sel);
                }
            }
        }
    }
    if response.dragged() {
        if let (Some(pointer), Some(sel)) = (response.interact_pointer_pos(), app.dragging) {
            let (x, y) = app.viewport.screen_to_world(rect, pointer);
            let (x, y) = (app.snap(x), app.snap(y));
            match sel {
                Selection::AlignmentPoint {
                    alignment_id,
                    point_id,
                } => {
                    app.apply_edit(crate::domain::edit::EditCommand::MovePoint {
                        alignment_id,
                        point_id,
                        x_m: x,
                        y_m: y,
                    });
                }
                Selection::Node { id } => {
                    app.move_node_or_turnout(id, x, y);
                }
                Selection::Turnout { id } => {
                    app.apply_edit(crate::domain::edit::EditCommand::MoveTurnout {
                        id,
                        x_m: x,
                        y_m: y,
                    });
                }
                _ => {}
            }
        }
    }
    if response.drag_stopped() && app.dragging.take().is_some() {
        app.document.dirty = true;
        app.run_validation();
        app.status = Some("要素を移動しました".to_string());
    }
    if response.clicked() {
        if let Some(pointer) = response.interact_pointer_pos() {
            let (wx, wy) = app.viewport.screen_to_world(rect, pointer);
            let (wx, wy) = (app.snap(wx), app.snap(wy));
            let hit = hit_test(app, rect, pointer);
            match app.tool {
                crate::model::display::ToolMode::PlaceTurnout => {
                    if let Some(sel @ Selection::Turnout { .. }) = hit {
                        app.selection = Some(sel);
                    } else {
                        app.place_turnout_at(wx, wy);
                    }
                    return;
                }
                crate::model::display::ToolMode::PlaceSignal => {
                    if let Some(Selection::Edge { id }) = hit {
                        app.place_signal_on_edge(id, wx, wy);
                    } else if let Some(sel) = hit {
                        app.selection = Some(sel);
                        app.status = Some(
                            "信号配置: 線路(Edge)をクリックしてください（既存要素を選択しました）"
                                .to_string(),
                        );
                    } else {
                        app.status = Some("信号配置: 線路(Edge)をクリックしてください".to_string());
                    }
                    return;
                }
                crate::model::display::ToolMode::PlaceTrackCircuit => {
                    if let Some(Selection::Edge { id }) = hit {
                        app.place_track_circuit_on_edge(id);
                    } else if let Some(sel) = hit {
                        app.selection = Some(sel);
                        app.status = Some("軌道回路配置: 線路(Edge)をクリックしてください（既存要素を選択しました）".to_string());
                    } else {
                        app.status =
                            Some("軌道回路配置: 線路(Edge)をクリックしてください".to_string());
                    }
                    return;
                }
                crate::model::display::ToolMode::ConnectTrack => {
                    app.handle_connect_click(hit, wx, wy);
                    return;
                }
                crate::model::display::ToolMode::RouteEdit => {
                    if let (
                        Some(Selection::Route { id: route_id }),
                        Some(Selection::Edge { id: edge_id }),
                    ) = (app.selection, hit)
                    {
                        app.append_edge_to_route(route_id, edge_id);
                        return;
                    }
                    if let Some(sel) = hit {
                        app.selection = Some(sel);
                    }
                    return;
                }
                crate::model::display::ToolMode::Select => {}
            }
            if let Some(sel) = hit {
                app.selection = Some(sel);
            }
        }
    }
}

fn hit_test(app: &StacadApp, rect: egui::Rect, pointer: egui::Pos2) -> Option<Selection> {
    let mut best: Option<(f32, Selection)> = None;
    let mut consider = |dist: f32, sel: Selection, max: f32| {
        if dist <= max {
            if best.map(|(d, _)| dist < d).unwrap_or(true) {
                best = Some((dist, sel));
            }
        }
    };

    let alignments = if let Some(yard) = &app.document.project.yard {
        &yard.alignments
    } else {
        &app.document.project.alignments
    };
    for a in alignments {
        for p in &a.points {
            let pos = app.viewport.world_to_screen(rect, p.x_m, p.y_m);
            consider(
                pos.distance(pointer),
                Selection::AlignmentPoint {
                    alignment_id: a.id,
                    point_id: p.id,
                },
                8.0,
            );
        }
    }
    if app.display.show_nodes {
        for (id, p) in &app.resolved.node_positions {
            let pos = app.viewport.world_point_to_screen(rect, *p);
            consider(pos.distance(pointer), Selection::Node { id: *id }, 8.0);
        }
    }
    if let Some(yard) = &app.document.project.yard {
        if app.display.show_turnouts {
            for t in &yard.turnouts {
                let pos = app.viewport.world_point_to_screen(rect, t.position);
                consider(pos.distance(pointer), Selection::Turnout { id: t.id }, 10.0);
            }
        }
        if app.display.show_signals {
            for s in &yard.signals {
                if let Some(Some(p)) = app.resolved.signal_positions.get(&s.id) {
                    let pos = app.viewport.world_point_to_screen(rect, *p);
                    consider(pos.distance(pointer), Selection::Signal { id: s.id }, 8.0);
                }
            }
        }
        if app.display.show_edges {
            for e in &yard.topology.edges {
                let p1 = app.resolved.node_positions.get(&e.from_node).copied();
                let p2 = app.resolved.node_positions.get(&e.to_node).copied();
                if let (Some(p1), Some(p2)) = (p1, p2) {
                    let a = app.viewport.world_point_to_screen(rect, p1);
                    let b = app.viewport.world_point_to_screen(rect, p2);
                    let dist = distance_to_segment(pointer, a, b);
                    consider(dist, Selection::Edge { id: e.id }, 6.0);
                }
            }
        }
        if app.display.show_track_circuits {
            for tc in &yard.track_circuits {
                for segment in &tc.ranges {
                    let Some(d) = tc_segment_drawing(app, yard, tc.id, segment) else {
                        continue;
                    };
                    for pair in d.points.windows(2) {
                        let a = app.viewport.world_point_to_screen(rect, pair[0]);
                        let b = app.viewport.world_point_to_screen(rect, pair[1]);
                        let dist = distance_to_segment(pointer, a, b);
                        consider(dist, Selection::TrackCircuit { id: tc.id }, 7.0);
                    }
                }
            }
        }
    }
    best.map(|(_, s)| s)
}

fn distance_to_segment(p: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
    let ab = b - a;
    let ap = p - a;
    let ab_len2 = ab.x * ab.x + ab.y * ab.y;
    if ab_len2 <= f32::EPSILON {
        return ap.length();
    }
    let t = ((ap.x * ab.x + ap.y * ab.y) / ab_len2).clamp(0.0, 1.0);
    let proj = a + ab * t;
    (p - proj).length()
}

fn draw_grid(painter: &egui::Painter, rect: egui::Rect, app: &StacadApp) {
    let (min_x, min_y) = app.viewport.screen_to_world(rect, rect.left_bottom());
    let (max_x, max_y) = app.viewport.screen_to_world(rect, rect.right_top());
    let grid = app.display.grid_m.max(0.1);
    let start_x = (min_x / grid).floor() * grid;
    let start_y = (min_y / grid).floor() * grid;
    let mut x = start_x;
    while x <= max_x {
        let p1 = app.viewport.world_to_screen(rect, x, min_y);
        let p2 = app.viewport.world_to_screen(rect, x, max_y);
        painter.line_segment(
            [p1, p2],
            egui::Stroke::new(1.0_f32, egui::Color32::from_gray(230)),
        );
        x += grid;
    }
    let mut y = start_y;
    while y <= max_y {
        let p1 = app.viewport.world_to_screen(rect, min_x, y);
        let p2 = app.viewport.world_to_screen(rect, max_x, y);
        painter.line_segment(
            [p1, p2],
            egui::Stroke::new(1.0_f32, egui::Color32::from_gray(230)),
        );
        y += grid;
    }
}

fn sample_segment_points(
    built: &stacad_types::alignment::BuiltAlignment,
    seg: &AlignmentSegment,
) -> Vec<stacad_types::point::Point2> {
    let steps = match seg {
        AlignmentSegment::Line { .. } => 1usize,
        AlignmentSegment::Arc {
            delta_angle_rad, ..
        } => {
            ((delta_angle_rad.abs() / (std::f64::consts::PI / 36.0)).ceil() as usize).clamp(2, 360)
        }
        AlignmentSegment::Transition(t) => {
            let angle = t.length_m * t.length_m / (2.0 * t.a_squared_m2);
            ((angle / (std::f64::consts::PI / 36.0)).ceil() as usize).clamp(2, 360)
        }
    };
    let a = seg.start_kp_m();
    let b = seg.end_kp_m();
    (0..=steps)
        .filter_map(|i| built.point_at(a + (b - a) * (i as f64 / steps as f64)).ok())
        .collect()
}

struct TcSegmentDrawing {
    points: Vec<stacad_types::point::Point2>,
    start_label: String,
    end_label: String,
}

/// 軌道回路の1区間（Edge または分岐器）を描画用の点列に変換する。
fn tc_segment_drawing(
    app: &StacadApp,
    yard: &stacad_types::station_yard::StationYard,
    tc_id: u32,
    segment: &TrackCircuitSegment,
) -> Option<TcSegmentDrawing> {
    match segment {
        TrackCircuitSegment::Edge(r) => {
            let points = edge_range_polyline(app, yard, r.edge_id, r.from_m, r.to_m, 48)?;
            Some(TcSegmentDrawing {
                start_label: format!("TC{}:{:.0}m", tc_id, r.from_m),
                end_label: format!("TC{}:{:.0}m", tc_id, r.to_m),
                points,
            })
        }
        TrackCircuitSegment::Turnout(r) => {
            let turnout = yard.turnouts.iter().find(|t| t.id == r.turnout_id)?;
            let geometry = app
                .resolved
                .turnout_geometries
                .iter()
                .find(|(id, _)| *id == r.turnout_id)
                .map(|(_, g)| g)?;
            use stacad_types::track_circuit::TurnoutPortSide;
            let port_point = |side: TurnoutPortSide| -> Option<stacad_types::point::Point2> {
                let node_id = turnout.ports.as_ref().map(|p| match side {
                    TurnoutPortSide::Common => p.common,
                    TurnoutPortSide::Normal => p.normal,
                    TurnoutPortSide::Reverse => p.reverse,
                })?;
                app.resolved
                    .node_positions
                    .get(&node_id)
                    .copied()
                    .or_else(|| yard.resolved_node_position(node_id))
            };
            let start = port_point(r.from_port)?;
            let end = port_point(r.to_port)?;
            let sample =
                |side: TurnoutPortSide, reverse: bool| -> Vec<stacad_types::point::Point2> {
                    let at = |t: f64| match side {
                        TurnoutPortSide::Common => geometry.common,
                        TurnoutPortSide::Normal => geometry.normal_point_at(t),
                        TurnoutPortSide::Reverse => geometry.reverse_point_at(t),
                    };
                    (0..=16)
                        .map(|i| {
                            let t = i as f64 / 16.0;
                            at(if reverse { 1.0 - t } else { t })
                        })
                        .collect()
                };
            let mut points = match (r.from_port, r.to_port) {
                (TurnoutPortSide::Common, TurnoutPortSide::Normal) => {
                    sample(TurnoutPortSide::Normal, false)
                }
                (TurnoutPortSide::Normal, TurnoutPortSide::Common) => {
                    sample(TurnoutPortSide::Normal, true)
                }
                (TurnoutPortSide::Common, TurnoutPortSide::Reverse) => {
                    sample(TurnoutPortSide::Reverse, false)
                }
                (TurnoutPortSide::Reverse, TurnoutPortSide::Common) => {
                    sample(TurnoutPortSide::Reverse, true)
                }
                (TurnoutPortSide::Normal, TurnoutPortSide::Reverse) => {
                    let mut p = sample(TurnoutPortSide::Normal, true);
                    p.extend(sample(TurnoutPortSide::Reverse, false));
                    p
                }
                (TurnoutPortSide::Reverse, TurnoutPortSide::Normal) => {
                    let mut p = sample(TurnoutPortSide::Reverse, true);
                    p.extend(sample(TurnoutPortSide::Normal, false));
                    p
                }
                _ => vec![start, end],
            };
            if points.is_empty() {
                points = vec![start, end];
            }
            Some(TcSegmentDrawing {
                points,
                start_label: format!("TC{}:{:?}", tc_id, r.from_port),
                end_label: format!("TC{}:{:?}", tc_id, r.to_port),
            })
        }
    }
}

fn edge_range_points(
    app: &StacadApp,
    yard: &stacad_types::station_yard::StationYard,
    edge_id: u32,
    from_m: f64,
    to_m: f64,
) -> Option<(stacad_types::point::Point2, stacad_types::point::Point2)> {
    let edge = yard.topology.edge(edge_id)?;
    Some((
        edge_range_point_at(app, yard, edge, from_m)?,
        edge_range_point_at(app, yard, edge, to_m)?,
    ))
}

fn edge_range_point_at(
    app: &StacadApp,
    yard: &stacad_types::station_yard::StationYard,
    edge: &stacad_types::topology::Edge,
    offset_m: f64,
) -> Option<stacad_types::point::Point2> {
    if let Some(alignment_id) = edge.alignment_id {
        let built = app
            .resolved
            .built_alignments
            .iter()
            .find(|(id, _)| *id == alignment_id)?
            .1
            .as_ref()
            .ok()?;
        // Edge の kp は絶対距離程、BuiltAlignment は線形の start_kp_m 基準。
        return built
            .point_at(built_kp_for_offset(edge, built, offset_m))
            .ok();
    }
    let p1 = *app.resolved.node_positions.get(&edge.from_node)?;
    let p2 = *app.resolved.node_positions.get(&edge.to_node)?;
    let len = edge.length_m();
    if len <= 0.0 {
        return Some(p1);
    }
    Some(p1 + (p2 - p1) * (offset_m / len))
}

fn edge_range_polyline(
    app: &StacadApp,
    yard: &stacad_types::station_yard::StationYard,
    edge_id: u32,
    from_m: f64,
    to_m: f64,
    steps: usize,
) -> Option<Vec<stacad_types::point::Point2>> {
    let edge = yard.topology.edge(edge_id)?;
    (0..=steps)
        .map(|i| {
            let t = i as f64 / steps as f64;
            edge_range_point_at(app, yard, edge, from_m + (to_m - from_m) * t)
        })
        .collect()
}

/// 同じ軌道回路内の別区間と端点が一致していれば、そこは内部接続なので境界ではない。
fn is_internal_boundary(
    point: stacad_types::point::Point2,
    boundaries: &[(
        stacad_types::point::Point2,
        stacad_types::point::Point2,
        String,
    )],
    index: usize,
) -> bool {
    boundaries
        .iter()
        .enumerate()
        // 端点データに cm オーダーの隙間があっても内部接続として扱う
        .any(|(i, (other, _, _))| i != index && distance_sq_m(point, *other) < 0.5 * 0.5)
}

fn distance_sq_m(a: stacad_types::point::Point2, b: stacad_types::point::Point2) -> f64 {
    use uom::si::length::meter;
    let (ax, ay) = (a.x.get::<meter>(), a.y.get::<meter>());
    let (bx, by) = (b.x.get::<meter>(), b.y.get::<meter>());
    (ax - bx).powi(2) + (ay - by).powi(2)
}

/// Edge 始点からの距離 [m] を、線形上の kp に変換する。
/// `start_kp_m > end_kp_m` の Edge（距離程が減少する向き）にも対応する。
fn built_kp_for_offset(
    edge: &stacad_types::topology::Edge,
    built: &stacad_types::alignment::BuiltAlignment,
    offset_m: f64,
) -> f64 {
    let span = (edge.end_kp_m - edge.start_kp_m).abs();
    let u = if span <= 1e-9 { 0.0 } else { offset_m / span };
    let (from_kp, to_kp) = if edge.start_kp_m <= edge.end_kp_m {
        (built.start_kp_m(), built.end_kp_m())
    } else {
        (built.end_kp_m(), built.start_kp_m())
    };
    from_kp + (to_kp - from_kp) * u
}

fn palette(i: usize) -> egui::Color32 {
    const COLORS: &[(u8, u8, u8)] = &[
        (0, 0, 0),
        (0, 87, 184),
        (198, 40, 40),
        (46, 125, 50),
        (106, 27, 154),
        (239, 108, 0),
    ];
    let (r, g, b) = COLORS[i % COLORS.len()];
    egui::Color32::from_rgb(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::built_kp_for_offset;
    use stacad_types::alignment::{AlignmentSegment, BuiltAlignment};
    use stacad_types::point::Point2;
    use stacad_types::topology::Edge;
    use uom::si::f64::Length;
    use uom::si::length::meter;

    fn p(x: f64, y: f64) -> Point2 {
        Point2::new(Length::new::<meter>(x), Length::new::<meter>(y))
    }

    fn built() -> BuiltAlignment {
        BuiltAlignment {
            alignment_id: 17,
            segments: vec![AlignmentSegment::Line {
                start: p(120.0, 8.0),
                end: p(200.0, 8.0),
                start_kp_m: 0.0,
                end_kp_m: 80.0,
            }],
            total_length_m: 80.0,
        }
    }

    #[test]
    fn track_circuit_offset_maps_to_built_kp_even_when_edge_kp_decreases() {
        let edge = Edge {
            id: 20,
            name: None,
            from_node: 24,
            to_node: 40,
            alignment_id: Some(17),
            start_kp_m: 86.68924562871504,
            end_kp_m: 6.689245628715042,
            length_m: Some(80.0),
        };
        let b = built();
        assert!((built_kp_for_offset(&edge, &b, 0.0) - 80.0).abs() < 1e-9);
        assert!((built_kp_for_offset(&edge, &b, 40.0) - 40.0).abs() < 1e-9);
        assert!((built_kp_for_offset(&edge, &b, 80.0) - 0.0).abs() < 1e-9);
    }
}
