use uom::si::f64::{Area, Length};

use crate::unit_vector::UnitVector2;

/// ベクトルを表す
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Vector2 {
    pub x: Length,
    pub y: Length,
}

impl Vector2 {
    pub fn new<T: Into<Length>>(x: T, y: T) -> Self {
        Self {
            x: x.into(),
            y: y.into(),
        }
    }

    /// 大きさ
    pub fn norm(&self) -> Length {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    /// 基底ベクトル
    pub fn normalized(&self) -> UnitVector2 {
        self.try_normalized()
            .expect("zero vector cannot be normalized")
    }

    /// 基底ベクトル。ゼロベクトルの場合は None。
    pub fn try_normalized(&self) -> Option<UnitVector2> {
        let norm = self.norm();
        let norm_m = norm.get::<uom::si::length::meter>();
        if norm_m.abs() <= f64::EPSILON {
            return None;
        }
        Some(UnitVector2::new(
            (self.x / norm).get::<uom::si::ratio::ratio>(),
            (self.y / norm).get::<uom::si::ratio::ratio>(),
        ))
    }

    /// ゼロベクトルか
    pub fn is_zero(&self) -> bool {
        self.norm().get::<uom::si::length::meter>().abs() <= 1e-9
    }

    /// 内積
    pub fn dot(&self, other: Self) -> Area {
        self.x * other.x + self.y * other.y
    }

    /// 外積
    pub fn cross(&self, other: Self) -> Area {
        self.x * other.y - self.y * other.x
    }
}

// vector + vector = vector
impl std::ops::Add for Vector2 {
    type Output = Vector2;

    fn add(self, rhs: Self) -> Self::Output {
        Self::Output {
            x: self.x + rhs.x,
            y: self.y + rhs.y,
        }
    }
}

// vector - vector = vector
impl std::ops::Sub for Vector2 {
    type Output = Vector2;

    fn sub(self, rhs: Self) -> Self::Output {
        Self::Output {
            x: self.x - rhs.x,
            y: self.y - rhs.y,
        }
    }
}

// vector * scalar = vector
impl std::ops::Mul<f64> for Vector2 {
    type Output = Vector2;

    fn mul(self, rhs: f64) -> Self::Output {
        Self::Output {
            x: self.x * rhs,
            y: self.y * rhs,
        }
    }
}

// vector / scalar = vector
impl std::ops::Div<f64> for Vector2 {
    type Output = Vector2;

    fn div(self, rhs: f64) -> Self::Output {
        Self::Output {
            x: self.x / rhs,
            y: self.y / rhs,
        }
    }
}

// scalar * vector
impl std::ops::Mul<Vector2> for f64 {
    type Output = Vector2;

    fn mul(self, rhs: Vector2) -> Self::Output {
        Self::Output {
            x: self * rhs.x,
            y: self * rhs.y,
        }
    }
}
