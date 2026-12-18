use stacad_types::alignment::{Alignment, AlignmentPoint};
use stacad_types::point::Point2;
use stacad_types::route::{Route, RouteConflict, RouteEnd};
use stacad_types::signal::Signal;
use stacad_types::station_yard::StationYard;
use stacad_types::topology::{Edge, Node, Port, PortOwnerKind};
use stacad_types::track_circuit::TrackCircuit;
use stacad_types::turnout::Turnout;
use uom::si::f64::Length;
use uom::si::length::meter;

use crate::model::project::ProjectDocument;

#[derive(Clone, Debug)]
pub enum EditCommand {
    AddAlignment {
        id: u32,
    },
    RemoveAlignment {
        id: u32,
    },
    SetAlignmentId {
        id: u32,
        alignment_id: u32,
    },
    SetAlignmentName {
        id: u32,
        name: Option<String>,
    },
    SetAlignmentStartKp {
        id: u32,
        start_kp_m: f64,
    },
    AddPoint {
        alignment_id: u32,
        point: AlignmentPoint,
    },
    RemovePoint {
        alignment_id: u32,
        point_id: u32,
    },
    MovePoint {
        alignment_id: u32,
        point_id: u32,
        x_m: f64,
        y_m: f64,
    },
    SetPoint {
        alignment_id: u32,
        point_id: u32,
        point: AlignmentPoint,
    },

    AddNode(Node),
    RemoveNode {
        id: u32,
    },
    MoveNode {
        id: u32,
        x_m: f64,
        y_m: f64,
    },
    SetNode {
        id: u32,
        node: Node,
    },

    AddEdge(Edge),
    RemoveEdge {
        id: u32,
    },
    SetEdge {
        id: u32,
        edge: Edge,
    },

    AddTurnout(Turnout),
    RemoveTurnout {
        id: u32,
    },
    MoveTurnout {
        id: u32,
        x_m: f64,
        y_m: f64,
    },
    SetTurnout {
        id: u32,
        turnout: Turnout,
    },

    AddTrackCircuit(TrackCircuit),
    RemoveTrackCircuit {
        id: u32,
    },
    SetTrackCircuit {
        id: u32,
        tc: TrackCircuit,
    },

    AddSignal(Signal),
    RemoveSignal {
        id: u32,
    },
    SetSignal {
        id: u32,
        signal: Signal,
    },

    AddRoute(Route),
    RemoveRoute {
        id: u32,
    },
    SetRoute {
        id: u32,
        route: Route,
    },

    /// 選択Edgeを起点に、接続（分岐器ポート接続を含む）へLRS距離程を伝播する。
    ApplyLrsChainage {
        anchor_edge_id: u32,
        anchor_at_from_node: bool,
        start_s_m: f64,
    },

    AddPort(Port),
    RemovePort {
        id: u32,
    },
    SetPort {
        id: u32,
        port: Port,
    },
}

