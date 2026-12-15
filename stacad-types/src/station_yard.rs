use crate::alignment::Alignment;
use crate::route::Route;
use crate::signal::Signal;
use crate::topology::Topology;
use crate::track_circuit::TrackCircuit;
use crate::turnout::Turnout;

/// 駅構内の線形セット + トポロジー + 設備（Phase 1 モデル）
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StationYard {
    /// 駅ID
    pub id: u32,
    /// 駅名
    #[serde(default)]
    pub name: Option<String>,
    /// 駅構内の線形（軌道中心線）
    #[serde(default)]
    pub alignments: Vec<Alignment>,
    /// トポロジー
    #[serde(default)]
    pub topology: Topology,
    /// 分岐器
    #[serde(default)]
    pub turnouts: Vec<Turnout>,
    /// 軌道回路
    #[serde(default)]
    pub track_circuits: Vec<TrackCircuit>,
    /// 信号機
    #[serde(default)]
    pub signals: Vec<Signal>,
    /// 進路
    #[serde(default)]
    pub routes: Vec<Route>,
}
