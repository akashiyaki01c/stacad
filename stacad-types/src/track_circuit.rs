/// 線路上の区間（edge 始点からの offset）
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TrackRange {
    pub edge_id: u32,
    pub from_m: f64,
    pub to_m: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackCircuitKind {
    #[default]
    Berth,
    Approach,
    Block,
    Other,
}

/// 軌道回路
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TrackCircuit {
    pub id: u32,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub kind: TrackCircuitKind,
    pub ranges: Vec<TrackRange>,
}
