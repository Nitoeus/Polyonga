//! Simple shapes around a model, for the collisions of a game.

use crate::model::{Model, Part};
use crate::options::{Collision, Engine, Options};
use glam::{Mat4, Vec3};
use polyonga_core::ObjectId;
use polyonga_core::geometry::hull::hull;
use polyonga_core::geometry::{Bounds, Mesh};

/// Engines get slow with more corners, and some of them refuse more than 255 triangles.
const MAX_CORNERS: usize = 64;
/// Least thickness, as a part of the longest side.
const THIN: f32 = 0.01;

pub struct Body {
    pub mesh: Mesh,
    /// Leads from the shape to the project.
    pub world: Mat4,
    /// Object that it belongs to, unless the model is merged.
    pub owner: Option<ObjectId>,
    /// Not turned against the mesh that it belongs to.
    is_straight_box: bool,
}

/// Models with a skeleton get none, because games move those with a capsule. `place` leads
/// from the project to the file.
pub fn bodies(model: &Model, options: Options, place: Mat4) -> Vec<Body> {
    if options.collision == Collision::None {
        return Vec::new();
    }
    let is_box = options.collision == Collision::Box;
    if options.merge && !options.collision_parts {
        let moved = |p: &Part, v: Vec3| (place * p.world).transform_point3(v);
        let points: Vec<Vec3> =
            model.still().flat_map(|(_, p)| p.mesh.mesh.positions.iter().map(move |&v| moved(p, v))).collect();
        let mesh = around(&points, options.collision);
        let body = |mesh| Body { mesh, world: place.inverse(), owner: None, is_straight_box: is_box };
        return mesh.map(body).into_iter().collect();
    }
    let one = |(id, part): (ObjectId, &Part)| {
        let mut mesh = around(&part.mesh.mesh.positions, options.collision)?;
        if !options.merge {
            return Some(Body { mesh, world: part.world, owner: Some(id), is_straight_box: is_box });
        }
        mesh.transform(place * part.world);
        Some(Body { mesh, world: place.inverse(), owner: None, is_straight_box: false })
    };
    model.still().filter_map(one).collect()
}

fn around(points: &[Vec3], kind: Collision) -> Option<Mesh> {
    let convex = if kind == Collision::Convex { hull(points, MAX_CORNERS) } else { None };
    convex.or_else(|| {
        // Flat shapes have no inside, so they get some.
        let Bounds { min, max } = Bounds::from_points(points.iter().copied());
        let size = max - min;
        let more = (Vec3::splat(size.max_element() * THIN) - size).max(Vec3::ZERO) / 2.0;
        let ends = [min - more, max + more];
        let corner = |i: usize| Vec3::new(ends[i & 1].x, ends[i >> 1 & 1].y, ends[i >> 2].z);
        hull(&std::array::from_fn::<_, 8, _>(corner), 8)
    })
}

impl Body {
    /// Name that an engine recognizes. `mesh` is the name of what it belongs to.
    pub(crate) fn name(&self, engine: Engine, mesh: &str, number: usize) -> String {
        match engine {
            Engine::Unreal if self.is_straight_box => format!("UBX_{mesh}_{number:02}"),
            Engine::Unreal => format!("UCX_{mesh}_{number:02}"),
            Engine::Godot => format!("{mesh}_{number:02}-convcolonly"),
            Engine::Any | Engine::Unity => format!("{mesh}_collision_{number:02}"),
        }
    }
}
