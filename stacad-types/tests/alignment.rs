use std::f64::consts::PI;

use stacad_types::alignment::{Alignment, AlignmentPoint, AlignmentSegment, GeometryError};
use stacad_types::project::AlignmentProject;
use stacad_types::validation::{Severity, validate_alignments};

fn meters(v: f64) -> f64 {
    (v * 1_000_000.0).round() / 1_000_000.0
}

fn sample_alignment() -> Alignment {
    // 直線 -> 左曲線 -> 直線
    Alignment {
        id: 1,
        name: Some("sample".to_string()),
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
fn build_straight_alignment() {
    let a = Alignment {
        id: 1,
        name: None,
        start_kp_m: 10.0,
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
                y_m: 0.0,
                radius_m: 0.0,
                transition_length_m: 0.0,
            },
        ],
    };
    let built = a.build().unwrap();
    assert_eq!(built.segments.len(), 1);
    assert_eq!(built.total_length_m, 100.0);

    let p = built.point_at(60.0).unwrap();
    assert_eq!(meters(p.x.get::<uom::si::length::meter>()), 50.0);
    assert_eq!(meters(p.y.get::<uom::si::length::meter>()), 0.0);
}

#[test]
fn build_curve_and_lrs() {
    let a = sample_alignment();
    let built = a.build().unwrap();
    assert_eq!(built.segments.len(), 3);
    match built.segments[1] {
        AlignmentSegment::Arc {
            ip_id, radius_m, ..
        } => {
            assert_eq!(ip_id, 2);
            assert_eq!(radius_m, 50.0);
        }
        _ => panic!("expected arc segment"),
    }

    let arc = match &built.segments[1] {
        AlignmentSegment::Arc { .. } => built.segments[1].clone(),
        _ => unreachable!(),
    };
    let mid_kp = (arc.start_kp_m() + arc.end_kp_m()) / 2.0;
    let p = built.point_at(mid_kp).unwrap();
    let center = match arc {
        AlignmentSegment::Arc { center, .. } => center,
        _ => unreachable!(),
    };
    let r = match arc {
        AlignmentSegment::Arc { radius_m, .. } => radius_m,
        _ => unreachable!(),
    };
    let dist = ((p.x - center.x).get::<uom::si::length::meter>().powi(2)
        + (p.y - center.y).get::<uom::si::length::meter>().powi(2))
    .sqrt();
    assert!(
        (dist - r).abs() < 1e-6,
        "mid point should be on circle: {dist} vs {r}"
    );

    // 始点 / 終点
    let start = built.point_at(0.0).unwrap();
    assert_eq!(meters(start.x.get::<uom::si::length::meter>()), 0.0);
    let end = built.point_at(built.end_kp_m()).unwrap();
    assert_eq!(meters(end.x.get::<uom::si::length::meter>()), 200.0);
    assert_eq!(meters(end.y.get::<uom::si::length::meter>()), 50.0);
}

#[test]
fn curve_geometry_known_values() {
    let a = sample_alignment();
    let built = a.build().unwrap();
    let arc = match &built.segments[1] {
        AlignmentSegment::Arc { .. } => built.segments[1].clone(),
        _ => unreachable!(),
    };
    match arc {
        AlignmentSegment::Arc {
            ip_id,
            center,
            radius_m,
            bc,
            ec,
            start_angle_rad,
            delta_angle_rad,
            ..
        } => {
            assert_eq!(ip_id, 2);
            assert_eq!(radius_m, 50.0);
            assert!((delta_angle_rad - (-0.4636476090008061)).abs() < 1e-9);
            assert!((center.x.get::<uom::si::length::meter>() - 111.80339887498948).abs() < 1e-6);
            assert!((center.y.get::<uom::si::length::meter>() - 0.0).abs() < 1e-6);
            assert!((bc.x.get::<uom::si::length::meter>() - 89.44271909999159).abs() < 1e-6);
            assert!((bc.y.get::<uom::si::length::meter>() - 44.721359549995796).abs() < 1e-6);
            assert!((ec.x.get::<uom::si::length::meter>() - 111.80339887498948).abs() < 1e-6);
            assert!((ec.y.get::<uom::si::length::meter>() - 50.0).abs() < 1e-6);
            assert!(start_angle_rad.is_finite());
        }
        _ => unreachable!(),
    }

    // TL = R * tan(|IA|/2), CL = R * |IA|
    let expected_tl: f64 = 50.0 * ((0.4636476090008061_f64) / 2.0).tan();
    let expected_cl: f64 = 50.0 * 0.4636476090008061_f64;
    assert!((expected_tl - 11.803398874989485_f64).abs() < 1e-6);
    assert!((expected_cl - 23.182380450040306_f64).abs() < 1e-6);
}

