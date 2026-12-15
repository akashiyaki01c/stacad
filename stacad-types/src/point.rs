use uom::si::f64::Length;

use crate::vector::Vector2;

/// 座標を表す
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Point2 {
    pub x: Length,
    pub y: Length,
}

impl Point2 {
    pub fn new<T: Into<Length>>(x: T, y: T) -> Self {
        Self {
            x: x.into(),
            y: y.into(),
        }
    }

    /// 2点間距離
    pub fn length(&self, other: Point2) -> Length {
        (*self - other).norm()
    }

    /// 2点間距離 (m, f64)
    pub fn length_m(&self, other: Point2) -> f64 {
        self.length(other).get::<uom::si::length::meter>()
    }
}

// point - point = vector
impl std::ops::Sub for Point2 {
    type Output = Vector2;

    fn sub(self, rhs: Self) -> Self::Output {
        Self::Output {
            x: self.x - rhs.x,
            y: self.y - rhs.y,
        }
    }
}

// point + vector = point
impl std::ops::Add<Vector2> for Point2 {
    type Output = Point2;

    fn add(self, rhs: Vector2) -> Self::Output {
        Self::Output {
            x: self.x + rhs.x,
            y: self.y + rhs.y,
        }
    }
}

// point - vector = point
impl std::ops::Sub<Vector2> for Point2 {
    type Output = Point2;

    fn sub(self, rhs: Vector2) -> Self::Output {
        Self::Output {
            x: self.x - rhs.x,
            y: self.y - rhs.y,
        }
    }
}
