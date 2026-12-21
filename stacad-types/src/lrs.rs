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

/// Edgeの向き付き始端。
/// `at_from_node=true` のとき `s_m` は from_node の距離程。
/// `increasing_from_to` は from_node -> to_node 方向に距離程が増えるか。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LrsAnchor {
    pub edge_id: u32,
    pub at_from_node: bool,
    pub s_m: f64,
    pub increasing_from_to: bool,
}

/// 接続グラフに沿ってLRS（累積距離程）を伝播する。
///
/// - Nodeで接続するEdgeへは連続して伝播する。
/// - 分岐器ポートNodeを経由する接続も辿る（= 分岐器を通じた接続を含む）。
/// - 分岐器内部は common を経由する経路長（normal_length_m / reverse_length_m）を加算する。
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
        let dir: f64 = if cur.increasing_from_to { 1.0 } else { -1.0 };
        let (start_s_m, end_s_m) = if cur.at_from_node {
            (cur.s_m, cur.s_m + dir * len)
        } else {
            (cur.s_m - dir * len, cur.s_m)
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
        // to_node側: 連鎖は from->to 方向にそのまま進む（符号 = dir）
        // from_node側: 連鎖は to->from 方向に進む（符号 = -dir）
        for (end_node, end_s, away_dir) in [
            (edge.to_node, end_s_m, dir),
            (edge.from_node, start_s_m, -dir),
        ] {
            // frontier: (node_id, station_s, outward_dir)
            // outward_dir: そのNodeから「分岐器の外へ」進むときの距離程増減符号
            let mut frontier: Vec<(u32, f64, f64)> = vec![(end_node, end_s, away_dir)];
            // 分岐器内部の経路長を加算して他ポートへ伝播
            for t in &yard.turnouts {
                let Some(ports) = &t.ports else { continue; };
                let pn = [ports.common, ports.normal, ports.reverse];
                if pn.contains(&end_node) {
                    let g = t.geometry_with_topology(&yard.topology, crate::turnout::JAPANESE_GAUGE_M);
                    let entry_is_common = end_node == ports.common;
                    for n in pn {
                        if n == 0 || frontier.iter().any(|(nn, _, _)| *nn == n) {
                            continue;
                        }
                        let delta = turnout_port_chainage_delta_m(&g, ports, end_node, n);
                        let s_at = end_s + away_dir * delta;
                        // common から出る向きと normal/reverse から出る向きは反対。
                        // entry が common なら分岐側へは同じ向きで出る。
                        // entry が分岐側なら common へは同じ向き、もう一方の分岐側へは反対向き。
                        let outward = if n == ports.common {
                            away_dir
                        } else if entry_is_common {
                            away_dir
                        } else {
                            -away_dir
                        };
                        frontier.push((n, s_at, outward));
                    }
                }
            }
            for (node_id, s_at_node, outward_dir) in frontier {
                for next in yard.topology.edges.iter().filter(|e| e.id != edge.id) {
                    if out.contains_key(&next.id) {
                        continue;
                    }
                    if next.from_node == node_id {
                        q.push_back(LrsAnchor {
                            edge_id: next.id,
                            at_from_node: true,
                            s_m: s_at_node,
                            increasing_from_to: outward_dir >= 0.0,
                        });
                    } else if next.to_node == node_id {
                        q.push_back(LrsAnchor {
                            edge_id: next.id,
                            at_from_node: false,
                            s_m: s_at_node,
                            increasing_from_to: outward_dir < 0.0,
                        });
                    }
                }
            }
        }
    }

    out
}

fn turnout_port_local_s_m(
    g: &crate::turnout::TurnoutGeometry,
    ports: &crate::turnout::TurnoutPorts,
    node: u32,
) -> Option<f64> {
    if node == ports.common {
        Some(0.0)
    } else if node == ports.normal {
        Some(g.normal_length_m)
    } else if node == ports.reverse {
        Some(g.reverse_length_m)
    } else {
        None
    }
}

