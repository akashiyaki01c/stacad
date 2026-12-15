use crate::alignment::Alignment;

/// 線形定義ファイルの最小コンテナ
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AlignmentProject {
    pub schema_version: String,
    #[serde(default)]
    pub alignments: Vec<Alignment>,
}

impl AlignmentProject {
    pub fn new(alignments: Vec<Alignment>) -> Self {
        Self {
            schema_version: "0.1.0".to_string(),
            alignments,
        }
    }
}
