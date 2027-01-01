//! Reads binary glTF 2.0: shapes with their colors and pictures, skeletons and clips.

mod acting;
mod channel;
mod clips;
pub(crate) mod file;
pub(crate) mod format;
mod material;
mod mesh;
mod morph;
pub(crate) mod names;
pub(crate) mod notes;
mod polygon;
mod quads;
mod skeleton;
mod still;
mod tree;

use acting::Actor;
use clips::{Clips, Measured};
use file::{File, Result};
use material::Materials;
use mesh::Piece;
use morph::Amount;
use names::short;
use notes::Notes;
use polygon::Cutter;
use polyonga_core::geometry::rig::Weights;
use polyonga_core::{Document, Object, Transform};
use skeleton::Skeleton;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use tree::{Tree, split};

/// More parts than this could not be edited any more.
const MAX_OBJECTS: usize = 5000;

/// A model from a file.
#[derive(Debug)]
pub struct Imported {
    pub doc: Document,
    /// What the project cannot keep, in plain words.
    pub notes: Vec<&'static str>,
}

pub fn load(path: &Path) -> Result<Imported> {
    let bytes = std::fs::read(path).map_err(|e| format!("could not read {}: {e}", path.display()))?;
    read(&bytes, &path.file_stem().unwrap_or_default().to_string_lossy())
}

pub fn read(bytes: &[u8], name: &str) -> Result<Imported> {
    build(&File::new(bytes)?, name, Notes::default())
}

/// Makes a project of a file that was opened, also of one that another reader has put together.
pub(crate) fn build(file: &File, name: &str, notes: Notes) -> Result<Imported> {
    let tree = Tree::new(file)?;
    let mut doc = Document::default();
    doc.name = name.to_owned();
    let mut reader = Reader {
        file,
        doc,
        notes,
        materials: Materials::default(),
        meshes: HashMap::new(),
        faces: 0,
        amount: Amount::default(),
        cutter: Cutter::default(),
        measured: Measured::default(),
    };
    let nodes = &file.parts.nodes;
    let shown = || tree.order.iter().copied().filter(|&n| tree.is_shown[n]);
    let skin_of = |n: usize| nodes[n].skin.filter(|_| nodes[n].mesh.is_some());
    let skeletons = Skeleton::find(file, &tree, &shown().filter_map(skin_of).collect::<BTreeSet<_>>())?;
    let mut bone_of: Vec<Option<(usize, usize)>> = vec![None; nodes.len()];
    for (s, skeleton) in skeletons.iter().enumerate() {
        skeleton.joints.iter().enumerate().for_each(|(b, joint)| bone_of[joint.node] = Some((s, b)));
    }
    // Nodes with a shape that stands on its own, here or further below.
    let mut is_still = vec![false; nodes.len()];
    let mut held: Vec<Vec<(usize, usize)>> = vec![Vec::new(); skeletons.len()];
    for node in shown() {
        bone_of[node] = bone_of[node].or_else(|| bone_of[tree.parents[node]?]);
        if nodes[node].mesh.is_none() || nodes[node].skin.is_some() {
            continue;
        }
        match bone_of[node] {
            Some((skeleton, bone)) => held[skeleton].push((node, bone)),
            None => {
                for above in tree.line(node) {
                    // The rest of the way up is known.
                    if std::mem::replace(&mut is_still[above], true) {
                        break;
                    }
                }
            }
        }
    }
    let placed = reader.still(&tree, &is_still)?;
    reader.act(&tree, placed)?;
    let owner: HashMap<usize, usize> =
        skeletons.iter().enumerate().flat_map(|(i, s)| s.skins().map(move |skin| (skin, i))).collect();
    let mut skinned: Vec<Vec<usize>> = vec![Vec::new(); skeletons.len()];
    for node in shown() {
        if let Some(&skeleton) = skin_of(node).and_then(|skin| owner.get(&skin)) {
            skinned[skeleton].push(node);
        }
    }
    for ((skeleton, held), skinned) in skeletons.iter().zip(&held).zip(&skinned) {
        reader.model(&tree, skeleton, skinned, held)?;
    }
    reader.note_lost_movements(&skeletons);
    let Reader { mut doc, notes, .. } = reader;
    drop_empty_groups(&mut doc)?;
    if doc.is_empty() {
        return Err("the file has no faces".into());
    }
    doc.validate()?;
    Ok(Imported { doc, notes: notes.list() })
}

struct Reader<'a> {
    file: &'a File,
    doc: Document,
    notes: Notes,
    materials: Materials,
    /// Shapes that were read before, with the number of their faces in the file.
    meshes: HashMap<usize, (usize, Vec<Piece>)>,
    faces: usize,
    amount: Amount,
    cutter: Cutter,
    measured: Measured,
}

