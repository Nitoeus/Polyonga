//! Everything that no skeleton moves. Shapes whose shape keys are animated get one with a
//! single bone, because clips live there.

use super::acting::Actor;
use super::clips::Clips;
use super::file::Result;
use super::skeleton::Skeleton;
use super::tree::{Pose, Tree, split};
use super::{Reader, notes};
use glam::{Mat4, Quat, Vec3};
use polyonga_core::geometry::{Bounds, Shape};
use polyonga_core::{Bone, Document, Object, ObjectId, Rig, Transform};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Where the nodes went.
#[derive(Default)]
pub struct Placed {
    /// The first object of every node.
    objects: HashMap<usize, ObjectId>,
    /// Nodes with shape keys and all of their objects.
    actors: Vec<(Actor, Vec<ObjectId>)>,
}

impl Reader<'_> {
    /// Adds everything that no skeleton moves, in the same tree as in the file.
    pub(super) fn still(&mut self, tree: &Tree, is_still: &[bool]) -> Result<Placed> {
        let nodes = &self.file.parts.nodes;
        let roots =
            tree.order.iter().filter(|&&n| tree.parents[n].is_none() || !tree.is_shown[tree.parents[n].unwrap_or(n)]);
        // A scene can begin in the middle of the tree.
        let place = |n: usize| tree.parents[n].map_or(Mat4::IDENTITY, |p| tree.places[p]);
        let mut open: Vec<(usize, Option<ObjectId>, Mat4)> = roots.map(|&n| (n, None, place(n))).collect();
        open.reverse();
        let mut placed = Placed::default();
        while let Some((node, parent, above)) = open.pop() {
            if !is_still[node] || !tree.is_shown[node] {
                continue;
            }
            self.check_size()?;
            let Some((transform, change)) = split(above * Pose::of(&nodes[node]).matrix()) else {
                self.notes.add(notes::HIDDEN);
                continue;
            };
            let name = self.name(node, "group");
            let mut pieces = if nodes[node].skin.is_none() { self.shaped(node)? } else { Vec::new() };
            pieces.iter_mut().for_each(|p| p.transform(change));
            let actor = Actor::new(node, &pieces);
            let mut pieces = pieces.into_iter();
            let id = match pieces.next() {
                Some(piece) => piece.add_to(&mut self.doc, &name, parent, transform)?,
                None => {
                    let mut group = Object::new(&name, None);
                    (group.parent, group.transform) = (parent, transform);
                    self.doc.add(group)?
                }
            };
            let mut ids = vec![id];
            for (i, piece) in pieces.enumerate() {
                let name = format!("{name}_{}", i + 2);
                ids.push(piece.add_to(&mut self.doc, &name, Some(id), Transform::default())?);
            }
            placed.objects.insert(node, id);
            placed.actors.extend(actor.map(|actor| (actor, ids)));
            open.extend(nodes[node].children.iter().rev().map(|&c| (c, Some(id), change)));
        }
        Ok(placed)
    }

    /// Lets clips change the shape keys of shapes that no skeleton moves.
    pub(super) fn act(&mut self, tree: &Tree, placed: Placed) -> Result {
        let Placed { objects, mut actors } = placed;
        let channels = self.file.parts.animations.iter().flat_map(|a| &a.channels);
        let moved: HashSet<usize> =
            channels.filter(|c| c.target.path == "weights").filter_map(|c| c.target.node).collect();
        let moved: HashSet<usize> = actors.iter().map(|(a, _)| a.node).filter(|n| moved.contains(n)).collect();
        if moved.is_empty() {
            return Ok(());
        }
        let tops = self.tops(tree, &moved, &objects);
        // The one of these nodes that is above each node.
        let mut owner: Vec<Option<usize>> = vec![None; tree.order.len()];
        for &node in &tree.order {
            let own = tops.contains_key(&node).then_some(node);
            owner[node] = own.or_else(|| owner[tree.parents[node]?]);
        }
        let mut casts: HashMap<usize, (Vec<Actor>, Vec<Vec<ObjectId>>)> = HashMap::new();
        for (actor, ids) in actors.drain(..) {
            if let Some(top) = owner[actor.node] {
                let (actors, objects) = casts.entry(top).or_default();
                actors.push(actor);
                objects.push(ids);
            }
        }
        for top in tree.order.iter().filter(|n| tops.contains_key(n)) {
            let Some((mut actors, objects)) = casts.remove(top) else { continue };
            let before: Vec<Vec<String>> = actors.iter().map(names).collect();
            let mut rig = Rig::given(vec![bone(&self.doc, tops[top])?])?;
            let clips = Clips { file: self.file, tree, skeleton: &Skeleton::default() };
            clips.add_to(&mut rig, &mut actors, &mut self.measured, &mut self.notes)?;
            if rig.shapes().is_empty() {
                continue;
            }
            for ((actor, before), ids) in actors.iter().zip(&before).zip(&objects) {
                for (old, new) in before.iter().zip(names(actor)).filter(|(old, new)| *old != new) {
                    self.rename_key(ids, old, &new)?;
                }
            }
            self.doc.get_mut(tops[top])?.rig = Some(Arc::new(rig));
        }
        Ok(())
    }

    fn rename_key(&mut self, ids: &[ObjectId], old: &str, new: &str) -> Result {
        for &id in ids {
            if self.doc.require(id)?.morphs().iter().any(|k| k.name == old) {
                self.doc.rename_morph(id, old, new)?;
            }
        }
        Ok(())
    }

    /// The lowest objects that have all of these nodes below them, one for each tree.
    fn tops(
        &self,
        tree: &Tree,
        moved: &HashSet<usize>,
        objects: &HashMap<usize, ObjectId>,
    ) -> HashMap<usize, ObjectId> {
        let mut below = vec![0; tree.order.len()];
        for &node in tree.order.iter().rev() {
            below[node] += usize::from(moved.contains(&node));
            if let Some(parent) = tree.parents[node] {
                below[parent] += below[node];
            }
        }
        let children = |node: usize| self.file.parts.nodes[node].children.iter().copied();
        let mut open: Vec<usize> = (0..below.len()).filter(|&n| tree.parents[n].is_none()).collect();
        let mut out = HashMap::new();
        while let Some(mut top) = open.pop() {
            if below[top] == 0 {
                continue;
            }
            while !moved.contains(&top)
                && let Some(child) = children(top).find(|&c| below[c] == below[top])
            {
                top = child;
            }
            match objects.get(&top) {
                Some(&id) => _ = out.insert(top, id),
                // Only parts of this tree are shown.
                None => open.extend(children(top)),
            }
        }
        out
    }
}

