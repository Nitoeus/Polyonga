//! Keeps shape keys in step with everything that changes the mesh of their object.

use super::{Morph, Morphs};
use crate::document::Document;
use crate::object::Object;
use glam::Vec3;
use polyonga_geometry::SharedMesh;
use polyonga_geometry::follow::follow;
use std::sync::Arc;

impl Document {
    /// Called after every edit. What moved points while a key is edited belongs to this key, and
    /// new points take the movements of the surface around them.
    pub(crate) fn sync_morphs(&mut self, before: &Document) {
        for object in &mut self.objects {
            if object.centered && object.morphs.is_some() {
                Arc::make_mut(object).center_for_good();
            }
            let Some(morphs) = object.morphs.clone() else { continue };
            let old = before.get(object.id);
            if old.is_some_and(|old| Arc::ptr_eq(old, object)) {
                continue;
            }
            match synced(object, &morphs, old) {
                Some(Some(next)) => Arc::make_mut(object).morphs = Some(Arc::new(next)),
                Some(None) => {}
                None => Arc::make_mut(object).morphs = None,
            }
        }
    }
}

/// The keys for the mesh of an object now. `None` when they are lost, and `Some(None)` when they
/// can stay as they are.
fn synced(object: &Object, morphs: &Arc<Morphs>, old: Option<&Arc<Object>>) -> Option<Option<Morphs>> {
    let mesh = object.plain().filter(|_| !object.centered)?;
    let count = mesh.positions.len();
    let fits = morphs.keys.iter().all(|k| k.moves.len() == count)
        && morphs.active.as_ref().is_none_or(|a| a.rest.has_same_faces(mesh));
    let was = old.and_then(|o| Some((o.plain()?, o.morphs.as_ref()?)));
    let Some((shown, old_morphs)) = was else { return fits.then_some(None) };
    if fits && !Arc::ptr_eq(old_morphs, morphs) && *old_morphs != *morphs {
        // The edit took care of them itself.
        return Some(None);
    }
    if shown.is_same(mesh) {
        return fits.then_some(None);
    }
    if fits && shown.has_same_faces(mesh) {
        let Some(active) = &morphs.active else { return Some(None) };
        let key = &morphs.keys[active.key];
        let pairs = mesh.positions.iter().zip(&active.rest.positions);
        let next: Vec<Vec3> = pairs.zip(key.moves.iter()).map(|((p, rest), old)| kept(*p - *rest, *old)).collect();
        if next == **key.moves {
            return Some(None);
        }
        let mut out = Morphs::clone(morphs);
        out.keys[active.key].moves = Arc::new(next);
        return Some(Some(out));
    }
    // Faces were added or removed.
    let lists: Vec<&[Vec3]> = old_morphs.keys.iter().map(|k| &k.moves[..]).collect();
    let moved = follow(shown, &lists, mesh);
    let key = |(old, moves): (&Morph, Vec<Vec3>)| Morph { moves: Arc::new(moves), ..old.clone() };
    let keys: Vec<Morph> = old_morphs.keys.iter().zip(moved).map(key).collect();
    let active = old_morphs.active.as_ref().map(|active| {
        let mut rest = SharedMesh::clone(mesh);
        rest.positions.iter_mut().zip(keys[active.key].moves.iter()).for_each(|(p, m)| *p -= *m);
        super::ActiveMorph { key: active.key, rest }
    });
    Some(Some(Morphs { keys, active }))
}

/// Points that nobody touched keep their exact movement, which adding it to the rest rounds.
fn kept(new: Vec3, old: Vec3) -> Vec3 {
    let limit = 4.0 * f32::EPSILON * (1.0 + new.abs().max_element());
    if new.abs_diff_eq(old, limit) { old } else { new }
}
