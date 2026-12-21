use stacad_types::point::Point2;
use stacad_types::signal::{Direction, Signal, SignalAspect, SignalKind, TrackLocation};
use stacad_types::station_yard::StationYard;
use stacad_types::topology::{Edge, Node, NodeKind, Topology};
use stacad_types::track_circuit::{TrackCircuit, TrackCircuitKind, TrackCircuitSegment, TrackRange};
use stacad_types::turnout::Turnout;
use stacad_types::validation::validate_station_yard;
use uom::si::f64::Length;
use uom::si::length::meter;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(Length::new::<meter>(x), Length::new::<meter>(y))
}

fn minimal_yard() -> StationYard {
    StationYard {
        id: 1,
        name: None,
        alignments: vec![],
        topology: Topology {
            nodes: vec![
                Node {
                    id: 1,
                    kind: NodeKind::Endpoint,
                    position: Some(p(0.0, 0.0)),
                    name: None,
                },
                Node {
                    id: 2,
                    kind: NodeKind::Endpoint,
                    position: Some(p(100.0, 0.0)),
                    name: None,
                },
            ],
            edges: vec![Edge {
                id: 1,
                name: None,
                from_node: 1,
                to_node: 2,
                alignment_id: None,
                start_kp_m: 0.0,
                end_kp_m: 100.0,
                length_m: None,
            }],
            ports: vec![],
        },
        turnouts: vec![],
        track_circuits: vec![],
        signals: vec![],
        routes: vec![],
    }
}

#[test]
fn minimal_yard_valid() {
    let issues = validate_station_yard(&minimal_yard());
    assert!(issues.is_empty(), "{issues:?}");
}

#[test]
fn detects_missing_edge_node() {
    let mut yard = minimal_yard();
    yard.topology.edges[0].to_node = 99;
    let issues = validate_station_yard(&yard);
    assert!(issues.iter().any(|i| i.code == "E_TOPO_MISSING_TO_NODE"));
}

#[test]
fn detects_invalid_track_circuit_range() {
    let mut yard = minimal_yard();
    yard.track_circuits.push(TrackCircuit {
        id: 1,
        name: None,
        kind: TrackCircuitKind::Berth,
        ranges: vec![TrackCircuitSegment::Edge(TrackRange {
            edge_id: 1,
            from_m: 90.0,
            to_m: 110.0,
        })],
    });
    let issues = validate_station_yard(&yard);
    assert!(
        issues
            .iter()
            .any(|i| i.code == "E_TRACKCIRCUIT_RANGE_INVALID")
    );
}

#[test]
fn detects_signal_out_of_range() {
    let mut yard = minimal_yard();
    yard.signals.push(Signal {
        id: 1,
        name: None,
        kind: SignalKind::Departure,
        location: TrackLocation {
            edge_id: 1,
            offset_m: 101.0,
        },
        direction: Direction::Forward,
        aspects: vec![SignalAspect::G],
    });
    let issues = validate_station_yard(&yard);
    assert!(
        issues
            .iter()
            .any(|i| i.code == "E_SIGNAL_LOCATION_OUT_OF_RANGE")
    );
}

#[test]
fn detects_turnout_duplicate_port_nodes() {
    let mut yard = minimal_yard();
    yard.turnouts.push(Turnout {
        id: 1,
            name: None,
        position: p(50.0, 0.0),
        angle: 0.0,
        number: 10.0,
        branch_ratio: 1.0,
        ports: Some(stacad_types::turnout::TurnoutPorts {
            common: 1,
            normal: 2,
            reverse: 2,
        }),
        branch_side: None,
    });
    let issues = validate_station_yard(&yard);
    assert!(issues.iter().any(|i| i.code == "E_TURNOUT_PORT_DUP_NODE"));
}

#[test]
fn detects_invalid_turnout_number() {
    let mut yard = minimal_yard();
    yard.turnouts.push(Turnout {
        id: 1,
            name: None,
        position: p(50.0, 0.0),
        angle: 0.0,
        number: 0.0,
        branch_ratio: 1.0,
        ports: None,
        branch_side: None,
    });
    let issues = validate_station_yard(&yard);
    assert!(issues.iter().any(|i| i.code == "E_TURNOUT_NUMBER_INVALID"));
}

#[test]
fn detects_invalid_turnout_branch_ratio() {
    let mut yard = minimal_yard();
    yard.turnouts.push(Turnout {
        id: 1,
            name: None,
        position: p(50.0, 0.0),
        angle: 0.0,
        number: 8.0,
        branch_ratio: 1.5,
        ports: None,
        branch_side: None,
    });
    let issues = validate_station_yard(&yard);
    assert!(
        issues
            .iter()
            .any(|i| i.code == "E_TURNOUT_BRANCH_RATIO_INVALID")
    );
}

