use stacad_export::typst::{TypstOptions, render_alignments_typst, render_station_yard_typst};
use stacad_types::alignment::{Alignment, AlignmentPoint};
use stacad_types::point::Point2;
use stacad_types::station_yard::StationYard;
use stacad_types::topology::{Node, NodeKind, Port, PortOwnerKind, Topology};
use stacad_types::turnout::{JAPANESE_GAUGE_M, Turnout, TurnoutPorts};
use uom::si::f64::Length;
use uom::si::length::meter;

fn sample() -> Alignment {
    Alignment {
        id: 1,
        name: Some("テスト線".into()),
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
                x_m: 100.0,
                y_m: 50.0,
                radius_m: 50.0,
                transition_length_m: 0.0,
            },
            AlignmentPoint {
                id: 3,
                x_m: 200.0,
                y_m: 50.0,
                radius_m: 0.0,
                transition_length_m: 0.0,
            },
        ],
    }
}

#[test]
fn render_typst_contains_key_elements() {
    let typ = render_alignments_typst("テスト", &[sample()], &TypstOptions::default()).unwrap();
    assert!(typ.contains("#image(bytes("));
    assert!(typ.contains("<polyline"));
    assert!(typ.contains("START (0, 0)"));
    assert!(typ.contains("IP2 (100, 50)"));
    assert!(typ.contains("END (200, 50)"));
    assert!(!typ.contains("IP1 ("));
    assert!(!typ.contains("IP3 ("));
    assert!(typ.contains("BCC2"));
    assert!(typ.contains("ECC2"));
    assert!(typ.contains("kp"));
}

#[test]
fn render_typst_rejects_invalid_alignment() {
    let mut a = sample();
    a.points.clear();
    assert!(render_alignments_typst("テスト", &[a], &TypstOptions::default()).is_err());
}

#[test]
fn render_transition_labels() {
    let mut a = sample();
    a.points[1].transition_length_m = 10.0;
    let typ = render_alignments_typst("緩和曲線", &[a], &TypstOptions::default()).unwrap();
    assert!(typ.contains("BTC2"));
    assert!(typ.contains("BCC2"));
    assert!(typ.contains("ECC2"));
    assert!(typ.contains("ETC2"));
}

#[test]
fn render_station_yard_draws_turnout_geometry() {
    fn p(x_m: f64, y_m: f64) -> Point2 {
        Point2::new(Length::new::<meter>(x_m), Length::new::<meter>(y_m))
    }

    fn node(id: u32, position: Point2) -> Node {
        Node {
            id,
            kind: NodeKind::Junction,
            position: Some(position),
            name: None,
        }
    }

    fn port(id: u32, owner_id: u32, name: &str, node_id: u32) -> Port {
        Port {
            id,
            owner_kind: PortOwnerKind::Turnout,
            owner_id,
            name: name.into(),
            node_id,
        }
    }

    let theta = 2.0 * (1.0 / 16.0_f64).asin();
    let radius = JAPANESE_GAUGE_M * (1.0 / (1.0 - theta.cos()) - 0.5);
    let dx = radius * theta.sin();
    let dy = radius * (1.0 - theta.cos());

    let yard = StationYard {
        id: 1,
        name: Some("分岐器描画テスト".into()),
        alignments: vec![],
        topology: Topology {
            nodes: vec![
                node(1, p(-dx, -dy)),
                node(2, p(0.0, -dy)),
                node(3, p(0.0, 0.0)),
            ],
            edges: vec![],
            ports: vec![
                port(1, 1, "common", 1),
                port(2, 1, "normal", 2),
                port(3, 1, "reverse", 3),
            ],
        },
        turnouts: vec![Turnout {
            id: 1,
            name: None,
            position: p(-dx, -dy),
            angle: 0.0,
            number: 8.0,
            branch_ratio: 1.0,
            ports: Some(TurnoutPorts {
                common: 1,
                normal: 2,
                reverse: 3,
            }),
            branch_side: None,
        }],
        track_circuits: vec![],
        signals: vec![],
        routes: vec![],
    };

    let typ = render_station_yard_typst("分岐器", &yard, &TypstOptions::default()).unwrap();
    // 分岐器は線形より後に描画し、オレンジの分岐曲線が隠れないようにする
    assert!(typ.contains("#e65100"));
    assert!(typ.contains("<polyline"));
    assert!(typ.contains(">C1</text>"));
    assert!(typ.contains(">N1</text>"));
    assert!(typ.contains(">R1</text>"));
    assert!(typ.contains(">#1</text>"));
}
