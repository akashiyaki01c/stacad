use std::f64::consts::PI;

use stacad_types::boundary::{TurnoutBoundary, turnout_boundaries};
use stacad_types::point::Point2;
use stacad_types::station_yard::StationYard;
use stacad_types::topology::Edge;
use uom::si::f64::Length;
use uom::si::length::meter;

use crate::model::project::ProjectDocument;

const TOL_RAD: f64 = 1e-3;
const MAX_ITERATIONS: usize = 8;

/// 編集後に分岐器境界の接線角を自動拘束する。
///
/// 分岐器幾何（位置・角度）を正とし、線形の先頭/末尾IP（IPが無ければ反対側端点）
/// を境界ポートを通る接線方向の直線へ投影する。変更が幾何エラーを起こした場合は
/// その操作を取り消す。
pub fn enforce_turnout_angles(doc: &mut ProjectDocument) -> Result<usize, String> {
    let Some(yard) = doc.project.yard.as_mut() else {
        return Ok(0);
    };

    let mut adjusted = 0usize;
    for _ in 0..MAX_ITERATIONS {
        let built = match yard.built_alignments() {
            Ok(built) => built,
            Err(_) => break,
        };
        let boundaries = turnout_boundaries(yard);
        let mut changed_this_round = false;

        for boundary in &boundaries {
            let Some(b) = built
                .iter()
                .find(|b| b.alignment_id == boundary.alignment_id)
            else {
                continue;
            };
            let Ok(tan) = b.tangent_at(boundary.kp_m) else {
                continue;
            };
            let actual = tan.y.atan2(tan.x);
            let needs_angle_fix = angle_diff(actual, boundary.heading_rad) > TOL_RAD;
            let needs_line_fix = boundary_point_off_line(yard, boundary, &built);
            if !needs_angle_fix && !needs_line_fix {
                continue;
            }
            if apply_boundary(yard, boundary, &built) {
                changed_this_round = true;
                adjusted += 1;
            }
        }

        if !changed_this_round {
            break;
        }
    }

    if adjusted > 0 {
        doc.mark_dirty();
    }
    Ok(adjusted)
}

/// Nodeが分岐器ポート由来なら、その分岐器IDを返す。
pub fn turnout_owner_of_node(yard: &StationYard, node_id: u32) -> Option<u32> {
    yard.turnouts
        .iter()
        .find(|t| {
            t.ports
                .as_ref()
                .is_some_and(|p| p.common == node_id || p.normal == node_id || p.reverse == node_id)
        })
        .map(|t| t.id)
}

fn apply_boundary(
    yard: &mut StationYard,
    boundary: &TurnoutBoundary,
    built: &[stacad_types::alignment::BuiltAlignment],
) -> bool {
    let Some(b) = built
        .iter()
        .find(|b| b.alignment_id == boundary.alignment_id)
    else {
        return false;
    };
    let Some((start_node, end_node)) = alignment_endpoint_nodes(yard, boundary.alignment_id) else {
        return false;
    };
    let at_start = (boundary.kp_m - b.start_kp_m()).abs() <= (b.end_kp_m() - boundary.kp_m).abs();

    let origin = xy(boundary.position);
    let dir = (boundary.heading_rad.cos(), boundary.heading_rad.sin());
    let snapshot = yard.clone();
    let mut changed = false;

    if let Some(alignment) = yard
        .alignments
        .iter_mut()
        .find(|a| a.id == boundary.alignment_id)
    {
        if alignment.points.is_empty() {
            // IPが無い直線: 反対側端点を接線方向上へ移す
            let opposite = if at_start { end_node } else { start_node };
            changed |= project_node(yard, opposite, origin, dir);
            let near = if at_start { start_node } else { end_node };
            changed |= project_node(yard, near, origin, dir);
        } else {
            let idx = if at_start {
                0
            } else {
                alignment.points.len() - 1
            };
            let p = &mut alignment.points[idx];
            let projected = project((p.x_m, p.y_m), origin, dir);
            if (projected.0 - p.x_m).abs() > 1e-9 || (projected.1 - p.y_m).abs() > 1e-9 {
                p.x_m = projected.0;
                p.y_m = projected.1;
                changed = true;
            }
            let near = if at_start { start_node } else { end_node };
            changed |= project_node(yard, near, origin, dir);
        }
    }

    if changed && yard.built_alignments().is_err() {
        *yard = snapshot;
        return false;
    }
    changed
}

