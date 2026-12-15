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
    /// 定位端（直進側のヒール）
    pub normal: Point2,
    /// 反位端（分岐側のヒール = クロッシング）
    pub reverse: Point2,
    /// 交叉角 θ [rad]
    pub crossing_angle_rad: f64,
    /// 分岐側曲線半径 R [m]
    pub branch_radius_m: f64,
    /// 分岐曲線の中心
    pub branch_center: Point2,
    /// 分岐曲線の開始半径角 [rad]
    pub branch_start_angle_rad: f64,
    /// 分岐曲線の中心角（符号付き）[rad]
    pub branch_delta_rad: f64,
    /// 共通端からクロッシングまでの距離 [m]
    pub length_m: f64,
    /// 分岐方向: +1 = 左（ccw）, -1 = 右（cw）
    pub branch_side: f64,
}

impl TurnoutGeometry {
    /// 分岐曲線上の点（t=0: 共通端, t=1: 反位端）
    pub fn branch_point_at(&self, t: f64) -> Point2 {
        let angle = self.branch_start_angle_rad + self.branch_delta_rad * t.clamp(0.0, 1.0);
        self.branch_center
            + Vector2::new(
                Length::new::<meter>(self.branch_radius_m * angle.cos()),
                Length::new::<meter>(self.branch_radius_m * angle.sin()),
            )
    }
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

    /// 分岐側曲線半径 R [m]。
    /// `R = G (1/(1-cos θ) - 1/2)`（図書 03-senro-chushin.typ より）。
    pub fn branch_radius_m(&self, gauge_m: f64) -> f64 {
        let theta = self.crossing_angle_rad();
        gauge_m * (1.0 / (1.0 - theta.cos()) - 0.5)
    }

    /// 分岐器の幾何を計算する。
    ///
    /// `branch_side`: +1 = 左分岐（ccw）, -1 = 右分岐（cw）。
    /// `position` を共通端（トウ）、`angle` を直進方向として扱う。
    pub fn geometry(&self, gauge_m: f64, branch_side: f64) -> TurnoutGeometry {
        let side = if branch_side >= 0.0 { 1.0 } else { -1.0 };
        let theta = self.crossing_angle_rad();
        let r = self.branch_radius_m(gauge_m);
        let alpha = self.angle;

        // 共通端から見た分岐曲線端点（ローカル座標）
        let local_x = r * theta.sin();
        let local_y = side * r * (1.0 - theta.cos());
        let cos_a = alpha.cos();
        let sin_a = alpha.sin();
        let to_global = |x: f64, y: f64| {
            self.position
                + Vector2::new(
                    Length::new::<meter>(x * cos_a - y * sin_a),
                    Length::new::<meter>(x * sin_a + y * cos_a),
                )
        };

        let reverse = to_global(local_x, local_y);
        // クロッシングは直進中心線上、共通端から R sin θ の位置
        let normal = to_global(local_x, 0.0);

        // 分岐曲線の中心：共通端から直進方向の左右法線へ R
        let center_local_x = 0.0;
        let center_local_y = side * r;
        let branch_center = to_global(center_local_x, center_local_y);
        let branch_start_angle_rad = alpha - side * PI / 2.0;
        let branch_delta_rad = side * theta;

        TurnoutGeometry {
            common: self.position,
            normal,
            reverse,
            crossing_angle_rad: theta,
            branch_radius_m: r,
            branch_center,
            branch_start_angle_rad,
            branch_delta_rad,
            length_m: local_x,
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
