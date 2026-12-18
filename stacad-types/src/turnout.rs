use std::f64::consts::PI;

use uom::si::f64::Length;
use uom::si::length::meter;

use crate::point::Point2;
use crate::topology::Topology;
use crate::vector::Vector2;

/// 分岐器の接続ポート
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TurnoutPorts {
    /// 共通側（入口側）
    pub common: u32,
    /// 定位側
    pub normal: u32,
    /// 反位側
    pub reverse: u32,
}

/// 日本の在来線軌間 [m]
pub const JAPANESE_GAUGE_M: f64 = 1.067;

/// 分岐器の幾何（分岐器自身が管理する曲線）
#[derive(Debug, Clone, PartialEq)]
pub struct TurnoutGeometry {
    /// 共通端（トウ）：`Turnout::position`
    pub common: Point2,
    /// 定位側（normal）端
    pub normal: Point2,
    /// 反位側（reverse）端
    pub reverse: Point2,
    /// 交叉角 θ [rad]（総角度）
    pub crossing_angle_rad: f64,
    /// 定位側の角度 θ_n [rad]（0 なら直進）
    pub normal_angle_rad: f64,
    /// 反位側の角度 θ_r [rad]
    pub reverse_angle_rad: f64,
    /// 定位側曲線半径 R_n [m]（直進時は無限大扱いのため 0）
    pub normal_radius_m: f64,
    /// 反位側曲線半径 R_r [m]
    pub reverse_radius_m: f64,
    /// 定位側曲線の中心（直進時は未使用）
    pub normal_center: Point2,
    /// 反位側曲線の中心
    pub reverse_center: Point2,
    /// 定位側曲線の開始半径角 [rad]
    pub normal_start_angle_rad: f64,
    /// 反位側曲線の開始半径角 [rad]
    pub reverse_start_angle_rad: f64,
    /// 定位側曲線の中心角（符号付き）[rad]
    pub normal_delta_rad: f64,
    /// 反位側曲線の中心角（符号付き）[rad]
    pub reverse_delta_rad: f64,
    /// 共通端から定位側端までの距離（直進方向投影）[m]
    pub normal_length_m: f64,
    /// 共通端から反位側端までの距離（直進方向投影）[m]
    pub reverse_length_m: f64,
    /// 分岐方向: +1 = 反位側が左（ccw）, -1 = 反位側が右（cw）
    pub branch_side: f64,
}

impl TurnoutGeometry {
    /// 反位側分岐曲線上の点（t=0: 共通端, t=1: 反位端）
    pub fn reverse_point_at(&self, t: f64) -> Point2 {
        arc_point_at(
            self.common,
            self.reverse_center,
            self.reverse_radius_m,
            self.reverse_start_angle_rad,
            self.reverse_delta_rad,
            t,
        )
    }

    /// 定位側曲線上の点（t=0: 共通端, t=1: 定位端）。片開きでは直線。
    pub fn normal_point_at(&self, t: f64) -> Point2 {
        if self.normal_angle_rad.abs() <= 1e-12 || self.normal_radius_m <= 0.0 {
            lerp_point(self.common, self.normal, t)
        } else {
            arc_point_at(
                self.common,
                self.normal_center,
                self.normal_radius_m,
                self.normal_start_angle_rad,
                self.normal_delta_rad,
                t,
            )
        }
    }

    /// 互換: 反位側分岐曲線上の点（t=0: 共通端, t=1: 反位端）
    pub fn branch_point_at(&self, t: f64) -> Point2 {
        self.reverse_point_at(t)
    }

