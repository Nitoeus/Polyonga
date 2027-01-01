//! What the layers of a clip do to the place, the rotation or the size of an object.

use super::curve::Curve;
use super::place::Joint;
use super::scene::Object;
use glam::{DQuat, DVec3};
use std::rc::Rc;

/// How a layer changes what the ones below it say.
#[derive(Clone, Copy)]
pub enum Mode {
    /// Takes the place of them, or a share of it.
    Replace(f64),
    /// Adds a share of its values. Rotations follow each other then, or angles are added.
    Add { share: f64, is_by_angle: bool },
}

impl Mode {
    /// `level` is 0 for the first layer. That one says that it adds as well, but there is
    /// nothing below it.
    pub fn of(layer: &Object, level: usize) -> Self {
        let share = (layer.number("Weight").unwrap_or(100.0) / 100.0).clamp(0.0, 1.0);
        match layer.whole("BlendMode").unwrap_or(0) {
            _ if level == 0 => Self::Replace(1.0),
            0 => Self::Add { share, is_by_angle: layer.whole("RotationAccumulationMode") == Some(1) },
            1 => Self::Replace(1.0),
            _ => Self::Replace(share),
        }
    }
}

/// Three numbers of one layer.
pub struct Values {
    pub curves: [Option<Rc<Curve>>; 3],
    /// Values without a curve, when the file has them.
    pub usual: [Option<f64>; 3],
    pub mode: Mode,
}

impl Values {
    fn at(&self, i: usize, seconds: f64) -> Option<f64> {
        self.curves[i].as_ref().map(|curve| curve.at(seconds)).or(self.usual[i])
    }
}

/// Three numbers that change with the time, by their layers from the bottom to the top.
#[derive(Default)]
pub struct Track(pub Vec<Values>);

impl Track {
    pub fn curves(&self) -> impl Iterator<Item = &Curve> {
        self.0.iter().flat_map(|v| v.curves.iter().flatten()).map(|c| &**c)
    }

    /// Whether the first number always is the one at rest.
    pub fn stays(&self, rest: f64, error: f64) -> bool {
        self.0.iter().all(|layer| {
            let wanted = if matches!(layer.mode, Mode::Replace(_)) { rest } else { 0.0 };
            match &layer.curves[0] {
                Some(curve) => curve.stays(wanted, error),
                None => layer.usual[0].is_none_or(|own| (own - wanted).abs() < error),
            }
        })
    }

    pub fn shift(&self, seconds: f64, rest: DVec3) -> DVec3 {
        self.each(seconds, rest, |now, own, share| now + own.unwrap_or(0.0) * share)
    }

    /// Sizes are multiplied, so 1 changes nothing.
    pub fn size(&self, seconds: f64, rest: DVec3) -> DVec3 {
        self.each(seconds, rest, |now, own, share| now * (1.0 + (own.unwrap_or(1.0) - 1.0) * share))
    }

    fn each(&self, seconds: f64, rest: DVec3, add: impl Fn(f64, Option<f64>, f64) -> f64) -> DVec3 {
        DVec3::from_array(std::array::from_fn(|i| {
            self.0.iter().fold(rest[i], |now, layer| match (layer.mode, layer.at(i, seconds)) {
                (Mode::Replace(share), own) => now + (own.unwrap_or(now) - now) * share,
                (Mode::Add { share, .. }, own) => add(now, own, share),
            })
        }))
    }

    /// The rotation that people see, without the ones before and after it.
    pub fn turn(&self, seconds: f64, joint: &Joint) -> DQuat {
        let (mut angles, mut more) = (joint.turn, DQuat::IDENTITY);
        for layer in &self.0 {
            let own: [Option<f64>; 3] = std::array::from_fn(|i| layer.at(i, seconds));
            let change = || DVec3::from_array(own.map(Option::unwrap_or_default));
            match layer.mode {
                Mode::Replace(share) => {
                    let wanted = DVec3::from_array(std::array::from_fn(|i| own[i].unwrap_or(angles[i])));
                    angles = angles.lerp(wanted, share);
                    if own.iter().any(Option::is_some) {
                        more = more.slerp(DQuat::IDENTITY, share);
                    }
                }
                Mode::Add { share, is_by_angle: true } => angles += change() * share,
                Mode::Add { share, .. } => more *= DQuat::IDENTITY.slerp(joint.turned(change()), share),
            }
        }
        joint.turned(angles) * more
    }
}
