use crate::ip::IntersectionPoint;

/// 1つの素線路を表す構造体
pub struct Track {
    /// 素線路ID
    pub id: u32,
    /// 開始分岐器ID
    pub start_turnout: Option<u32>,
    /// 終了分岐器ID
    pub end_turnout: Option<u32>,
    /// 交会点列
    pub points: Vec<IntersectionPoint>,
}
