//! Reads binary FBX: shapes with their colors and pictures, skeletons, shape keys and clips.
//! Everything is brought into the form of a GLB file, whose reader does the rest.

mod bones;
mod clips;
mod curve;
mod layers;
mod material;
mod mesh;
mod morph;
mod morph_clips;
mod movements;
mod parts;
mod place;
mod record;
mod scene;
mod skin;
#[cfg(test)]
mod tests;
mod twins;

use crate::glb_import::file::File;
use crate::glb_import::format::{Node, Scene as SceneList};
use crate::glb_import::notes::Notes;
use crate::glb_import::{Imported, build};
use crate::obj_import::MAX_FACES;
use clips::Measured;
use glam::{DMat4, DQuat};
use material::Materials;
use mesh::Shapes;
use morph::Channels;
use morph_clips::FormClip;
use parts::Parts;
use place::{Joint, Spot, axes};
use scene::{Object, ROOT, Scene};
use std::collections::HashMap;
use std::path::Path;

type Result<T = ()> = std::result::Result<T, String>;

fn damaged(what: &str) -> String {
    format!("the FBX file is damaged: {what}")
}

pub fn load(path: &Path) -> Result<Imported> {
    let bytes = std::fs::read(path).map_err(|e| format!("could not read {}: {e}", path.display()))?;
    read(&bytes, &path.file_stem().unwrap_or_default().to_string_lossy(), path.parent())
}

/// Reads a file. Pictures that are not in it are looked for in the folder.
pub fn read(bytes: &[u8], name: &str, folder: Option<&Path>) -> Result<Imported> {
    let Collected { file, notes, clips } = collect(bytes, name, folder)?;
    // The other reader does not know where its file comes from.
    let renamed = |e: String| e.strip_prefix("the GLB file is damaged: ").map(damaged).unwrap_or(e);
    let mut model = build(&file, name, notes).map_err(renamed)?;
    morph_clips::finish(&mut model, &clips)?;
    Ok(model)
}

/// What a file has, in the form of a GLB file.
struct Collected {
    file: File,
    notes: Notes,
    clips: Vec<FormClip>,
}

fn collect(bytes: &[u8], name: &str, folder: Option<&Path>) -> Result<Collected> {
    let root = record::read(bytes)?;
    let scene = Scene::new(&root)?;
    let mut reader = Reader {
        scene: &scene,
        parts: Parts::default(),
        notes: Notes::default(),
        models: Vec::new(),
        node_of: HashMap::new(),
        axes: axes(&scene.settings),
        folder,
        name,
        materials: Materials::default(),
        shapes: Shapes::default(),
        binds: HashMap::new(),
        channels: Channels::default(),
        measured: Measured::default(),
        clips: Vec::new(),
        size: 0,
        faces: 0,
    };
    reader.models()?;
    reader.find_binds();
    reader.find_channels()?;
    for node in 0..reader.models.len() {
        reader.shape(node)?;
    }
    reader.show_hidden();
    reader.loose_bones();
    reader.clips();
    Ok(Collected { file: reader.parts.finish(), notes: reader.notes, clips: reader.clips })
}

/// An object that stands somewhere. Its place in the list is that of its node.
struct Model<'a> {
    object: Object<'a>,
    joint: Joint,
    parent: Option<usize>,
    /// How much larger numbers inside of the parent and inside of this object become. Files
    /// often count in centimeters and scale the objects, which nobody wants to see here.
    above: f64,
    inside: f64,
}

struct Reader<'a> {
    scene: &'a Scene<'a>,
    parts: Parts,
    notes: Notes,
    models: Vec<Model<'a>>,
    node_of: HashMap<i64, usize>,
    axes: DQuat,
    folder: Option<&'a Path>,
    /// Name of the file.
    name: &'a str,
    materials: Materials<'a>,
    shapes: Shapes,
    /// Places of the bones in the world when surfaces were tied to them.
    binds: HashMap<usize, DMat4>,
    channels: Channels<'a>,
    measured: Measured,
    /// Names and shape keys of the clips, which get them at the end.
    clips: Vec<FormClip>,
    /// Points, corners and weights of all surfaces that were made.
    size: usize,
    faces: usize,
}

/// Many times more than a model with the most faces needs.
const MOST_NUMBERS: usize = MAX_FACES * 32;

