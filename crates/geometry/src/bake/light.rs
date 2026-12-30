//! Colors as amounts of light, in which they have to be mixed.

use glam::Vec3;
use std::sync::LazyLock;

static LIGHT: LazyLock<[f32; 256]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let c = i as f32 / 255.0;
        if c <= 0.040_45 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    })
});

pub fn linear(color: [u8; 3]) -> Vec3 {
    Vec3::from_array(color.map(|c| LIGHT[usize::from(c)]))
}

pub fn srgb(light: Vec3) -> [u8; 3] {
    let curve = |c: f32| if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    light.to_array().map(|c| (curve(c.clamp(0.0, 1.0)) * 255.0).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_come_back_the_same() {
        for c in 0..=255u8 {
            assert_eq!(srgb(linear([c, 0, 255])), [c, 0, 255]);
        }
    }
}
