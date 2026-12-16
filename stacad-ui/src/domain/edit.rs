use stacad_types::alignment::{Alignment, AlignmentPoint};
use stacad_types::point::Point2;
use stacad_types::route::Route;
use stacad_types::signal::Signal;
use stacad_types::station_yard::StationYard;
use stacad_types::topology::{Edge, Node, Port};
use stacad_types::track_circuit::TrackCircuit;
use stacad_types::turnout::Turnout;
use uom::si::f64::Length;
use uom::si::length::meter;

use crate::model::project::ProjectDocument;

#[derive(Clone, Debug)]
pub enum EditCommand {
    AddAlignment { id: u32 },
    RemoveAlignment { id: u32 },
    SetAlignmentName { id: u32, name: Option<String> },
    SetAlignmentStartKp { id: u32, start_kp_m: f64 },
    AddPoint { alignment_id: u32, point: AlignmentPoint },
    RemovePoint { alignment_id: u32, point_id: u32 },
    MovePoint { alignment_id: u32, point_id: u32, x_m: f64, y_m: f64 },
    SetPoint { alignment_id: u32, point: AlignmentPoint },

    AddNode(Node),
    RemoveNode { id: u32 },
    MoveNode { id: u32, x_m: f64, y_m: f64 },
    SetNode(Node),

    AddEdge(Edge),
    RemoveEdge { id: u32 },
    SetEdge(Edge),

    AddTurnout(Turnout),
    RemoveTurnout { id: u32 },
    MoveTurnout { id: u32, x_m: f64, y_m: f64 },
    SetTurnout(Turnout),

    AddTrackCircuit(TrackCircuit),
    RemoveTrackCircuit { id: u32 },
    SetTrackCircuit(TrackCircuit),

    AddSignal(Signal),
    RemoveSignal { id: u32 },
    SetSignal(Signal),

    AddRoute(Route),
    RemoveRoute { id: u32 },
    SetRoute(Route),

    AddPort(Port),
    RemovePort { id: u32 },
    SetPort(Port),
}

