use crate::camera::Ray;
use glam::Vec3;
use polyonga_core::geometry::triangulate::triangulate;
use polyonga_core::{Instance, ObjectId};

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub id: ObjectId,
    pub face: usize,
    pub point: Vec3,
    pub normal: Vec3,
    pub distance: f32,
}

/// Closest surface under a ray.
pub fn pick<'a>(ray: &Ray, instances: impl IntoIterator<Item = &'a Instance>) -> Option<Hit> {
    let hits = instances.into_iter().filter_map(|i| pick_instance(ray, i));
    hits.min_by(|a, b| a.distance.total_cmp(&b.distance))
}

pub fn pick_instance(ray: &Ray, instance: &Instance) -> Option<Hit> {
    let to_local = instance.world.inverse();
    // The local direction keeps its length, so distances stay in world units.
    let local = Ray { origin: to_local.transform_point3(ray.origin), dir: to_local.transform_vector3(ray.dir) };
    let mesh = &instance.mesh.mesh;
    if !hits_box(&local, mesh.bounds().min, mesh.bounds().max) {
        return None;
    }
    let mut best: Option<(f32, usize)> = None;
    for (i, face) in mesh.faces.iter().enumerate() {
        for tri in triangulate(mesh, &face.verts) {
            let [a, b, c] = tri.map(|v| mesh.positions[v as usize]);
            if let Some(t) = hit_triangle(&local, a, b, c).filter(|t| best.is_none_or(|b| *t < b.0)) {
                best = Some((t, i));
            }
        }
    }
    let (distance, face) = best?;
    let normal = to_local.transpose().transform_vector3(mesh.face_normal(face)).normalize_or_zero();
    Some(Hit { id: instance.id, face, point: ray.origin + ray.dir * distance, normal, distance })
}

fn hits_box(ray: &Ray, min: Vec3, max: Vec3) -> bool {
    let inverse = ray.dir.recip();
    let (a, b) = ((min - ray.origin) * inverse, (max - ray.origin) * inverse);
    let near = a.min(b).max_element();
    let far = a.max(b).min_element();
    // Flat boxes and rays along an axis produce NaN, which must not reject the box.
    !(near > far + 1e-4 || far < 0.0)
}

fn hit_triangle(ray: &Ray, a: Vec3, b: Vec3, c: Vec3) -> Option<f32> {
    let (ab, ac) = (b - a, c - a);
    let p = ray.dir.cross(ac);
    let det = ab.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let s = ray.origin - a;
    let u = s.dot(p) / det;
    let q = s.cross(ab);
    let v = ray.dir.dot(q) / det;
    let t = ac.dot(q) / det;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 0.0).then_some(t)
}
