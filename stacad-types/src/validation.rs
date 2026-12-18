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
    pub node_id: Option<u32>,
    pub edge_id: Option<u32>,
    pub port_id: Option<u32>,
    pub turnout_id: Option<u32>,
    pub track_circuit_id: Option<u32>,
    pub signal_id: Option<u32>,
    pub route_id: Option<u32>,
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
            node_id: None,
            edge_id: None,
            port_id: None,
            turnout_id: None,
            track_circuit_id: None,
            signal_id: None,
            route_id: None,
        }
    }

    fn with_node(mut self, id: u32) -> Self {
        self.node_id = Some(id);
        self
    }
    fn with_edge(mut self, id: u32) -> Self {
        self.edge_id = Some(id);
        self
    }
    fn with_port(mut self, id: u32) -> Self {
        self.port_id = Some(id);
        self
    }
    fn with_turnout(mut self, id: u32) -> Self {
        self.turnout_id = Some(id);
        self
    }
    fn with_track_circuit(mut self, id: u32) -> Self {
        self.track_circuit_id = Some(id);
        self
    }
    fn with_signal(mut self, id: u32) -> Self {
        self.signal_id = Some(id);
        self
    }
    fn with_route(mut self, id: u32) -> Self {
        self.route_id = Some(id);
        self
    }
}

