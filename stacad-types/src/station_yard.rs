use crate::alignment::{Alignment, BuiltAlignment, GeometryError};
use crate::point::Point2;
use crate::route::Route;
use crate::signal::Signal;
use crate::topology::{Edge, Topology};
use crate::track_circuit::TrackCircuit;
use crate::turnout::{JAPANESE_GAUGE_M, Turnout};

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

impl StationYard {
    /// `Alignment.points` を実 IP のみとして解釈し、
    /// 始点・終点を topology / 分岐器制約から求めて線形を構築する。
    pub fn built_alignments(&self) -> Result<Vec<BuiltAlignment>, GeometryError> {
        self.alignments
            .iter()
            .map(|a| {
                let (start, end) = self.alignment_endpoints(a.id)?;
                a.build_with_endpoints(start, end)
            })
            .collect()
    }

    /// 指定線形の始点・終点を topology の両端 Edge から求める。
    pub fn alignment_endpoints(
        &self,
        alignment_id: u32,
    ) -> Result<(Point2, Point2), GeometryError> {
        let edges: Vec<&Edge> = self
            .topology
            .edges
            .iter()
            .filter(|e| e.alignment_id == Some(alignment_id))
            .collect();
        if edges.is_empty() {
            return Err(GeometryError::AlignmentEndpointsUnresolved { alignment_id });
        }

        let start_edge = edges
            .iter()
            .min_by(|a, b| edge_low_kp(a).total_cmp(&edge_low_kp(b)))
            .unwrap();
        let end_edge = edges
            .iter()
            .max_by(|a, b| edge_high_kp(a).total_cmp(&edge_high_kp(b)))
            .unwrap();

        let start_node = node_at_low_kp(start_edge);
        let end_node = node_at_high_kp(end_edge);
        let start = self
            .resolved_node_position(start_node)
            .ok_or(GeometryError::AlignmentEndpointsUnresolved { alignment_id })?;
        let end = self
            .resolved_node_position(end_node)
            .ok_or(GeometryError::AlignmentEndpointsUnresolved { alignment_id })?;
        Ok((start, end))
    }

    /// Node の座標を解決する。分岐器ポートなら分岐器幾何から計算する。
    pub fn resolved_node_position(&self, node_id: u32) -> Option<Point2> {
        for turnout in &self.turnouts {
            let Some(ports) = &turnout.ports else {
                continue;
            };
            let geometry = turnout.geometry_with_topology(&self.topology, JAPANESE_GAUGE_M);
            if ports.common == node_id {
                return Some(geometry.common);
            }
            if ports.normal == node_id {
                return Some(geometry.normal);
            }
            if ports.reverse == node_id {
                return Some(geometry.reverse);
            }
        }
        self.topology.node(node_id).and_then(|n| n.position)
    }
}

fn edge_low_kp(edge: &Edge) -> f64 {
    edge.start_kp_m.min(edge.end_kp_m)
}

fn edge_high_kp(edge: &Edge) -> f64 {
    edge.start_kp_m.max(edge.end_kp_m)
}

fn node_at_low_kp(edge: &Edge) -> u32 {
    if edge.start_kp_m <= edge.end_kp_m {
        edge.from_node
    } else {
        edge.to_node
    }
}

fn node_at_high_kp(edge: &Edge) -> u32 {
    if edge.start_kp_m <= edge.end_kp_m {
        edge.to_node
    } else {
        edge.from_node
    }
}
