use crate::ip::IntersectionPoint;

/// 1つの素線路を表す構造体
pub struct Track {
	/// 素線路ID
	id: u32,
	/// 開始分岐器ID
	start_turnout: Option<u32>,
	/// 終了分岐器ID
	end_turnout: Option<u32>,
	/// 交会点列
	points: Vec<IntersectionPoint>
}
