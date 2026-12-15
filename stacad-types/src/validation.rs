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
