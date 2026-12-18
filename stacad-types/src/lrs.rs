use std::collections::{HashMap, VecDeque};

use crate::station_yard::StationYard;
use crate::topology::Edge;

/// LRS上の1区間（Edge）の連鎖結果
#[derive(Debug, Clone, PartialEq)]
pub struct EdgeChainage {
    pub edge_id: u32,
    /// 始点ノード側の累積距離程 [m]
    pub start_s_m: f64,
    /// 終点ノード側の累積距離程 [m]
    pub end_s_m: f64,
}

/// Edgeの向き付き始端。`forward=true` は edge.from_node -> edge.to_node の向きで
/// start_s_m を与える。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LrsAnchor {
    pub edge_id: u32,
    pub at_from_node: bool,
    pub s_m: f64,
}

/// 接続グラフに沿ってLRS（累積距離程）を伝播する。
///
/// - Nodeで接続するEdgeへは連続して伝播する。
/// - 分岐器ポートNodeを経由する接続も、通常のトポロジー接続としてそのまま辿る
///   （= 分岐器を通じた接続を含む）。
/// - 既に値があるEdgeは上書きしない（最初に到達した連鎖を優先）。
pub fn propagate_chainage(yard: &StationYard, anchor: LrsAnchor) -> HashMap<u32, EdgeChainage> {
    let mut out: HashMap<u32, EdgeChainage> = HashMap::new();
    let mut q: VecDeque<LrsAnchor> = VecDeque::new();
    q.push_back(anchor);

    while let Some(cur) = q.pop_front() {
        let Some(edge) = yard.topology.edge(cur.edge_id) else {
            continue;
        };
        if out.contains_key(&edge.id) {
            continue;
        }

        let len = edge.length_m();
        let (start_s_m, end_s_m) = if cur.at_from_node {
            (cur.s_m, cur.s_m + len)
        } else {
            (cur.s_m + len, cur.s_m)
        };
        out.insert(
            edge.id,
            EdgeChainage {
                edge_id: edge.id,
                start_s_m,
                end_s_m,
            },
        );

        // 両端から接続先Edgeへ連鎖（分岐器を通じた接続を含む）。
        for (end_node, end_s) in [(edge.to_node, end_s_m), (edge.from_node, start_s_m)] {
            let mut frontier: Vec<(u32, f64)> = vec![(end_node, end_s)];
            // 分岐器内部の経路長を加算して他ポートへ伝播
            for t in &yard.turnouts {
                let Some(ports) = &t.ports else { continue; };
                let pn = [ports.common, ports.normal, ports.reverse];
                if pn.contains(&end_node) {
                    let g = t.geometry_with_topology(&yard.topology, crate::turnout::JAPANESE_GAUGE_M);
                    for n in pn {
                        if n == 0 || frontier.iter().any(|(nn, _)| *nn == n) {
                            continue;
                        }
                        let add = turnout_port_path_length_m(&g, ports, end_node, n);
                        frontier.push((n, end_s + add));
                    }
                }
            }
            for (node_id, s_at_node) in frontier {
                for next in yard.topology.edges.iter().filter(|e| e.id != edge.id) {
                    if out.contains_key(&next.id) {
                        continue;
                    }
                    if next.from_node == node_id {
                        q.push_back(LrsAnchor {
                            edge_id: next.id,
                            at_from_node: true,
                            s_m: s_at_node,
                        });
                    } else if next.to_node == node_id {
                        q.push_back(LrsAnchor {
                            edge_id: next.id,
                            at_from_node: false,
                            s_m: s_at_node,
                        });
                    }
                }
            }
        }
    }

    out
}

fn turnout_port_path_length_m(
    g: &crate::turnout::TurnoutGeometry,
    ports: &crate::turnout::TurnoutPorts,
    from_node: u32,
    to_node: u32,
) -> f64 {
    if from_node == to_node {
        return 0.0;
    }
    let d = |node: u32| -> Option<f64> {
        if node == ports.common {
            Some(0.0)
        } else if node == ports.normal {
            Some(g.normal_length_m)
        } else if node == ports.reverse {
            Some(g.reverse_length_m)
        } else {
            None
        }
    };
    match (d(from_node), d(to_node)) {
        (Some(a), Some(b)) => (a - b).abs(),
        _ => 0.0,
    }
}

