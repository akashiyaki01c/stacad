use crate::point::Point2;

/// 分岐器を表す構造体
pub struct Turnout {
    /// 分岐器ID
    pub id: u32,
    /// 分岐器対向端の座標 [m, m]
    pub position: Point2,
    /// 分岐器対向端の角度 [rad]
    pub angle: f64,
    /// 分岐器の番数 [#]
    pub number: f64,
    /// 分岐側角度の割合 [0-1] 1なら片開き、0.5なら両開き
    pub branch_ratio: f64,
}
