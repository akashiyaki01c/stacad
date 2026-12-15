use std::collections::HashSet;

use crate::alignment::Alignment;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    pub code: &'static str,
    pub severity: Severity,
    pub message: String,
    pub alignment_id: Option<u32>,
    pub point_id: Option<u32>,
}

impl ValidationIssue {
    fn error(
        code: &'static str,
        message: impl Into<String>,
        alignment_id: Option<u32>,
        point_id: Option<u32>,
    ) -> Self {
        Self {
            code,
            severity: Severity::Error,
            message: message.into(),
            alignment_id,
            point_id,
        }
    }
}

pub fn validate_alignment(alignment: &Alignment) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();

    if alignment.points.len() < 2 {
        issues.push(ValidationIssue::error(
            "E_ALIGNMENT_POINTS_TOO_FEW",
            "alignment requires at least 2 points",
            Some(alignment.id),
            None,
        ));
    }

    let mut seen_point_ids = HashSet::new();
    for p in &alignment.points {
        if !seen_point_ids.insert(p.id) {
            issues.push(ValidationIssue::error(
                "E_IP_ID_DUPLICATE",
                format!("duplicate point id {} in alignment {}", p.id, alignment.id),
                Some(alignment.id),
                Some(p.id),
            ));
        }
        if p.radius_m < 0.0 {
            issues.push(ValidationIssue::error(
                "E_IP_RADIUS_NEGATIVE",
                format!("point {} has negative radius {}", p.id, p.radius_m),
                Some(alignment.id),
                Some(p.id),
            ));
        }
        if p.transition_length_m < 0.0 {
            issues.push(ValidationIssue::error(
                "E_IP_TRANSITION_NEGATIVE",
                format!(
                    "point {} has negative transition_length_m {}",
                    p.id, p.transition_length_m
                ),
                Some(alignment.id),
                Some(p.id),
            ));
        }
        if p.transition_length_m > 0.0 {
            issues.push(ValidationIssue::error(
                "E_TRANSITION_NOT_SUPPORTED",
                format!(
                    "point {} has transition_length_m={} but transitions are not supported yet",
                    p.id, p.transition_length_m
                ),
                Some(alignment.id),
                Some(p.id),
            ));
        }
    }

    for w in alignment.points.windows(2) {
        let a = &w[0];
        let b = &w[1];
        let dx = b.x_m - a.x_m;
        let dy = b.y_m - a.y_m;
        if (dx * dx + dy * dy).sqrt() <= 1e-9 {
            issues.push(ValidationIssue::error(
                "E_IP_DUPLICATE_POSITION",
                format!("points {} and {} have duplicate positions", a.id, b.id),
                Some(alignment.id),
                Some(b.id),
            ));
        }
    }

    // 幾何計算可能性チェック（曲線長過大など）
    match alignment.build() {
        Ok(_) => {}
        Err(e) => issues.push(ValidationIssue::error(
            "E_ALIGNMENT_GEOMETRY_INVALID",
            e.to_string(),
            Some(alignment.id),
            None,
        )),
    }

    issues
}

pub fn validate_alignments(alignments: &[Alignment]) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    let mut seen = HashSet::new();
    for a in alignments {
        if !seen.insert(a.id) {
            issues.push(ValidationIssue::error(
                "E_ALIGNMENT_ID_DUPLICATE",
                format!("duplicate alignment id {}", a.id),
                Some(a.id),
                None,
            ));
        }
        issues.extend(validate_alignment(a));
    }
    issues
}

