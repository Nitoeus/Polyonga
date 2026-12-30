//! Binary glTF 2.0. Groups become nodes, palette swatches become materials, and skeletons
//! become skins with their clips.

mod animation;
mod material;
mod mesh;
mod skin;
mod writer;

pub(crate) use animation::moved_bones;

use crate::model::{Model, Part};
use crate::{Options, Package, Selection};
use glam::{Mat4, Vec3};
use mesh::Piece;
use polyonga_core::{Document, Object, ObjectId};
use serde_json::{Value, json};
use writer::Writer;

/// The file of a model without its versions for far away.
pub fn encode(doc: &Document, selection: &Selection, options: Options) -> Result<Vec<u8>, String> {
    write(&Package::of(doc, selection.clone(), Options { levels: 0, ..options })?, 0, &doc.name)
}

/// What does not change while the tree is written.
struct Source<'a> {
    package: &'a Package,
    model: &'a Model,
    has_bodies: bool,
}

/// One of the files of a package. `name` is the name of a merged model.
pub(crate) fn write(package: &Package, level: usize, name: &str) -> Result<Vec<u8>, String> {
    let Package { doc, selection, options, place, .. } = package;
    let source = Source { package, model: &package.levels[level], has_bodies: level == 0 };
    let mut writer = Writer::new(options.engine);
    let mut roots = Vec::new();
    if options.merge {
        roots.extend(writer.merged(&source, name)?);
        for root in package.roots() {
            let node = writer.model(&source, doc.require(root)?, *place * doc.world_matrix(root))?;
            roots.push(writer.push(node));
        }
    } else {
        for object in selection.roots(doc) {
            // A selected child keeps its place in the world.
            let is_moved = object.parent.is_some() || *place != Mat4::IDENTITY;
            let world = is_moved.then(|| *place * doc.world_matrix(object.id));
            roots.push(writer.node(&source, object.id, world)?);
        }
    }
    writer.finish(&doc.name, &roots)
}

impl Writer {
    fn push(&mut self, node: Value) -> usize {
        self.nodes.push(node);
        self.nodes.len() - 1
    }

    /// One mesh of every shape that no skeleton moves.
    fn merged(&mut self, source: &Source, name: &str) -> Result<Option<usize>, String> {
        let Source { package, model, .. } = *source;
        let place = |part: &Part| Some(package.place * part.world);
        let pieces: Vec<Piece> = model.still().map(|(_, part)| Piece { part, place: place(part) }).collect();
        if pieces.is_empty() {
            return Ok(None);
        }
        let name = self.names.take(name);
        let mesh = self.mesh(&package.doc, &name, &pieces)?;
        let mut node = json!({ "name": name, "mesh": mesh });
        let bodies = self.bodies(source, None, &name);
        if !bodies.is_empty() {
            node["children"] = json!(bodies);
        }
        Ok(Some(self.push(node)))
    }

    /// Writes an object with everything below it. `world` is set where it does not simply
    /// stand in its parent.
    fn node(&mut self, source: &Source, id: ObjectId, world: Option<Mat4>) -> Result<usize, String> {
        let Source { package, model, .. } = *source;
        let object = package.doc.require(id)?;
        if !model.held_by(id).is_empty() {
            let node = self.model(source, object, world.unwrap_or_else(|| object.transform.matrix()))?;
            return Ok(self.push(node));
        }
        let mut node = world.map_or_else(|| transform_node(object), placed);
        let name = self.names.take(&object.name);
        let mut children = Vec::new();
        if let Some(part) = model.parts.get(&id) {
            node["mesh"] = json!(self.mesh(&package.doc, &name, &[Piece { place: None, part }])?);
            children = self.bodies(source, Some(id), &name);
        }
        node["name"] = json!(name);
        for child in package.doc.children(Some(id)).filter(|c| package.selection.contains(c.id)) {
            children.push(self.node(source, child.id, None)?);
        }
        if !children.is_empty() {
            node["children"] = json!(children);
        }
        Ok(self.push(node))
    }

    /// Collision shapes of an object, or of the merged model.
    fn bodies(&mut self, source: &Source, owner: Option<ObjectId>, mesh: &str) -> Vec<usize> {
        let package = source.package;
        let own = package.bodies.iter().filter(|b| source.has_bodies && b.owner == owner).enumerate();
        own.map(|(i, body)| {
            let name = body.name(package.options.engine, mesh, i);
            let mesh = self.body(&name, &body.mesh);
            self.push(json!({ "name": name, "mesh": mesh }))
        })
        .collect()
    }
}

fn transform_node(object: &Object) -> Value {
    let t = &object.transform;
    json!({ "translation": t.position, "rotation": t.quat().normalize().to_array(), "scale": t.scale })
}

/// A node at a place. Only skewed ones need a matrix.
fn placed(at: Mat4) -> Value {
    let (scale, turn, position) = at.to_scale_rotation_translation();
    let turn = turn.normalize();
    let again = Mat4::from_scale_rotation_translation(scale, turn, position);
    if !again.abs_diff_eq(at, 1e-4) {
        return json!({ "matrix": at.to_cols_array() });
    }
    // Dividing by its own length leaves a size of almost one.
    let scale = if scale.abs_diff_eq(Vec3::ONE, 1e-5) { Vec3::ONE } else { scale };
    json!({ "translation": position, "rotation": turn.to_array(), "scale": scale })
}
