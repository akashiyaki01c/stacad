use std::f64::consts::PI;

use stacad_types::point::Point2;
use stacad_types::topology::{Node, Topology};
use stacad_types::turnout::{JAPANESE_GAUGE_M, Turnout, TurnoutPorts};
use uom::si::f64::Length;
use uom::si::length::meter;

fn p(x_m: f64, y_m: f64) -> Point2 {
    Point2::new(Length::new::<meter>(x_m), Length::new::<meter>(y_m))
}

fn node(id: u32, position: Point2) -> Node {
    Node {
        id,
        kind: Default::default(),
        position: Some(position),
        name: None,
    }
}

fn xy(p: Point2) -> (f64, f64) {
    (p.x.get::<meter>(), p.y.get::<meter>())
}

fn assert_xy(actual: Point2, expected: (f64, f64)) {
    let (x, y) = xy(actual);
    assert!((x - expected.0).abs() < 1e-9, "x: {x} != {}", expected.0);
    assert!((y - expected.1).abs() < 1e-9, "y: {y} != {}", expected.1);
}

fn turnout_8(position: Point2, angle: f64) -> Turnout {
    Turnout {
        id: 1,
            name: None,
        position,
        angle,
        number: 8.0,
        branch_ratio: 1.0,
        ports: None,
        branch_side: None,
    }
}

#[test]
fn eight_turnout_geometry_matches_diagram_book() {
    // 図書 03-senro-chushin.typ:
    //   N = 1/(2 sin(theta/2)), R = G(1/(1-cos theta) - 1/2)
    let theta = 2.0 * (1.0 / 16.0_f64).asin();
    let radius = JAPANESE_GAUGE_M * (1.0 / (1.0 - theta.cos()) - 0.5);
    let dx = radius * theta.sin();
    let dy = radius * (1.0 - theta.cos());

    let t = turnout_8(p(-dx, -dy), 0.0);
    let g = t.geometry(JAPANESE_GAUGE_M, 1.0);

    assert!((g.crossing_angle_rad - theta).abs() < 1e-12);
    assert!((g.reverse_radius_m - radius).abs() < 1e-9);
    assert!((g.normal_radius_m).abs() < 1e-9);
    assert!((g.reverse_angle_rad - theta).abs() < 1e-12);
    assert!((g.normal_angle_rad).abs() < 1e-12);
    assert_xy(g.common, (-dx, -dy));
    assert_xy(g.normal, (0.0, -dy));
    assert_xy(g.reverse, (0.0, 0.0));

    assert_xy(g.reverse_point_at(0.0), (-dx, -dy));
    assert_xy(g.reverse_point_at(1.0), (0.0, 0.0));
    assert_xy(g.normal_point_at(0.0), (-dx, -dy));
    assert_xy(g.normal_point_at(1.0), (0.0, -dy));
    // compat
    assert_xy(g.branch_point_at(1.0), (0.0, 0.0));
}

#[test]
fn turnout_geometry_uses_topology_to_infer_branch_side() {
    let theta = 2.0 * (1.0 / 16.0_f64).asin();
    let radius = JAPANESE_GAUGE_M * (1.0 / (1.0 - theta.cos()) - 0.5);
    let dx = radius * theta.sin();
    let dy = radius * (1.0 - theta.cos());

    // 西向き（angle = pi）の分岐器。reverse が common より南にあるので左分岐。
    let t = Turnout {
        id: 2,
            name: None,
        position: p(dx, dy),
        angle: PI,
        number: 8.0,
        branch_ratio: 1.0,
        ports: Some(TurnoutPorts {
            common: 1,
            normal: 2,
            reverse: 3,
        }),
        branch_side: None,
    };
    let topology = Topology {
        nodes: vec![
            node(1, p(dx, dy)),
            node(2, p(0.0, dy)),
            node(3, p(0.0, 0.0)),
        ],
        ..Topology::default()
    };

    assert_eq!(t.branch_side_from_ports(&topology), Some(1.0));
    let g = t.geometry_with_topology(&topology, JAPANESE_GAUGE_M);
    assert_xy(g.reverse, (0.0, 0.0));
    assert_xy(g.normal, (0.0, dy));
}

#[test]
fn symmetrical_turnout_splits_angle_by_branch_ratio() {
    let t = Turnout {
        id: 3,
            name: None,
        position: p(0.0, 0.0),
        angle: 0.0,
        number: 8.0,
        branch_ratio: 0.5,
        ports: None,
        branch_side: Some(1.0),
    };
    let g = t.geometry(JAPANESE_GAUGE_M, 1.0);
    let theta = t.crossing_angle_rad();
    assert!((g.reverse_angle_rad - theta * 0.5).abs() < 1e-12);
    assert!((g.normal_angle_rad - theta * 0.5).abs() < 1e-12);
    // symmetrical: both sides should be mirror around x axis
    let (nx, ny) = xy(g.normal);
    let (rx, ry) = xy(g.reverse);
    assert!((nx - rx).abs() < 1e-9);
    assert!((ny + ry).abs() < 1e-9);
    assert!(g.normal_radius_m > 0.0);
    assert!(g.reverse_radius_m > 0.0);
    assert!((g.normal_radius_m - g.reverse_radius_m).abs() < 1e-9);
    // endpoints lie on their respective arcs
    assert_xy(g.normal_point_at(1.0), (nx, ny));
    assert_xy(g.reverse_point_at(1.0), (rx, ry));
}
