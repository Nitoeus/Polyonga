//! Shape keys: other forms of a mesh, such as a smile, that are mixed by values. Each one
//! remembers how far its points move away from the rest.

mod in_document;
mod mirror;
mod shaping;
mod sync;

pub(crate) use shaping::Shaped;
pub use shaping::{Shaping, morph_values};

use crate::object::Object;
use glam::Vec3;
use polyonga_geometry::{Mesh, Shape, SharedMesh};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::Arc;

type Result<T = ()> = std::result::Result<T, String>;

/// More than every list of expressions for faces has.
pub const MOST_KEYS: usize = 300;
/// Files of other programs go a little below 0 and above 1.
const MOST_VALUE: f32 = 10.0;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Morph {
    pub name: String,
    /// How much of it is shown: 0 is the rest, and 1 the whole form.
    #[serde(default, skip_serializing_if = "crate::object::is_zero")]
    pub value: f32,
    /// Way of every point of the mesh away from the rest.
    pub moves: Arc<Vec<Vec3>>,
}

/// Objects are compared often, and their keys mostly share the same list.
impl PartialEq for Morph {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value && self.name == other.name && self.same_moves(other)
    }
}

impl Morph {
    fn same_moves(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.moves, &other.moves) || self.moves == other.moves
    }

    /// Whether it does nothing yet.
    pub fn is_empty(&self) -> bool {
        self.moves.iter().all(|m| *m == Vec3::ZERO)
    }
}

/// The key that is edited. Meanwhile the mesh of the object has the form of this key, so that
/// every tool can change it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ActiveMorph {
    pub key: usize,
    /// The mesh at rest.
    rest: SharedMesh,
}

/// The shape keys of an object, which is always a mesh.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Morphs {
    keys: Vec<Morph>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    active: Option<ActiveMorph>,
}

impl Morphs {
    pub fn keys(&self) -> &[Morph] {
        &self.keys
    }

    pub fn find(&self, name: &str) -> Option<usize> {
        self.keys.iter().position(|k| k.name == name)
    }

    pub fn get(&self, name: &str) -> Option<&Morph> {
        self.keys.iter().find(|k| k.name == name)
    }

    fn require(&self, name: &str) -> Result<usize> {
        self.find(name).ok_or_else(|| "this shape key does not exist".into())
    }

    /// The key that is edited.
    pub fn active(&self) -> Option<usize> {
        self.active.as_ref().map(|a| a.key)
    }

    fn free_name(&self, name: &str) -> Result<String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("a shape key needs a name".into());
        }
        if self.find(name).is_some() {
            return Err("another shape key already has this name".into());
        }
        Ok(name.into())
    }

    /// Takes the movements for another mesh.
    pub(crate) fn replace_moves(&mut self, moves: &[Vec<Vec3>]) {
        self.keys.iter_mut().zip(moves).for_each(|(k, m)| k.moves = Arc::new(m.clone()));
    }

    pub(crate) fn size(&self) -> usize {
        self.keys.iter().map(|k| size_of_val(&k.moves[..]) + 64).sum()
    }

    /// Checks keys that come from files.
    fn is_sound(&self, mesh: &Mesh) -> bool {
        let count = mesh.positions.len();
        let mut names = HashSet::new();
        let is_key = |k: &Morph| {
            k.moves.len() == count
                && k.moves.iter().all(|m| m.is_finite())
                && k.value.is_finite()
                && !k.name.trim().is_empty()
        };
        let is_active = |a: &ActiveMorph| {
            a.key < self.keys.len() && a.rest.has_same_faces(mesh) && a.rest.positions.iter().all(|p| p.is_finite())
        };
        (1..=MOST_KEYS).contains(&self.keys.len())
            && self.keys.iter().all(|k| is_key(k) && names.insert(&k.name))
            && self.active.as_ref().is_none_or(is_active)
    }
}

/// Keeps values in a range that makes sense.
pub fn clean_value(value: f32) -> f32 {
    if value.is_finite() { value.clamp(-MOST_VALUE, MOST_VALUE) } else { 0.0 }
}

fn shifted(rest: &Mesh, moves: &[Vec3]) -> SharedMesh {
    let mut mesh = rest.clone();
    mesh.positions.iter_mut().zip(moves).for_each(|(p, m)| *p += *m);
    mesh.into()
}

impl Object {
    pub fn morphs(&self) -> &[Morph] {
        self.morphs.as_ref().map_or(&[], |m| m.keys())
    }

    /// Name of the shape key that is edited.
    pub fn active_morph(&self) -> Option<&str> {
        let morphs = self.morphs.as_ref()?;
        Some(&morphs.keys[morphs.active()?].name)
    }

    fn plain(&self) -> Option<&SharedMesh> {
        if let Some(Shape::Mesh(mesh)) = &self.shape { Some(mesh) } else { None }
    }

    /// The mesh at rest. While a shape key is edited, faces can be painted and edges marked on
    /// the form that is shown, which belongs to the rest as well.
    fn rest(&self) -> Option<SharedMesh> {
        let shown = self.plain();
        let Some(active) = self.morphs.as_ref().and_then(|m| m.active.as_ref()) else { return shown.cloned() };
        let mut rest = active.rest.clone();
        if let Some(shown) = shown.filter(|shown| shown.has_same_faces(&rest)) {
            if shown.faces != rest.faces {
                rest.faces.clone_from(&shown.faces);
            }
            if shown.sharp != rest.sharp {
                rest.sharp.clone_from(&shown.sharp);
            }
        }
        Some(rest)
    }

    /// Ends the editing of a shape key, which brings the mesh back to its rest.
    pub(crate) fn leave_morph(&mut self) {
        let rest = self.rest();
        let Some(morphs) = self.morphs.as_mut().filter(|m| m.active.is_some()) else { return };
        Arc::make_mut(morphs).active = None;
        self.shape = rest.map(Shape::Mesh);
    }

    /// Moves the origin of a mesh into its middle for good. Keys need points that stay where
    /// they are, and the middle moves along with every change.
    fn center_for_good(&mut self) {
        let Some(mut rest) = self.plain().and_then(|_| self.rest()) else { return };
        let active = self.morphs.as_ref().and_then(|m| m.active.clone());
        let middle = rest.bounds().center();
        rest.translate(-middle);
        let mut shown = rest.clone();
        if let (Some(morphs), Some(ActiveMorph { key, .. })) = (&mut self.morphs, active) {
            shown = shifted(&rest, &morphs.keys[key].moves);
            Arc::make_mut(morphs).active = Some(ActiveMorph { key, rest });
        }
        self.shape = Some(Shape::Mesh(shown));
        self.centered = false;
    }

    pub(crate) fn validate_morphs(&mut self) {
        let Some(morphs) = &self.morphs else { return };
        if self.plain().is_none_or(|mesh| !morphs.is_sound(mesh)) {
            self.leave_morph();
            self.morphs = None;
        } else if self.centered {
            self.center_for_good();
        }
    }
}