pub fn apply(doc: &mut ProjectDocument, cmd: EditCommand) -> Result<(), String> {
    match cmd {
        EditCommand::AddAlignment { id } => {
            if alignments_mut(doc).iter().any(|a| a.id == id) {
                return Err(format!("alignment id {id} already exists"));
            }
            let a = Alignment {
                id,
                name: Some(format!("Alignment {id}")),
                start_kp_m: 0.0,
                points: Vec::new(),
            };
            alignments_mut(doc).push(a);
        }
        EditCommand::RemoveAlignment { id } => {
            alignments_mut(doc).retain(|a| a.id != id);
            if let Some(yard) = doc.project.yard.as_mut() {
                for e in &mut yard.topology.edges {
                    if e.alignment_id == Some(id) {
                        e.alignment_id = None;
                    }
                }
            }
        }
        EditCommand::SetAlignmentId { id, alignment_id } => {
            if id != alignment_id && alignments_mut(doc).iter().any(|a| a.id == alignment_id) {
                return Err(format!("alignment id {alignment_id} already exists"));
            }
            {
                let a = alignment_mut(doc, id)?;
                a.id = alignment_id;
            }
            if id != alignment_id {
                rename_alignment_refs(doc, id, alignment_id);
            }
        }
        EditCommand::SetAlignmentName { id, name } => {
            alignment_mut(doc, id)?.name = name;
        }
        EditCommand::SetAlignmentStartKp { id, start_kp_m } => {
            alignment_mut(doc, id)?.start_kp_m = start_kp_m;
        }
        EditCommand::AddPoint {
            alignment_id,
            point,
        } => {
            let a = alignment_mut(doc, alignment_id)?;
            if a.points.iter().any(|p| p.id == point.id) {
                return Err(format!("point id {} already exists", point.id));
            }
            a.points.push(point);
        }
        EditCommand::RemovePoint {
            alignment_id,
            point_id,
        } => {
            let a = alignment_mut(doc, alignment_id)?;
            a.points.retain(|p| p.id != point_id);
        }
        EditCommand::MovePoint {
            alignment_id,
            point_id,
            x_m,
            y_m,
        } => {
            let p = point_mut(doc, alignment_id, point_id)?;
            p.x_m = x_m;
            p.y_m = y_m;
        }
        EditCommand::SetPoint {
            alignment_id,
            point_id,
            point,
        } => {
            let a = alignment_mut(doc, alignment_id)?;
            if point.id != point_id && a.points.iter().any(|p| p.id == point.id) {
                return Err(format!("point id {} already exists", point.id));
            }
            let p = a
                .points
                .iter_mut()
                .find(|p| p.id == point_id)
                .ok_or_else(|| format!("point {point_id} not found"))?;
            *p = point;
        }

        EditCommand::AddNode(node) => {
            let yard = yard_mut(doc)?;
            if yard.topology.nodes.iter().any(|n| n.id == node.id) {
                return Err(format!("node id {} already exists", node.id));
            }
            yard.topology.nodes.push(node);
        }
        EditCommand::RemoveNode { id } => {
            let yard = yard_mut(doc)?;
            yard.topology.nodes.retain(|n| n.id != id);
            cleanup_dangling_refs(yard);
        }
        EditCommand::MoveNode { id, x_m, y_m } => {
            let n = yard_mut(doc)?
                .topology
                .nodes
                .iter_mut()
                .find(|n| n.id == id)
                .ok_or("node not found")?;
            n.position = Some(Point2::new(
                Length::new::<meter>(x_m),
                Length::new::<meter>(y_m),
            ));
        }
        EditCommand::SetNode { id, node } => {
            let yard = yard_mut(doc)?;
            let new_id = node.id;
            if new_id != id && yard.topology.nodes.iter().any(|n| n.id == new_id) {
                return Err(format!("node id {new_id} already exists"));
            }
            let n = yard
                .topology
                .nodes
                .iter_mut()
                .find(|n| n.id == id)
                .ok_or("node not found")?;
            *n = node;
            if id != new_id {
                rename_node_refs(yard, id, new_id);
            }
        }

        EditCommand::AddEdge(edge) => {
            let yard = yard_mut(doc)?;
            if yard.topology.edges.iter().any(|e| e.id == edge.id) {
                return Err(format!("edge id {} already exists", edge.id));
            }
            yard.topology.edges.push(edge);
        }
        EditCommand::RemoveEdge { id } => {
            let yard = yard_mut(doc)?;
            yard.topology.edges.retain(|e| e.id != id);
            cleanup_edge_refs(yard);
        }
        EditCommand::SetEdge { id, edge } => {
            let yard = yard_mut(doc)?;
            let new_id = edge.id;
            if new_id != id && yard.topology.edges.iter().any(|e| e.id == new_id) {
                return Err(format!("edge id {new_id} already exists"));
            }
            let e = yard
                .topology
                .edges
                .iter_mut()
                .find(|e| e.id == id)
                .ok_or("edge not found")?;
            *e = edge;
            if id != new_id {
                rename_edge_refs(yard, id, new_id);
            }
        }

        EditCommand::AddTurnout(turnout) => {
            let yard = yard_mut(doc)?;
            if yard.turnouts.iter().any(|t| t.id == turnout.id) {
                return Err(format!("turnout id {} already exists", turnout.id));
            }
            yard.turnouts.push(turnout);
        }
        EditCommand::RemoveTurnout { id } => {
            let yard = yard_mut(doc)?;
            let removed_ports: Vec<u32> = yard
                .turnouts
                .iter()
                .find(|t| t.id == id)
                .and_then(|t| t.ports.as_ref())
                .map(|p| vec![p.common, p.normal, p.reverse])
                .unwrap_or_default();
            yard.turnouts.retain(|t| t.id != id);
            yard.topology
                .ports
                .retain(|p| !(p.owner_kind == PortOwnerKind::Turnout && p.owner_id == id));
            for node_id in removed_ports {
                if node_id == 0 {
                    continue;
                }
                let still_used_by_turnout = yard.turnouts.iter().any(|t| {
                    t.ports.as_ref().is_some_and(|p| {
                        p.common == node_id || p.normal == node_id || p.reverse == node_id
                    })
                });
                let still_used_by_port = yard.topology.ports.iter().any(|p| p.node_id == node_id);
                if !still_used_by_turnout && !still_used_by_port {
                    yard.topology.nodes.retain(|n| n.id != node_id);
                    yard.topology
                        .edges
                        .retain(|e| e.from_node != node_id && e.to_node != node_id);
                    yard.topology.ports.retain(|p| p.node_id != node_id);
                    yard.routes.retain(
                        |r| !matches!(r.end, RouteEnd::TrackEnd { node_id: n } if n == node_id),
                    );
                }
            }
            cleanup_turnout_refs(yard, id);
            cleanup_edge_refs(yard);
        }
        EditCommand::MoveTurnout { id, x_m, y_m } => {
            let t = yard_mut(doc)?
                .turnouts
                .iter_mut()
                .find(|t| t.id == id)
                .ok_or("turnout not found")?;
            t.position = Point2::new(Length::new::<meter>(x_m), Length::new::<meter>(y_m));
        }
        EditCommand::SetTurnout { id, turnout } => {
            let yard = yard_mut(doc)?;
            let new_id = turnout.id;
            if new_id != id && yard.turnouts.iter().any(|t| t.id == new_id) {
                return Err(format!("turnout id {new_id} already exists"));
            }
            let t = yard
                .turnouts
                .iter_mut()
                .find(|t| t.id == id)
                .ok_or("turnout not found")?;
            *t = turnout.clone();
            if id != new_id {
                rename_turnout_refs(yard, id, new_id);
            }
            sync_turnout_ports(yard, &turnout);
        }

        EditCommand::AddTrackCircuit(tc) => {
            let yard = yard_mut(doc)?;
            if yard.track_circuits.iter().any(|t| t.id == tc.id) {
                return Err(format!("track circuit id {} already exists", tc.id));
            }
            yard.track_circuits.push(tc);
        }
        EditCommand::RemoveTrackCircuit { id } => {
            yard_mut(doc)?.track_circuits.retain(|t| t.id != id)
        }
        EditCommand::SetTrackCircuit { id, tc } => {
            let yard = yard_mut(doc)?;
            let new_id = tc.id;
            if new_id != id && yard.track_circuits.iter().any(|t| t.id == new_id) {
                return Err(format!("track circuit id {new_id} already exists"));
            }
            let t = yard
                .track_circuits
                .iter_mut()
                .find(|t| t.id == id)
                .ok_or("track circuit not found")?;
            *t = tc;
            if id != new_id {
                rename_track_circuit_refs(yard, id, new_id);
            }
        }

        EditCommand::AddSignal(signal) => {
            let yard = yard_mut(doc)?;
            if yard.signals.iter().any(|s| s.id == signal.id) {
                return Err(format!("signal id {} already exists", signal.id));
            }
            yard.signals.push(signal);
        }
        EditCommand::RemoveSignal { id } => yard_mut(doc)?.signals.retain(|s| s.id != id),
        EditCommand::SetSignal { id, signal } => {
            let yard = yard_mut(doc)?;
            let new_id = signal.id;
            if new_id != id && yard.signals.iter().any(|s| s.id == new_id) {
                return Err(format!("signal id {new_id} already exists"));
            }
            let s = yard
                .signals
                .iter_mut()
                .find(|s| s.id == id)
                .ok_or("signal not found")?;
            *s = signal;
            if id != new_id {
                rename_signal_refs(yard, id, new_id);
            }
        }

        EditCommand::AddRoute(route) => {
            let yard = yard_mut(doc)?;
            if yard.routes.iter().any(|r| r.id == route.id) {
                return Err(format!("route id {} already exists", route.id));
            }
            yard.routes.push(route);
        }
        EditCommand::RemoveRoute { id } => yard_mut(doc)?.routes.retain(|r| r.id != id),
        EditCommand::SetRoute { id, route } => {
            let yard = yard_mut(doc)?;
            let new_id = route.id;
            if new_id != id && yard.routes.iter().any(|r| r.id == new_id) {
                return Err(format!("route id {new_id} already exists"));
            }
            let r = yard
                .routes
                .iter_mut()
                .find(|r| r.id == id)
                .ok_or("route not found")?;
            *r = route;
            if id != new_id {
                rename_route_refs(yard, id, new_id);
            }
        }

        EditCommand::AddPort(port) => {
            let yard = yard_mut(doc)?;
            if yard.topology.ports.iter().any(|p| p.id == port.id) {
                return Err(format!("port id {} already exists", port.id));
            }
            yard.topology.ports.push(port);
        }
        EditCommand::RemovePort { id } => yard_mut(doc)?.topology.ports.retain(|p| p.id != id),
        EditCommand::SetPort { id, port } => {
            let yard = yard_mut(doc)?;
            let new_id = port.id;
            if new_id != id && yard.topology.ports.iter().any(|p| p.id == new_id) {
                return Err(format!("port id {new_id} already exists"));
            }
            let p = yard
                .topology
                .ports
                .iter_mut()
                .find(|p| p.id == id)
                .ok_or("port not found")?;
            *p = port.clone();
            sync_port_owner(yard, &port);
            if id != new_id {
                // Port自体を参照するIDは現状持たないため、ID変更時は値更新のみ。
            }
        }

        EditCommand::ApplyLrsChainage {
            anchor_edge_id,
            anchor_at_from_node,
            start_s_m,
        } => {
            let yard = yard_mut(doc)?;
            let edge = yard
                .topology
                .edge(anchor_edge_id)
                .ok_or_else(|| format!("edge {anchor_edge_id} not found"))?;
            // 既存のedge.start/end_kp_mの向きから、from->toで距離程が増えるかを推定する。
            let increasing_from_to = edge.end_kp_m >= edge.start_kp_m;
            let anchor = stacad_types::lrs::LrsAnchor {
                edge_id: anchor_edge_id,
                at_from_node: anchor_at_from_node,
                s_m: start_s_m,
                increasing_from_to,
            };
            let updated = stacad_types::lrs::apply_chainage_to_edges(yard, anchor);
            yard.topology.edges = updated;
        }
    }
    doc.mark_dirty();
    Ok(())
}

