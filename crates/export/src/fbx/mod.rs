//! Binary FBX, which game engines and other 3D programs read without additions. Contains the
//! same as GLB files: groups, colors, pictures, skeletons, shape keys, clips and collision shapes.

mod animation;
mod frame;
mod material;
mod mesh;
mod morph;
mod node;
mod place;
mod setting;
mod skin;

use crate::model::{Model, Part, Piece};
use crate::names::Names;
use crate::picture::{Key, Pictures};
use crate::{Engine, Options, Package, Selection};
use glam::{DMat4, Mat4};
use node::Node;
use place::{CENTIMETERS, Place, angles};
use polyonga_core::{Document, ObjectId};
use std::collections::{BTreeMap, HashSet};

/// The file of a model without its versions for far away.
pub fn encode(doc: &Document, selection: &Selection, options: Options) -> Result<Vec<u8>, String> {
    let package = Package::of(doc, selection.clone(), Options { levels: 0, ..options })?;
    write(&package, 0, &doc.name, &mut Pictures::of(&doc.name))
}

/// What does not change while the tree is written.
struct Source<'a> {
    package: &'a Package,
    model: &'a Model,
    has_bodies: bool,
}

/// An object of the tree, with its place in the file in meters.
#[derive(Clone, Copy)]
struct Spot {
    id: i64,
    world: DMat4,
}

/// Everything is below this one.
const ROOT: Spot = Spot { id: 0, world: DMat4::IDENTITY };

/// The parts of a file: objects, and what belongs to what.
struct Scene {
    objects: Vec<Node>,
    links: Vec<Node>,
    names: Names,
    /// Also those of the files before this one.
    pictures: Pictures,
    last: i64,
    materials: BTreeMap<(u16, Option<usize>), i64>,
    textures: BTreeMap<Key, i64>,
    /// Names of materials and pictures. Programs mix up those that are called the same.
    used: HashSet<String>,
    hidden: Option<i64>,
    /// Names of the clips with their last moments.
    clips: Vec<(String, i64)>,
    /// Most frames in a second of any clip.
    rate: u32,
}

/// One of the files of a package. `name` is the name of a merged model. `pictures` is the same
/// for all files and gets what this one shows.
pub(crate) fn write(package: &Package, level: usize, name: &str, pictures: &mut Pictures) -> Result<Vec<u8>, String> {
    let Package { doc, selection, options, place, .. } = package;
    let source = Source { package, model: &package.levels[level], has_bodies: level == 0 };
    let mut scene = Scene::new(Names::new(options.engine), std::mem::take(pictures));
    if options.merge {
        scene.merged(&source, name)?;
        for root in package.roots() {
            scene.rigged(&source, doc.require(root)?, ROOT, *place * doc.world_matrix(root))?;
        }
    } else {
        for object in selection.roots(doc) {
            // A selected child keeps its place in the world.
            let is_moved = object.parent.is_some() || *place != Mat4::IDENTITY;
            let world = is_moved.then(|| *place * doc.world_matrix(object.id));
            scene.node(&source, object.id, ROOT, world)?;
        }
    }
    *pictures = std::mem::take(&mut scene.pictures);
    frame::file(scene)
}

impl Scene {
    fn new(names: Names, pictures: Pictures) -> Self {
        let used = pictures.saved.values().map(|p| p.name.to_lowercase()).collect();
        Self {
            objects: Vec::new(),
            links: Vec::new(),
            names,
            pictures,
            last: 1_000_000,
            materials: BTreeMap::new(),
            textures: BTreeMap::new(),
            used,
            hidden: None,
            clips: Vec::new(),
            rate: 0,
        }
    }

    /// Adds an object. `make` gets its number.
    fn add(&mut self, make: impl FnOnce(i64) -> Node) -> i64 {
        self.last += 1;
        self.objects.push(make(self.last));
        self.last
    }

    fn link(&mut self, child: i64, parent: i64) {
        self.links.push(Node::of("C", "OO").value(child).value(parent));
    }

    /// Ties an object to a setting of another one.
    fn link_to(&mut self, child: i64, parent: i64, setting: &str) {
        self.links.push(Node::of("C", "OP").value(child).value(parent).value(setting));
    }

    fn unique(&mut self, name: &str) -> String {
        let mut out = name.to_owned();
        let mut number = 2;
        while !self.used.insert(out.to_lowercase()) {
            out = format!("{name}_{number}");
            number += 1;
        }
        out
    }

