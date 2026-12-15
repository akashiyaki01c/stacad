use crate::alignment::Alignment;
use crate::station_yard::StationYard;

/// 線形定義ファイルの最小コンテナ
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AlignmentProject {
    pub schema_version: String,
    #[serde(default)]
    pub alignments: Vec<Alignment>,
    /// 駅構内コンテナ（線形定義段階では任意）
    #[serde(default)]
    pub yard: Option<StationYard>,
}

impl AlignmentProject {
    pub fn new(alignments: Vec<Alignment>) -> Self {
        Self {
            schema_version: "0.1.0".to_string(),
            alignments,
            yard: None,
        }
    }
}