fn alignments_mut(doc: &mut ProjectDocument) -> &mut Vec<Alignment> {
    if let Some(yard) = doc.project.yard.as_mut() {
        &mut yard.alignments
    } else {
        &mut doc.project.alignments
    }
}

fn alignment_mut(doc: &mut ProjectDocument, id: u32) -> Result<&mut Alignment, String> {
    alignments_mut(doc)
        .iter_mut()
        .find(|a| a.id == id)
        .ok_or_else(|| format!("alignment {id} not found"))
}

fn point_mut(
    doc: &mut ProjectDocument,
    alignment_id: u32,
    point_id: u32,
) -> Result<&mut AlignmentPoint, String> {
    alignment_mut(doc, alignment_id)?
        .points
        .iter_mut()
        .find(|p| p.id == point_id)
        .ok_or_else(|| format!("point {point_id} not found"))
}

fn yard_mut(doc: &mut ProjectDocument) -> Result<&mut StationYard, String> {
    doc.project
        .yard
        .as_mut()
        .ok_or_else(|| "yard project required".to_string())
}

fn rename_alignment_refs(doc: &mut ProjectDocument, old: u32, new: u32) {
    // project.alignments が優先される場合は yard 側を書き換えない。
    if doc.project.alignments.iter().any(|a| a.id == old) {
        return;
    }
    if let Some(yard) = doc.project.yard.as_mut() {
        for e in &mut yard.topology.edges {
            if e.alignment_id == Some(old) {
                e.alignment_id = Some(new);
            }
        }
    }
}

