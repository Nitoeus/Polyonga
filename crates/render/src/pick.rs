use crate::camera::Ray;
use glam::Vec3;
use polyonga_core::geometry::bvh::entry;
use polyonga_core::{Instance, ObjectId};

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub id: ObjectId,
    pub face: usize,
    pub point: Vec3,
    pub normal: Vec3,
    pub distance: f32,
}

/// Room around the boxes for rounding, as a part of the distance.
const MARGIN: f32 = 1e-3;

/// Closest surface under a ray.
pub fn pick<'a>(ray: &Ray, instances: impl IntoIterator<Item = &'a Instance>) -> Option<Hit> {
    // Meshes are only searched where their box is hit, the closest box first.
    let reached = instances
        .into_iter()
        .enumerate()
        .filter_map(|(order, instance)| way_to(ray, instance).map(|near| (near, order, instance)));
    let mut reached: Vec<(f32, usize, &Instance)> = reached.collect();
    reached.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut best: Option<(Hit, usize)> = None;
    for (near, order, instance) in reached {
        if best.as_ref().is_some_and(|(hit, _)| near > hit.distance + MARGIN * hit.distance.max(1.0)) {
            break;
        }
        // Of two surfaces in the same place, the first in the list counts.
        let is_closer =
            |hit: &Hit| best.as_ref().is_none_or(|(old, first)| (hit.distance, order) < (old.distance, *first));
        if let Some(hit) = pick_instance(ray, instance).filter(is_closer) {
            best = Some((hit, order));
        }
    }
    best.map(|(hit, _)| hit)
}

/// Where the ray enters the box around an object. Nothing else is looked at before that.
fn way_to(ray: &Ray, instance: &Instance) -> Option<f32> {
    let bounds = instance.bounds();
    if bounds.is_empty() { None } else { entry(ray.origin, ray.dir, bounds) }
}

pub fn pick_instance(ray: &Ray, instance: &Instance) -> Option<Hit> {
    pick_face(ray, instance, |_| true)
}

/// Closest of the wanted faces; looks through all others.
pub fn pick_face(ray: &Ray, instance: &Instance, wanted: impl Fn(usize) -> bool) -> Option<Hit> {
    way_to(ray, instance)?;
    let to_local = instance.world.inverse();
    // The local direction keeps its length, so distances stay in world units.
    let (origin, dir) = (to_local.transform_point3(ray.origin), to_local.transform_vector3(ray.dir));
    let (distance, face) = instance.mesh.tree().hit_if(origin, dir, wanted)?;
    let normal = to_local.transpose().transform_vector3(instance.mesh.mesh.face_normal(face)).normalize_or_zero();
    Some(Hit { id: instance.id, face, point: ray.origin + ray.dir * distance, normal, distance })
}