/// A part of a model with a skeleton.
struct Part {
    node: usize,
    name: String,
    piece: Piece,
    transform: Transform,
    tie: Tie,
}

/// What moves a part of a model with a skeleton.
enum Tie {
    Weights(Weights),
    Bone(usize),
}

impl Reader<'_> {
    fn check_size(&self) -> Result {
        let is_large = self.doc.objects().len() > MAX_OBJECTS;
        if is_large { Err(format!("the model has more than {MAX_OBJECTS} parts")) } else { Ok(()) }
    }

    /// Adds a skeleton with its clips and everything that it moves.
    fn model(&mut self, tree: &Tree, skeleton: &Skeleton, skinned: &[usize], held: &[(usize, usize)]) -> Result {
        let (mut parts, mut actors) = (Vec::new(), Vec::new());
        for &node in skinned {
            let Some(skin) = self.file.parts.nodes[node].skin else { continue };
            let pieces = self.shaped(node)?;
            actors.extend(Actor::new(node, &pieces));
            for mut piece in pieces {
                piece.transform(skeleton.change(skin));
                let weights = skeleton.weights(skin, &piece.bones)?;
                let (name, transform) = (self.name(node, "model"), Transform::default());
                parts.push(Part { node, name, piece, transform, tie: Tie::Weights(weights) });
            }
        }
        for &(node, bone) in held {
            let joint = &skeleton.joints[bone];
            let place = joint.rest * tree.places[joint.node].inverse() * tree.places[node];
            let Some((transform, change)) = split(place).filter(|_| place.is_finite()) else { continue };
            let pieces = self.shaped(node)?;
            actors.extend(Actor::new(node, &pieces));
            for mut piece in pieces {
                piece.transform(change);
                parts.push(Part { node, name: self.name(node, "part"), piece, transform, tie: Tie::Bone(bone) });
            }
        }
        if parts.is_empty() {
            return Ok(());
        }
        let mut rig = skeleton.rig(self.file)?;
        let clips = Clips { file: self.file, tree, skeleton };
        clips.add_to(&mut rig, &mut actors, &mut self.measured, &mut self.notes)?;
        for part in &mut parts {
            if let Some(actor) = actors.iter().find(|a| a.node == part.node) {
                actor.rename(&mut part.piece.forms);
            }
        }
        let (pose, has_sizes) = skeleton.pose(|node| tree.places[node]);
        self.notes.add_if(has_sizes, notes::SIZES);
        rig.set_pose(&pose);
        let place = Transform::from_matrix(skeleton.place);
        // A model of one part needs no group around it.
        let mut root = None;
        if parts.len() > 1 || matches!(parts[0].tie, Tie::Bone(_)) {
            let mut group = Object::new(&skeleton.name, None);
            (group.transform, group.rig) = (place, Some(Arc::new(rig.clone())));
            root = Some(self.doc.add(group)?);
        }
        for Part { name, piece, transform, tie, .. } in parts {
            self.check_size()?;
            let id = piece.add_to(&mut self.doc, &name, root, if root.is_some() { transform } else { place })?;
            if root.is_none() {
                self.doc.get_mut(id)?.rig = Some(Arc::new(rig.clone()));
            }
            match tie {
                Tie::Weights(weights) => self.doc.set_weights(id, &weights)?,
                Tie::Bone(bone) => self.doc.follow(&[id], Some(rig.bones()[bone].id))?,
            }
        }
        Ok(())
    }

    fn name(&self, node: usize, usual: &str) -> String {
        let node = &self.file.parts.nodes[node];
        let mesh = node.mesh.and_then(|m| self.file.parts.meshes.get(m)).map_or("", |m| short(&m.name));
        [short(&node.name), mesh, usual].into_iter().find(|n| !n.is_empty()).unwrap_or_default().to_owned()
    }

    fn note_lost_movements(&mut self, skeletons: &[Skeleton]) {
        let known: HashSet<usize> = skeletons.iter().flat_map(|s| s.chain.iter().copied()).collect();
        for target in self.file.parts.animations.iter().flat_map(|a| &a.channels).map(|c| &c.target) {
            // Those of shape keys were all read.
            let is_lost = target.path != "weights" && target.node.is_some_and(|n| !known.contains(&n));
            self.notes.add_if(is_lost, notes::MOVEMENTS);
        }
    }
}

/// Groups whose shapes were all left out.
fn drop_empty_groups(doc: &mut Document) -> Result {
    let mut full = BTreeSet::new();
    let mut empty = Vec::new();
    // Children come after their parents.
    for object in doc.objects().iter().rev() {
        if object.is_group() && !full.contains(&object.id) {
            empty.push(object.id);
        } else {
            full.extend(object.parent);
        }
    }
    doc.delete(&doc.top_level(&empty))
}