pub fn validate_alignment(alignment: &Alignment) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();

    // points は実 IP のみ。空でも始点・終点が外部から与えられれば有効。
    if alignment.points.is_empty() {
        return issues;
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
        if p.transition_length_m > 0.0 && p.radius_m == 0.0 {
            issues.push(ValidationIssue::error(
                "E_TRANSITION_WITHOUT_RADIUS",
                format!(
                    "point {} has transition_length_m={} but radius_m is 0",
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

    // 緩和曲線が交会角に対して長すぎないか（円弧が残るか）
    for w in alignment.points.windows(3) {
        let cur = &w[1];
        if cur.radius_m <= 0.0 || cur.transition_length_m <= 0.0 {
            continue;
        }
        let v1x = cur.x_m - w[0].x_m;
        let v1y = cur.y_m - w[0].y_m;
        let v2x = w[2].x_m - cur.x_m;
        let v2y = w[2].y_m - cur.y_m;
        let ia = (v1x * v2y - v1y * v2x).atan2(v1x * v2x + v1y * v2y).abs();
        let phi = cur.transition_length_m / (2.0 * cur.radius_m);
        if 2.0 * phi >= ia {
            issues.push(ValidationIssue::error(
                "E_TRANSITION_TOO_LONG",
                format!(
                    "point {} has transition_length_m={} with radius_m={} but IA={} rad",
                    cur.id, cur.transition_length_m, cur.radius_m, ia
                ),
                Some(alignment.id),
                Some(cur.id),
            ));
        }
    }

    // 幾何計算可能性チェック（曲線長過大など）。
    // IP が 1 つ以下なら端点外部指定が必要なため、ここでは build() しない。
    if alignment.points.len() < 2 {
        return issues;
    }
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

    // 始点・終点を topology / 分岐器から導出した上で幾何を検証する
    let built = yard.built_alignments();
    if let Err(e) = &built {
        issues.push(ValidationIssue::error(
            "E_ALIGNMENT_GEOMETRY_INVALID",
            e.to_string(),
            None,
            None,
        ));
    }
    if let Ok(built) = &built {
        issues.extend(validate_turnout_boundary_angles(yard, built));
    }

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
            node_id: t.node_id,
            edge_id: t.edge_id,
            port_id: t.port_id,
            turnout_id: None,
            track_circuit_id: None,
            signal_id: None,
            route_id: None,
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
        if !to.number.is_finite() || to.number <= 0.0 {
            issues.push(ValidationIssue::error(
                "E_TURNOUT_NUMBER_INVALID",
                format!("turnout {} has invalid number {}", to.id, to.number),
                None,
                None,
            ));
        }
        if !to.branch_ratio.is_finite() || to.branch_ratio <= 0.0 || to.branch_ratio > 1.0 {
            issues.push(ValidationIssue::error(
                "E_TURNOUT_BRANCH_RATIO_INVALID",
                format!(
                    "turnout {} has invalid branch_ratio {} (expected 0 < x <= 1)",
                    to.id, to.branch_ratio
                ),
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

            // トポロジー上の Port との整合チェック
            let topology_ports: Vec<_> = yard
                .topology
                .ports
                .iter()
                .filter(|p| {
                    p.owner_kind == crate::topology::PortOwnerKind::Turnout && p.owner_id == to.id
                })
                .collect();
            if !topology_ports.is_empty() {
                for (name, node_id) in [
                    ("common", ports.common),
                    ("normal", ports.normal),
                    ("reverse", ports.reverse),
                ] {
                    match topology_ports.iter().find(|p| p.name == name) {
                        None => issues.push(ValidationIssue::error(
                            "E_TURNOUT_PORT_TOPOLOGY_MISSING",
                            format!(
                                "turnout {} has no topology port named '{}'",
                                to.id, name
                            ),
                            None,
                            None,
                        )),
                        Some(p) if p.node_id != node_id => issues.push(ValidationIssue::error(
                            "E_TURNOUT_PORT_TOPOLOGY_MISMATCH",
                            format!(
                                "turnout {} port '{}' references node {} but topology port references node {}",
                                to.id, name, node_id, p.node_id
                            ),
                            None,
                            None,
                        ).with_turnout(to.id).with_port(p.id).with_node(node_id)),
                        _ => {}
                    }
                }
            }
        }
    }

    for tc in &yard.track_circuits {
        for segment in &tc.ranges {
            match segment {
                crate::track_circuit::TrackCircuitSegment::Edge(r) => {
                    match yard.topology.edge(r.edge_id) {
                        None => issues.push(
                            ValidationIssue::error(
                                "E_TRACKCIRCUIT_EDGE_NOT_FOUND",
                                format!(
                                    "track circuit {} references unknown edge {}",
                                    tc.id, r.edge_id
                                ),
                                None,
                                None,
                            )
                            .with_track_circuit(tc.id)
                            .with_edge(r.edge_id),
                        ),
                        Some(e) => {
                            if r.from_m < -1e-6
                                || r.to_m > e.length_m() + 1e-6
                                || (r.to_m - r.from_m).abs() < 1e-9
                            {
                                issues.push(
                                    ValidationIssue::error(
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
                                    )
                                    .with_track_circuit(tc.id)
                                    .with_edge(r.edge_id),
                                );
                            }
                        }
                    }
                }
                crate::track_circuit::TrackCircuitSegment::Turnout(r) => {
                    let turnout = yard.turnouts.iter().find(|t| t.id == r.turnout_id);
                    let ports = turnout.and_then(|t| t.ports.as_ref());
                    let port_node = |side: crate::track_circuit::TurnoutPortSide| {
                        ports.map(|p| match side {
                            crate::track_circuit::TurnoutPortSide::Common => p.common,
                            crate::track_circuit::TurnoutPortSide::Normal => p.normal,
                            crate::track_circuit::TurnoutPortSide::Reverse => p.reverse,
                        })
                    };
                    let invalid = turnout.is_none()
                        || ports.is_none()
                        || r.from_port == r.to_port
                        || port_node(r.from_port).is_none()
                        || port_node(r.to_port).is_none();
                    if invalid {
                        issues.push(
                            ValidationIssue::error(
                                "E_TRACKCIRCUIT_TURNOUT_RANGE_INVALID",
                                format!(
                                    "track circuit {} turnout range {:?}->{:?} is invalid",
                                    tc.id, r.from_port, r.to_port
                                ),
                                None,
                                None,
                            )
                            .with_track_circuit(tc.id)
                            .with_turnout(r.turnout_id),
                        );
                    }
                }
            }
        }
    }

    for sig in &yard.signals {
        match yard.topology.edge(sig.location.edge_id) {
            None => issues.push(
                ValidationIssue::error(
                    "E_SIGNAL_EDGE_NOT_FOUND",
                    format!(
                        "signal {} references unknown edge {}",
                        sig.id, sig.location.edge_id
                    ),
                    None,
                    None,
                )
                .with_signal(sig.id)
                .with_edge(sig.location.edge_id),
            ),
            Some(e) => {
                if sig.location.offset_m < -1e-6 || sig.location.offset_m > e.length_m() + 1e-6 {
                    issues.push(
                        ValidationIssue::error(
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
                        )
                        .with_signal(sig.id)
                        .with_edge(sig.location.edge_id),
                    );
                }
            }
        }
    }

    issues.extend(validate_routes(yard));

    issues
}

fn validate_turnout_boundary_angles(
    yard: &crate::station_yard::StationYard,
    built: &[crate::alignment::BuiltAlignment],
) -> Vec<ValidationIssue> {
    use std::f64::consts::PI;

    let mut issues = Vec::new();
    let tol = 1e-3; // rad (~0.057deg)

    let angle_diff = |a: f64, b: f64| {
        let mut d = (a - b).abs() % (2.0 * PI);
        if d > PI {
            d = 2.0 * PI - d;
        }
        d.min((PI - d).abs()) // 方向反転も許容して最小差を取る
    };

    for boundary in crate::boundary::turnout_boundaries(yard) {
        let Some(b) = built
            .iter()
            .find(|x| x.alignment_id == boundary.alignment_id)
        else {
            continue;
        };
        let Ok(tan) = b.tangent_at(boundary.kp_m) else {
            continue;
        };
        let actual = tan.y.atan2(tan.x);
        let d = angle_diff(actual, boundary.heading_rad);
        if d > tol {
            issues.push(
                ValidationIssue::error(
                    "E_TURNOUT_ALIGNMENT_ANGLE_MISMATCH",
                    format!(
                        "turnout {} port '{}' (node {}) alignment {} tangent differs by {:.6} rad at edge {}",
                        boundary.turnout_id, boundary.port_name, boundary.node_id,
                        boundary.alignment_id, d, boundary.edge_id
                    ),
                    Some(boundary.alignment_id),
                    None,
                )
                .with_turnout(boundary.turnout_id)
                .with_node(boundary.node_id)
                .with_edge(boundary.edge_id),
            );
        }
    }
    issues
}
pub fn validate_routes(yard: &crate::station_yard::StationYard) -> Vec<ValidationIssue> {
    use crate::route::{RouteConflict, RouteEnd};

    let mut issues = Vec::new();
    let mut seen = HashSet::new();

    for route in &yard.routes {
        if !seen.insert(route.id) {
            issues.push(
                ValidationIssue::error(
                    "E_ROUTE_ID_DUPLICATE",
                    format!("duplicate route id {}", route.id),
                    None,
                    None,
                )
                .with_route(route.id),
            );
        }

        if yard.signals.iter().all(|s| s.id != route.start_signal) {
            issues.push(
                ValidationIssue::error(
                    "E_ROUTE_START_SIGNAL_NOT_FOUND",
                    format!(
                        "route {} references unknown signal {}",
                        route.id, route.start_signal
                    ),
                    None,
                    None,
                )
                .with_route(route.id)
                .with_signal(route.start_signal),
            );
        }

        match route.end {
            RouteEnd::Signal { signal_id } => {
                if yard.signals.iter().all(|s| s.id != signal_id) {
                    issues.push(
                        ValidationIssue::error(
                            "E_ROUTE_END_SIGNAL_NOT_FOUND",
                            format!(
                                "route {} references unknown end signal {}",
                                route.id, signal_id
                            ),
                            None,
                            None,
                        )
                        .with_route(route.id)
                        .with_signal(signal_id),
                    );
                }
            }
            RouteEnd::Boundary { boundary_id } => {
                issues.push(
                    ValidationIssue::error(
                        "E_ROUTE_END_BOUNDARY_UNSUPPORTED",
                        format!(
                            "route {} references boundary {} but boundaries are not modeled yet",
                            route.id, boundary_id
                        ),
                        None,
                        None,
                    )
                    .with_route(route.id),
                );
            }
            RouteEnd::TrackEnd { node_id } => {
                if yard.topology.node(node_id).is_none() {
                    issues.push(
                        ValidationIssue::error(
                            "E_ROUTE_END_NODE_NOT_FOUND",
                            format!("route {} references unknown end node {}", route.id, node_id),
                            None,
                            None,
                        )
                        .with_route(route.id)
                        .with_node(node_id),
                    );
                }
            }
            RouteEnd::CarStop { .. } => {}
        }

        if route.path.is_empty() {
            issues.push(
                ValidationIssue::error(
                    "E_ROUTE_PATH_EMPTY",
                    format!("route {} has empty path", route.id),
                    None,
                    None,
                )
                .with_route(route.id),
            );
        }

        let edges: Vec<_> = route
            .path
            .iter()
            .filter_map(|id| yard.topology.edge(*id))
            .collect();
        if edges.len() != route.path.len() {
            issues.push(
                ValidationIssue::error(
                    "E_ROUTE_EDGE_NOT_FOUND",
                    format!("route {} references unknown edge", route.id),
                    None,
                    None,
                )
                .with_route(route.id),
            );
        }

        for pair in edges.windows(2) {
            let a = pair[0];
            let b = pair[1];
            let connected = a.to_node == b.from_node
                || a.from_node == b.to_node
                || a.to_node == b.to_node
                || a.from_node == b.from_node;
            if !connected {
                issues.push(
                    ValidationIssue::error(
                        "E_ROUTE_PATH_DISCONNECTED",
                        format!(
                            "route {} path edges {} and {} are not connected",
                            route.id, a.id, b.id
                        ),
                        None,
                        None,
                    )
                    .with_route(route.id)
                    .with_edge(a.id),
                );
            }
        }

        let mut seen_turnout = HashSet::new();
        for tp in &route.turnout_positions {
            if yard.turnouts.iter().all(|t| t.id != tp.turnout_id) {
                issues.push(
                    ValidationIssue::error(
                        "E_ROUTE_TURNOUT_NOT_FOUND",
                        format!(
                            "route {} references unknown turnout {}",
                            route.id, tp.turnout_id
                        ),
                        None,
                        None,
                    )
                    .with_route(route.id)
                    .with_turnout(tp.turnout_id),
                );
            }
            if !seen_turnout.insert(tp.turnout_id) {
                issues.push(
                    ValidationIssue::error(
                        "E_ROUTE_TURNOUT_DUPLICATE",
                        format!(
                            "route {} has duplicate turnout condition {}",
                            route.id, tp.turnout_id
                        ),
                        None,
                        None,
                    )
                    .with_route(route.id)
                    .with_turnout(tp.turnout_id),
                );
            }
        }

        for tc in &route.signal_controls {
            if yard.track_circuits.iter().all(|t| t.id != *tc) {
                issues.push(
                    ValidationIssue::error(
                        "E_ROUTE_SIGNAL_CONTROL_NOT_FOUND",
                        format!("route {} references unknown track circuit {}", route.id, tc),
                        None,
                        None,
                    )
                    .with_route(route.id)
                    .with_track_circuit(*tc),
                );
            }
        }

        for conflict in &route.conflicts {
            match conflict {
                RouteConflict::Route { route_id } => {
                    if *route_id == route.id {
                        issues.push(
                            ValidationIssue::error(
                                "E_ROUTE_CONFLICT_SELF",
                                format!("route {} conflicts with itself", route.id),
                                None,
                                None,
                            )
                            .with_route(route.id),
                        );
                    } else if yard.routes.iter().all(|r| r.id != *route_id) {
                        issues.push(
                            ValidationIssue::error(
                                "E_ROUTE_CONFLICT_NOT_FOUND",
                                format!(
                                    "route {} references unknown conflicting route {}",
                                    route.id, route_id
                                ),
                                None,
                                None,
                            )
                            .with_route(route.id),
                        );
                    }
                }
                RouteConflict::Turnout { turnout_id, .. } => {
                    if yard.turnouts.iter().all(|t| t.id != *turnout_id) {
                        issues.push(
                            ValidationIssue::error(
                                "E_ROUTE_CONFLICT_TURNOUT_NOT_FOUND",
                                format!(
                                    "route {} references unknown conflicting turnout {}",
                                    route.id, turnout_id
                                ),
                                None,
                                None,
                            )
                            .with_route(route.id)
                            .with_turnout(*turnout_id),
                        );
                    }
                }
            }
        }

        if let Some(lock) = &route.approach_lock {
            for tc in &lock.track_circuits {
                if yard.track_circuits.iter().all(|t| t.id != *tc) {
                    issues.push(
                        ValidationIssue::error(
                            "E_ROUTE_APPROACH_LOCK_NOT_FOUND",
                            format!(
                                "route {} approach lock references unknown track circuit {}",
                                route.id, tc
                            ),
                            None,
                            None,
                        )
                        .with_route(route.id)
                        .with_track_circuit(*tc),
                    );
                }
            }
        }
    }

    issues
}