fn boundary_point_off_line(
    yard: &StationYard,
    boundary: &TurnoutBoundary,
    built: &[stacad_types::alignment::BuiltAlignment],
) -> bool {
    let Some(b) = built
        .iter()
        .find(|b| b.alignment_id == boundary.alignment_id)
    else {
        return false;
    };
    let Some((start_node, end_node)) = alignment_endpoint_nodes(yard, boundary.alignment_id) else {
        return false;
    };
    let at_start = (boundary.kp_m - b.start_kp_m()).abs() <= (b.end_kp_m() - boundary.kp_m).abs();
    let origin = xy(boundary.position);
    let dir = (boundary.heading_rad.cos(), boundary.heading_rad.sin());

    let mut off = false;
    if let Some(alignment) = yard
        .alignments
        .iter()
        .find(|a| a.id == boundary.alignment_id)
    {
        if alignment.points.is_empty() {
            let opposite = if at_start { end_node } else { start_node };
            let near = if at_start { start_node } else { end_node };
            off |= node_off_line(yard, opposite, origin, dir);
            off |= node_off_line(yard, near, origin, dir);
        } else {
            let idx = if at_start {
                0
            } else {
                alignment.points.len() - 1
            };
            let p = &alignment.points[idx];
            let projected = project((p.x_m, p.y_m), origin, dir);
            off |= (projected.0 - p.x_m).abs() > 1e-6 || (projected.1 - p.y_m).abs() > 1e-6;
            let near = if at_start { start_node } else { end_node };
            off |= node_off_line(yard, near, origin, dir);
        }
    }
    off
}

fn node_off_line(yard: &StationYard, node_id: u32, origin: (f64, f64), dir: (f64, f64)) -> bool {
    if turnout_owner_of_node(yard, node_id).is_some() {
        return false;
    }
    let Some(node) = yard.topology.nodes.iter().find(|n| n.id == node_id) else {
        return false;
    };
    let Some(pos) = node.position else {
        return false;
    };
    let (x, y) = xy(pos);
    let projected = project((x, y), origin, dir);
    (projected.0 - x).abs() > 1e-6 || (projected.1 - y).abs() > 1e-6
}

fn project_node(yard: &mut StationYard, node_id: u32, origin: (f64, f64), dir: (f64, f64)) -> bool {
    // 分岐器ポートの位置は分岐器幾何から解決されるため、topology側Nodeは動かさない。
    if turnout_owner_of_node(yard, node_id).is_some() {
        return false;
    }
    let Some(node) = yard.topology.nodes.iter_mut().find(|n| n.id == node_id) else {
        return false;
    };
    let Some(pos) = node.position else {
        return false;
    };
    let projected = project(xy(pos), origin, dir);
    if (projected.0 - pos.x.get::<meter>()).abs() <= 1e-9
        && (projected.1 - pos.y.get::<meter>()).abs() <= 1e-9
    {
        return false;
    }
    node.position = Some(point(projected));
    true
}

fn project(point: (f64, f64), origin: (f64, f64), dir: (f64, f64)) -> (f64, f64) {
    let t = (point.0 - origin.0) * dir.0 + (point.1 - origin.1) * dir.1;
    (origin.0 + dir.0 * t, origin.1 + dir.1 * t)
}

fn point((x, y): (f64, f64)) -> Point2 {
    Point2::new(Length::new::<meter>(x), Length::new::<meter>(y))
}

fn xy(p: Point2) -> (f64, f64) {
    (p.x.get::<meter>(), p.y.get::<meter>())
}

fn angle_diff(a: f64, b: f64) -> f64 {
    let mut d = (a - b).abs() % (2.0 * PI);
    if d > PI {
        d = 2.0 * PI - d;
    }
    d.min((PI - d).abs())
}

fn alignment_endpoint_nodes(yard: &StationYard, alignment_id: u32) -> Option<(u32, u32)> {
    let edges: Vec<&Edge> = yard
        .topology
        .edges
        .iter()
        .filter(|e| e.alignment_id == Some(alignment_id))
        .collect();
    if edges.is_empty() {
        return None;
    }
    let start_edge = edges
        .iter()
        .min_by(|a, b| edge_low_kp(a).total_cmp(&edge_low_kp(b)))?;
    let end_edge = edges
        .iter()
        .max_by(|a, b| edge_high_kp(a).total_cmp(&edge_high_kp(b)))?;
    Some((node_at_low_kp(start_edge), node_at_high_kp(end_edge)))
}

fn edge_low_kp(edge: &Edge) -> f64 {
    edge.start_kp_m.min(edge.end_kp_m)
}

fn edge_high_kp(edge: &Edge) -> f64 {
    edge.start_kp_m.max(edge.end_kp_m)
}

fn node_at_low_kp(edge: &Edge) -> u32 {
    if edge.start_kp_m <= edge.end_kp_m {
        edge.from_node
    } else {
        edge.to_node
    }
}