#[test]
fn detects_turnout_port_topology_mismatch() {
    let mut yard = minimal_yard();
    use stacad_types::topology::{Port, PortOwnerKind};
    yard.topology.ports.push(Port {
        id: 1,
        owner_kind: PortOwnerKind::Turnout,
        owner_id: 1,
        name: "common".into(),
        node_id: 2, // turnout ports.common = 1 と不一致
    });
    yard.turnouts.push(Turnout {
        id: 1,
            name: None,
        position: p(50.0, 0.0),
        angle: 0.0,
        number: 8.0,
        branch_ratio: 1.0,
        ports: Some(stacad_types::turnout::TurnoutPorts {
            common: 1,
            normal: 2,
            reverse: 1,
        }),
        branch_side: None,
    });
    let issues = validate_station_yard(&yard);
    assert!(
        issues
            .iter()
            .any(|i| i.code == "E_TURNOUT_PORT_TOPOLOGY_MISMATCH")
    );
}

#[test]
fn sample_yard_json_validates() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../examples/station-yard.json");
    let json = std::fs::read_to_string(path).unwrap();
    let project: stacad_types::project::AlignmentProject = serde_json::from_str(&json).unwrap();
    let yard = project.yard.unwrap();
    let issues = validate_station_yard(&yard);
    assert!(issues.is_empty(), "{issues:?}");
}

#[test]
fn turnout_boundary_angle_mismatch_is_reported() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../examples/station-yard.json");
    let json = std::fs::read_to_string(path).unwrap();
    let project: stacad_types::project::AlignmentProject = serde_json::from_str(&json).unwrap();
    let mut yard = project.yard.unwrap();
    // 1本目の線形のIPをずらして、分岐器境界の接線角を不整合にする
    yard.alignments[0].points[0].y_m = -50.0;
    let issues = validate_station_yard(&yard);
    assert!(
        issues
            .iter()
            .any(|i| i.code == "E_TURNOUT_ALIGNMENT_ANGLE_MISMATCH")
    );
}

#[test]
fn detects_empty_route_path() {
    use stacad_types::route::{Route, RouteEnd};

    let mut yard = minimal_yard();
    yard.signals.push(Signal {
        id: 1,
        name: None,
        kind: SignalKind::Departure,
        location: TrackLocation {
            edge_id: 1,
            offset_m: 0.0,
        },
        direction: Direction::Forward,
        aspects: vec![SignalAspect::G],
    });
    yard.routes.push(Route {
        id: 1,
        name: "1R".into(),
        kind: Default::default(),
        start_signal: 1,
        end: RouteEnd::TrackEnd { node_id: 2 },
        path: vec![],
        turnout_positions: vec![],
        signal_controls: vec![],
        conflicts: vec![],
        approach_lock: None,
    });
    let issues = validate_station_yard(&yard);
    assert!(issues.iter().any(|i| i.code == "E_ROUTE_PATH_EMPTY"));
}