/// 分岐器内の距離程増分。
/// entry_node に「距離程が増える向きで」到達したとき、to_node での距離程増分を返す。
/// common は local s=0、normal/reverse は common からの距離を正とするローカル座標で計算し、
/// entry が normal/reverse 側なら符号を反転する（normal→common が増加なら normal→reverse は減少しうる）。
fn turnout_port_chainage_delta_m(
    g: &crate::turnout::TurnoutGeometry,
    ports: &crate::turnout::TurnoutPorts,
    entry_node: u32,
    to_node: u32,
) -> f64 {
    if entry_node == to_node {
        return 0.0;
    }
    let Some(entry_s) = turnout_port_local_s_m(g, ports, entry_node) else {
        return 0.0;
    };
    let Some(to_s) = turnout_port_local_s_m(g, ports, to_node) else {
        return 0.0;
    };
    let local_delta = to_s - entry_s;
    // entry が common なら local 増加方向が「分岐器へ入る向き」。
    // entry が normal/reverse なら local 減少方向が「分岐器へ入る向き」。
    let into_turnout_sign = if entry_node == ports.common { 1.0 } else { -1.0 };
    into_turnout_sign * local_delta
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
                name: None,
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

        let chain = propagate_chainage(&yard, LrsAnchor { edge_id: 100, at_from_node: true, s_m: 100.0, increasing_from_to: true });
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

    #[test]
    fn turnout_reverse_becomes_decreasing_when_entering_from_normal() {
        // normal側(高い距離程) -> turnout -> common/reverse 側へ進むケース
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
                    Edge { id: 101, name: None, from_node: 20, to_node: 2, alignment_id: Some(2), start_kp_m: 0.0, end_kp_m: 10.0, length_m: Some(10.0) },
                    Edge { id: 102, name: None, from_node: 3, to_node: 30, alignment_id: Some(3), start_kp_m: 0.0, end_kp_m: 10.0, length_m: Some(10.0) },
                ],
                ports: vec![],
            },
            turnouts: vec![Turnout {
                id: 1,
                name: None,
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

        // anchor: edge101 を to_node(2=normal) 側が 100.0、from_node(20) 側が 110.0（増加方向は 20->2）
        let chain = propagate_chainage(&yard, LrsAnchor { edge_id: 101, at_from_node: false, s_m: 100.0, increasing_from_to: true });
        let g = yard.turnouts[0].geometry_with_topology(&yard.topology, crate::turnout::JAPANESE_GAUGE_M);
        // normal(2) に 100.0 で到着（20->2 方向に増加）し、そのまま分岐器へ進むと距離程は増加し続ける
        // common は normal から normal_length_m だけ進んだ位置
        let s_common = 100.0 + g.normal_length_m;
        // edge100: to_node=1(common), from_node=10。common側がend_s_m。逆向きに伝播したので from->to は減少。
        assert!((chain.get(&100).unwrap().end_s_m - s_common).abs() < 1e-6);
        assert!((chain.get(&100).unwrap().start_s_m - (s_common + 5.0)).abs() < 1e-6);
        // normal から reverse へ出る場合、進行向きは normal->common とは逆側になるため距離程は減少する
        let s_reverse = 100.0 - (g.reverse_length_m - g.normal_length_m);
        // edge102: from_node=3(reverse), to_node=30。reverse側から外へは減少方向
        assert!((chain.get(&102).unwrap().start_s_m - s_reverse).abs() < 1e-6);
        assert!((chain.get(&102).unwrap().end_s_m - (s_reverse - 10.0)).abs() < 1e-6);
    }

    #[test]
    fn reverse_entry_gives_common_added_and_normal_same_level_for_simple_turnout() {
        // ユーザー報告ケース: reverse側から距離程を加算して分岐器に入る
        // common は加算、normal は common から減算（= reverseと同レベル、ratio=1.0なので同長）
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
                    // common側: node1 -> node10 (commonから外へ)
                    Edge { id: 100, name: None, from_node: 1, to_node: 10, alignment_id: Some(1), start_kp_m: 0.0, end_kp_m: 5.0, length_m: Some(5.0) },
                    // normal側: node2 -> node20
                    Edge { id: 101, name: None, from_node: 2, to_node: 20, alignment_id: Some(2), start_kp_m: 0.0, end_kp_m: 10.0, length_m: Some(10.0) },
                    // reverse側: node30 -> node3 (外からreverseへ来る向き。3側が大きい)
                    Edge { id: 102, name: None, from_node: 30, to_node: 3, alignment_id: Some(3), start_kp_m: 160.0, end_kp_m: 172.0, length_m: Some(12.0) },
                ],
                ports: vec![],
            },
            turnouts: vec![Turnout {
                id: 1,
                name: None,
                position: p(0.0,0.0),
                angle: 0.0,
                number: 10.0,
                branch_ratio: 1.0,
                ports: Some(TurnoutPorts { common: 1, normal: 2, reverse: 3 }),
                branch_side: Some(1.0),
            }],
            track_circuits: vec![],
            signals: vec![],
            routes: vec![],
        };

        let chain = propagate_chainage(&yard, LrsAnchor { edge_id: 102, at_from_node: false, s_m: 172.0, increasing_from_to: true });
        let g = yard.turnouts[0].geometry_with_topology(&yard.topology, crate::turnout::JAPANESE_GAUGE_M);
        // reverse(3) = 172.0 から分岐器へ入る
        let s_common = 172.0 + g.reverse_length_m;
        let s_normal = 172.0 + (g.reverse_length_m - g.normal_length_m);
        // common側: from_node=1(common) なので start が common
        assert!((chain.get(&100).unwrap().start_s_m - s_common).abs() < 1e-6, "common side start");
        assert!((chain.get(&100).unwrap().end_s_m - (s_common + 5.0)).abs() < 1e-6, "common side end");
        // normal側: ratio=1.0 なので normal_length == reverse_length、normalはreverseと同レベル
        assert!((g.normal_length_m - g.reverse_length_m).abs() < 1e-6, "simple turnout lengths should match");
        assert!((chain.get(&101).unwrap().start_s_m - s_normal).abs() < 1e-6, "normal should not be added like common");
        // reverseから入ってnormalへ出る向きは common へ進む向きと反対なので減少
        assert!((chain.get(&101).unwrap().end_s_m - (s_normal - 10.0)).abs() < 1e-6);
        // normal は common より減っている（reverseと同レベル）
        assert!(chain.get(&101).unwrap().start_s_m < chain.get(&100).unwrap().start_s_m);
    }
}