#[test]
fn tangent_direction_on_curve() {
    let built = sample_alignment().build().unwrap();
    let arc = match &built.segments[1] {
        AlignmentSegment::Arc { .. } => built.segments[1].clone(),
        _ => unreachable!(),
    };
    let mid = (arc.start_kp_m() + arc.end_kp_m()) / 2.0;
    let tan = built.tangent_at(mid).unwrap();
    let len = (tan.x * tan.x + tan.y * tan.y).sqrt();
    assert!((len - 1.0).abs() < 1e-9);
}

#[test]
fn kp_out_of_range() {
    let built = sample_alignment().build().unwrap();
    let err = built.point_at(-1.0).unwrap_err();
    assert!(matches!(err, GeometryError::KpOutOfRange { .. }));
    assert!(built.point_at(built.end_kp_m() + 1.0).is_err());
}

#[test]
fn validation_ok() {
    let issues = validate_alignments(&[sample_alignment()]);
    assert!(issues.is_empty(), "{issues:?}");
}

fn transition_alignment() -> Alignment {
    let mut a = sample_alignment();
    a.points[1].transition_length_m = 10.0;
    a
}

#[test]
fn build_transition_segments() {
    let built = transition_alignment().build().unwrap();
    // 直線 -> 入口クロソイド -> 円弧 -> 出口クロソイド -> 直線
    assert_eq!(built.segments.len(), 5);
    assert!(matches!(built.segments[0], AlignmentSegment::Line { .. }));
    match &built.segments[1] {
        AlignmentSegment::Transition(t) => {
            assert_eq!(t.ip_id, 2);
            assert_eq!(t.radius_m, 50.0);
            assert_eq!(t.length_m, 10.0);
            assert_eq!(t.a_squared_m2, 500.0);
            assert_eq!(t.sign, -1.0);
            assert!(!t.decreasing);
        }
        _ => panic!("expected entry transition"),
    }
    match &built.segments[2] {
        AlignmentSegment::Arc {
            radius_m,
            delta_angle_rad,
            ..
        } => {
            assert_eq!(*radius_m, 50.0);
            // 円弧中心角 = |IA| - L/R
            let expected = -(0.4636476090008061_f64 - 10.0 / 50.0);
            assert!((delta_angle_rad - expected).abs() < 1e-9);
        }
        _ => panic!("expected arc"),
    }
    match &built.segments[3] {
        AlignmentSegment::Transition(t) => assert!(t.decreasing),
        _ => panic!("expected exit transition"),
    }
    assert!(matches!(built.segments[4], AlignmentSegment::Line { .. }));

    let sum: f64 = built.segments.iter().map(|s| s.length_m()).sum();
    assert!((sum - built.total_length_m).abs() < 1e-6);
}

#[test]
fn transition_tangent_continuity() {
    let built = transition_alignment().build().unwrap();
    for pair in built.segments.windows(2) {
        let kp = pair[0].end_kp_m();
        let a = built.tangent_at(kp - 1e-4).unwrap();
        let b = built.tangent_at(kp + 1e-4).unwrap();
        let dot = a.x * b.x + a.y * b.y;
        assert!(dot > 0.999999, "tangent discontinuity at kp {kp}: {dot}");
    }
    let start = built.tangent_at(built.start_kp_m()).unwrap();
    let end = built.tangent_at(built.end_kp_m()).unwrap();
    // 始点は e1 方向、終点は e2 方向
    let expected_cos = 100.0 / 12500.0_f64.sqrt();
    assert!((start.x - expected_cos).abs() < 1e-6);
    assert!((end.y - 0.0).abs() < 1e-6);
}

#[test]
fn transition_lrs_is_arc_length() {
    let built = transition_alignment().build().unwrap();
    let min = built.start_kp_m();
    let max = built.end_kp_m();
    let steps = 200;
    let ds = (max - min) / steps as f64;
    let mut prev = built.point_at(min).unwrap();
    for i in 1..=steps {
        let kp = min + ds * i as f64;
        let p = built.point_at(kp).unwrap();
        let d = ((p.x - prev.x).get::<uom::si::length::meter>().powi(2)
            + (p.y - prev.y).get::<uom::si::length::meter>().powi(2))
        .sqrt();
        assert!(
            (d - ds).abs() < 2e-3,
            "arc-length parameterization broken at kp {kp}: {d} vs {ds}"
        );
        prev = p;
    }
}

#[test]
fn transition_arc_points_on_circle() {
    let built = transition_alignment().build().unwrap();
    let arc = match &built.segments[2] {
        AlignmentSegment::Arc {
            center, radius_m, ..
        } => (*center, *radius_m),
        _ => unreachable!(),
    };
    let seg = &built.segments[2];
    for i in 0..=10 {
        let kp = seg.start_kp_m() + (seg.end_kp_m() - seg.start_kp_m()) * (i as f64 / 10.0);
        let p = built.point_at(kp).unwrap();
        let d = ((p.x - arc.0.x).get::<uom::si::length::meter>().powi(2)
            + (p.y - arc.0.y).get::<uom::si::length::meter>().powi(2))
        .sqrt();
        assert!((d - arc.1).abs() < 1e-6, "arc point off circle: {d}");
    }
}

