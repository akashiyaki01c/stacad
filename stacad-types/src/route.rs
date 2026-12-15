#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RouteKind {
    #[default]
    Home,
    Departure,
    Shunting,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RouteEnd {
    Signal { signal_id: u32 },
    Boundary { boundary_id: u32 },
    TrackEnd { node_id: u32 },
    CarStop { name: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnoutSide {
    Normal,
    Reverse,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TurnoutPosition {
    pub turnout_id: u32,
    pub position: TurnoutSide,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RouteConflict {
    Route {
        route_id: u32,
    },
    Turnout {
        turnout_id: u32,
        position: TurnoutSide,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ApproachLock {
    pub track_circuits: Vec<u32>,
}

/// 進路
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Route {
    pub id: u32,
    pub name: String,
    #[serde(default)]
    pub kind: RouteKind,
    pub start_signal: u32,
    pub end: RouteEnd,
    /// 通過する線路エッジID列
    pub path: Vec<u32>,
    #[serde(default)]
    pub turnout_positions: Vec<TurnoutPosition>,
    /// 信号制御条件（軌道回路ID）
    #[serde(default)]
    pub signal_controls: Vec<u32>,
    #[serde(default)]
    pub conflicts: Vec<RouteConflict>,
    #[serde(default)]
    pub approach_lock: Option<ApproachLock>,
}
