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
    /// 緩和曲線長 [m] (前後それぞれのクロソイド長。0 は円曲線のみ)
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

/// クロソイド緩和曲線セグメント
#[derive(Debug, Clone, PartialEq)]
pub struct TransitionSegment {
    pub ip_id: u32,
    pub radius_m: f64,
    /// 片側の緩和曲線長 [m]
    pub length_m: f64,
    /// クロソイドパラメータ A^2 = R * L [m^2]
    pub a_squared_m2: f64,
    /// +1: 左曲がり (ccw), -1: 右曲がり (cw)
    pub sign: f64,
    /// 始点における進行方向角 [rad]（グローバル座標系）
    pub start_heading_rad: f64,
    /// true: 曲率 1/R -> 0（出口）, false: 0 -> 1/R（入口）
    pub decreasing: bool,
    pub start: Point2,
    pub end: Point2,
    pub start_kp_m: f64,
    pub end_kp_m: f64,
}

impl TransitionSegment {
    /// 始点からの距離における進行方向角 [rad]
    pub fn heading_at_m(&self, distance_m: f64) -> f64 {
        let u = distance_m.clamp(0.0, self.length_m);
        self.start_heading_rad + self.heading_delta(u)
    }

    fn heading_delta(&self, u: f64) -> f64 {
        if self.decreasing {
            self.sign * (self.length_m * u - u * u / 2.0) / self.a_squared_m2
        } else {
            self.sign * (u * u / 2.0) / self.a_squared_m2
        }
    }

    /// 始点からの距離における座標
    pub fn point_at_m(&self, distance_m: f64) -> Point2 {
        let u = distance_m.clamp(0.0, self.length_m);
        let (dx, dy, _) = clothoid_integrate(
            self.start_heading_rad,
            self.length_m,
            self.a_squared_m2,
            self.sign,
            self.decreasing,
            u,
        );
        self.start + Vector2::new(Length::new::<meter>(dx), Length::new::<meter>(dy))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AlignmentSegment {
    Line {
        start: Point2,
        end: Point2,
        start_kp_m: f64,
        end_kp_m: f64,
    },
    Transition(TransitionSegment),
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
            Self::Line { start_kp_m, .. }
            | Self::Arc { start_kp_m, .. }
            | Self::Transition(TransitionSegment { start_kp_m, .. }) => start_kp_m,
        }
    }

    pub fn end_kp_m(&self) -> f64 {
        match *self {
            Self::Line { end_kp_m, .. }
            | Self::Arc { end_kp_m, .. }
            | Self::Transition(TransitionSegment { end_kp_m, .. }) => end_kp_m,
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
    NegativeTransition {
        ip_id: u32,
        transition_length_m: f64,
    },
    TransitionWithoutRadius {
        ip_id: u32,
        transition_length_m: f64,
    },
    TransitionTooLong {
        ip_id: u32,
        radius_m: f64,
        transition_length_m: f64,
        ia_rad: f64,
    },
    KpOutOfRange {
        kp_m: f64,
        min_kp_m: f64,
        max_kp_m: f64,
    },
    AlignmentEndpointsUnresolved {
        alignment_id: u32,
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
            Self::NegativeTransition {
                ip_id,
                transition_length_m,
            } => write!(
                f,
                "negative transition length at ip {ip_id}: {transition_length_m}"
            ),
            Self::TransitionWithoutRadius {
                ip_id,
                transition_length_m,
            } => write!(
                f,
                "transition length at ip {ip_id} requires a positive radius: {transition_length_m}"
            ),
            Self::TransitionTooLong {
                ip_id,
                radius_m,
                transition_length_m,
                ia_rad,
            } => write!(
                f,
                "transition too long at ip {ip_id}: L={transition_length_m}, R={radius_m}, IA={ia_rad}"
            ),
            Self::KpOutOfRange {
                kp_m,
                min_kp_m,
                max_kp_m,
            } => write!(f, "kp out of range: {kp_m} not in [{min_kp_m}, {max_kp_m}]"),
            Self::AlignmentEndpointsUnresolved { alignment_id } => {
                write!(
                    f,
                    "could not resolve endpoints for alignment {alignment_id}"
                )
            }
        }
    }
}

impl std::error::Error for GeometryError {}

#[derive(Debug, Clone, PartialEq)]
struct CurveLayout {
    ip_id: u32,
    radius_m: f64,
    transition_m: f64,
    a_squared_m2: f64,
    /// +1: 左曲がり, -1: 右曲がり
    sign: f64,
    /// 入口接線点から出口接線点までの接線長 [m]
    tl_m: f64,
    /// 円弧長 [m]
    circle_length_m: f64,
    /// 入口接線点（TS / L=0 のときは BC）
    ts: Point2,
    /// クロソイド→円弧接続点（L=0 のときは ts）
    cs: Point2,
    /// 円弧→クロソイド接続点（L=0 のときは sp）
    ce: Point2,
    /// 出口接線点（SP / L=0 のときは EC）
    sp: Point2,
    center: Point2,
    /// ローカル座標系での CS 進行方向角 [rad]
    cs_heading_local_rad: f64,
    /// グローバル座標系での円弧開始半径角 [rad]
    arc_start_angle_rad: f64,
    /// 円弧中心角（符号付き）[rad]
    arc_delta_rad: f64,
    /// 進行方向 e1 のグローバル方向角 [rad]
    alpha_rad: f64,
}

impl CurveLayout {
    fn global_start_heading_rad(&self) -> f64 {
        self.alpha_rad
    }