fn node_at_high_kp(edge: &Edge) -> u32 {
    if edge.start_kp_m <= edge.end_kp_m {
        edge.to_node
    } else {
        edge.from_node
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stacad_types::project::AlignmentProject;
    use stacad_types::validation::validate_station_yard;

    fn sample_doc() -> ProjectDocument {
        let json = include_str!("../../../examples/station-yard.json");
        let project: AlignmentProject = serde_json::from_str(json).unwrap();
        ProjectDocument::from_project(None, project)
    }

    fn angle_issues(doc: &ProjectDocument) -> usize {
        validate_station_yard(doc.project.yard.as_ref().unwrap())
            .iter()
            .filter(|i| i.code == "E_TURNOUT_ALIGNMENT_ANGLE_MISMATCH")
            .count()
    }

    #[test]
    fn keeps_angle_when_turnout_moves() {
        let mut doc = sample_doc();
        assert_eq!(angle_issues(&doc), 0);

        let t = doc.project.yard.as_ref().unwrap().turnouts[0].clone();
        let x = t.position.x.get::<meter>();
        let y = t.position.y.get::<meter>();
        crate::domain::edit::apply(
            &mut doc,
            crate::domain::edit::EditCommand::MoveTurnout {
                id: t.id,
                x_m: x + 5.0,
                y_m: y + 10.0,
            },
        )
        .unwrap();
        assert!(angle_issues(&doc) > 0);

        let n = enforce_turnout_angles(&mut doc).unwrap();
        assert!(n > 0);
        assert_eq!(angle_issues(&doc), 0);
    }

    #[test]
    fn projects_ip_and_endpoint_back_onto_constraint_line() {
        let mut doc = sample_doc();
        {
            let yard = doc.project.yard.as_mut().unwrap();
            yard.alignments[0].points[0].y_m += 25.0;
            let node = yard.topology.nodes.iter_mut().find(|n| n.id == 5).unwrap();
            let mut p = node.position.unwrap();
            p.y = Length::new::<meter>(p.y.get::<meter>() + 30.0);
            node.position = Some(p);
        }
        assert!(angle_issues(&doc) > 0);

        enforce_turnout_angles(&mut doc).unwrap();
        assert_eq!(angle_issues(&doc), 0);
    }

    #[test]
    fn moving_constrained_ip_by_x_keeps_boundary_angle() {
        let mut doc = sample_doc();
        assert_eq!(angle_issues(&doc), 0);
        // alignment 1 の先頭IP(id=2)は turnout 1 common 境界に拘束される
        let p = doc.project.yard.as_ref().unwrap().alignments[0].points[0].clone();
        crate::domain::edit::apply(
            &mut doc,
            crate::domain::edit::EditCommand::MovePoint {
                alignment_id: 1,
                point_id: p.id,
                x_m: p.x_m + 10.0,
                y_m: p.y_m,
            },
        )
        .unwrap();
        // 手動移動直後は不整合になりうるが、拘束適用で解消される
        let _ = enforce_turnout_angles(&mut doc).unwrap();
        assert_eq!(angle_issues(&doc), 0);
    }

    #[test]
    fn snap_to_constraint_line_preserves_changed_axis() {
        let origin = (0.0, 0.0);
        let dir = (1.0 / 2.0_f64.sqrt(), 1.0 / 2.0_f64.sqrt()); // 45deg
        // Xを固定して動かした場合、Yが追従
        let (x, y) = snap_to_constraint_line(10.0, 0.0, origin, dir, true, false);
        assert!((x - 10.0).abs() < 1e-9);
        assert!((y - 10.0).abs() < 1e-9);
        // Yを固定
        let (x, y) = snap_to_constraint_line(0.0, 5.0, origin, dir, false, true);
        assert!((y - 5.0).abs() < 1e-9);
        assert!((x - 5.0).abs() < 1e-9);
    }
}

/// 分岐器境界に拘束されるAlignment端点IPの拘束線を返す。
pub fn alignment_point_constraint_line(
    doc: &ProjectDocument,
    alignment_id: u32,
    point_id: u32,
) -> Option<((f64, f64), (f64, f64))> {
    let yard = doc.project.yard.as_ref()?;
    let alignment = yard.alignments.iter().find(|a| a.id == alignment_id)?;
    if alignment.points.is_empty() {
        return None;
    }
    let is_start = alignment.points.first().is_some_and(|p| p.id == point_id);
    let is_end = alignment.points.last().is_some_and(|p| p.id == point_id);
    if !is_start && !is_end {
        return None;
    }
    let built = yard.built_alignments().ok()?;
    let b = built.iter().find(|b| b.alignment_id == alignment_id)?;
    let kp = if is_start {
        b.start_kp_m()
    } else {
        b.end_kp_m()
    };
    let boundary = turnout_boundaries(yard)
        .into_iter()
        .find(|bd| bd.alignment_id == alignment_id && (bd.kp_m - kp).abs() < 1e-6)?;
    let (ox, oy) = xy(boundary.position);
    let dir = (boundary.heading_rad.cos(), boundary.heading_rad.sin());
    Some(((ox, oy), dir))
}

/// 拘束線上に点を載せる。編集された軸を優先してもう一方を追従させる。
pub fn snap_to_constraint_line(
    x_m: f64,
    y_m: f64,
    origin: (f64, f64),
    dir: (f64, f64),
    preserve_x: bool,
    preserve_y: bool,
) -> (f64, f64) {
    let dx = dir.0;
    let dy = dir.1;
    if preserve_x && !preserve_y && dx.abs() > 1e-9 {
        let t = (x_m - origin.0) / dx;
        return (x_m, origin.1 + dy * t);
    }
    if preserve_y && !preserve_x && dy.abs() > 1e-9 {
        let t = (y_m - origin.1) / dy;
        return (origin.0 + dx * t, y_m);
    }
    project((x_m, y_m), origin, dir)
}