// ID変更時に参照切れを作らないための更新処理。
fn rename_node_refs(yard: &mut StationYard, old: u32, new: u32) {
    for e in &mut yard.topology.edges {
        if e.from_node == old {
            e.from_node = new;
        }
        if e.to_node == old {
            e.to_node = new;
        }
    }
    for p in &mut yard.topology.ports {
        if p.node_id == old {
            p.node_id = new;
        }
    }
    for t in &mut yard.turnouts {
        if let Some(ports) = &mut t.ports {
            for id in [&mut ports.common, &mut ports.normal, &mut ports.reverse] {
                if *id == old {
                    *id = new;
                }
            }
        }
    }
    for r in &mut yard.routes {
        if let RouteEnd::TrackEnd { node_id } = &mut r.end {
            if *node_id == old {
                *node_id = new;
            }
        }
    }
}

fn rename_edge_refs(yard: &mut StationYard, old: u32, new: u32) {
    for tc in &mut yard.track_circuits {
        for r in &mut tc.ranges {
            if let stacad_types::track_circuit::TrackCircuitSegment::Edge(e) = r {
                if e.edge_id == old {
                    e.edge_id = new;
                }
            }
        }
    }
    for s in &mut yard.signals {
        if s.location.edge_id == old {
            s.location.edge_id = new;
        }
    }
    for r in &mut yard.routes {
        for id in &mut r.path {
            if *id == old {
                *id = new;
            }
        }
    }
}

