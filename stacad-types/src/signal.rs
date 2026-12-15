/// 線路上の位置
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TrackLocation {
    pub edge_id: u32,
    pub offset_m: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    #[default]
    Forward,
    Reverse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignalKind {
    #[default]
    Home,
    Departure,
    Shunting,
    Block,
    Distant,
    Repeater,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignalAspect {
    G,
    YG,
    Y,
    YY,
    R,
    Other(String),
}

/// 信号機
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Signal {
    pub id: u32,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub kind: SignalKind,
    pub location: TrackLocation,
    #[serde(default)]
    pub direction: Direction,
    #[serde(default)]
    pub aspects: Vec<SignalAspect>,
}
