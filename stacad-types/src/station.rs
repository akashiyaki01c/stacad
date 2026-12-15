use crate::{track::Track, turnout::Turnout};

/// 駅を表す構造体
pub struct Station {
    /// 駅ID
    pub id: u32,
    /// 分岐器リスト
    pub turnouts: Vec<Turnout>,
    /// 素線路リスト
    pub tracks: Vec<Track>,
}