fn rename_turnout_refs(yard: &mut StationYard, old: u32, new: u32) {
    for tc in &mut yard.track_circuits {
        for r in &mut tc.ranges {
            if let stacad_types::track_circuit::TrackCircuitSegment::Turnout(t) = r {
                if t.turnout_id == old {
                    t.turnout_id = new;
                }
            }
        }
    }
    for p in &mut yard.topology.ports {
        if p.owner_kind == PortOwnerKind::Turnout && p.owner_id == old {
            p.owner_id = new;
        }
    }
    for r in &mut yard.routes {
        for tp in &mut r.turnout_positions {
            if tp.turnout_id == old {
                tp.turnout_id = new;
            }
        }
        for c in &mut r.conflicts {
            if let RouteConflict::Turnout { turnout_id, .. } = c {
                if *turnout_id == old {
                    *turnout_id = new;
                }
            }
        }
    }
}

fn rename_track_circuit_refs(yard: &mut StationYard, old: u32, new: u32) {
    for r in &mut yard.routes {
        for id in &mut r.signal_controls {
            if *id == old {
                *id = new;
            }
        }
        if let Some(lock) = &mut r.approach_lock {
            for id in &mut lock.track_circuits {
                if *id == old {
                    *id = new;
                }
            }
        }
    }
}

fn rename_signal_refs(yard: &mut StationYard, old: u32, new: u32) {
    for r in &mut yard.routes {
        if r.start_signal == old {
            r.start_signal = new;
        }
        if let RouteEnd::Signal { signal_id } = &mut r.end {
            if *signal_id == old {
                *signal_id = new;
            }
        }
    }
}

fn rename_route_refs(yard: &mut StationYard, old: u32, new: u32) {
    for r in &mut yard.routes {
        for c in &mut r.conflicts {
            if let RouteConflict::Route { route_id } = c {
                if *route_id == old {
                    *route_id = new;
                }
            }
        }
    }
}

fn cleanup_edge_refs(yard: &mut StationYard) {
    let edge_ids: std::collections::HashSet<u32> =
        yard.topology.edges.iter().map(|e| e.id).collect();
    for tc in &mut yard.track_circuits {
        tc.ranges.retain(|r| match r {
            stacad_types::track_circuit::TrackCircuitSegment::Edge(e) => {
                edge_ids.contains(&e.edge_id)
            }
            stacad_types::track_circuit::TrackCircuitSegment::Turnout(_) => true,
        });
    }
    yard.signals
        .retain(|s| edge_ids.contains(&s.location.edge_id));
    for r in &mut yard.routes {
        r.path.retain(|id| edge_ids.contains(id));
    }
}

fn cleanup_turnout_refs(yard: &mut StationYard, turnout_id: u32) {
    for tc in &mut yard.track_circuits {
        tc.ranges.retain(|r| {
            !matches!(r, stacad_types::track_circuit::TrackCircuitSegment::Turnout(t) if t.turnout_id == turnout_id)
        });
    }
    for r in &mut yard.routes {
        r.turnout_positions.retain(|tp| tp.turnout_id != turnout_id);
        r.conflicts.retain(
            |c| !matches!(c, RouteConflict::Turnout { turnout_id: tid, .. } if *tid == turnout_id),
        );
    }
}

