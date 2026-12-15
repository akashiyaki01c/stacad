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