    /// 車両限界位置（分岐側と直線側が干渉しない限界）。
    /// half_width_m: 軌道中心線から車両側面までの距離 [m]（例 1.4）。
    pub fn clearance_point(&self, half_width_m: f64) -> Option<Point2> {
        let hw = half_width_m.abs();
        if hw <= 1e-9 {
            return Some(self.common);
        }
        // ローカル座標: common を原点、直進方向を +x、branch_side が +y
        let (cx, cy) = xy(self.common);
        let (nx, ny) = xy(self.normal);
        let dx = nx - cx;
        let dy = ny - cy;
        let alpha = dy.atan2(dx);
        let cos_a = alpha.cos();
        let sin_a = alpha.sin();
        let to_local = |p: Point2| -> (f64, f64) {
            let (px, py) = xy(p);
            let rx = px - cx;
            let ry = py - cy;
            (rx * cos_a + ry * sin_a, -rx * sin_a + ry * cos_a)
        };
        let to_global = |x: f64, y: f64| -> Point2 {
            Point2::new(
                Length::new::<meter>(cx + x * cos_a - y * sin_a),
                Length::new::<meter>(cy + x * sin_a + y * cos_a),
            )
        };

        // reverse 側の内側（normalに向く側）オフセット円弧と、
        // normal 側の内側（reverseに向く側）オフセット線の交点を求める。
        // branch_side=+1 のとき reverse は +y 側、normal は 0（直線）または -y 側。
        let side = if self.branch_side >= 0.0 { 1.0 } else { -1.0 };

        // reverse offset arc: center は local で (0, side*Rr), 半径は Rr - hw（内側）
        let rr = self.reverse_radius_m;
        if rr <= hw {
            return None;
        }
        let r_off = rr - hw;
        let center = (0.0, side * rr);

        // normal 側の代表線（オフセット）
        if self.normal_angle_rad.abs() <= 1e-12 || self.normal_radius_m <= 0.0 {
            // 直線 normal: y=0。reverseに向く側は y = side*hw
            let y_line = side * hw;
            // (x - 0)^2 + (y_line - side*rr)^2 = r_off^2
            let dyc = y_line - center.1;
            let rem = r_off * r_off - dyc * dyc;
            if rem < 0.0 {
                return None;
            }
            let x = rem.sqrt();
            // 交点は分岐器の前方(x>0)
            if x <= 0.0 {
                return None;
            }
            return Some(to_global(x, y_line));
        }

        // 両開き（normal も曲線）の場合: normal 側オフセット円弧との交点
        let rn = self.normal_radius_m;
        if rn <= hw {
            return None;
        }
        let r_off_n = rn - hw;
        let center_n = (0.0, -side * rn);
        // 2円交点: |p-c1|=r1, |p-c2|=r2, c1=(0,side*rr), c2=(0,-side*rn)
        // x^2 + (y-side*rr)^2 = r1^2, x^2 + (y+side*rn)^2 = r2^2
        // 引き算: -2*y*side*rr - rr^2? better expand:
        // y^2 - 2*side*rr*y + rr^2 = r1^2 - x^2
        // y^2 + 2*side*rn*y + rn^2 = r2^2 - x^2
        // subtract: -2*side*rr*y - 2*side*rn*y + rr^2 - rn^2 = r1^2 - r2^2
        // -2*side*(rr+rn)*y = r1^2 - r2^2 - rr^2 + rn^2
        let denom = -2.0 * side * (rr + rn);
        if denom.abs() <= 1e-12 {
            return None;
        }
        let y = (r_off * r_off - r_off_n * r_off_n - rr * rr + rn * rn) / denom;
        let rem = r_off * r_off - (y - center.1) * (y - center.1);
        if rem < 0.0 {
            return None;
        }
        let x = rem.sqrt();
        Some(to_global(x, y))
    }
}

fn lerp_point(a: Point2, b: Point2, t: f64) -> Point2 {
    let t = t.clamp(0.0, 1.0);
    a + (b - a) * t
}

fn arc_point_at(
    _common: Point2,
    center: Point2,
    radius_m: f64,
    start_angle_rad: f64,
    delta_rad: f64,
    t: f64,
) -> Point2 {
    let angle = start_angle_rad + delta_rad * t.clamp(0.0, 1.0);
    center
        + Vector2::new(
            Length::new::<meter>(radius_m * angle.cos()),
            Length::new::<meter>(radius_m * angle.sin()),
        )
}

/// 分岐器を表す構造体
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Turnout {
    /// 分岐器ID
    pub id: u32,
    /// 分岐器共通端（トウ）の座標 [m, m]
    pub position: Point2,
    /// 分岐器共通端における直進方向角 [rad]
    pub angle: f64,
    /// 分岐器の番数 [#]
    pub number: f64,
    /// 分岐側角度の割合 [0-1] 1なら片開き、0.5なら両開き
    pub branch_ratio: f64,
    /// トポロジー上の接続ポート（任意。未指定なら旧モデルとみなす）
    #[serde(default)]
    pub ports: Option<TurnoutPorts>,
    /// 分岐方向: +1 = 直進方向から左, -1 = 右。
    /// 未指定なら topology の common/reverse から推定する。
    #[serde(default)]
    pub branch_side: Option<f64>,
}

impl Turnout {
    /// 交叉角 θ [rad]。
    /// 図書 03-senro-chushin.typ の定義 `N = 1 / (2 sin(θ/2))` より。
    pub fn crossing_angle_rad(&self) -> f64 {
        2.0 * (1.0 / (2.0 * self.number)).asin()
    }

    /// 分岐側曲線半径 R [m]（片開き/反位側の代表値）。
    /// `R = G (1/(1-cos θ) - 1/2)`（図書 03-senro-chushin.typ より）。
    pub fn branch_radius_m(&self, gauge_m: f64) -> f64 {
        let theta = self.crossing_angle_rad();
        branch_radius_for_angle(gauge_m, theta, 1.0, theta)
    }

