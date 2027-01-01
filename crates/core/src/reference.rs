//! Pictures to model after. They are only shown, so models that are exported do not have them.

use crate::document::Document;
use crate::image::Image;
use crate::texture::ImageId;
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// Longest side of these pictures in pixels.
const MAX_SIDE: u32 = 2048;
/// Height in meters to begin with, about that of a person.
const HEIGHT: f32 = 2.0;
const LARGEST: f32 = 1000.0;

/// Where a picture is looked at from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    #[default]
    Front,
    Side,
    Top,
}

impl Side {
    pub const ALL: [Self; 3] = [Self::Front, Self::Side, Self::Top];

    pub fn id(self) -> &'static str {
        match self {
            Self::Front => "front",
            Self::Side => "side",
            Self::Top => "top",
        }
    }

    /// Directions to the right and up on the picture.
    pub fn axes(self) -> [Vec3; 2] {
        match self {
            Self::Front => [Vec3::X, Vec3::Y],
            Self::Side => [Vec3::NEG_Z, Vec3::Y],
            Self::Top => [Vec3::X, Vec3::NEG_Z],
        }
    }

    /// Direction towards the one who looks at it.
    pub fn normal(self) -> Vec3 {
        let [right, up] = self.axes();
        right.cross(up)
    }
}

/// A picture that shows the model from one side.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reference {
    pub side: Side,
    pub picture: ImageId,
    /// In meters; the width follows from the picture.
    pub height: f32,
    /// Middle of the picture, to the right and up.
    pub center: Vec2,
    pub opacity: f32,
    /// Covers the model instead of being covered by it.
    #[serde(default)]
    pub in_front: bool,
    /// Cannot be dragged.
    #[serde(default)]
    pub locked: bool,
}

impl Reference {
    pub fn middle(&self) -> Vec3 {
        let [right, up] = self.side.axes();
        right * self.center.x + up * self.center.y
    }

    fn limit(&mut self) -> bool {
        self.height = self.height.clamp(0.01, LARGEST);
        self.opacity = self.opacity.clamp(0.0, 1.0);
        self.center = self.center.clamp(Vec2::splat(-LARGEST), Vec2::splat(LARGEST));
        self.height.is_finite() && self.opacity.is_finite() && self.center.is_finite()
    }
}

impl Document {
    pub fn references(&self) -> &[Reference] {
        &self.references
    }

    pub fn reference(&self, side: Side) -> Option<&Reference> {
        self.references.iter().find(|r| r.side == side)
    }

    /// Width and height in meters.
    pub fn reference_size(&self, reference: &Reference) -> Vec2 {
        let [width, height] = self.image(reference.picture).map_or([1, 1], |p| p.image.size());
        Vec2::new(reference.height * width as f32 / height.max(1) as f32, reference.height)
    }

    /// Shows another picture on one side. The first one there fits to those of the other sides.
    pub fn add_reference(&mut self, side: Side, name: &str, image: Image) -> Result<(), String> {
        if image.pixels().is_empty() {
            return Err("the picture is empty".into());
        }
        let ratio = image.height as f32 / image.width as f32;
        let picture = self.add_image(name, image.within(MAX_SIDE));
        if let Some(known) = self.references.iter_mut().find(|r| r.side == side) {
            known.picture = picture;
            return Ok(());
        }
        let upright = |r: &&Reference| r.side != Side::Top;
        let height = match side {
            Side::Top => self.reference(Side::Front).map(|r| self.reference_size(r).x * ratio),
            _ => self.references.iter().find(upright).map(|r| r.height),
        };
        let height = height.unwrap_or(HEIGHT);
        // Seen from the side, the model stands on the lower edge.
        let center = Vec2::new(0.0, if side == Side::Top { 0.0 } else { height * 0.5 });
        let new = Reference { side, picture, height, center, opacity: 0.6, in_front: false, locked: false };
        self.set_reference(new)
    }

    /// Changes the picture of a side, or adds it.
    pub fn set_reference(&mut self, mut reference: Reference) -> Result<(), String> {
        if !reference.limit() {
            return Err("position, height and opacity must be finite".into());
        }
        if self.image(reference.picture).is_none() {
            return Err(format!("picture {} does not exist", reference.picture.0));
        }
        match self.references.iter_mut().find(|r| r.side == reference.side) {
            Some(known) => *known = reference,
            None => self.references.push(reference),
        }
        Ok(())
    }

    pub fn remove_reference(&mut self, side: Side) {
        self.references.retain(|r| r.side != side);
    }

    /// Repairs values after loading a file.
    pub(crate) fn validate_references(&mut self) {
        for reference in std::mem::take(&mut self.references) {
            // Whatever cannot be shown is left out.
            if self.reference(reference.side).is_none()
                && let Err(e) = self.set_reference(reference)
            {
                crate::log::write(format!("reference picture: {e}"));
            }
        }
    }
}
