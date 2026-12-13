use crate::point::Point2;

/// 分岐器を表す構造体
pub struct Turnout {
	/// 分岐器ID
	pub id: u32,
	/// 分岐器対向端の座標 [m, m]
	pub position: Point2,
	/// 分岐器対向端の角度 [rad]
	pub angle: f64,
	/// 分岐側の曲線半径 [m]
	pub branch_radius: f64,
	/// 直線側の曲線半径 [m]
	pub main_radius: f64,
}