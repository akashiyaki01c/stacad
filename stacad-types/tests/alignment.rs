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

#[test]
fn validation_detects_transition_not_supported() {
    let mut a = sample_alignment();
    a.points[1].transition_length_m = 10.0;
    let issues = validate_alignments(&[a]);
    assert!(
        issues
            .iter()
            .any(|i| i.code == "E_TRANSITION_NOT_SUPPORTED")
    );
    assert!(issues.iter().any(|i| i.severity == Severity::Error));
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

    let built = yard.alignments[0].build().unwrap();
    let p = built.point_at(0.0).unwrap();
    assert_eq!(meters(p.x.get::<uom::si::length::meter>()), 0.0);
    assert_eq!(meters(p.y.get::<uom::si::length::meter>()), 0.0);
}