    /// One mesh of every shape that no skeleton moves.
    fn merged(&mut self, source: &Source, name: &str) -> Result<(), String> {
        let Source { package, model, .. } = *source;
        let place = |part: &Part| Some(package.place * part.world);
        let pieces: Vec<Piece> = model.still().map(|(_, part)| Piece { part, place: place(part) }).collect();
        if pieces.is_empty() {
            return Ok(());
        }
        let name = self.names.take(name);
        let spot = self.placed("Mesh", &name, ROOT, Mat4::IDENTITY);
        self.mesh(&package.doc, &name, spot, &pieces)?;
        self.bodies(source, None, &name, spot);
        Ok(())
    }

    /// Writes an object with everything below it. `world` is set where it does not simply
    /// stand in its parent.
    fn node(&mut self, source: &Source, id: ObjectId, parent: Spot, world: Option<Mat4>) -> Result<(), String> {
        let Source { package, model, .. } = *source;
        let object = package.doc.require(id)?;
        if !model.held_by(id).is_empty() {
            return self.rigged(source, object, parent, world.unwrap_or_else(|| object.transform.matrix()));
        }
        let name = self.names.take(&object.name);
        let part = model.parts.get(&id);
        let kind = if part.is_some() { "Mesh" } else { "Null" };
        let spot = match world {
            Some(world) => self.placed(kind, &name, parent, world),
            None => {
                let t = &object.transform;
                self.model(kind, &name, parent, Place::new(t.position, t.quat(), t.scale))
            }
        };
        if let Some(part) = part {
            self.mesh(&package.doc, &name, spot, &[Piece { place: None, part }])?;
            self.bodies(source, Some(id), &name, spot);
        }
        for child in package.doc.children(Some(id)).filter(|c| package.selection.contains(c.id)) {
            self.node(source, child.id, spot, None)?;
        }
        Ok(())
    }

    /// Collision shapes of an object, or of the merged model.
    fn bodies(&mut self, source: &Source, owner: Option<ObjectId>, mesh: &str, parent: Spot) {
        let package = source.package;
        let own = package.bodies.iter().filter(|b| source.has_bodies && b.owner == owner).enumerate();
        for (i, body) in own {
            let name = body.name(package.options.engine, mesh, i);
            // Unity would show a clear surface as a thin veil, and with a shadow.
            let hidden = (package.options.engine == Engine::Unity).then(setting::hidden);
            let spot = self.model_with("Mesh", &name, parent, Place::split(Mat4::IDENTITY).0, hidden);
            self.body(&name, spot, &body.mesh);
        }
    }

    /// An object at any place, also a skewed one.
    fn placed(&mut self, kind: &'static str, name: &str, parent: Spot, at: Mat4) -> Spot {
        let (outer, inner) = Place::split(at);
        let Some(inner) = inner else { return self.model(kind, name, parent, outer) };
        let outer = self.model("Null", &format!("{name}_place"), parent, outer);
        self.model(kind, name, outer, inner)
    }

    fn model(&mut self, kind: &'static str, name: &str, parent: Spot, place: Place) -> Spot {
        self.model_with(kind, name, parent, place, None)
    }

    fn model_with(&mut self, kind: &'static str, name: &str, parent: Spot, place: Place, more: Option<Node>) -> Spot {
        let settings = [
            // Scales of parents work like everywhere else.
            setting::choice("InheritType", 1),
            setting::whole("DefaultAttributeIndex", 0),
            setting::vector("Lcl Translation", place.shift * CENTIMETERS),
            setting::vector("Lcl Rotation", angles(place.turn)),
            setting::vector("Lcl Scaling", place.scale),
        ];
        let id = self.add(|id| {
            let model = Node::object("Model", id, name, "Model", kind).with([Node::of("Version", 232)]);
            model.settings(settings.into_iter().chain(more)).with([Node::of("Culling", "CullingOff")])
        });
        self.link(id, parent.id);
        // Meshes have their surface instead.
        if kind != "Mesh" {
            let flags = if kind == "Null" { "Null" } else { "Skeleton" };
            let what = self.add(|id| {
                Node::object("NodeAttribute", id, name, "NodeAttribute", kind).with([Node::of("TypeFlags", flags)])
            });
            self.link(what, id);
        }
        Spot { id, world: parent.world * place.matrix() }
    }
}