fn names(actor: &Actor) -> Vec<String> {
    actor.acts.iter().map(|a| a.name.clone()).collect()
}

/// A bone that stands in the middle of everything below an object.
fn bone(doc: &Document, root: ObjectId) -> Result<Bone> {
    let back = doc.world_matrix(root).inverse();
    let mut bounds = Bounds::EMPTY;
    for id in doc.subtree(root) {
        if let Some(Shape::Mesh(mesh)) = &doc.require(id)?.shape {
            let place = back * doc.world_matrix(id);
            bounds = bounds.union(Bounds::from_points(mesh.positions.iter().map(|&p| place.transform_point3(p))));
        }
    }
    let (low, high) = if bounds.size().is_finite() { (bounds.min, bounds.max) } else { (Vec3::ZERO, Vec3::Y) };
    let middle = (low + high) * 0.5;
    // Flat shapes have no height.
    let size = (high - low).max_element().max(1e-3);
    let top = if high.y - low.y < size * 0.01 { low.y + size } else { high.y };
    Ok(Bone {
        id: 0,
        name: "root".into(),
        parent: None,
        head: middle.with_y(low.y),
        tail: middle.with_y(top),
        bend: None,
        turn: Quat::IDENTITY,
        shift: Vec3::ZERO,
    })
}
