use gla_domain::NormalizedRegion;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelRegion {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

impl PixelRegion {
    pub fn from_normalized(region: NormalizedRegion, frame_width: u32, frame_height: u32) -> Self {
        let left = (region.x() * f64::from(frame_width)).floor() as u32;
        let top = (region.y() * f64::from(frame_height)).floor() as u32;
        let right = ((region.x() + region.width()) * f64::from(frame_width)).ceil() as u32;
        let bottom = ((region.y() + region.height()) * f64::from(frame_height)).ceil() as u32;
        Self {
            x: left.min(frame_width),
            y: top.min(frame_height),
            width: right.min(frame_width).saturating_sub(left),
            height: bottom.min(frame_height).saturating_sub(top),
        }
    }

    pub const fn x(self) -> u32 {
        self.x
    }

    pub const fn y(self) -> u32 {
        self.y
    }

    pub const fn width(self) -> u32 {
        self.width
    }

    pub const fn height(self) -> u32 {
        self.height
    }
}
