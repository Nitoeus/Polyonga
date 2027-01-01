//! Models with shape keys.

use glam::{Vec3, vec3};
use polyonga_core::geometry::rig::fit::Template;
use polyonga_core::geometry::{Mesh, Shape};
use polyonga_core::{Document, Evaluator, Object, ObjectId, Transform};

pub fn mesh(doc: &Document, id: ObjectId) -> Mesh {
    match &doc.get(id).unwrap().shape {
        Some(Shape::Mesh(mesh)) => Mesh::clone(mesh),
        other => panic!("not a mesh: {other:?}"),
    }
}

/// Adds a shape as a mesh, which shape keys need.
pub fn add(doc: &mut Document, name: &str, shape: Shape, transform: Transform) -> ObjectId {
    let mut object = Object::new(name, Some(Shape::Mesh(shape.build().into())));
    object.transform = transform;
    doc.add(object).unwrap()
}

/// Adds a shape key that moves every point by what `way` says about its place.
pub fn key(doc: &mut Document, id: ObjectId, name: &str, value: f32, way: impl Fn(Vec3) -> Vec3) {
    let moves = mesh(doc, id).positions.iter().map(|&p| way(p)).collect();
    doc.insert_morph(id, name, moves).unwrap();
    doc.set_morph(id, name, value).unwrap();
}

/// Lifts and widens the upper half.
pub fn tall(p: Vec3) -> Vec3 {
    if p.y > 0.3 { vec3(p.x * 0.5, 0.4, 0.0) } else { Vec3::ZERO }
}

/// Moves one side.
pub fn wide(p: Vec3) -> Vec3 {
    if p.x > 0.1 { vec3(0.3, 0.0, p.z) } else { Vec3::ZERO }
}

/// A round head with two shape keys.
pub fn head(doc: &mut Document, name: &str, transform: Transform) -> ObjectId {
    let id = add(doc, name, Shape::all().into_iter().find(|s| matches!(s, Shape::Sphere(_))).unwrap(), transform);
    doc.get_mut(id).unwrap().smooth = 50.0;
    key(doc, id, "tall", 0.25, tall);
    key(doc, id, "wide", 0.0, wide);
    id
}

/// A head with a skeleton and three clips: one that only bends, one that only moves shape keys,
/// and one with both.
pub fn talking(scale: Vec3) -> (Document, ObjectId) {
    let mut doc = Document::default();
    let place = Transform { position: vec3(1.0, 0.5, -2.0), rotation: vec3(10.0, 70.0, 0.0), scale };
    let id = head(&mut doc, "head", place);
    doc.add_rig(&[id], Template::Chain(2), "head", &mut Evaluator::default()).unwrap();
    clips(&mut doc, id);
    (doc, id)
}

/// Adds the three clips to a skeleton.
pub fn clips(doc: &mut Document, root: ObjectId) {
    use glam::Quat;
    use polyonga_core::Easing;
    use polyonga_core::clip::Key;
    doc.edit_rig(root, |rig| {
        let bone = rig.bones().last().unwrap().id;
        let bend = |frame: u32, angle: f32| Key {
            frame,
            turn: Quat::from_rotation_z(angle),
            shift: Vec3::ZERO,
            easing: Easing::Linear,
        };
        for name in ["bend", "talk", "both"] {
            rig.add_clip(name)?;
            rig.edit_clip(name, |clip| {
                (clip.rate, clip.length, clip.loops) = (24, 24, false);
                if name != "talk" {
                    [(0, 0.0), (10, 0.9), (24, 0.1)].iter().for_each(|k| clip.put(bone, bend(k.0, k.1)));
                }
                Ok(())
            })?;
        }
        rig.add_shape_track("talk", "tall", &[(0, 0.0), (6, 1.0), (24, 0.5)])?;
        rig.add_shape_track("talk", "wide", &[(0, -0.2), (24, 1.2)])?;
        rig.add_shape_track("both", "wide", &[(3, 1.0), (12, 0.25), (20, 0.75)])?;
        // This one jumps.
        let id = rig.find_shape("wide").unwrap().id;
        rig.edit_clip("both", |clip| {
            clip.ease(&[(id, 3), (id, 12)], Easing::Hold);
            Ok(())
        })
    })
    .unwrap();
}