    /// 分岐器の幾何を計算する。
    ///
    /// `branch_side`: +1 = 左分岐（ccw）, -1 = 右分岐（cw）。
    /// `position` を共通端（トウ）、`angle` を直進方向として扱う。
    /// `branch_ratio` は反位側の角度割合（1.0=片開き、0.5=両開き）。
    pub fn geometry(&self, gauge_m: f64, branch_side: f64) -> TurnoutGeometry {
        let side = if branch_side >= 0.0 { 1.0 } else { -1.0 };
        let theta = self.crossing_angle_rad();
        let ratio = self.branch_ratio.clamp(1e-6, 1.0);
        let theta_reverse = theta * ratio;
        let theta_normal = theta * (1.0 - ratio);
        let alpha = self.angle;

        let cos_a = alpha.cos();
        let sin_a = alpha.sin();
        let to_global = |x: f64, y: f64| {
            self.position
                + Vector2::new(
                    Length::new::<meter>(x * cos_a - y * sin_a),
                    Length::new::<meter>(x * sin_a + y * cos_a),
                )
        };

        // reverse side (+side)
        let (
            reverse,
            reverse_radius_m,
            reverse_center,
            reverse_start_angle_rad,
            reverse_delta_rad,
            reverse_length_m,
        ) = side_geometry(gauge_m, theta, theta_reverse, alpha, side, side, to_global);
        // normal side (-side) : ratio==1 means straight
        let (
            mut normal,
            normal_radius_m,
            normal_center,
            normal_start_angle_rad,
            normal_delta_rad,
            mut normal_length_m,
        ) = side_geometry(gauge_m, theta, theta_normal, alpha, -side, side, to_global);
        if theta_normal.abs() <= 1e-12 {
            // 片開き: 定位側は直進。クロッシング位置は反位側と同じ投影距離にそろえる。
            normal_length_m = reverse_length_m;
            normal = to_global(normal_length_m, 0.0);
        }

        TurnoutGeometry {
            common: self.position,
            normal,
            reverse,
            crossing_angle_rad: theta,
            normal_angle_rad: theta_normal,
            reverse_angle_rad: theta_reverse,
            normal_radius_m,
            reverse_radius_m,
            normal_center,
            reverse_center,
            normal_start_angle_rad,
            reverse_start_angle_rad,
            normal_delta_rad,
            reverse_delta_rad,
            normal_length_m,
            reverse_length_m,
            branch_side: side,
        }
    }

    /// 片開き分岐器の両側をまとめて計算する（左・右）。
    pub fn both_geometries(&self, gauge_m: f64) -> [TurnoutGeometry; 2] {
        [self.geometry(gauge_m, 1.0), self.geometry(gauge_m, -1.0)]
    }

    /// topology の common/reverse 端口から分岐方向を推定する。
    /// 情報が不足する場合は `None`。
    pub fn branch_side_from_ports(&self, topology: &Topology) -> Option<f64> {
        let ports = self.ports.as_ref()?;
        let (Some(common), Some(reverse)) =
            (topology.node(ports.common), topology.node(ports.reverse))
        else {
            return None;
        };
        let (Some(c), Some(r)) = (common.position, reverse.position) else {
            return None;
        };
        let (cx, cy) = xy(c);
        let (rx, ry) = xy(r);
        let dx = rx - cx;
        let dy = ry - cy;
        let cross = self.angle.cos() * dy - self.angle.sin() * dx;
        Some(if cross >= 0.0 { 1.0 } else { -1.0 })
    }

    /// topology を考慮して分岐器幾何を計算する。
    /// `branch_side` が指定されていればそれを優先し、未指定なら topology から推定する。
    pub fn geometry_with_topology(&self, topology: &Topology, gauge_m: f64) -> TurnoutGeometry {
        let side = self
            .branch_side
            .or_else(|| self.branch_side_from_ports(topology))
            .unwrap_or(1.0);
        self.geometry(gauge_m, side)
    }
}

fn xy(p: Point2) -> (f64, f64) {
    (p.x.get::<meter>(), p.y.get::<meter>())
}

/// 図書(分岐器)の式:
/// R_s = G * (theta_s/(theta_s+theta_b)) * (1/(1-cos(theta_s)) - 1/2)
/// ここでは theta_b は反対側角、theta = theta_s + theta_b。
fn branch_radius_for_angle(gauge_m: f64, theta_total: f64, side_angle: f64, _unused: f64) -> f64 {
    if side_angle.abs() <= 1e-12 {
        return 0.0;
    }
    let factor = side_angle / theta_total.max(1e-12);
    gauge_m * factor * (1.0 / (1.0 - side_angle.cos()) - 0.5)
}

fn side_geometry<F>(
    gauge_m: f64,
    theta_total: f64,
    side_angle: f64,
    alpha: f64,
    side_sign: f64, // +1 left, -1 right
    _branch_side: f64,
    to_global: F,
) -> (Point2, f64, Point2, f64, f64, f64)
where
    F: Fn(f64, f64) -> Point2,
{
    if side_angle.abs() <= 1e-12 {
        // straight side: keep endpoint on the same crossing x as reverse side.
        // x is determined by reverse side; caller adjusts? we'll compute with theta_total as projection.
        let x = 0.0;
        let p = to_global(x, 0.0);
        return (p, 0.0, p, alpha, 0.0, x);
    }

    let r = branch_radius_for_angle(gauge_m, theta_total, side_angle, theta_total - side_angle);
    let local_x = r * side_angle.sin();
    let local_y = side_sign * r * (1.0 - side_angle.cos());
    let end = to_global(local_x, local_y);
    let center = to_global(0.0, side_sign * r);
    let start_angle = alpha - side_sign * PI / 2.0;
    let delta = side_sign * side_angle;
    (end, r, center, start_angle, delta, local_x)
}
