//! Weights that were painted by hand. The surface they were painted on is remembered, so
//! that they stay in their place when the shape changes.

use super::{BoneId, Rig};
use crate::pack::{Packer, Unpacker, plain};
use polyonga_geometry::Mesh;
use polyonga_geometry::rig::{Influences, MAX_BONES, Weights, carry};
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug)]
pub struct HandWeights {
    /// Shared by all strokes on the same surface.
    surface: Arc<Mesh>,
    /// By the numbers of the bones instead of their places in the skeleton.
    shares: Weights,
}

impl PartialEq for HandWeights {
    fn eq(&self, other: &Self) -> bool {
        // Most copies share the same memory.
        std::ptr::eq(self, other) || self.shares == other.shares && self.surface == other.surface
    }
}

impl HandWeights {
    pub(super) fn new(mesh: &Mesh, weights: &Weights, rig: &Rig, before: Option<&Self>) -> Self {
        let known = before.map(|b| &b.surface);
        let known = known.filter(|s| s.positions == mesh.positions && s.has_same_faces(mesh));
        let id = |bone: u16| rig.bones[usize::from(bone)].id;
        let shares = weights.0.iter().map(|w| w.map(|(bone, share)| (id(bone), share)));
        Self { surface: known.cloned().unwrap_or_else(|| Arc::new(plain(mesh))), shares: Weights(shares.collect()) }
    }

    /// Weights of a mesh by the places of the bones in the skeleton.
    pub(super) fn on(&self, mesh: &Mesh, rig: &Rig) -> Weights {
        let places: HashMap<BoneId, u16> = rig.bones.iter().enumerate().map(|(i, b)| (b.id, i as u16)).collect();
        let shares = self.shares.0.iter().map(|w| with_bones(w, |id| places.get(&id).copied().unwrap_or(0)));
        let weights = Weights(shares.collect());
        if self.surface.has_same_faces(mesh) { weights } else { carry(&self.surface, &weights, mesh) }
    }

    /// Gives the shares of removed bones to others. `None` when none of them had any.
    pub(super) fn without(&self, heirs: &HashMap<BoneId, BoneId>) -> Option<Self> {
        let is_gone = |s: &(BoneId, f32)| s.1 > 0.0 && heirs.contains_key(&s.0);
        if !self.shares.0.iter().flatten().any(is_gone) {
            return None;
        }
        let shares = self.shares.0.iter().map(|w| with_bones(w, |id| heirs.get(&id).copied().unwrap_or(id)));
        Some(Self { surface: self.surface.clone(), shares: Weights(shares.collect()) })
    }

    /// Memory that a step of the history needs for it.
    pub(crate) fn size(&self) -> usize {
        self.shares.0.len() * size_of::<Influences>()
    }
}

/// Replaces the bones of a point. Those that become the same one are added up.
fn with_bones(shares: &Influences, bone: impl Fn(u16) -> u16) -> Influences {
    let mut out = [(0, 0.0); MAX_BONES];
    let mut count = 0;
    for &(old, share) in shares.iter().filter(|s| s.1 > 0.0) {
        let new = bone(old);
        match out[..count].iter_mut().find(|s| s.0 == new) {
            Some(known) => known.1 += share,
            None => {
                out[count] = (new, share);
                count += 1;
            }
        }
    }
    out
}

impl Serialize for HandWeights {
    fn serialize<S: Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        let mut pack = Packer::default();
        pack.add_mesh(&self.surface);
        for shares in &self.shares.0 {
            let used = shares.iter().filter(|s| s.1 > 0.0);
            pack.add(used.clone().count() as u32);
            used.for_each(|&(bone, share)| {
                pack.add(u32::from(bone));
                pack.add_float(share);
            });
        }
        pack.write(out)
    }
}

impl<'de> Deserialize<'de> for HandWeights {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        read(Unpacker::read(from)?).ok_or_else(|| D::Error::custom("painted weights are not complete"))
    }
}

fn read(mut pack: Unpacker) -> Option<HandWeights> {
    let surface = pack.mesh()?;
    let one = |pack: &mut Unpacker| {
        let mut shares = [(0, 0.0); MAX_BONES];
        let count = pack.count().filter(|c| (1..=MAX_BONES).contains(c))?;
        for slot in &mut shares[..count] {
            *slot = (u16::try_from(pack.next()?).ok()?, pack.float()?);
        }
        let sum: f32 = shares.iter().map(|s| s.1).sum();
        // Also false for numbers that are not finite.
        let is_fine = (sum - 1.0).abs() < 1e-3 && shares.iter().all(|s| s.1 >= 0.0);
        is_fine.then_some(shares)
    };
    let shares = pack.list(surface.positions.len(), one)?;
    Some(HandWeights { surface: Arc::new(surface), shares: Weights(shares) })
}
