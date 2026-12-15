use crate::alignment::Alignment;

/// 駅構内の線形セット（Phase 1 最小モデル）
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
}