/// 8番分岐器から分岐して8番分岐器で合流する渡り線のテストケース。
///
/// 分岐器番数 N と交叉角 θ の関係（図書 03-senro-chushin.typ より）:
///   N = 1 / (2 sin(θ/2))  =>  θ = 2 asin(1/(2N))
/// `Alignment.points` は実 IP のみを持ち、始点・終点は topology と
/// 分岐器幾何から導出する。
#[test]
fn eight_turnout_crossover() {
    use std::f64::consts::PI;

    use stacad_types::alignment::{Alignment, AlignmentPoint};
    use stacad_types::topology::{Port, PortOwnerKind};
    use stacad_types::turnout::{JAPANESE_GAUGE_M, TurnoutPorts};

    let theta = 2.0 * (1.0 / 16.0_f64).asin();
    assert!((theta - 0.12508).abs() < 1e-4, "8番の交叉角: {theta}");

    let radius = JAPANESE_GAUGE_M * (1.0 / (1.0 - theta.cos()) - 0.5);
    let dx = radius * theta.sin();
    let dy = radius * (1.0 - theta.cos());
    let d = 6.0; // 線路間隔 [m]

    let t1 = Turnout {
        id: 1,
            name: None,
        position: p(-dx, -dy),
        angle: 0.0,
        number: 8.0,
        branch_ratio: 1.0,
        ports: None,
        branch_side: Some(1.0),
    };
    let g1 = t1.geometry(JAPANESE_GAUGE_M, 1.0);
    let t2 = Turnout {
        id: 2,
            name: None,
        position: p(100.0 + dx, d + dy),
        angle: PI,
        number: 8.0,
        branch_ratio: 1.0,
        ports: None,
        branch_side: Some(1.0),
    };
    let g2 = t2.geometry(JAPANESE_GAUGE_M, 1.0);

    let xy = |pt: Point2| (pt.x.get::<meter>(), pt.y.get::<meter>());
    assert!(xy(g1.reverse).0.abs() < 1e-9);
    assert!(xy(g1.reverse).1.abs() < 1e-9);
    assert!((xy(g2.reverse).0 - 100.0).abs() < 1e-9);
    assert!((xy(g2.reverse).1 - d).abs() < 1e-9);

    fn straight(id: u32, name: &str, _y: f64) -> Alignment {
        Alignment {
            id,
            name: Some(name.into()),
            start_kp_m: 0.0,
            // 本線は IP なし
            points: vec![],
        }
    }

    // 渡り線の IP は分岐曲線の外側にのみ置く。始点 (0,0), 終点 (100,6) は
    // topology と分岐器から導出する。IP は始点/終点の接線（角度 theta）上に置く。
    let t = (d / 2.0) / theta.sin();
    let (ct, st) = (theta.cos(), theta.sin());
    let crossover = Alignment {
        id: 10,
        name: Some("8番-8番 渡り線".into()),
        start_kp_m: 0.0,
        points: vec![
            AlignmentPoint {
                id: 1,
                x_m: t * ct,
                y_m: t * st,
                radius_m: 80.0,
                transition_length_m: 0.0,
            },
            AlignmentPoint {
                id: 2,
                x_m: 100.0 - t * ct,
                y_m: d - t * st,
                radius_m: 80.0,
                transition_length_m: 0.0,
            },
        ],
    };

    let mut yard = minimal_yard();
    yard.alignments = vec![
        straight(1, "下り本線（T1を通過）", -dy),
        straight(2, "上り本線（T2を通過）", d + dy),
        crossover,
    ];

    yard.topology.nodes = vec![
        Node {
            id: 1,
            kind: NodeKind::Endpoint,
            position: Some(p(-50.0, -dy)),
            name: Some("下り本線西端".into()),
        },
        Node {
            id: 2,
            kind: NodeKind::Junction,
            position: Some(g1.common),
            name: Some("T1共通端".into()),
        },
        Node {
            id: 3,
            kind: NodeKind::Junction,
            position: Some(g1.normal),
            name: Some("T1定位端".into()),
        },
        Node {
            id: 4,
            kind: NodeKind::Endpoint,
            position: Some(p(150.0, -dy)),
            name: Some("下り本線東端".into()),
        },
        Node {
            id: 5,
            kind: NodeKind::Junction,
            position: Some(g1.reverse),
            name: Some("T1反位端（渡り線起点）".into()),
        },
        Node {
            id: 6,
            kind: NodeKind::Junction,
            position: Some(g2.reverse),
            name: Some("T2反位端（渡り線終点）".into()),
        },
        Node {
            id: 7,
            kind: NodeKind::Junction,
            position: Some(g2.normal),
            name: Some("T2定位端".into()),
        },
        Node {
            id: 8,
            kind: NodeKind::Endpoint,
            position: Some(p(150.0, d + dy)),
            name: Some("上り本線東端".into()),
        },
        Node {
            id: 9,
            kind: NodeKind::Junction,
            position: Some(g2.common),
            name: Some("T2共通端".into()),
        },
        Node {
            id: 10,
            kind: NodeKind::Endpoint,
            position: Some(p(-50.0, d + dy)),
            name: Some("上り本線西端".into()),
        },
    ];

    // エッジ: T1手前 / T1定位側 / 渡り線 / T2定位側 / T2手前 の5本
    yard.topology.edges = vec![
        Edge {
            id: 1,
            name: Some("T1手前".into()),
            from_node: 1,
            to_node: 2,
            alignment_id: Some(1),
            start_kp_m: 0.0,
            end_kp_m: 50.0 - dx,
            length_m: None,
        },
        Edge {
            id: 2,
            name: Some("T1定位側".into()),
            from_node: 3,
            to_node: 4,
            alignment_id: Some(1),
            start_kp_m: 50.0,
            end_kp_m: 200.0,
            length_m: None,
        },
        Edge {
            id: 3,
            name: Some("8番-8番渡り線".into()),
            from_node: 5,
            to_node: 6,
            alignment_id: Some(10),
            start_kp_m: 0.0,
            end_kp_m: 114.2362493596606,
            length_m: None,
        },
        Edge {
            id: 4,
            name: Some("T2定位側".into()),
            from_node: 10,
            to_node: 7,
            alignment_id: Some(2),
            start_kp_m: 0.0,
            end_kp_m: 150.0,
            length_m: None,
        },
        Edge {
            id: 5,
            name: Some("T2手前".into()),
            from_node: 9,
            to_node: 8,
            alignment_id: Some(2),
            start_kp_m: 150.0 + dx,
            end_kp_m: 200.0,
            length_m: None,
        },
    ];

    yard.turnouts = vec![
        Turnout {
            id: 1,
            name: None,
            position: g1.common,
            angle: 0.0,
            number: 8.0,
            branch_ratio: 1.0,
            ports: Some(TurnoutPorts {
                common: 2,
                normal: 3,
                reverse: 5,
            }),
            branch_side: Some(1.0),
        },
        Turnout {
            id: 2,
            name: None,
            position: g2.common,
            angle: PI,
            number: 8.0,
            branch_ratio: 1.0,
            ports: Some(TurnoutPorts {
                common: 9,
                normal: 7,
                reverse: 6,
            }),
            branch_side: Some(1.0),
        },
    ];
    yard.topology.ports = vec![
        Port {
            id: 1,
            owner_kind: PortOwnerKind::Turnout,
            owner_id: 1,
            name: "common".into(),
            node_id: 2,
        },
        Port {
            id: 2,
            owner_kind: PortOwnerKind::Turnout,
            owner_id: 1,
            name: "normal".into(),
            node_id: 3,
        },
        Port {
            id: 3,
            owner_kind: PortOwnerKind::Turnout,
            owner_id: 1,
            name: "reverse".into(),
            node_id: 5,
        },
        Port {
            id: 4,
            owner_kind: PortOwnerKind::Turnout,
            owner_id: 2,
            name: "common".into(),
            node_id: 9,
        },
        Port {
            id: 5,
            owner_kind: PortOwnerKind::Turnout,
            owner_id: 2,
            name: "normal".into(),
            node_id: 7,
        },
        Port {
            id: 6,
            owner_kind: PortOwnerKind::Turnout,
            owner_id: 2,
            name: "reverse".into(),
            node_id: 6,
        },
    ];

    assert_eq!(yard.alignments.len(), 3);
    let built = yard.built_alignments().unwrap();
    let cross = &built[2];
    assert_eq!(cross.segments.len(), 5);

    let start = cross.point_at(cross.start_kp_m()).unwrap();
    let end = cross.point_at(cross.end_kp_m()).unwrap();
    assert!((xy(start).0 - 0.0).abs() < 1e-6);
    assert!((xy(start).1 - 0.0).abs() < 1e-6);
    assert!((xy(end).0 - 100.0).abs() < 1e-6);
    assert!((xy(end).1 - d).abs() < 1e-6);

    // 両端の接線は分岐曲線と連続（END4 で折れ角が出ないこと）
    let start_heading = cross.tangent_at(cross.start_kp_m()).unwrap().angle_rad();
    assert!((start_heading - theta).abs() < 1e-9, "{start_heading}");
    let end_heading = cross.tangent_at(cross.end_kp_m()).unwrap().angle_rad();
    let diff = (end_heading - theta).rem_euclid(PI);
    assert!(diff < 1e-9 || (PI - diff).abs() < 1e-9, "{end_heading}");

    let issues = validate_station_yard(&yard);
    assert!(issues.is_empty(), "{issues:?}");
}

