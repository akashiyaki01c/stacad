use stacad_export::typst::{TypstOptions, render_alignments_typst};
use stacad_types::alignment::{Alignment, AlignmentPoint};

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
    assert!(typ.contains("IP2 (100, 50)"));
    assert!(typ.contains("BC2"));
    assert!(typ.contains("EC2"));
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
    assert!(typ.contains("TS2"));
    assert!(typ.contains("CS2"));
    assert!(typ.contains("CE2"));
    assert!(typ.contains("SP2"));
}
