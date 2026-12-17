use std::collections::HashMap;

use stacad_types::alignment::{Alignment, BuiltAlignment, GeometryError};
use stacad_types::point::Point2;
use stacad_types::project::AlignmentProject;
use stacad_types::station_yard::StationYard;
use stacad_types::turnout::{JAPANESE_GAUGE_M, TurnoutGeometry};
use uom::si::length::meter;

use crate::model::project::ProjectMode;

#[derive(Clone, Debug)]
pub struct ResolvedProject {
    pub built_alignments: Vec<(u32, Result<BuiltAlignment, String>)>,
    pub turnout_geometries: Vec<(u32, TurnoutGeometry)>,
    pub node_positions: HashMap<u32, Point2>,
    pub signal_positions: HashMap<u32, Option<Point2>>,
}

impl Default for ResolvedProject {
    fn default() -> Self {
        Self {
            built_alignments: Vec::new(),
            turnout_geometries: Vec::new(),
            node_positions: HashMap::new(),
            signal_positions: HashMap::new(),
        }
    }
}

pub fn resolve(project: &AlignmentProject, mode: ProjectMode) -> ResolvedProject {
    match (mode, &project.yard) {
        (ProjectMode::Yard, Some(yard)) => resolve_yard(project, yard),
        _ => resolve_alignments_only(project),
    }
}

fn resolve_alignments_only(project: &AlignmentProject) -> ResolvedProject {
    let built_alignments = project
        .alignments
        .iter()
        .map(|a| (a.id, a.build().map_err(err_to_string)))
        .collect();
    ResolvedProject {
        built_alignments,
        ..ResolvedProject::default()
    }
}

fn resolve_yard(_project: &AlignmentProject, yard: &StationYard) -> ResolvedProject {
    let built_alignments = yard
        .alignments
        .iter()
        .map(|a| {
            let r = yard
                .alignment_endpoints(a.id)
                .and_then(|(s, e)| a.build_with_endpoints(s, e))
                .map_err(err_to_string);
            (a.id, r)
        })
        .collect();

    let turnout_geometries = yard
        .turnouts
        .iter()
        .map(|t| {
            (
                t.id,
                t.geometry_with_topology(&yard.topology, JAPANESE_GAUGE_M),
            )
        })
        .collect();

    let mut node_positions = HashMap::new();
    for n in &yard.topology.nodes {
        if let Some(p) = yard.resolved_node_position(n.id) {
            node_positions.insert(n.id, p);
        } else if let Some(p) = n.position {
            node_positions.insert(n.id, p);
        }
    }

    let mut signal_positions = HashMap::new();
    for sig in &yard.signals {
        signal_positions.insert(sig.id, resolve_signal_position(yard, sig));
    }

    ResolvedProject {
        built_alignments,
        turnout_geometries,
        node_positions,
        signal_positions,
    }
}

fn resolve_signal_position(
    yard: &StationYard,
    sig: &stacad_types::signal::Signal,
) -> Option<Point2> {
    let edge = yard.topology.edge(sig.location.edge_id)?;
    let alignment_id = edge.alignment_id?;
    let alignment = yard.alignments.iter().find(|a| a.id == alignment_id)?;
    let (s, e) = yard.alignment_endpoints(alignment_id).ok()?;
    let built = alignment.build_with_endpoints(s, e).ok()?;
    let kp = edge.start_kp_m + sig.location.offset_m;
    built.point_at(kp).ok()
}

fn err_to_string(e: GeometryError) -> String {
    e.to_string()
}

pub fn compute_bounds(
    project: &AlignmentProject,
    resolved: &ResolvedProject,
) -> Option<(f64, f64, f64, f64)> {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let mut add = |x: f64, y: f64| {
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    };

    for (_, b) in &resolved.built_alignments {
        if let Ok(built) = b {
            for seg in &built.segments {
                for p in sample_segment_points_pub(built, seg) {
                    add(p.x.get::<meter>(), p.y.get::<meter>());
                }
            }
        }
    }
    // fallback: raw points
    for a in &project.alignments {
        for p in &a.points {
            add(p.x_m, p.y_m);
        }
    }
    if let Some(yard) = &project.yard {
        for a in &yard.alignments {
            for p in &a.points {
                add(p.x_m, p.y_m);
            }
        }
        for (_, g) in &resolved.turnout_geometries {
            for i in 0..=16 {
                let p = g.branch_point_at(i as f64 / 16.0);
                add(p.x.get::<meter>(), p.y.get::<meter>());
            }
            for p in [g.common, g.normal, g.reverse] {
                add(p.x.get::<meter>(), p.y.get::<meter>());
            }
        }
    }
    for p in resolved.node_positions.values() {
        add(p.x.get::<meter>(), p.y.get::<meter>());
    }
    for p in resolved.signal_positions.values().flatten() {
        add(p.x.get::<meter>(), p.y.get::<meter>());
    }

    if min_x.is_finite() {
        let pad = ((max_x - min_x).max(max_y - min_y) * 0.1).max(10.0);
        Some((min_x - pad, min_y - pad, max_x + pad, max_y + pad))
    } else {
        None
    }
}

pub fn sample_segment_points_pub(
    built: &BuiltAlignment,
    seg: &stacad_types::alignment::AlignmentSegment,
) -> Vec<Point2> {
    let steps = match seg {
        stacad_types::alignment::AlignmentSegment::Line { .. } => 1usize,
        stacad_types::alignment::AlignmentSegment::Arc {
            delta_angle_rad, ..
        } => {
            ((delta_angle_rad.abs() / (std::f64::consts::PI / 36.0)).ceil() as usize).clamp(2, 360)
        }
        stacad_types::alignment::AlignmentSegment::Transition(t) => {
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

pub fn point_xy(p: Point2) -> (f64, f64) {
    (p.x.get::<meter>(), p.y.get::<meter>())
}

pub fn alignment_by_id<'a>(project: &'a AlignmentProject, id: u32) -> Option<&'a Alignment> {
    project.alignments.iter().find(|a| a.id == id).or_else(|| {
        project
            .yard
            .as_ref()
            .and_then(|y| y.alignments.iter().find(|a| a.id == id))
    })
}

pub fn alignment_by_id_mut<'a>(
    project: &'a mut AlignmentProject,
    id: u32,
) -> Option<&'a mut Alignment> {
    if let Some(a) = project.alignments.iter_mut().find(|a| a.id == id) {
        return Some(a);
    }
    project
        .yard
        .as_mut()
        .and_then(|y| y.alignments.iter_mut().find(|a| a.id == id))
}