#[test]
fn validation_accepts_transition() {
    let issues = validate_alignments(&[transition_alignment()]);
    assert!(issues.is_empty(), "{issues:?}");
}

#[test]
fn validation_detects_transition_too_long() {
    let mut a = transition_alignment();
    // |IA| = 0.4636 rad に対して L/R = 0.5 以上なら円弧が消える
    a.points[1].transition_length_m = 30.0;
    let issues = validate_alignments(&[a]);
    assert!(issues.iter().any(|i| i.code == "E_TRANSITION_TOO_LONG"));
    assert!(issues.iter().any(|i| i.severity == Severity::Error));
}

#[test]
fn validation_detects_transition_without_radius() {
    let mut a = sample_alignment();
    a.points[1].radius_m = 0.0;
    a.points[1].transition_length_m = 10.0;
    let issues = validate_alignments(&[a]);
    assert!(
        issues
            .iter()
            .any(|i| i.code == "E_TRANSITION_WITHOUT_RADIUS")
    );
}

#[test]
fn json_roundtrip() {
    let project = AlignmentProject::new(vec![sample_alignment()]);
    let json = serde_json::to_string_pretty(&project).unwrap();
    assert!(json.contains("transition_length_m"));
    let parsed: AlignmentProject = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed, project);
}

#[test]
fn json_alias_for_typo() {
    let json = r#"{
        "schema_version": "0.1.0",
        "alignments": [{
            "id": 1,
            "start_kp_m": 0.0,
            "points": [
                {"id": 1, "x_m": 0, "y_m": 0, "radius_m": 0, "trainsition_length": 0},
                {"id": 2, "x_m": 100, "y_m": 0, "radius_m": 0, "trainsition_length_m": 0}
            ]
        }]
    }"#;
    let parsed: AlignmentProject = serde_json::from_str(json).unwrap();
    assert_eq!(parsed.alignments.len(), 1);
    assert_eq!(parsed.alignments[0].points.len(), 2);
}

#[test]
fn intersection_angle_normalization() {
    // 150deg -> -150deg は -60deg (右曲がり) ではなく +60deg として扱われる
    // normalize の結果は (-pi, pi] に収まる
    let a = sample_alignment().build().unwrap();
    let arc = a.segments[1].clone();
    match arc {
        AlignmentSegment::Arc {
            delta_angle_rad, ..
        } => {
            assert!(delta_angle_rad > -PI && delta_angle_rad <= PI);
            assert!(delta_angle_rad.abs() < PI);
        }
        _ => unreachable!(),
    }
}

#[test]
fn load_station_yard_sample() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../examples/station-yard.json");
    let json = std::fs::read_to_string(path).unwrap();
    let project: AlignmentProject = serde_json::from_str(&json).unwrap();

    let yard = project.yard.expect("yard should exist in sample");
    assert_eq!(yard.id, 1);
    assert_eq!(yard.alignments.len(), 2);

    let issues = stacad_types::validation::validate_alignments(&yard.alignments);
    assert!(issues.is_empty(), "{issues:?}");

    let built = yard.built_alignments().unwrap();
    let p = built[0].point_at(built[0].start_kp_m()).unwrap();
    assert_eq!(meters(p.x.get::<uom::si::length::meter>()), 0.0);
    assert_eq!(meters(p.y.get::<uom::si::length::meter>()), 0.0);
}

#[test]
fn left_hand_transition() {
    let a = Alignment {
        id: 2,
        name: None,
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
                y_m: 0.0,
                radius_m: 100.0,
                transition_length_m: 10.0,
            },
            AlignmentPoint {
                id: 3,
                x_m: 150.0,
                y_m: 50.0,
                radius_m: 0.0,
                transition_length_m: 0.0,
            },
        ],
    };
    let issues = validate_alignments(std::slice::from_ref(&a));
    assert!(issues.is_empty(), "{issues:?}");
    let built = a.build().unwrap();
    match &built.segments[1] {
        AlignmentSegment::Transition(t) => assert_eq!(t.sign, 1.0),
        _ => panic!("expected entry transition"),
    }
    for pair in built.segments.windows(2) {
        let kp = pair[0].end_kp_m();
        let x = built.tangent_at(kp - 1e-4).unwrap();
        let y = built.tangent_at(kp + 1e-4).unwrap();
        assert!(x.x * y.x + x.y * y.y > 0.999999);
    }
    let end = built.point_at(built.end_kp_m()).unwrap();
    assert_eq!(meters(end.x.get::<uom::si::length::meter>()), 150.0);
    assert_eq!(meters(end.y.get::<uom::si::length::meter>()), 50.0);
}
