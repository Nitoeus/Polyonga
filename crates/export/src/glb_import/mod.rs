//! Reads binary glTF 2.0: shapes with their colors and pictures, skeletons and clips.

mod channel;
mod clips;
mod file;
mod format;
mod material;
mod mesh;
mod notes;
mod quads;
mod skeleton;
mod tree;

use clips::Clips;
use file::{File, Result};
use glam::Mat4;
use material::Materials;
use mesh::Piece;
use notes::Notes;
use polyonga_core::geometry::rig::Weights;
use polyonga_core::{Document, Object, ObjectId, Transform};
use skeleton::Skeleton;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::Arc;
use tree::{Pose, Tree, split};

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
    let file = File::new(bytes)?;
    let tree = Tree::new(&file)?;
    let mut doc = Document::default();
    doc.name = name.to_owned();
    let mut reader = Reader {
        file: &file,
        doc,
        notes: Notes::default(),
        materials: Materials::default(),
        meshes: HashMap::new(),
        faces: 0,
    };
    let nodes = &file.parts.nodes;
    let shown = || tree.order.iter().copied().filter(|&n| tree.is_shown[n]);
    let skin_of = |n: usize| nodes[n].skin.filter(|_| nodes[n].mesh.is_some());
    let skeletons = Skeleton::find(&file, &tree, &shown().filter_map(skin_of).collect::<BTreeSet<_>>())?;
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
    reader.still(&tree, &is_still)?;
    for (skeleton, held) in skeletons.iter().zip(&held) {
        let skinned: Vec<usize> = shown().filter(|&n| skin_of(n).is_some_and(|s| skeleton.has(s))).collect();
        reader.model(&tree, skeleton, &skinned, held)?;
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

    /// Adds everything that no skeleton moves, in the same tree as in the file.
    fn still(&mut self, tree: &Tree, is_still: &[bool]) -> Result {
        let nodes = &self.file.parts.nodes;
        let roots =
            tree.order.iter().filter(|&&n| tree.parents[n].is_none() || !tree.is_shown[tree.parents[n].unwrap_or(n)]);
        // A scene can begin in the middle of the tree.
        let place = |n: usize| tree.parents[n].map_or(Mat4::IDENTITY, |p| tree.places[p]);
        let mut open: Vec<(usize, Option<ObjectId>, Mat4)> = roots.map(|&n| (n, None, place(n))).collect();
        open.reverse();
        while let Some((node, parent, above)) = open.pop() {
            if !is_still[node] || !tree.is_shown[node] {
                continue;
            }
            self.check_size()?;
            let Some((transform, change)) = split(above * Pose::of(&nodes[node]).matrix()) else {
                self.notes.add(notes::HIDDEN);
                continue;
            };
            let mesh = nodes[node].mesh.filter(|_| nodes[node].skin.is_none());
            let name = self.name(node, "group");
            let mut pieces = mesh.map_or(Ok(Vec::new()), |m| self.pieces(m))?;
            pieces.iter_mut().for_each(|p| p.transform(change));
            let mut pieces = pieces.into_iter();
            let id = match pieces.next() {
                Some(piece) => piece.add_to(&mut self.doc, &name, parent, transform)?,
                None => {
                    let mut group = Object::new(&name, None);
                    (group.parent, group.transform) = (parent, transform);
                    self.doc.add(group)?
                }
            };
            for (i, piece) in pieces.enumerate() {
                piece.add_to(&mut self.doc, &format!("{name}_{}", i + 2), Some(id), Transform::default())?;
            }
            open.extend(nodes[node].children.iter().rev().map(|&c| (c, Some(id), change)));
        }
        Ok(())
    }

    /// Adds a skeleton with its clips and everything that it moves.
    fn model(&mut self, tree: &Tree, skeleton: &Skeleton, skinned: &[usize], held: &[(usize, usize)]) -> Result {
        let mut parts: Vec<(String, Piece, Transform, Tie)> = Vec::new();
        for &node in skinned {
            let part = &self.file.parts.nodes[node];
            let (Some(mesh), Some(skin)) = (part.mesh, part.skin) else { continue };
            for mut piece in self.pieces(mesh)? {
                piece.transform(skeleton.change(skin));
                let weights = skeleton.weights(skin, &piece.bones)?;
                parts.push((self.name(node, "model"), piece, Transform::default(), Tie::Weights(weights)));
            }
        }
        for &(node, bone) in held {
            let joint = &skeleton.joints[bone];
            let place = joint.rest * tree.places[joint.node].inverse() * tree.places[node];
            let Some((transform, change)) = split(place).filter(|_| place.is_finite()) else { continue };
            for mut piece in self.pieces(self.file.parts.nodes[node].mesh.unwrap_or(usize::MAX))? {
                piece.transform(change);
                parts.push((self.name(node, "part"), piece, transform, Tie::Bone(bone)));
            }
        }
        if parts.is_empty() {
            return Ok(());
        }
        let mut rig = skeleton.rig(self.file)?;
        Clips { file: self.file, tree, skeleton }.add_to(&mut rig, &mut self.notes)?;
        let (pose, has_sizes) = skeleton.pose(&tree.places);
        self.notes.add_if(has_sizes, notes::SIZES);
        rig.set_pose(&pose);
        let place = Transform::from_matrix(skeleton.place);
        // A model of one part needs no group around it.
        let mut root = None;
        if parts.len() > 1 || matches!(parts[0].3, Tie::Bone(_)) {
            let mut group = Object::new(&skeleton.name, None);
            (group.transform, group.rig) = (place, Some(Arc::new(rig.clone())));
            root = Some(self.doc.add(group)?);
        }
        for (name, piece, transform, tie) in parts {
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
        let mesh = node.mesh.and_then(|m| self.file.parts.meshes.get(m)).map_or("", |m| m.name.trim());
        [node.name.trim(), mesh, usual].into_iter().find(|n| !n.is_empty()).unwrap_or_default().to_owned()
    }

    fn note_lost_movements(&mut self, skeletons: &[Skeleton]) {
        for target in self.file.parts.animations.iter().flat_map(|a| &a.channels).map(|c| &c.target) {
            let is_known = |node: usize| skeletons.iter().any(|s| s.chain.contains(&node));
            if target.path == "weights" {
                self.notes.add(notes::FORMS);
            } else if target.node.is_some_and(|n| !is_known(n)) {
                self.notes.add(notes::MOVEMENTS);
            }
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
