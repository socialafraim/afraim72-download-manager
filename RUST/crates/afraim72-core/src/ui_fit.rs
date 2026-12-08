//! Ported from UiFit.cs — DPI/zoom fit honoring owner decision D17: 175% is the
//! Tier-1 contract; 200% is deferred and must not be applied by itself.

pub const CONTRACT_SCALE: f32 = 1.75;

pub fn contract_scale() -> f32 {
    CONTRACT_SCALE
}

/// rem-to-px conversion at a given scale (1rem = 16px * scale).
pub fn rem_px(base: f32, scale: f32) -> f32 {
    base * 16.0 * scale.clamp(0.5, 4.0)
}

#[derive(Debug, Clone)]
pub struct UiFit {
    pub scale: f32,
}

impl UiFit {
    pub fn new(scale: f32) -> Self {
        Self {
            scale: scale.clamp(0.5, 4.0),
        }
    }
    /// Clamps the requested scale into the fit range and keeps D17 honest.
    pub fn clamp_fit(&self, min: f32, max: f32) -> UiFit {
        let clamped = self.scale.clamp(min.min(max), max.max(min));
        UiFit { scale: clamped }
    }
    pub fn px(&self, rem: f32) -> f32 {
        rem_px(rem, self.scale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tier1_contract_is_175_percent() {
        assert_eq!(contract_scale(), 1.75);
    }

    #[test]
    fn rem_conversion_follows_the_scale() {
        assert!((rem_px(1.0, 1.0) - 16.0).abs() < f32::EPSILON);
        assert!((rem_px(1.0, 1.75) - 28.0).abs() < 0.001);
    }

    #[test]
    fn clamp_fit_never_exceeds_the_contract() {
        let f = UiFit::new(2.5).clamp_fit(1.0, 1.75);
        assert_eq!(f.scale, 1.75);
        let f2 = UiFit::new(0.2).clamp_fit(0.5, 1.75);
        assert_eq!(f2.scale, 0.5);
    }
}