#[test]
fn crossover_example_json_validates() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../examples/turnout-crossover.json"
    );
    let json = std::fs::read_to_string(path).unwrap();
    let project: stacad_types::project::AlignmentProject = serde_json::from_str(&json).unwrap();
    let yard = project.yard.unwrap();
    assert_eq!(yard.turnouts.len(), 2);
    assert!(yard.turnouts.iter().all(|t| t.number == 8.0));
    // 2本の本線（各分岐器の定位側）+ 1本の渡り線
    assert_eq!(yard.alignments.len(), 3);

    let theta = 2.0 * (1.0 / 16.0_f64).asin();
    use stacad_types::turnout::JAPANESE_GAUGE_M;
    assert_eq!(yard.alignments[2].points.len(), 2, "IP列に端点を含めない");

    let built = yard.built_alignments().unwrap();
    let cross = &built[2];
    let g1 = yard.turnouts[0].geometry(JAPANESE_GAUGE_M, 1.0);
    let g2 = yard.turnouts[1].geometry(JAPANESE_GAUGE_M, 1.0);
    let start = cross.point_at(cross.start_kp_m()).unwrap();
    let end = cross.point_at(cross.end_kp_m()).unwrap();
    for (actual, expected) in [(start, g1.reverse), (end, g2.reverse)] {
        assert!((actual.x.get::<meter>() - expected.x.get::<meter>()).abs() < 1e-6);
        assert!((actual.y.get::<meter>() - expected.y.get::<meter>()).abs() < 1e-6);
    }
    let end_heading = cross.tangent_at(cross.end_kp_m()).unwrap().angle_rad();
    let diff = (end_heading - theta).rem_euclid(std::f64::consts::PI);
    assert!(diff < 1e-9 || (std::f64::consts::PI - diff).abs() < 1e-9);

    let issues = validate_station_yard(&yard);
    assert!(issues.is_empty(), "{issues:?}");
}
