use uom::si::f64::Length;

use crate::vector::Vector2;

/// 単位ベクトルを表す
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct UnitVector2 {
    pub x: f64,
    pub y: f64,
}

impl UnitVector2 {
    pub fn new<T: Into<f64>>(x: T, y: T) -> Self {
        Self {
            x: x.into(),
            y: y.into(),
        }
    }

    /// 左法線 (-y, x)
    pub fn left_normal(&self) -> Self {
        Self {
            x: -self.y,
            y: self.x,
        }
    }

    /// 右法線 (y, -x)
    pub fn right_normal(&self) -> Self {
        Self {
            x: self.y,
            y: -self.x,
        }
    }

    /// 角度 [rad] (atan2(y, x))
    pub fn angle_rad(&self) -> f64 {
        self.y.atan2(self.x)
    }

    /// Length を掛けて Vector2 にする
    pub fn scale(&self, length: Length) -> Vector2 {
        Vector2::new(self.x * length, self.y * length)
    }

    /// f64(m) を掛けて Vector2 にする
    pub fn scale_m(&self, meters: f64) -> Vector2 {
        Vector2::new(
            Length::new::<uom::si::length::meter>(self.x * meters),
            Length::new::<uom::si::length::meter>(self.y * meters),
        )
    }
}

impl std::ops::Mul<Length> for UnitVector2 {
    type Output = Vector2;

    fn mul(self, rhs: Length) -> Self::Output {
        self.scale(rhs)
    }
}

impl std::ops::Mul<UnitVector2> for Length {
    type Output = Vector2;

    fn mul(self, rhs: UnitVector2) -> Self::Output {
        rhs.scale(self)
    }
}
