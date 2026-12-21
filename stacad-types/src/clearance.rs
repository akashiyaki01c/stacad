use crate::point::Point2;
use crate::station_yard::StationYard;
use crate::topology::Edge;

/// 車両半幅 [m]（車両幅 2800mm の半分）
pub const VEHICLE_HALF_WIDTH_M: f64 = 1.4;

/// 分岐器ごとの車両限界位置
#[derive(Debug, Clone, PartialEq)]
pub struct ClearanceMark {
    pub turnout_id: u32,
    /// マークを置く世界座標
    pub point: Point2,
    /// 限界位置を含む（最も近い）Edge。分岐側を優先する。
    pub edge_id: Option<u32>,
    /// `edge_id` の始点からの距離 [m]
    pub offset_m: Option<f64>,
}

/// 全分岐器について、車両限界位置を計算する。
///
/// 限界位置は分岐器内部ではなく、分岐器から伸びる Edge 側に来る。
pub fn clearance_marks(yard: &StationYard, half_width_m: f64) -> Vec<ClearanceMark> {
    let mut marks = Vec::new();
    for turnout in &yard.turnouts {
        let Some(ports) = &turnout.ports else {
            continue;
        };
        let geometry =
            turnout.geometry_with_topology(&yard.topology, crate::turnout::JAPANESE_GAUGE_M);
        let Some(point) = geometry.clearance_point(half_width_m) else {
            continue;
        };
        // 分岐器から伸びる Edge（common 側を除く）を探す。分岐側を優先する。
        let reverse_edge = find_outgoing_edge(yard, ports.reverse, ports.common);
        let normal_edge = find_outgoing_edge(yard, ports.normal, ports.common);
        let (edge_id, offset_m) = reverse_edge
            .and_then(|e| nearest_offset(yard, e, point).map(|o| (e.id, o)))
            .or_else(|| normal_edge.and_then(|e| nearest_offset(yard, e, point).map(|o| (e.id, o))))
            .unzip();
        marks.push(ClearanceMark {
            turnout_id: turnout.id,
            point,
            edge_id,
            offset_m,
        });
    }
    marks
}

/// `node_id` から外へ伸びる Edge を返す（`except_node` 側へは戻らない）。
fn find_outgoing_edge<'a>(
    yard: &'a StationYard,
    node_id: u32,
    except_node: u32,
) -> Option<&'a Edge> {
    yard.topology
        .edges
        .iter()
        .filter(|e| {
            (e.from_node == node_id && e.to_node != except_node)
                || (e.to_node == node_id && e.from_node != except_node)
        })
        .max_by(|a, b| a.length_m().total_cmp(&b.length_m()))
}

/// Edge 上の点列（port 側から外へ順）を作り、`point` に最も近い場所の
/// Edge 始点からの距離を返す。
fn nearest_offset(yard: &StationYard, edge: &Edge, point: Point2) -> Option<f64> {
    let samples = edge_samples(yard, edge);
    let (best_kp, _) = samples
        .iter()
        .min_by(|(_, a), (_, b)| distance_sq(*a, point).total_cmp(&distance_sq(*b, point)))?;
    Some((*best_kp - edge.start_kp_m).abs())
}

fn distance_sq(a: Point2, b: Point2) -> f64 {
    use uom::si::length::meter;
    let (ax, ay) = (a.x.get::<meter>(), a.y.get::<meter>());
    let (bx, by) = (b.x.get::<meter>(), b.y.get::<meter>());
    (ax - bx).powi(2) + (ay - by).powi(2)
}

/// Edge の kp と座標の組を、from_node 側（= start_kp_m）から並べたもの。
fn edge_samples(yard: &StationYard, edge: &Edge) -> Vec<(f64, Point2)> {
    let kp_a = edge.start_kp_m;
    let kp_b = edge.end_kp_m;
    let length = (kp_b - kp_a).abs();
    let steps = ((length / 1.0).ceil() as usize).clamp(2, 256);

    let built = edge.alignment_id.and_then(|id| {
        let alignment = yard.alignments.iter().find(|a| a.id == id)?;
        let (start, end) = yard.alignment_endpoints(id).ok()?;
        alignment.build_with_endpoints(start, end).ok()
    });

    let point_at = |kp: f64| -> Option<Point2> {
        if let Some(b) = &built {
            // Edge の kp は絶対距離程、BuiltAlignment は self.start_kp_m 基準なので
            // Edge 内の位置比率で対応付ける。
            let u = if length <= 1e-9 {
                0.0
            } else {
                ((kp - kp_a) / (kp_b - kp_a)).clamp(0.0, 1.0)
            };
            let built_kp = b.start_kp_m() + (b.end_kp_m() - b.start_kp_m()) * u;
            return b.point_at(built_kp).ok();
        }
        // 線形が無い場合は両端ノードを直線補間する
        let p1 = yard.resolved_node_position(edge.from_node)?;
        let p2 = yard.resolved_node_position(edge.to_node)?;
        let t = if length <= 1e-9 {
            0.0
        } else {
            ((kp - kp_a) / (kp_b - kp_a)).clamp(0.0, 1.0)
        };
        Some(lerp(p1, p2, t))
    };

    (0..=steps)
        .filter_map(|i| {
            let kp = kp_a + (kp_b - kp_a) * (i as f64 / steps as f64);
            point_at(kp).map(|p| (kp, p))
        })
        .collect()
}

