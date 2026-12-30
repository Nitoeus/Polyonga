//! Ready-made lighting for the view and for pictures. Exported models do not contain it.

use glam::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Light {
    #[default]
    Day,
    Studio,
    Sunset,
    Night,
}

pub(crate) struct Rays {
    /// Points to the sun.
    pub direction: Vec3,
    pub sun: Vec3,
    /// Light from above and from below.
    pub sky: Vec3,
    pub ground: Vec3,
    /// Strength of highlights.
    pub shine: f32,
}

impl Light {
    pub const ALL: [Self; 4] = [Self::Day, Self::Studio, Self::Sunset, Self::Night];

    pub fn id(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Studio => "studio",
            Self::Sunset => "sunset",
            Self::Night => "night",
        }
    }

    pub(crate) fn rays(self) -> Rays {
        let (direction, sun, sky, ground, shine) = match self {
            Self::Day => ([0.45, 0.85, 0.5], [0.80, 0.76, 0.68], [0.60, 0.64, 0.72], [0.40, 0.36, 0.34], 1.0),
            Self::Studio => ([0.25, 0.8, 0.75], [0.50, 0.50, 0.50], [0.74, 0.74, 0.74], [0.54, 0.54, 0.54], 1.2),
            Self::Sunset => ([0.8, 0.34, 0.4], [1.10, 0.60, 0.30], [0.42, 0.38, 0.50], [0.34, 0.25, 0.25], 1.0),
            Self::Night => ([-0.4, 0.8, 0.45], [0.16, 0.21, 0.36], [0.13, 0.16, 0.28], [0.06, 0.07, 0.12], 0.4),
        };
        let [sun, sky, ground] = [sun, sky, ground].map(Vec3::from_array);
        Rays { direction: Vec3::from_array(direction).normalize(), sun, sky, ground, shine }
    }
}
