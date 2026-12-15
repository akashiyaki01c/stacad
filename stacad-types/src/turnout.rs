use crate::point::Point2;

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

/// 分岐器を表す構造体
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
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
    /// トポロジー上の接続ポート（任意。未指定なら旧モデルとみなす）
    #[serde(default)]
    pub ports: Option<TurnoutPorts>,
}
