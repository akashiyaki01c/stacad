/// 線路上の区間（edge 始点からの offset）
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TrackRange {
    pub edge_id: u32,
    pub from_m: f64,
    pub to_m: f64,
}

/// 分岐器上の区間（ポート間）
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnoutPortSide {
    Common,
    Normal,
    Reverse,
}

/// 分岐器を構成する2ポート間の区間
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TurnoutRange {
    pub turnout_id: u32,
    pub from_port: TurnoutPortSide,
    pub to_port: TurnoutPortSide,
}

/// 軌道回路を構成する区間。
/// 既存JSONとの互換のため `untagged`（`edge_id` があれば Edge、`turnout_id` があれば分岐器）。
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub enum TrackCircuitSegment {
    Edge(TrackRange),
    Turnout(TurnoutRange),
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
    #[serde(default)]
    pub ranges: Vec<TrackCircuitSegment>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_legacy_edge_range_and_turnout_range() {
        let json = r#"{
            "id": 1,
            "name": "1T",
            "kind": "berth",
            "ranges": [
                {"edge_id": 20, "from_m": 0.0, "to_m": 80.0},
                {"turnout_id": 1, "from_port": "common", "to_port": "reverse"}
            ]
        }"#;
        let tc: TrackCircuit = serde_json::from_str(json).unwrap();
        assert_eq!(tc.ranges.len(), 2);
        assert!(matches!(
            &tc.ranges[0],
            TrackCircuitSegment::Edge(r) if r.edge_id == 20 && r.to_m == 80.0
        ));
        assert!(matches!(
            &tc.ranges[1],
            TrackCircuitSegment::Turnout(r)
                if r.turnout_id == 1
                    && r.from_port == TurnoutPortSide::Common
                    && r.to_port == TurnoutPortSide::Reverse
        ));
        let roundtrip: TrackCircuit =
            serde_json::from_str(&serde_json::to_string(&tc).unwrap()).unwrap();
        assert_eq!(roundtrip, tc);
    }
}
