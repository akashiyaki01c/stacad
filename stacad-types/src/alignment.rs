use std::f64::consts::PI;

use uom::si::f64::Length;
use uom::si::length::meter;

use crate::point::Point2;
use crate::unit_vector::UnitVector2;
use crate::vector::Vector2;

/// 線形定義における交会点（IP）
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AlignmentPoint {
    /// 交会点ID
    pub id: u32,
    /// X座標 [m]
    pub x_m: f64,
    /// Y座標 [m]
    pub y_m: f64,
    /// 曲線半径 [m] (0 は直線/折れ点)
    #[serde(default)]
    pub radius_m: f64,
    /// 緩和曲線長 [m] (現時点では 0 のみ対応)
    #[serde(default, alias = "trainsition_length", alias = "transition_length_m")]
    pub transition_length_m: f64,
}

impl AlignmentPoint {
    pub fn position(&self) -> Point2 {
        Point2::new(
            Length::new::<meter>(self.x_m),
            Length::new::<meter>(self.y_m),
        )
    }
}

/// 駅構内の1本の線形（軌道中心線）
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Alignment {
    /// 線形ID
    pub id: u32,
    /// 線形名
    #[serde(default)]
    pub name: Option<String>,
    /// 始点距離程 [m]
    #[serde(default)]
    pub start_kp_m: f64,
    /// 交会点列（始点, IP..., 終点）
    #[serde(default)]
    pub points: Vec<AlignmentPoint>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CircularCurve {
    pub ip_index: usize,
    pub ip_id: u32,
    pub ia_rad: f64,
    pub tl_m: f64,
    pub cl_m: f64,
    pub bc: Point2,
    pub ec: Point2,
    pub center: Point2,
    pub radius_m: f64,
    pub kp_bc_m: f64,
    pub kp_ec_m: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AlignmentSegment {
    Line {
        start: Point2,
        end: Point2,
        start_kp_m: f64,
        end_kp_m: f64,
    },
    Arc {
        ip_id: u32,
        center: Point2,
        radius_m: f64,
        bc: Point2,
        ec: Point2,
        start_angle_rad: f64,
        delta_angle_rad: f64, // 符号付き（ccw:+, cw:-）
        start_kp_m: f64,
        end_kp_m: f64,
    },
}

impl AlignmentSegment {
    pub fn start_kp_m(&self) -> f64 {
        match *self {
            Self::Line { start_kp_m, .. } | Self::Arc { start_kp_m, .. } => start_kp_m,
        }
    }

    pub fn end_kp_m(&self) -> f64 {
        match *self {
            Self::Line { end_kp_m, .. } | Self::Arc { end_kp_m, .. } => end_kp_m,
        }
    }

    pub fn length_m(&self) -> f64 {
        (self.end_kp_m() - self.start_kp_m()).abs()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BuiltAlignment {
    pub alignment_id: u32,
    pub segments: Vec<AlignmentSegment>,
    pub total_length_m: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum GeometryError {
    PointsTooFew,
    ZeroVector {
        ip_id: Option<u32>,
    },
    InvalidIntersectionAngle {
        ip_id: u32,
        ia_rad: f64,
    },
    CurveTooLong {
        ip_id: u32,
        tl_m: f64,
        available_m: f64,
        side: &'static str,
    },
    NegativeRadius {
        ip_id: u32,
        radius_m: f64,
    },
    TransitionNotSupported {
        ip_id: u32,
        transition_length_m: f64,
    },
    KpOutOfRange {
        kp_m: f64,
        min_kp_m: f64,
        max_kp_m: f64,
    },
}

impl std::fmt::Display for GeometryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PointsTooFew => write!(f, "alignment requires at least 2 points"),
            Self::ZeroVector { ip_id } => write!(f, "zero-length vector near ip {:?}", ip_id),
            Self::InvalidIntersectionAngle { ip_id, ia_rad } => {
                write!(f, "invalid intersection angle at ip {ip_id}: {ia_rad} rad")
            }
            Self::CurveTooLong {
                ip_id,
                tl_m,
                available_m,
                side,
            } => write!(
                f,
                "curve too long at ip {ip_id}: tl={tl_m}m exceeds {side} segment {available_m}m"
            ),
            Self::NegativeRadius { ip_id, radius_m } => {
                write!(f, "negative radius at ip {ip_id}: {radius_m}")
            }
            Self::TransitionNotSupported {
                ip_id,
                transition_length_m,
            } => write!(
                f,
                "transition curve not supported at ip {ip_id}: transition_length_m={transition_length_m}"
            ),
            Self::KpOutOfRange {
                kp_m,
                min_kp_m,
                max_kp_m,
            } => write!(f, "kp out of range: {kp_m} not in [{min_kp_m}, {max_kp_m}]"),
        }
    }
}

impl std::error::Error for GeometryError {}

impl Alignment {
    pub fn build(&self) -> Result<BuiltAlignment, GeometryError> {
        if self.points.len() < 2 {
            return Err(GeometryError::PointsTooFew);
        }

        let mut segments = Vec::new();
        let mut current_point = self.points[0].position();
        let mut current_kp = self.start_kp_m;

        // 端点のみ
        if self.points.len() == 2 {
            let end = self.points[1].position();
            let len = dist_m(current_point, end);
            segments.push(AlignmentSegment::Line {
                start: current_point,
                end,
                start_kp_m: current_kp,
                end_kp_m: current_kp + len,
            });
            return Ok(BuiltAlignment {
                alignment_id: self.id,
                segments,
                total_length_m: len,
            });
        }

        // 各IPのTLを事前計算（隣接曲線の干渉チェック用）
        let mut pre_tl: Vec<Option<f64>> = vec![None; self.points.len()];
        for (i, tl) in pre_tl
            .iter_mut()
            .enumerate()
            .skip(1)
            .take(self.points.len().saturating_sub(2))
        {
            let cur = &self.points[i];
            if cur.radius_m == 0.0 {
                continue;
            }
            let p_prev = self.points[i - 1].position();
            let p_cur = cur.position();
            let p_next = self.points[i + 1].position();
            let v1 = p_cur - p_prev;
            let v2 = p_next - p_cur;
            if v1.is_zero() || v2.is_zero() {
                return Err(GeometryError::ZeroVector {
                    ip_id: Some(cur.id),
                });
            }
            let ia = intersection_angle(v1, v2);
            let ia_abs = ia.abs();
            if ia_abs < 1e-9 || (PI - ia_abs).abs() < 1e-9 {
                return Err(GeometryError::InvalidIntersectionAngle {
                    ip_id: cur.id,
                    ia_rad: ia,
                });
            }
            *tl = Some(cur.radius_m * (ia_abs / 2.0).tan());
        }

        for i in 1..(self.points.len() - 1) {
            let prev = &self.points[i - 1];
            let cur = &self.points[i];
            let next = &self.points[i + 1];

            let p_prev = prev.position();
            let p_cur = cur.position();
            let p_next = next.position();

            let v1 = p_cur - p_prev;
            let v2 = p_next - p_cur;
            if v1.is_zero() || v2.is_zero() {
                return Err(GeometryError::ZeroVector {
                    ip_id: Some(cur.id),
                });
            }
            if cur.radius_m < 0.0 {
                return Err(GeometryError::NegativeRadius {
                    ip_id: cur.id,
                    radius_m: cur.radius_m,
                });
            }
            if cur.transition_length_m > 0.0 {
                return Err(GeometryError::TransitionNotSupported {
                    ip_id: cur.id,
                    transition_length_m: cur.transition_length_m,
                });
            }

            // radius 0 は折れ点として扱う
            if cur.radius_m == 0.0 {
                let len = dist_m(current_point, p_cur);
                if len > 1e-9 {
                    segments.push(AlignmentSegment::Line {
                        start: current_point,
                        end: p_cur,
                        start_kp_m: current_kp,
                        end_kp_m: current_kp + len,
                    });
                    current_kp += len;
                }
                current_point = p_cur;
                continue;
            }

            let curve = calc_circular_curve(i, prev, cur, next, p_prev, p_cur, p_next)?;

            // 直線: current_point -> BC
            let prev_seg_len = dist_m(p_prev, p_cur);
            let next_seg_len = dist_m(p_cur, p_next);
            let next_tl = if i + 1 < self.points.len() - 1 {
                pre_tl[i + 1].unwrap_or(0.0)
            } else {
                0.0
            };

            if curve.tl_m - prev_seg_len > 1e-6 {
                return Err(GeometryError::CurveTooLong {
                    ip_id: cur.id,
                    tl_m: curve.tl_m,
                    available_m: prev_seg_len,
                    side: "previous",
                });
            }
            if curve.tl_m + next_tl - next_seg_len > 1e-6 {
                return Err(GeometryError::CurveTooLong {
                    ip_id: cur.id,
                    tl_m: curve.tl_m + next_tl,
                    available_m: next_seg_len,
                    side: "next",
                });
            }

            let line_len = dist_m(current_point, curve.bc);
            // current_point が前曲線ECの場合、数値誤差でわずかに負になることを許容
            if line_len < -1e-6 {
                return Err(GeometryError::CurveTooLong {
                    ip_id: cur.id,
                    tl_m: curve.tl_m,
                    available_m: dist_m(current_point, p_cur),
                    side: "previous",
                });
            }

            if line_len > 1e-9 {
                segments.push(AlignmentSegment::Line {
                    start: current_point,
                    end: curve.bc,
                    start_kp_m: current_kp,
                    end_kp_m: current_kp + line_len,
                });
                current_kp += line_len;
            }

            // 円弧
            let (start_angle, delta_angle) =
                arc_angles(curve.center, curve.bc, curve.ec, curve.ia_rad);
            segments.push(AlignmentSegment::Arc {
                ip_id: cur.id,
                center: curve.center,
                radius_m: curve.radius_m,
                bc: curve.bc,
                ec: curve.ec,
                start_angle_rad: start_angle,
                delta_angle_rad: delta_angle,
                start_kp_m: current_kp,
                end_kp_m: current_kp + curve.cl_m,
            });
            current_kp += curve.cl_m;
            current_point = curve.ec;
        }

        // 最終点まで
        let last = self.points.last().unwrap().position();
        let tail = dist_m(current_point, last);
        if tail > 1e-9 {
            segments.push(AlignmentSegment::Line {
                start: current_point,
                end: last,
                start_kp_m: current_kp,
                end_kp_m: current_kp + tail,
            });
            current_kp += tail;
        }

        Ok(BuiltAlignment {
            alignment_id: self.id,
            segments,
            total_length_m: current_kp - self.start_kp_m,
        })
    }
}

impl BuiltAlignment {
    pub fn start_kp_m(&self) -> f64 {
        self.segments.first().map(|s| s.start_kp_m()).unwrap_or(0.0)
    }

    pub fn end_kp_m(&self) -> f64 {
        self.segments
            .last()
            .map(|s| s.end_kp_m())
            .unwrap_or(self.start_kp_m())
    }

    pub fn point_at(&self, kp_m: f64) -> Result<Point2, GeometryError> {
        let min = self.start_kp_m();
        let max = self.end_kp_m();
        if kp_m < min - 1e-6 || kp_m > max + 1e-6 {
            return Err(GeometryError::KpOutOfRange {
                kp_m,
                min_kp_m: min,
                max_kp_m: max,
            });
        }
        let kp_m = kp_m.clamp(min, max);

        for seg in &self.segments {
            if kp_m >= seg.start_kp_m() - 1e-9 && kp_m <= seg.end_kp_m() + 1e-9 {
                return Ok(point_on_segment(seg, kp_m));
            }
        }
        // 浮動小数誤差フォールバック
        if let Some(last) = self.segments.last() {
            return Ok(point_on_segment(last, max));
        }
        Err(GeometryError::PointsTooFew)
    }

    pub fn tangent_at(&self, kp_m: f64) -> Result<UnitVector2, GeometryError> {
        let min = self.start_kp_m();
        let max = self.end_kp_m();
        if kp_m < min - 1e-6 || kp_m > max + 1e-6 {
            return Err(GeometryError::KpOutOfRange {
                kp_m,
                min_kp_m: min,
                max_kp_m: max,
            });
        }
        let kp_m = kp_m.clamp(min, max);
        for seg in &self.segments {
            if kp_m >= seg.start_kp_m() - 1e-9 && kp_m <= seg.end_kp_m() + 1e-9 {
                return tangent_on_segment(seg, kp_m);
            }
        }
        if let Some(last) = self.segments.last() {
            return tangent_on_segment(last, max);
        }
        Err(GeometryError::PointsTooFew)
    }
}

fn calc_circular_curve(
    ip_index: usize,
    _prev: &AlignmentPoint,
    cur: &AlignmentPoint,
    _next: &AlignmentPoint,
    p_prev: Point2,
    p_cur: Point2,
    p_next: Point2,
) -> Result<CircularCurve, GeometryError> {
    let v1 = p_cur - p_prev;
    let v2 = p_next - p_cur;
    let e1 = v1.try_normalized().ok_or(GeometryError::ZeroVector {
        ip_id: Some(cur.id),
    })?;
    let e2 = v2.try_normalized().ok_or(GeometryError::ZeroVector {
        ip_id: Some(cur.id),
    })?;

    let ia = intersection_angle(v1, v2);
    let ia_abs = ia.abs();
    if ia_abs < 1e-9 || (PI - ia_abs).abs() < 1e-9 {
        return Err(GeometryError::InvalidIntersectionAngle {
            ip_id: cur.id,
            ia_rad: ia,
        });
    }

    let r = cur.radius_m;
    let tl = r * (ia_abs / 2.0).tan();
    let cl = r * ia_abs;
    let bc = p_cur - e1.scale_m(tl);
    let ec = p_cur + e2.scale_m(tl);

    // 曲線中心: BC から法線方向に R（左曲がり=+IA なら e1の左法線、右曲がりなら右法線）
    let n1 = if ia >= 0.0 {
        e1.left_normal()
    } else {
        e1.right_normal()
    };
    let center = bc + n1.scale_m(r);

    Ok(CircularCurve {
        ip_index,
        ip_id: cur.id,
        ia_rad: ia,
        tl_m: tl,
        cl_m: cl,
        bc,
        ec,
        center,
        radius_m: r,
        kp_bc_m: 0.0,
        kp_ec_m: 0.0,
    })
}

fn intersection_angle(v1: Vector2, v2: Vector2) -> f64 {
    normalize_angle_signed(
        (v1.x.get::<meter>() * v2.y.get::<meter>() - v1.y.get::<meter>() * v2.x.get::<meter>())
            .atan2(
                v1.x.get::<meter>() * v2.x.get::<meter>()
                    + v1.y.get::<meter>() * v2.y.get::<meter>(),
            ),
    )
}

fn arc_angles(center: Point2, bc: Point2, ec: Point2, ia_rad: f64) -> (f64, f64) {
    let start = (bc.y - center.y)
        .get::<meter>()
        .atan2((bc.x - center.x).get::<meter>());
    let mut delta = ia_rad; // signed: +ccw, -cw
    // 念のため終点整合を確認し、数値誤差が大きい場合は終点角から補正
    let end = (ec.y - center.y)
        .get::<meter>()
        .atan2((ec.x - center.x).get::<meter>());
    let end_by_delta = normalize_angle_signed(start + delta);
    let diff = normalize_angle_signed(end - end_by_delta);
    if diff.abs() > 1e-6 {
        // end から delta を再構成（符号は ia）
        let mut d = normalize_angle_signed(end - start);
        if ia_rad >= 0.0 {
            if d < -1e-9 {
                d += 2.0 * PI;
            }
        } else if d > 1e-9 {
            d -= 2.0 * PI;
        }
        delta = d;
    }
    (start, delta)
}

fn point_on_segment(seg: &AlignmentSegment, kp_m: f64) -> Point2 {
    match *seg {
        AlignmentSegment::Line {
            start,
            end,
            start_kp_m,
            end_kp_m,
        } => {
            let len = (end_kp_m - start_kp_m).abs();
            if len <= 1e-9 {
                return start;
            }
            let t = ((kp_m - start_kp_m) / len).clamp(0.0, 1.0);
            let v = end - start;
            start + v * t
        }
        AlignmentSegment::Arc {
            center,
            radius_m,
            start_angle_rad,
            delta_angle_rad,
            start_kp_m,
            end_kp_m,
            ..
        } => {
            let len = (end_kp_m - start_kp_m).abs();
            if len <= 1e-9 {
                return point_on_circle(center, radius_m, start_angle_rad);
            }
            let t = ((kp_m - start_kp_m) / len).clamp(0.0, 1.0);
            let ang = start_angle_rad + delta_angle_rad * t;
            point_on_circle(center, radius_m, ang)
        }
    }
}

fn tangent_on_segment(seg: &AlignmentSegment, kp_m: f64) -> Result<UnitVector2, GeometryError> {
    match *seg {
        AlignmentSegment::Line { start, end, .. } => (end - start)
            .try_normalized()
            .ok_or(GeometryError::ZeroVector { ip_id: None }),
        AlignmentSegment::Arc {
            center,
            radius_m,
            start_angle_rad,
            delta_angle_rad,
            start_kp_m,
            end_kp_m,
            ..
        } => {
            let len = (end_kp_m - start_kp_m).abs();
            let t = if len <= 1e-9 {
                0.0
            } else {
                ((kp_m - start_kp_m) / len).clamp(0.0, 1.0)
            };
            let ang = start_angle_rad + delta_angle_rad * t;
            // 円弧の接線: 半径ベクトルを進行方向へ90度回転
            let radial = UnitVector2::new(ang.cos(), ang.sin());
            let tan = if delta_angle_rad >= 0.0 {
                radial.left_normal()
            } else {
                radial.right_normal()
            };
            let _ = (center, radius_m); // used by model; tangent only needs angle/sign
            Ok(tan)
        }
    }
}

fn point_on_circle(center: Point2, radius_m: f64, angle_rad: f64) -> Point2 {
    Point2::new(
        center.x + Length::new::<meter>(radius_m * angle_rad.cos()),
        center.y + Length::new::<meter>(radius_m * angle_rad.sin()),
    )
}

fn dist_m(a: Point2, b: Point2) -> f64 {
    a.length_m(b)
}

fn normalize_angle_signed(mut a: f64) -> f64 {
    while a <= -PI {
        a += 2.0 * PI;
    }
    while a > PI {
        a -= 2.0 * PI;
    }
    // -PI を PI 側に寄せない（範囲は (-PI, PI]）
    if (a + PI).abs() < 1e-12 {
        return PI;
    }
    a
}

fn _vector_to_unit(v: Vector2) -> Result<UnitVector2, GeometryError> {
    v.try_normalized()
        .ok_or(GeometryError::ZeroVector { ip_id: None })
}
