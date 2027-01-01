//! Copies how an object looks to others: colors, edges and, if wanted, modifiers.

use crate::document::Document;
use crate::object::{Object, ObjectId, ObjectModifier};
use crate::palette::Swatch;
use polyonga_geometry::{DIRECT_SWATCH, Modifier, Shape};
use std::collections::BTreeMap;

/// The look of an object, which also fits to objects of other projects.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// Colors of the slots.
    colors: Vec<Swatch>,
    smooth: f32,
    modifiers: Vec<Modifier>,
}

impl Look {
    pub fn has_modifiers(&self) -> bool {
        !self.modifiers.is_empty()
    }
}

/// How many color slots an object has.
fn slots(object: &Object) -> usize {
    match &object.shape {
        Some(Shape::Mesh(mesh)) => {
            let slots = mesh.faces.iter().filter(|f| f.slot & DIRECT_SWATCH == 0).map(|f| usize::from(f.slot) + 1);
            slots.max().unwrap_or(1)
        }
        Some(shape) => shape.slots().len().max(1),
        None => 1,
    }
}

/// Colors that can be seen. One color stands for faces that were painted one by one: the one
/// that most of them have.
fn colors(object: &Object) -> Vec<u16> {
    if let Some(Shape::Mesh(mesh)) = &object.shape
        && mesh.faces.iter().any(|f| f.slot & DIRECT_SWATCH != 0)
    {
        let mut counts: BTreeMap<u16, usize> = BTreeMap::new();
        mesh.faces.iter().for_each(|f| *counts.entry(object.swatch(f.slot)).or_default() += 1);
        return counts.into_iter().max_by_key(|(_, count)| *count).map(|(swatch, _)| swatch).into_iter().collect();
    }
    (0..slots(object)).map(|slot| object.swatch(slot as u16)).collect()
}

impl Document {
    pub fn look(&self, id: ObjectId) -> Result<Look, String> {
        let object = self.require(id)?;
        if object.is_group() {
            return Err("select one shape first".into());
        }
        let modifiers = object.modifiers.iter().filter_map(|m| match m {
            ObjectModifier::Geometry(modifier) => Some(modifier.clone()),
            // The other shape of a cut belongs to this object alone.
            ObjectModifier::Boolean(_) => None,
        });
        Ok(Look {
            colors: colors(object).into_iter().map(|c| self.palette.get(c).clone()).collect(),
            smooth: object.smooth,
            modifiers: modifiers.collect(),
        })
    }

    /// Gives shapes the look of another one. Without `with_modifiers` they keep their own.
    pub fn set_look(&mut self, ids: &[ObjectId], look: &Look, with_modifiers: bool) -> Result<(), String> {
        let colors = look.colors.iter().map(|c| self.palette.adopt(c)).collect::<Result<Vec<_>, _>>()?;
        for &id in ids {
            let object = self.get_mut(id)?;
            object.recolor(colors.clone());
            let count = slots(object);
            object.colors.truncate(count);
            object.smooth = look.smooth;
            if with_modifiers {
                let cuts: Vec<_> = object.modifiers.drain(..).filter(|m| m.operand().is_some()).collect();
                let new = look.modifiers.iter().cloned().map(ObjectModifier::Geometry);
                object.modifiers = new.chain(cuts).collect();
            }
        }
        Ok(())
    }
}
