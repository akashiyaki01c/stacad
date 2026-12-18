use stacad_types::alignment::Alignment;
use stacad_types::project::AlignmentProject;
use stacad_types::station_yard::StationYard;

pub fn next_alignment_id(project: &AlignmentProject) -> u32 {
    let mut max_id = project.alignments.iter().map(|a| a.id).max().unwrap_or(0);
    if let Some(yard) = &project.yard {
        max_id = max_id.max(yard.alignments.iter().map(|a| a.id).max().unwrap_or(0));
    }
    max_id + 1
}

pub fn next_point_id(alignment: &Alignment) -> u32 {
    // Alignment内で一意なら十分だが、削除後の再採番や手入力の混乱を避けるため
    // 同一Alignment内の既存IDと衝突しない値を返す。
    alignment.points.iter().map(|p| p.id).max().unwrap_or(0) + 1
}

pub fn next_point_id_global(project: &AlignmentProject) -> u32 {
    let mut max_id = project
        .alignments
        .iter()
        .flat_map(|a| a.points.iter().map(|p| p.id))
        .max()
        .unwrap_or(0);
    if let Some(yard) = &project.yard {
        max_id = max_id.max(
            yard.alignments
                .iter()
                .flat_map(|a| a.points.iter().map(|p| p.id))
                .max()
                .unwrap_or(0),
        );
    }
    max_id + 1
}

pub fn next_node_id(yard: &StationYard) -> u32 {
    yard.topology.nodes.iter().map(|n| n.id).max().unwrap_or(0) + 1
}

pub fn next_edge_id(yard: &StationYard) -> u32 {
    yard.topology.edges.iter().map(|e| e.id).max().unwrap_or(0) + 1
}

pub fn next_port_id(yard: &StationYard) -> u32 {
    yard.topology.ports.iter().map(|p| p.id).max().unwrap_or(0) + 1
}

pub fn next_turnout_id(yard: &StationYard) -> u32 {
    yard.turnouts.iter().map(|t| t.id).max().unwrap_or(0) + 1
}

pub fn next_track_circuit_id(yard: &StationYard) -> u32 {
    yard.track_circuits.iter().map(|t| t.id).max().unwrap_or(0) + 1
}

pub fn next_signal_id(yard: &StationYard) -> u32 {
    yard.signals.iter().map(|s| s.id).max().unwrap_or(0) + 1
}

pub fn next_route_id(yard: &StationYard) -> u32 {
    yard.routes.iter().map(|r| r.id).max().unwrap_or(0) + 1
}
