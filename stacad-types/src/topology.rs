use crate::point::Point2;

/// トポロジー上の接続点
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Node {
    pub id: u32,
    #[serde(default)]
    pub kind: NodeKind,
    #[serde(default)]
    pub position: Option<Point2>,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
    #[default]
    Endpoint,
    Junction,
    Boundary,
    Virtual,
}

/// トポロジー上の線路区間
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Edge {
    pub id: u32,
    #[serde(default)]
    pub name: Option<String>,
    pub from_node: u32,
    pub to_node: u32,
    /// 対応する線形ID（任意）
    #[serde(default)]
    pub alignment_id: Option<u32>,
    /// 線路上の始点距離程 [m]
    #[serde(default)]
    pub start_kp_m: f64,
    /// 線路上の終点距離程 [m]
    #[serde(default)]
    pub end_kp_m: f64,
    /// 区間長 [m]（未指定なら end_kp - start_kp）
    #[serde(default)]
    pub length_m: Option<f64>,
}

impl Edge {
    pub fn length_m(&self) -> f64 {
        self.length_m
            .unwrap_or_else(|| (self.end_kp_m - self.start_kp_m).abs())
    }

    pub fn contains_kp(&self, kp_m: f64) -> bool {
        let (a, b) = if self.start_kp_m <= self.end_kp_m {
            (self.start_kp_m, self.end_kp_m)
        } else {
            (self.end_kp_m, self.start_kp_m)
        };
        kp_m >= a - 1e-6 && kp_m <= b + 1e-6
    }
}

/// 設備側の接続ポート
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Port {
    pub id: u32,
    pub owner_kind: PortOwnerKind,
    pub owner_id: u32,
    pub name: String,
    pub node_id: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PortOwnerKind {
    Turnout,
    Signal,
    TrackCircuit,
    Boundary,
    Other,
}

/// 駅構内のトポロジー
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Topology {
    #[serde(default)]
    pub nodes: Vec<Node>,
    #[serde(default)]
    pub edges: Vec<Edge>,
    #[serde(default)]
    pub ports: Vec<Port>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TopologyIssueCode {
    DuplicateNodeId,
    DuplicateEdgeId,
    DuplicatePortId,
    MissingFromNode,
    MissingToNode,
    MissingPortNode,
    SameEndNode,
    NegativeLength,
    DisconnectedRoute,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopologyIssue {
    pub code: TopologyIssueCode,
    pub message: String,
    pub node_id: Option<u32>,
    pub edge_id: Option<u32>,
    pub port_id: Option<u32>,
}

impl Topology {
    pub fn node(&self, id: u32) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn edge(&self, id: u32) -> Option<&Edge> {
        self.edges.iter().find(|e| e.id == id)
    }

    pub fn validate(&self) -> Vec<TopologyIssue> {
        let mut issues = Vec::new();

        let mut seen = std::collections::HashSet::new();
        for n in &self.nodes {
            if !seen.insert(n.id) {
                issues.push(TopologyIssue {
                    code: TopologyIssueCode::DuplicateNodeId,
                    message: format!("duplicate node id {}", n.id),
                    node_id: Some(n.id),
                    edge_id: None,
                    port_id: None,
                });
            }
        }

        let mut seen = std::collections::HashSet::new();
        for e in &self.edges {
            if !seen.insert(e.id) {
                issues.push(TopologyIssue {
                    code: TopologyIssueCode::DuplicateEdgeId,
                    message: format!("duplicate edge id {}", e.id),
                    node_id: None,
                    edge_id: Some(e.id),
                    port_id: None,
                });
            }
            if self.node(e.from_node).is_none() {
                issues.push(TopologyIssue {
                    code: TopologyIssueCode::MissingFromNode,
                    message: format!("edge {} references unknown from_node {}", e.id, e.from_node),
                    node_id: Some(e.from_node),
                    edge_id: Some(e.id),
                    port_id: None,
                });
            }
            if self.node(e.to_node).is_none() {
                issues.push(TopologyIssue {
                    code: TopologyIssueCode::MissingToNode,
                    message: format!("edge {} references unknown to_node {}", e.id, e.to_node),
                    node_id: Some(e.to_node),
                    edge_id: Some(e.id),
                    port_id: None,
                });
            }
            if e.from_node == e.to_node {
                issues.push(TopologyIssue {
                    code: TopologyIssueCode::SameEndNode,
                    message: format!("edge {} has same from/to node {}", e.id, e.from_node),
                    node_id: Some(e.from_node),
                    edge_id: Some(e.id),
                    port_id: None,
                });
            }
            if e.length_m() <= 0.0 {
                issues.push(TopologyIssue {
                    code: TopologyIssueCode::NegativeLength,
                    message: format!("edge {} has non-positive length {}", e.id, e.length_m()),
                    node_id: None,
                    edge_id: Some(e.id),
                    port_id: None,
                });
            }
        }

        let mut seen = std::collections::HashSet::new();
        for p in &self.ports {
            if !seen.insert(p.id) {
                issues.push(TopologyIssue {
                    code: TopologyIssueCode::DuplicatePortId,
                    message: format!("duplicate port id {}", p.id),
                    node_id: Some(p.node_id),
                    edge_id: None,
                    port_id: Some(p.id),
                });
            }
            if self.node(p.node_id).is_none() {
                issues.push(TopologyIssue {
                    code: TopologyIssueCode::MissingPortNode,
                    message: format!("port {} references unknown node {}", p.id, p.node_id),
                    node_id: Some(p.node_id),
                    edge_id: None,
                    port_id: Some(p.id),
                });
            }
        }

        issues
    }
}
