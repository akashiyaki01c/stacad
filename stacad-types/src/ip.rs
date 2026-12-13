use crate::point::Point2;

/// 交会点を表す構造体
pub struct IntersectionPoint {
	/// 交会点ID
	pub id: u32,
	/// 交会点の座標 [m, m]
	pub position: Point2,
	/// IPを頂点とする曲線の曲線半径 [m]
	pub radius: f64,
	/// 緩和曲線長 [m]
	pub trainsition_length: f64,
}