pub fn apply(doc: &mut ProjectDocument, cmd: EditCommand) -> Result<(), String> {
    match cmd {
        EditCommand::AddAlignment { id } => {
            let a = Alignment { id, name: Some(format!("Alignment {id}")), start_kp_m: 0.0, points: Vec::new() };
            alignments_mut(doc).push(a);
        }
        EditCommand::RemoveAlignment { id } => {
            alignments_mut(doc).retain(|a| a.id != id);
        }
        EditCommand::SetAlignmentName { id, name } => {
            alignment_mut(doc, id)?.name = name;
        }
        EditCommand::SetAlignmentStartKp { id, start_kp_m } => {
            alignment_mut(doc, id)?.start_kp_m = start_kp_m;
        }
        EditCommand::AddPoint { alignment_id, point } => {
            alignment_mut(doc, alignment_id)?.points.push(point);
        }
        EditCommand::RemovePoint { alignment_id, point_id } => {
            let a = alignment_mut(doc, alignment_id)?;
            a.points.retain(|p| p.id != point_id);
        }
        EditCommand::MovePoint { alignment_id, point_id, x_m, y_m } => {
            let p = point_mut(doc, alignment_id, point_id)?;
            p.x_m = x_m;
            p.y_m = y_m;
        }
        EditCommand::SetPoint { alignment_id, point } => {
            let p = point_mut(doc, alignment_id, point.id)?;
            *p = point;
        }

        EditCommand::AddNode(node) => yard_mut(doc)?.topology.nodes.push(node),
        EditCommand::RemoveNode { id } => yard_mut(doc)?.topology.nodes.retain(|n| n.id != id),
        EditCommand::MoveNode { id, x_m, y_m } => {
            let n = yard_mut(doc)?.topology.nodes.iter_mut().find(|n| n.id == id).ok_or("node not found")?;
            n.position = Some(Point2::new(Length::new::<meter>(x_m), Length::new::<meter>(y_m)));
        }
        EditCommand::SetNode(node) => {
            let n = yard_mut(doc)?.topology.nodes.iter_mut().find(|n| n.id == node.id).ok_or("node not found")?;
            *n = node;
        }

        EditCommand::AddEdge(edge) => yard_mut(doc)?.topology.edges.push(edge),
        EditCommand::RemoveEdge { id } => yard_mut(doc)?.topology.edges.retain(|e| e.id != id),
        EditCommand::SetEdge(edge) => {
            let e = yard_mut(doc)?.topology.edges.iter_mut().find(|e| e.id == edge.id).ok_or("edge not found")?;
            *e = edge;
        }

        EditCommand::AddTurnout(turnout) => yard_mut(doc)?.turnouts.push(turnout),
        EditCommand::RemoveTurnout { id } => yard_mut(doc)?.turnouts.retain(|t| t.id != id),
        EditCommand::MoveTurnout { id, x_m, y_m } => {
            let t = yard_mut(doc)?.turnouts.iter_mut().find(|t| t.id == id).ok_or("turnout not found")?;
            t.position = Point2::new(Length::new::<meter>(x_m), Length::new::<meter>(y_m));
        }
        EditCommand::SetTurnout(turnout) => {
            let t = yard_mut(doc)?.turnouts.iter_mut().find(|t| t.id == turnout.id).ok_or("turnout not found")?;
            *t = turnout;
        }

        EditCommand::AddTrackCircuit(tc) => yard_mut(doc)?.track_circuits.push(tc),
        EditCommand::RemoveTrackCircuit { id } => yard_mut(doc)?.track_circuits.retain(|t| t.id != id),
        EditCommand::SetTrackCircuit(tc) => {
            let t = yard_mut(doc)?.track_circuits.iter_mut().find(|t| t.id == tc.id).ok_or("track circuit not found")?;
            *t = tc;
        }

        EditCommand::AddSignal(signal) => yard_mut(doc)?.signals.push(signal),
        EditCommand::RemoveSignal { id } => yard_mut(doc)?.signals.retain(|s| s.id != id),
        EditCommand::SetSignal(signal) => {
            let s = yard_mut(doc)?.signals.iter_mut().find(|s| s.id == signal.id).ok_or("signal not found")?;
            *s = signal;
        }

        EditCommand::AddRoute(route) => yard_mut(doc)?.routes.push(route),
        EditCommand::RemoveRoute { id } => yard_mut(doc)?.routes.retain(|r| r.id != id),
        EditCommand::SetRoute(route) => {
            let r = yard_mut(doc)?.routes.iter_mut().find(|r| r.id == route.id).ok_or("route not found")?;
            *r = route;
        }

        EditCommand::AddPort(port) => yard_mut(doc)?.topology.ports.push(port),
        EditCommand::RemovePort { id } => yard_mut(doc)?.topology.ports.retain(|p| p.id != id),
        EditCommand::SetPort(port) => {
            let p = yard_mut(doc)?.topology.ports.iter_mut().find(|p| p.id == port.id).ok_or("port not found")?;
            *p = port;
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

fn point_mut(doc: &mut ProjectDocument, alignment_id: u32, point_id: u32) -> Result<&mut AlignmentPoint, String> {
    alignment_mut(doc, alignment_id)?
        .points
        .iter_mut()
        .find(|p| p.id == point_id)
        .ok_or_else(|| format!("point {point_id} not found"))
}

fn yard_mut(doc: &mut ProjectDocument) -> Result<&mut StationYard, String> {
    doc.project.yard.as_mut().ok_or_else(|| "yard project required".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::project::ProjectDocument;
    use stacad_types::project::AlignmentProject;

    #[test]
    fn add_and_move_point() {
        let mut doc = ProjectDocument::from_project(None, AlignmentProject::new(vec![Alignment {
            id: 1, name: Some("a".into()), start_kp_m: 0.0,
            points: vec![AlignmentPoint { id: 1, x_m: 0.0, y_m: 0.0, radius_m: 0.0, transition_length_m: 0.0 }],
        }]));
        apply(&mut doc, EditCommand::AddPoint { alignment_id: 1, point: AlignmentPoint { id: 2, x_m: 10.0, y_m: 0.0, radius_m: 0.0, transition_length_m: 0.0 } }).unwrap();
        apply(&mut doc, EditCommand::MovePoint { alignment_id: 1, point_id: 2, x_m: 20.0, y_m: 5.0 }).unwrap();
        let a = &doc.project.alignments[0];
        assert_eq!(a.points.len(), 2);
        assert_eq!(a.points[1].x_m, 20.0);
        assert!(doc.dirty);
    }
}