fn lerp(a: Point2, b: Point2, t: f64) -> Point2 {
    use uom::si::f64::Length;
    use uom::si::length::meter;
    Point2::new(
        Length::new::<meter>(a.x.get::<meter>() + (b.x.get::<meter>() - a.x.get::<meter>()) * t),
        Length::new::<meter>(a.y.get::<meter>() + (b.y.get::<meter>() - a.y.get::<meter>()) * t),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::point::Point2;
    use crate::topology::{Node, Topology};
    use crate::turnout::{Turnout, TurnoutPorts};
    use uom::si::f64::Length;
    use uom::si::length::meter;

    fn p(x: f64, y: f64) -> Point2 {
        Point2::new(Length::new::<meter>(x), Length::new::<meter>(y))
    }

    fn yard_with_turnout() -> StationYard {
        StationYard {
            id: 1,
            name: None,
            alignments: vec![],
            topology: Topology {
                nodes: vec![
                    Node {
                        id: 1,
                        kind: Default::default(),
                        position: Some(p(0.0, 0.0)),
                        name: None,
                    },
                    Node {
                        id: 2,
                        kind: Default::default(),
                        position: Some(p(25.0, 0.0)),
                        name: None,
                    },
                    Node {
                        id: 3,
                        kind: Default::default(),
                        position: Some(p(25.0, 1.0)),
                        name: None,
                    },
                    Node {
                        id: 20,
                        kind: Default::default(),
                        position: Some(p(60.0, 0.0)),
                        name: None,
                    },
                    Node {
                        id: 30,
                        kind: Default::default(),
                        position: Some(p(60.0, 2.0)),
                        name: None,
                    },
                ],
                edges: vec![
                    Edge {
                        id: 101,
                        name: None,
                        from_node: 2,
                        to_node: 20,
                        alignment_id: None,
                        start_kp_m: 0.0,
                        end_kp_m: 35.0,
                        length_m: Some(35.0),
                    },
                    Edge {
                        id: 102,
                        name: None,
                        from_node: 3,
                        to_node: 30,
                        alignment_id: None,
                        start_kp_m: 0.0,
                        end_kp_m: 35.0,
                        length_m: Some(35.0),
                    },
                ],
                ports: vec![],
            },
            turnouts: vec![Turnout {
                id: 1,
                name: None,
                position: p(0.0, 0.0),
                angle: 0.0,
                number: 10.0,
                branch_ratio: 1.0,
                ports: Some(TurnoutPorts {
                    common: 1,
                    normal: 2,
                    reverse: 3,
                }),
                branch_side: Some(1.0),
            }],
            track_circuits: vec![],
            signals: vec![],
            routes: vec![],
        }
    }

    #[test]
    fn clearance_point_is_beyond_turnout_and_on_outgoing_edge() {
        let yard = yard_with_turnout();
        let marks = clearance_marks(&yard, VEHICLE_HALF_WIDTH_M);
        assert_eq!(marks.len(), 1);
        let mark = &marks[0];
        let (x, y) = (mark.point.x.get::<meter>(), mark.point.y.get::<meter>());
        // 片開き: x = 2*sqrt(R*hw) は分岐器長より大きい
        let g = yard.turnouts[0]
            .geometry_with_topology(&yard.topology, crate::turnout::JAPANESE_GAUGE_M);
        assert!(
            x > g.reverse_length_m,
            "clearance should be outside turnout"
        );
        assert!((y - VEHICLE_HALF_WIDTH_M).abs() < 1e-6);
        assert_eq!(mark.edge_id, Some(102));
        assert!(mark.offset_m.unwrap() > 0.0);
    }
}