/// 設備・トポロジーを含む駅構内モデル全体の検証
pub fn validate_station_yard(yard: &crate::station_yard::StationYard) -> Vec<ValidationIssue> {
    let mut issues = validate_alignments(&yard.alignments);

    for t in yard.topology.validate() {
        let code = match t.code {
            crate::topology::TopologyIssueCode::DuplicateNodeId => "E_TOPO_DUPLICATE_NODE",
            crate::topology::TopologyIssueCode::DuplicateEdgeId => "E_TOPO_DUPLICATE_EDGE",
            crate::topology::TopologyIssueCode::DuplicatePortId => "E_TOPO_DUPLICATE_PORT",
            crate::topology::TopologyIssueCode::MissingFromNode => "E_TOPO_MISSING_FROM_NODE",
            crate::topology::TopologyIssueCode::MissingToNode => "E_TOPO_MISSING_TO_NODE",
            crate::topology::TopologyIssueCode::MissingPortNode => "E_TOPO_MISSING_PORT_NODE",
            crate::topology::TopologyIssueCode::SameEndNode => "E_TOPO_SAME_END_NODE",
            crate::topology::TopologyIssueCode::NegativeLength => "E_TOPO_INVALID_LENGTH",
            crate::topology::TopologyIssueCode::DisconnectedRoute => "E_TOPO_DISCONNECTED_ROUTE",
        };
        issues.push(ValidationIssue {
            code,
            severity: Severity::Error,
            message: t.message,
            alignment_id: None,
            point_id: None,
        });
    }

    let mut seen_turnout = HashSet::new();
    for to in &yard.turnouts {
        if !seen_turnout.insert(to.id) {
            issues.push(ValidationIssue::error(
                "E_TURNOUT_ID_DUPLICATE",
                format!("duplicate turnout id {}", to.id),
                None,
                None,
            ));
        }
        if let Some(ports) = &to.ports {
            let ids = [ports.common, ports.normal, ports.reverse];
            if ids[0] == ids[1] || ids[1] == ids[2] || ids[0] == ids[2] {
                issues.push(ValidationIssue::error(
                    "E_TURNOUT_PORT_DUP_NODE",
                    format!("turnout {} ports share a node", to.id),
                    None,
                    None,
                ));
            }
            for node_id in ids {
                if yard.topology.node(node_id).is_none() {
                    issues.push(ValidationIssue::error(
                        "E_TURNOUT_PORT_NODE_NOT_FOUND",
                        format!("turnout {} references unknown node {}", to.id, node_id),
                        None,
                        None,
                    ));
                }
            }
        }
    }

    for tc in &yard.track_circuits {
        for r in &tc.ranges {
            match yard.topology.edge(r.edge_id) {
                None => issues.push(ValidationIssue::error(
                    "E_TRACKCIRCUIT_EDGE_NOT_FOUND",
                    format!(
                        "track circuit {} references unknown edge {}",
                        tc.id, r.edge_id
                    ),
                    None,
                    None,
                )),
                Some(e) => {
                    if r.from_m < -1e-6
                        || r.to_m > e.length_m() + 1e-6
                        || (r.to_m - r.from_m).abs() < 1e-9
                    {
                        issues.push(ValidationIssue::error(
                            "E_TRACKCIRCUIT_RANGE_INVALID",
                            format!(
                                "track circuit {} range {}-{} is invalid for edge {} (0-{})",
                                tc.id,
                                r.from_m,
                                r.to_m,
                                r.edge_id,
                                e.length_m()
                            ),
                            None,
                            None,
                        ));
                    }
                }
            }
        }
    }

    for sig in &yard.signals {
        match yard.topology.edge(sig.location.edge_id) {
            None => issues.push(ValidationIssue::error(
                "E_SIGNAL_EDGE_NOT_FOUND",
                format!(
                    "signal {} references unknown edge {}",
                    sig.id, sig.location.edge_id
                ),
                None,
                None,
            )),
            Some(e) => {
                if sig.location.offset_m < -1e-6 || sig.location.offset_m > e.length_m() + 1e-6 {
                    issues.push(ValidationIssue::error(
                        "E_SIGNAL_LOCATION_OUT_OF_RANGE",
                        format!(
                            "signal {} offset {} is outside edge {} (0-{})",
                            sig.id,
                            sig.location.offset_m,
                            sig.location.edge_id,
                            e.length_m()
                        ),
                        None,
                        None,
                    ));
                }
            }
        }
    }

    issues
}
