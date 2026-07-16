use serde::Serialize;

use crate::DomainError;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct NormalizedRegion {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl NormalizedRegion {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Result<Self, DomainError> {
        if !x.is_finite()
            || !y.is_finite()
            || !width.is_finite()
            || !height.is_finite()
            || x < 0.0
            || y < 0.0
            || width <= 0.0
            || height <= 0.0
            || x > 1.0 - width
            || y > 1.0 - height
        {
            return Err(DomainError::InvalidRegion);
        }
        Ok(Self {
            x,
            y,
            width,
            height,
        })
    }

    pub const fn x(&self) -> f64 {
        self.x
    }

    pub const fn y(&self) -> f64 {
        self.y
    }

    pub const fn width(&self) -> f64 {
        self.width
    }

    pub const fn height(&self) -> f64 {
        self.height
    }
}

#[cfg(test)]
mod tests {
    use super::NormalizedRegion;
    use crate::DomainError;

    #[test]
    fn normalized_region_rejects_non_positive_or_overflowing_geometry() {
        assert_eq!(
            NormalizedRegion::new(0.8, 0.1, 0.3, 0.2),
            Err(DomainError::InvalidRegion)
        );
        assert_eq!(
            NormalizedRegion::new(0.1, 0.1, 0.0, 0.2),
            Err(DomainError::InvalidRegion)
        );
    }
}