fn cleanup_dangling_refs(yard: &mut StationYard) {
    let node_ids: std::collections::HashSet<u32> =
        yard.topology.nodes.iter().map(|n| n.id).collect();
    yard.topology
        .ports
        .retain(|p| node_ids.contains(&p.node_id));
    yard.topology
        .edges
        .retain(|e| node_ids.contains(&e.from_node) && node_ids.contains(&e.to_node));
    for t in &mut yard.turnouts {
        if let Some(ports) = &t.ports {
            if !node_ids.contains(&ports.common)
                || !node_ids.contains(&ports.normal)
                || !node_ids.contains(&ports.reverse)
            {
                t.ports = None;
            }
        }
    }
    yard.routes.retain(
        |r| !matches!(r.end, RouteEnd::TrackEnd { node_id } if !node_ids.contains(&node_id)),
    );
    cleanup_edge_refs(yard);
}

fn sync_turnout_ports(yard: &mut StationYard, turnout: &Turnout) {
    let Some(ports) = &turnout.ports else {
        return;
    };
    for (name, node_id) in [
        ("common", ports.common),
        ("normal", ports.normal),
        ("reverse", ports.reverse),
    ] {
        for p in &mut yard.topology.ports {
            if p.owner_kind == PortOwnerKind::Turnout && p.owner_id == turnout.id && p.name == name
            {
                p.node_id = node_id;
            }
        }
    }
}