/// Part of a size that only changes the unit, such as 100 for centimeters.
fn unit_in(size: glam::DVec3) -> f64 {
    let size = size.abs();
    let power = size.element_product().log10() / 3.0;
    let is_even = (size - size.x).abs().max_element() < size.x * 1e-4;
    let is_exact = is_even && (power - power.round()).abs() < 1e-4;
    // Nobody makes things a hundred times larger by hand, so that much is a unit as well.
    let is_unit = power.is_finite() && (is_exact || power.round().abs() >= 2.0);
    if is_unit { 10_f64.powi(power.round() as i32) } else { 1.0 }
}
impl<'a> Reader<'a> {
    /// Finds all objects with their places.
    fn models(&mut self) -> Result {
        let scene = self.scene;
        let models = || scene.order.iter().map(|id| scene.objects[id]).filter(|o| o.kind == "Model");
        self.node_of = models().enumerate().map(|(i, m)| (m.id, i)).collect();
        for object in models() {
            // Cameras can also be tied to what they look at, which is a setting of theirs.
            let mut above = scene.links_above(object.id).iter().filter(|l| l.setting.is_empty());
            let parent = above.find_map(|l| self.node_of.get(&l.id).copied());
            self.models.push(Model { object, joint: Joint::new(&object), parent, above: 1.0, inside: 1.0 });
        }
        for node in 0..self.models.len() {
            let above = self.models[node].parent.map(|p| self.models[p].joint.size);
            self.models[node].joint.undo(above);
        }
        let mut children = vec![Vec::new(); self.models.len()];
        let mut roots = Vec::new();
        // The connections tell the order that people see.
        let ids = std::iter::once(ROOT).chain(scene.order.iter().copied());
        let mut is_listed = vec![false; self.models.len()];
        for link in ids.flat_map(|id| scene.links_below(id).iter().map(move |l| (id, l.id))) {
            let Some(&node) = self.node_of.get(&link.1) else { continue };
            let parent = self.models[node].parent;
            if parent == self.node_of.get(&link.0).copied() && !std::mem::replace(&mut is_listed[node], true) {
                parent.map_or(&mut roots, |p| &mut children[p]).push(node);
            }
        }
        roots.extend((0..self.models.len()).filter(|&n| !is_listed[n] && self.models[n].parent.is_none()));
        let unit = scene.settings.number("UnitScaleFactor").filter(|u| *u > 0.0).unwrap_or(1.0) / 100.0;
        let mut open: Vec<(usize, f64)> = roots.iter().map(|&r| (r, unit)).collect();
        while let Some((node, above)) = open.pop() {
            let model = &mut self.models[node];
            (model.above, model.inside) = (above, above * unit_in(model.joint.rest().size));
            open.extend(children[node].iter().map(|&c| (c, self.models[node].inside)));
        }
        for (node, children) in children.into_iter().enumerate() {
            let model = &self.models[node];
            let spot = self.spot(node, model.joint.rest());
            let part = Node {
                name: model.object.name().to_owned(),
                children,
                translation: Some(spot.shift.as_vec3().to_array()),
                rotation: Some(spot.turn.as_quat().to_array()),
                scale: Some(spot.size.as_vec3().to_array()),
                ..Node::default()
            };
            self.parts.gltf.nodes.push(part);
        }
        self.parts.gltf.scenes = vec![SceneList { nodes: roots }];
        Ok(())
    }

    /// Small files can use the same large lists many times.
    fn count(&mut self, more: usize) -> Result {
        self.size = self.size.saturating_add(more);
        if self.size > MOST_NUMBERS { Err("the model is too large".into()) } else { Ok(()) }
    }

    /// A place from the file in meters and with our axes.
    fn spot(&self, node: usize, spot: Spot) -> Spot {
        let model = &self.models[node];
        let turn = if model.parent.is_none() { self.axes } else { DQuat::IDENTITY };
        Spot {
            shift: turn * (spot.shift * model.above),
            turn: turn * spot.turn,
            size: spot.size * (model.above / model.inside),
        }
    }

    /// The object and those above it, from the bottom to the top.
    fn line(&self, node: usize) -> impl Iterator<Item = usize> {
        // A ring would never end; the reader of GLB files reports it.
        std::iter::successors(Some(node), |&n| self.models[n].parent).take(self.models.len())
    }
}
