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
}