/// 連鎖結果をEdgeの start_kp_m/end_kp_m に適用したコピーを返す。
pub fn apply_chainage_to_edges(yard: &StationYard, anchor: LrsAnchor) -> Vec<Edge> {
    let chain = propagate_chainage(yard, anchor);
    yard.topology
        .edges
        .iter()
        .cloned()
        .map(|mut e| {
            if let Some(c) = chain.get(&e.id) {
                e.start_kp_m = c.start_s_m;
                e.end_kp_m = c.end_s_m;
                if e.length_m.is_none() {
                    // length_m未指定なら従来どおりkp差を意味するので維持
                }
            }
            e
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::point::Point2;
    use crate::station_yard::StationYard;
    use crate::topology::{Edge, Node, Topology};
    use crate::turnout::{Turnout, TurnoutPorts};
    use uom::si::f64::Length;
    use uom::si::length::meter;

    fn p(x: f64, y: f64) -> Point2 {
        Point2::new(Length::new::<meter>(x), Length::new::<meter>(y))
    }

    #[test]
    fn propagates_through_turnout_ports() {
        let yard = StationYard {
            id: 1,
            name: None,
            alignments: vec![],
            topology: Topology {
                nodes: vec![
                    Node { id: 1, kind: Default::default(), position: Some(p(0.0,0.0)), name: None },
                    Node { id: 2, kind: Default::default(), position: Some(p(10.0,0.0)), name: None },
                    Node { id: 3, kind: Default::default(), position: Some(p(10.0,1.0)), name: None },
                    Node { id: 10, kind: Default::default(), position: Some(p(-5.0,0.0)), name: None },
                    Node { id: 20, kind: Default::default(), position: Some(p(20.0,0.0)), name: None },
                    Node { id: 30, kind: Default::default(), position: Some(p(20.0,2.0)), name: None },
                ],
                edges: vec![
                    Edge { id: 100, name: None, from_node: 10, to_node: 1, alignment_id: Some(1), start_kp_m: 0.0, end_kp_m: 5.0, length_m: Some(5.0) },
                    Edge { id: 101, name: None, from_node: 2, to_node: 20, alignment_id: Some(2), start_kp_m: 0.0, end_kp_m: 10.0, length_m: Some(10.0) },
                    Edge { id: 102, name: None, from_node: 3, to_node: 30, alignment_id: Some(3), start_kp_m: 0.0, end_kp_m: 10.0, length_m: Some(10.0) },
                ],
                ports: vec![],
            },
            turnouts: vec![Turnout {
                id: 1,
                position: p(0.0,0.0),
                angle: 0.0,
                number: 12.0,
                branch_ratio: 1.0,
                ports: Some(TurnoutPorts { common: 1, normal: 2, reverse: 3 }),
                branch_side: Some(1.0),
            }],
            track_circuits: vec![],
            signals: vec![],
            routes: vec![],
        };

        let chain = propagate_chainage(&yard, LrsAnchor { edge_id: 100, at_from_node: true, s_m: 100.0 });
        assert_eq!(chain.get(&100).unwrap().start_s_m, 100.0);
        assert_eq!(chain.get(&100).unwrap().end_s_m, 105.0);
        // turnout common(1) -> normal(2) : 分岐器内長（common->normal）を加算
        let g = yard.turnouts[0].geometry_with_topology(&yard.topology, crate::turnout::JAPANESE_GAUGE_M);
        let s_normal = 105.0 + g.normal_length_m;
        assert!((chain.get(&101).unwrap().start_s_m - s_normal).abs() < 1e-6);
        assert!((chain.get(&101).unwrap().end_s_m - (s_normal + 10.0)).abs() < 1e-6);
        // turnout common(1) -> reverse(3)
        let s_reverse = 105.0 + g.reverse_length_m;
        assert!((chain.get(&102).unwrap().start_s_m - s_reverse).abs() < 1e-6);
        assert!((chain.get(&102).unwrap().end_s_m - (s_reverse + 10.0)).abs() < 1e-6);
    }
}
