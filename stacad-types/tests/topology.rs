use stacad_types::point::Point2;
use stacad_types::signal::{Direction, Signal, SignalAspect, SignalKind, TrackLocation};
use stacad_types::station_yard::StationYard;
use stacad_types::topology::{Edge, Node, NodeKind, Topology};
use stacad_types::track_circuit::{TrackCircuit, TrackCircuitKind, TrackRange};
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
        ranges: vec![TrackRange {
            edge_id: 1,
            from_m: 90.0,
            to_m: 110.0,
        }],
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
        position: p(50.0, 0.0),
        angle: 0.0,
        number: 10.0,
        branch_ratio: 1.0,
        ports: Some(stacad_types::turnout::TurnoutPorts {
            common: 1,
            normal: 2,
            reverse: 2,
        }),
    });
    let issues = validate_station_yard(&yard);
    assert!(issues.iter().any(|i| i.code == "E_TURNOUT_PORT_DUP_NODE"));
}

#[test]
fn detects_invalid_turnout_number() {
    let mut yard = minimal_yard();
    yard.turnouts.push(Turnout {
        id: 1,
        position: p(50.0, 0.0),
        angle: 0.0,
        number: 0.0,
        branch_ratio: 1.0,
        ports: None,
    });
    let issues = validate_station_yard(&yard);
    assert!(issues.iter().any(|i| i.code == "E_TURNOUT_NUMBER_INVALID"));
}

#[test]
fn detects_invalid_turnout_branch_ratio() {
    let mut yard = minimal_yard();
    yard.turnouts.push(Turnout {
        id: 1,
        position: p(50.0, 0.0),
        angle: 0.0,
        number: 8.0,
        branch_ratio: 1.5,
        ports: None,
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
        position: p(50.0, 0.0),
        angle: 0.0,
        number: 8.0,
        branch_ratio: 1.0,
        ports: Some(stacad_types::turnout::TurnoutPorts {
            common: 1,
            normal: 2,
            reverse: 1,
        }),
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
/// 分岐器番数 N とクロッシング角 θ の関係（図書 03-senro-chushin.typ より）:
///   N = 1 / (2 sin(θ/2))  =>  θ = 2 asin(1/(2N))
/// 分岐器の端点（common/normal/reverse）は `Turnout::geometry` から計算し、
/// IP 列には分岐曲線の外側にある点のみを保持する。
#[test]
fn eight_turnout_crossover() {
    use stacad_types::alignment::{Alignment, AlignmentPoint};
    use stacad_types::topology::{Port, PortOwnerKind};
    use stacad_types::turnout::{JAPANESE_GAUGE_M, TurnoutPorts};

    let theta = 2.0 * (1.0 / 16.0_f64).asin();
    assert!((theta - 0.12508).abs() < 1e-4, "8番の交叉角: {theta}");

    let radius = JAPANESE_GAUGE_M * (1.0 / (1.0 - theta.cos()) - 0.5);
    let dx = radius * theta.sin();
    let dy = radius * (1.0 - theta.cos());
    let d = 6.0; // 線路間隔 [m]

    // 分岐器の端点は IP ではなく Turnout から計算する
    let t1 = Turnout {
        id: 1,
        position: p(-dx, -dy),
        angle: 0.0,
        number: 8.0,
        branch_ratio: 1.0,
        ports: None,
    };
    let g1 = t1.geometry(JAPANESE_GAUGE_M, 1.0);
    let t2 = Turnout {
        id: 2,
        position: p(100.0 + dx, d + dy),
        angle: std::f64::consts::PI,
        number: 8.0,
        branch_ratio: 1.0,
        ports: None,
    };
    let g2 = t2.geometry(JAPANESE_GAUGE_M, 1.0);

    let xy = |pt: Point2| (pt.x.get::<meter>(), pt.y.get::<meter>());
    assert!(xy(g1.reverse).0.abs() < 1e-9);
    assert!(xy(g1.reverse).1.abs() < 1e-9);
    assert!((xy(g2.reverse).0 - 100.0).abs() < 1e-9);
    assert!((xy(g2.reverse).1 - d).abs() < 1e-9);

    fn straight(id: u32, name: &str, y: f64) -> Alignment {
        Alignment {
            id,
            name: Some(name.into()),
            start_kp_m: 0.0,
            points: vec![
                AlignmentPoint {
                    id: 1,
                    x_m: -50.0,
                    y_m: y,
                    radius_m: 0.0,
                    transition_length_m: 0.0,
                },
                AlignmentPoint {
                    id: 2,
                    x_m: 150.0,
                    y_m: y,
                    radius_m: 0.0,
                    transition_length_m: 0.0,
                },
            ],
        }
    }

    // 渡り線の線形: T1 反位端 (0,0) から T2 反位端 (100,6) まで。
    // points[0] / points[3] は始点・終点であり IP ではない。
    // 最初の実 IP は分岐器曲線の外側にある points[1]。
    let crossover = Alignment {
        id: 10,
        name: Some("8番-8番 渡り線".into()),
        start_kp_m: 0.0,
        points: vec![
            AlignmentPoint {
                id: 1,
                x_m: 0.0,
                y_m: 0.0,
                radius_m: 0.0,
                transition_length_m: 0.0,
            },
            AlignmentPoint {
                id: 2,
                x_m: 40.0,
                y_m: 40.0 * theta.tan(),
                radius_m: 80.0,
                transition_length_m: 0.0,
            },
            AlignmentPoint {
                id: 3,
                x_m: 60.0,
                y_m: d + 40.0 * theta.tan(),
                radius_m: 60.0,
                transition_length_m: 0.0,
            },
            AlignmentPoint {
                id: 4,
                x_m: 100.0,
                y_m: d,
                radius_m: 0.0,
                transition_length_m: 0.0,
            },
        ],
    };
    let built = crossover.build().unwrap();
    assert_eq!(built.segments.len(), 5);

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
            end_kp_m: 101.0,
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
            position: g1.common,
            angle: 0.0,
            number: 8.0,
            branch_ratio: 1.0,
            ports: Some(TurnoutPorts {
                common: 2,
                normal: 3,
                reverse: 5,
            }),
        },
        Turnout {
            id: 2,
            position: g2.common,
            angle: std::f64::consts::PI,
            number: 8.0,
            branch_ratio: 1.0,
            ports: Some(TurnoutPorts {
                common: 9,
                normal: 7,
                reverse: 6,
            }),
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

    // 渡り線の始点は T1 の反位端だが、最初の実 IP は分岐曲線の外側にある
    use stacad_types::turnout::JAPANESE_GAUGE_M;
    let crossover = &yard.alignments[2];
    let g1 = yard.turnouts[0].geometry(JAPANESE_GAUGE_M, 1.0);
    assert!((g1.reverse.x.get::<meter>() - crossover.points[0].x_m).abs() < 1e-6);
    assert!((g1.reverse.y.get::<meter>() - crossover.points[0].y_m).abs() < 1e-6);
    assert!((crossover.points[1].x_m - 40.0).abs() < 1e-6);

    let issues = validate_station_yard(&yard);
    assert!(issues.is_empty(), "{issues:?}");
}