fn sync_port_owner(yard: &mut StationYard, port: &Port) {
    if port.owner_kind != PortOwnerKind::Turnout {
        return;
    }
    if !matches!(port.name.as_str(), "common" | "normal" | "reverse") {
        return;
    }
    let node_id = port.node_id;
    for t in &mut yard.turnouts {
        if t.id != port.owner_id {
            continue;
        }
        if let Some(ports) = &mut t.ports {
            match port.name.as_str() {
                "common" => ports.common = node_id,
                "normal" => ports.normal = node_id,
                "reverse" => ports.reverse = node_id,
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::project::ProjectDocument;
    use stacad_types::project::AlignmentProject;

    fn sample_doc() -> ProjectDocument {
        let json = include_str!("../../../examples/station-yard.json");
        let project: AlignmentProject = serde_json::from_str(json).unwrap();
        ProjectDocument::from_project(None, project)
    }

    #[test]
    fn add_and_move_point() {
        let mut doc = ProjectDocument::from_project(
            None,
            AlignmentProject::new(vec![Alignment {
                id: 1,
                name: Some("a".into()),
                start_kp_m: 0.0,
                points: vec![AlignmentPoint {
                    id: 1,
                    x_m: 0.0,
                    y_m: 0.0,
                    radius_m: 0.0,
                    transition_length_m: 0.0,
                }],
            }]),
        );
        apply(
            &mut doc,
            EditCommand::AddPoint {
                alignment_id: 1,
                point: AlignmentPoint {
                    id: 2,
                    x_m: 10.0,
                    y_m: 0.0,
                    radius_m: 0.0,
                    transition_length_m: 0.0,
                },
            },
        )
        .unwrap();
        apply(
            &mut doc,
            EditCommand::MovePoint {
                alignment_id: 1,
                point_id: 2,
                x_m: 20.0,
                y_m: 5.0,
            },
        )
        .unwrap();
        let a = &doc.project.alignments[0];
        assert_eq!(a.points.len(), 2);
        assert_eq!(a.points[1].x_m, 20.0);
        assert!(doc.dirty);
    }

    #[test]
    fn set_point_updates_radius_and_transition() {
        let mut doc = sample_doc();
        let mut point = doc.project.yard.as_ref().unwrap().alignments[0].points[0].clone();
        point.radius_m = 80.0;
        point.transition_length_m = 15.0;
        apply(
            &mut doc,
            EditCommand::SetPoint {
                alignment_id: 1,
                point_id: 1,
                point,
            },
        )
        .unwrap();

        let point = &doc.project.yard.as_ref().unwrap().alignments[0].points[0];
        assert_eq!(point.radius_m, 80.0);
        assert_eq!(point.transition_length_m, 15.0);
    }

    #[test]
    fn rename_node_updates_references() {
        let mut doc = sample_doc();
        let yard = doc.project.yard.as_ref().unwrap();
        let mut node = yard
            .topology
            .nodes
            .iter()
            .find(|n| n.id == 2)
            .unwrap()
            .clone();
        node.id = 22;
        apply(&mut doc, EditCommand::SetNode { id: 2, node }).unwrap();

        let yard = doc.project.yard.as_ref().unwrap();
        assert!(yard.topology.nodes.iter().any(|n| n.id == 22));
        assert_eq!(yard.topology.edge(1).unwrap().to_node, 22);
        assert_eq!(yard.topology.edge(2).unwrap().from_node, 22);
        assert_eq!(
            yard.topology
                .ports
                .iter()
                .find(|p| p.id == 2)
                .unwrap()
                .node_id,
            22
        );
        assert_eq!(yard.turnouts[0].ports.as_ref().unwrap().normal, 22);
    }

    #[test]
    fn rename_alignment_updates_edge_references() {
        let mut doc = sample_doc();
        apply(
            &mut doc,
            EditCommand::SetAlignmentId {
                id: 1,
                alignment_id: 11,
            },
        )
        .unwrap();

        let yard = doc.project.yard.as_ref().unwrap();
        assert!(yard.alignments.iter().any(|a| a.id == 11));
        assert_eq!(yard.topology.edge(1).unwrap().alignment_id, Some(11));
        assert_eq!(yard.topology.edge(2).unwrap().alignment_id, Some(11));
        assert_eq!(yard.topology.edge(3).unwrap().alignment_id, Some(2));
    }

    #[test]
    fn rename_turnout_syncs_ports() {
        let mut doc = sample_doc();
        let yard = doc.project.yard.as_ref().unwrap();
        let mut turnout = yard.turnouts[0].clone();
        turnout.id = 11;
        let mut ports = turnout.ports.clone().unwrap();
        ports.normal = 42;
        turnout.ports = Some(ports);
        apply(&mut doc, EditCommand::SetTurnout { id: 1, turnout }).unwrap();

        let yard = doc.project.yard.as_ref().unwrap();
        assert!(yard.turnouts.iter().any(|t| t.id == 11));
        assert!(yard.topology.ports.iter().any(|p| {
            p.owner_kind == PortOwnerKind::Turnout
                && p.owner_id == 11
                && p.name == "normal"
                && p.node_id == 42
        }));
    }

    #[test]
    fn editing_port_syncs_turnout_ports() {
        let mut doc = sample_doc();
        let yard = doc.project.yard.as_ref().unwrap();
        let mut port = yard
            .topology
            .ports
            .iter()
            .find(|p| p.name == "normal")
            .unwrap()
            .clone();
        port.id = 21;
        port.node_id = 42;
        apply(&mut doc, EditCommand::SetPort { id: 2, port }).unwrap();

        let yard = doc.project.yard.as_ref().unwrap();
        assert!(yard
            .topology
            .ports
            .iter()
            .any(|p| p.id == 21 && p.name == "normal" && p.node_id == 42));
        assert_eq!(yard.turnouts[0].ports.as_ref().unwrap().normal, 42);
    }

    #[test]
    fn rename_edge_tc_signal_route_updates_references() {
        let mut doc = sample_doc();

        let edge = {
            let yard = doc.project.yard.as_ref().unwrap();
            let mut edge = yard.topology.edge(3).unwrap().clone();
            edge.id = 31;
            edge
        };
        apply(&mut doc, EditCommand::SetEdge { id: 3, edge }).unwrap();

        let tc = {
            let yard = doc.project.yard.as_ref().unwrap();
            let mut tc = yard.track_circuits[0].clone();
            tc.id = 11;
            tc
        };
        apply(&mut doc, EditCommand::SetTrackCircuit { id: 1, tc }).unwrap();

        let signal = {
            let yard = doc.project.yard.as_ref().unwrap();
            let mut signal = yard.signals[0].clone();
            signal.id = 11;
            signal
        };
        apply(&mut doc, EditCommand::SetSignal { id: 1, signal }).unwrap();

        let route = {
            let yard = doc.project.yard.as_ref().unwrap();
            let mut route = yard.routes[0].clone();
            route.id = 11;
            route.conflicts.push(RouteConflict::Route { route_id: 1 });
            route
        };
        apply(&mut doc, EditCommand::SetRoute { id: 1, route }).unwrap();

        let yard = doc.project.yard.as_ref().unwrap();
        assert!(matches!(
            &yard.track_circuits[0].ranges[0],
            stacad_types::track_circuit::TrackCircuitSegment::Edge(e) if e.edge_id == 31
        ));
        assert_eq!(yard.signals[0].location.edge_id, 31);
        let route = &yard.routes[0];
        assert_eq!(route.path, vec![31]);
        assert_eq!(route.signal_controls, vec![11]);
        assert_eq!(route.start_signal, 11);
        assert_eq!(route.conflicts, vec![RouteConflict::Route { route_id: 11 }]);
    }
}
