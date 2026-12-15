use serde::Deserialize;
use uom::si::f64::Length;

use crate::vector::Vector2;

/// 座標を表す
#[derive(Debug, Default, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename = "point")]
pub struct Point2 {
    #[serde(
        rename = "x_m",
        serialize_with = "serialize_length_m",
        deserialize_with = "deserialize_length_m"
    )]
    pub x: Length,
    #[serde(
        rename = "y_m",
        serialize_with = "serialize_length_m",
        deserialize_with = "deserialize_length_m"
    )]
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

fn serialize_length_m<S>(value: &Length, serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    serializer.serialize_f64(value.get::<uom::si::length::meter>())
}

fn deserialize_length_m<'de, D>(deserializer: D) -> Result<Length, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let v = f64::deserialize(deserializer)?;
    Ok(Length::new::<uom::si::length::meter>(v))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serde_point_json() {
        let p = Point2::new(
            Length::new::<uom::si::length::meter>(1.5),
            Length::new::<uom::si::length::meter>(2.5),
        );
        let json = serde_json::to_string(&p).unwrap();
        assert_eq!(json, r#"{"x_m":1.5,"y_m":2.5}"#);
        let parsed: Point2 = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, p);
    }
}