    fn global_cs_heading_rad(&self) -> f64 {
        self.alpha_rad + self.cs_heading_local_rad
    }
}

impl Alignment {
    /// 従来形式: `points` を `[始点, IP..., 終点]` として解釈する。
    pub fn build(&self) -> Result<BuiltAlignment, GeometryError> {
        if self.points.len() < 2 {
            return Err(GeometryError::PointsTooFew);
        }
        let start = self.points[0].position();
        let end = self.points.last().unwrap().position();
        self.build_from_ips(start, &self.points[1..self.points.len() - 1], end)
    }

    /// 新形式: 始点・終点は外部（topology / 分岐器制約）から与え、
    /// `points` は実 IP のみとして解釈する。
    pub fn build_with_endpoints(
        &self,
        start: Point2,
        end: Point2,
    ) -> Result<BuiltAlignment, GeometryError> {
        self.build_from_ips(start, &self.points, end)
    }

    fn build_from_ips(
        &self,
        start: Point2,
        ips: &[AlignmentPoint],
        end: Point2,
    ) -> Result<BuiltAlignment, GeometryError> {
        let mut segments = Vec::new();
        let mut current_point = start;
        let mut current_kp = self.start_kp_m;

        // IP がなければ始点から終点への直線のみ
        if ips.is_empty() {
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

        // 始点 / 実 IP... / 終点 の座標列
        let mut coords = Vec::with_capacity(ips.len() + 2);
        coords.push(start);
        coords.extend(ips.iter().map(|p| p.position()));
        coords.push(end);

        // 各 IP の曲線を事前計算（隣接曲線の干渉チェック用）
        let mut layouts: Vec<Option<CurveLayout>> = vec![None; ips.len()];
        for (i, ip) in ips.iter().enumerate() {
            layouts[i] = curve_layout(coords[i], ip, coords[i + 2])?;
        }

        for (i, ip) in ips.iter().enumerate() {
            let p_prev = coords[i];
            let p_cur = coords[i + 1];
            let p_next = coords[i + 2];

            let layout = match layouts[i].as_ref() {
                Some(layout) => layout,
                None => {
                    // radius 0 は折れ点として扱う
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
            };

            let prev_seg_len = dist_m(p_prev, p_cur);
            let next_seg_len = dist_m(p_cur, p_next);
            let next_tl = if i + 1 < ips.len() {
                layouts[i + 1].as_ref().map(|l| l.tl_m).unwrap_or(0.0)
            } else {
                0.0
            };

            if layout.tl_m - prev_seg_len > 1e-6 {
                return Err(GeometryError::CurveTooLong {
                    ip_id: ip.id,
                    tl_m: layout.tl_m,
                    available_m: prev_seg_len,
                    side: "previous",
                });
            }
            if layout.tl_m + next_tl - next_seg_len > 1e-6 {
                return Err(GeometryError::CurveTooLong {
                    ip_id: ip.id,
                    tl_m: layout.tl_m + next_tl,
                    available_m: next_seg_len,
                    side: "next",
                });
            }

            let line_len = dist_m(current_point, layout.ts);
            if line_len < -1e-6 {
                return Err(GeometryError::CurveTooLong {
                    ip_id: ip.id,
                    tl_m: layout.tl_m,
                    available_m: dist_m(current_point, p_cur),
                    side: "previous",
                });
            }
            if line_len > 1e-9 {
                segments.push(AlignmentSegment::Line {
                    start: current_point,
                    end: layout.ts,
                    start_kp_m: current_kp,
                    end_kp_m: current_kp + line_len,
                });
                current_kp += line_len;
            }

            if layout.transition_m > 0.0 {
                segments.push(AlignmentSegment::Transition(TransitionSegment {
                    ip_id: ip.id,
                    radius_m: layout.radius_m,
                    length_m: layout.transition_m,
                    a_squared_m2: layout.a_squared_m2,
                    sign: layout.sign,
                    start_heading_rad: layout.global_start_heading_rad(),
                    decreasing: false,
                    start: layout.ts,
                    end: layout.cs,
                    start_kp_m: current_kp,
                    end_kp_m: current_kp + layout.transition_m,
                }));
                current_kp += layout.transition_m;
            }

            segments.push(AlignmentSegment::Arc {
                ip_id: ip.id,
                center: layout.center,
                radius_m: layout.radius_m,
                bc: layout.cs,
                ec: layout.ce,
                start_angle_rad: layout.arc_start_angle_rad,
                delta_angle_rad: layout.arc_delta_rad,
                start_kp_m: current_kp,
                end_kp_m: current_kp + layout.circle_length_m,
            });
            current_kp += layout.circle_length_m;

            if layout.transition_m > 0.0 {
                segments.push(AlignmentSegment::Transition(TransitionSegment {
                    ip_id: ip.id,
                    radius_m: layout.radius_m,
                    length_m: layout.transition_m,
                    a_squared_m2: layout.a_squared_m2,
                    sign: layout.sign,
                    start_heading_rad: layout.global_cs_heading_rad() + layout.arc_delta_rad,
                    decreasing: true,
                    start: layout.ce,
                    end: layout.sp,
                    start_kp_m: current_kp,
                    end_kp_m: current_kp + layout.transition_m,
                }));
                current_kp += layout.transition_m;
            }

            current_point = layout.sp;
        }

        let tail = dist_m(current_point, end);
        if tail > 1e-9 {
            segments.push(AlignmentSegment::Line {
                start: current_point,
                end,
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

/// 1つのIPに対する S-C-S 曲線レイアウトを計算する。
/// radius_m == 0 の折れ点は None。
fn curve_layout(
    prev: Point2,
    cur: &AlignmentPoint,
    next: Point2,
) -> Result<Option<CurveLayout>, GeometryError> {
    if cur.radius_m == 0.0 {
        if cur.transition_length_m > 0.0 {
            return Err(GeometryError::TransitionWithoutRadius {
                ip_id: cur.id,
                transition_length_m: cur.transition_length_m,
            });
        }
        return Ok(None);
    }
    if cur.radius_m < 0.0 {
        return Err(GeometryError::NegativeRadius {
            ip_id: cur.id,
            radius_m: cur.radius_m,
        });
    }
    if cur.transition_length_m < 0.0 {
        return Err(GeometryError::NegativeTransition {
            ip_id: cur.id,
            transition_length_m: cur.transition_length_m,
        });
    }

    let p_prev = prev;
    let p_cur = cur.position();
    let p_next = next;
    let v1 = p_cur - p_prev;
    let v2 = p_next - p_cur;
    let e1 = v1.try_normalized().ok_or(GeometryError::ZeroVector {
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
    let l = cur.transition_length_m;
    let sign = if ia >= 0.0 { 1.0 } else { -1.0 };
    // クロソイド角 phi = L / (2R)。出口と入口で 2phi だけ円弧の中心角が減る。
    let phi = if l > 0.0 { l / (2.0 * r) } else { 0.0 };
    let circle_angle_abs = ia_abs - 2.0 * phi;
    if circle_angle_abs <= 1e-9 {
        return Err(GeometryError::TransitionTooLong {
            ip_id: cur.id,
            radius_m: r,
            transition_length_m: l,
            ia_rad: ia,
        });
    }

    let a2 = r * l;
    let arc_delta = sign * circle_angle_abs;
    let circle_length = r * circle_angle_abs;

    // ローカル座標系: TS を原点、e1 を +x 方向とする。
    let (cs_x, cs_y, cs_heading_local) = if l > 0.0 {
        clothoid_integrate(0.0, l, a2, sign, false, l)
    } else {
        (0.0, 0.0, 0.0)
    };

    // 円中心: CS から進行方向の左/右法線へ R
    let center_x = cs_x - r * phi.sin();
    let center_y = cs_y + sign * r * phi.cos();
    let arc_start_local = cs_heading_local - sign * PI / 2.0;
    let ce_x = center_x + r * (arc_start_local + arc_delta).cos();
    let ce_y = center_y + r * (arc_start_local + arc_delta).sin();

    // 出口クロソイド: 進行方向 ia - sign*phi から ia まで曲率を減らす
    let (exit_dx, exit_dy, _) = if l > 0.0 {
        let h0 = ia - sign * phi;
        clothoid_integrate(h0, l, a2, sign, true, l)
    } else {
        (0.0, 0.0, ia)
    };
    let sp_x = ce_x + exit_dx;
    let sp_y = ce_y + exit_dy;

    // 出口接線と入口接線(x軸)の交点が PI。その距離が接線長 T。
    let tl = sp_x - sp_y / ia.tan();

    let alpha = e1.angle_rad();
    let ts = p_cur - e1.scale_m(tl);
    let cos_a = alpha.cos();
    let sin_a = alpha.sin();
    let to_global = |x: f64, y: f64| {
        ts + Vector2::new(
            Length::new::<meter>(x * cos_a - y * sin_a),
            Length::new::<meter>(x * sin_a + y * cos_a),
        )
    };

    Ok(Some(CurveLayout {
        ip_id: cur.id,
        radius_m: r,
        transition_m: l,
        a_squared_m2: a2,
        sign,
        tl_m: tl,
        circle_length_m: circle_length,
        ts,
        cs: to_global(cs_x, cs_y),
        ce: to_global(ce_x, ce_y),
        sp: to_global(sp_x, sp_y),
        center: to_global(center_x, center_y),
        cs_heading_local_rad: cs_heading_local,
        arc_start_angle_rad: normalize_angle_signed(arc_start_local + alpha),
        arc_delta_rad: arc_delta,
        alpha_rad: alpha,
    }))
}

/// クロソイド上の変位 (dx, dy) と進行方向角を数値積分（Simpson）で求める
fn clothoid_integrate(
    heading0_rad: f64,
    length_m: f64,
    a_squared_m2: f64,
    sign: f64,
    decreasing: bool,
    distance_m: f64,
) -> (f64, f64, f64) {
    let u = distance_m.clamp(0.0, length_m);
    let heading_delta = |t: f64| {
        if decreasing {
            sign * (length_m * t - t * t / 2.0) / a_squared_m2
        } else {
            sign * (t * t / 2.0) / a_squared_m2
        }
    };
    if u <= 0.0 || a_squared_m2 <= 0.0 {
        return (0.0, 0.0, heading0_rad);
    }

    let n = 128usize;
    let ds = u / n as f64;
    let mut sx = 0.0;
    let mut sy = 0.0;
    for i in 0..=n {
        let t = i as f64 * ds;
        let h = heading0_rad + heading_delta(t);
        let w = if i == 0 || i == n {
            1.0
        } else if i % 2 == 1 {
            4.0
        } else {
            2.0
        };
        sx += w * h.cos();
        sy += w * h.sin();
    }
    (
        sx * ds / 3.0,
        sy * ds / 3.0,
        heading0_rad + heading_delta(u),
    )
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
        AlignmentSegment::Transition(ref seg) => seg.point_at_m(kp_m - seg.start_kp_m),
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
        AlignmentSegment::Transition(ref seg) => {
            let h = seg.heading_at_m(kp_m - seg.start_kp_m);
            Ok(UnitVector2::new(h.cos(), h.sin()))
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
