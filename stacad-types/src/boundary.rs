use crate::point::Point2;
use crate::station_yard::StationYard;
use crate::turnout::JAPANESE_GAUGE_M;

/// 分岐器ポートと、そこに接続する線形Edgeの境界条件。
///
/// 位置・接線方向ともに分岐器幾何を正とする。GUIの自動拘束と検証で共有する。
#[derive(Debug, Clone, PartialEq)]
pub struct TurnoutBoundary {
    pub turnout_id: u32,
    pub port_name: &'static str,
    pub node_id: u32,
    /// 分岐器幾何から求めたポート位置
    pub position: Point2,
    /// ポートにおける進行方向角 [rad]
    pub heading_rad: f64,
    pub alignment_id: u32,
    pub edge_id: u32,
    /// 境界に対応する線形上の距離程 [m]
    pub kp_m: f64,
}

/// 駅構内にある分岐器境界の接続条件を列挙する。
pub fn turnout_boundaries(yard: &StationYard) -> Vec<TurnoutBoundary> {
    let mut out = Vec::new();

    for turnout in &yard.turnouts {
        let Some(ports) = &turnout.ports else {
            continue;
        };
        let g = turnout.geometry_with_topology(&yard.topology, JAPANESE_GAUGE_M);
        let checks = [
            ("common", ports.common, g.common, turnout.angle),
            (
                "normal",
                ports.normal,
                g.normal,
                turnout.angle + g.normal_delta_rad,
            ),
            (
                "reverse",
                ports.reverse,
                g.reverse,
                turnout.angle + g.reverse_delta_rad,
            ),
        ];

        for (port_name, node_id, position, heading_rad) in checks {
            for edge in &yard.topology.edges {
                let Some(alignment_id) = edge.alignment_id else {
                    continue;
                };
                let kp_m = if edge.from_node == node_id {
                    Some(edge.start_kp_m)
                } else if edge.to_node == node_id {
                    Some(edge.end_kp_m)
                } else {
                    None
                };
                if let Some(kp_m) = kp_m {
                    out.push(TurnoutBoundary {
                        turnout_id: turnout.id,
                        port_name,
                        node_id,
                        position,
                        heading_rad,
                        alignment_id,
                        edge_id: edge.id,
                        kp_m,
                    });
                }
            }
        }
    }

    out
}
