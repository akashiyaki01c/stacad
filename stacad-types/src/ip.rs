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

/// 3つの交会点間のビューを表す構造体
pub struct IpView3<'a> {
    /// 1つ前の交会点
    pub previous: &'a IntersectionPoint,
    /// 対象の交会点
    pub current: &'a IntersectionPoint,
    /// 1つ後の交会点
    pub next: &'a IntersectionPoint,
}

impl IpView3<'_> {
    /// 1つ前の交会点から対象の交会点までの距離 [m]
    pub fn previous_length(&self) -> f64 {
        self.previous.position.length_m(self.current.position)
    }

    /// 対象の交会点から1つ後の交会点までの距離 [m]
    pub fn next_length(&self) -> f64 {
        self.next.position.length_m(self.current.position)
    }

    /// 1つ前の交会点から対象の交会点までの直線がつくる角度
    pub fn previous_angle(&self) -> f64 {
        let x = self.current.position.x - self.previous.position.x;
        let y = self.current.position.y - self.previous.position.y;

        y.value.atan2(x.value)
    }

    /// 対象の交会点から1つ後の交会点までの直線がつくる角度
    pub fn next_angle(&self) -> f64 {
        let x = self.next.position.x - self.current.position.x;
        let y = self.next.position.y - self.current.position.y;

        y.value.atan2(x.value)
    }

    /// 交会角 [rad]
    pub fn intersection_angle(&self) -> f64 {
        self.next_angle() - self.previous_angle()
    }
}
