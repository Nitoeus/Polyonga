//! Finding what is below the pointer in a scene with many objects.

use glam::{Vec2, Vec3};
use polyonga_core::geometry::{Bounds, Shape};
use polyonga_core::{Document, Evaluator, Instance, Object, ObjectId};
use polyonga_render::Camera;
use polyonga_render::pick::pick;

/// Every shape several times, turned, stretched and partly mirrored, some inside of others.
fn crowd() -> Document {
    let mut doc = Document::default();
    for i in 0..60u32 {
        let shapes = Shape::all();
        let mut object = Object::new("part", Some(shapes[i as usize % shapes.len()].clone()));
        let turn = i as f32 * 0.7;
        object.transform.position = Vec3::new((i % 8) as f32 * 0.7, turn.sin() * 0.6, (i / 8) as f32 * 0.7);
        object.transform.rotation = Vec3::new(i as f32 * 40.0, i as f32 * 52.0, 0.0);
        object.transform.scale = Vec3::new(if i % 5 == 0 { -1.0 } else { 1.0 }, 1.0 + (i % 3) as f32, 0.6);
        doc.add(object).unwrap();
    }
    doc
}

#[test]
fn boxes_never_hide_what_a_ray_hits() {
    let doc = crowd();
    let scene = Evaluator::default().scene(&doc);
    let mut camera = Camera::default();
    camera.frame(scene.iter().fold(Bounds::EMPTY, |b, i| b.union(i.bounds())), 1.0);
    let mut hits = 0;
    for step in 0..2500u32 {
        let ray = camera.ray(Vec2::new((step % 50) as f32, (step / 50) as f32) / 50.0, 1.0);
        // The slow way: every triangle of every object.
        let far = |i: &Instance| {
            let to_local = i.world.inverse();
            let (from, way) = (to_local.transform_point3(ray.origin), to_local.transform_vector3(ray.dir));
            i.mesh.tree().hit(from, way).map(|(distance, _)| (distance, i.id))
        };
        let expected = scene.iter().filter_map(far).min_by(|a, b| a.0.total_cmp(&b.0));
        let found = pick(&ray, &scene).map(|hit| (hit.distance, hit.id));
        assert_eq!(found, expected, "ray {step}");
        hits += u32::from(found.is_some());
    }
    assert!(hits > 200, "only {hits} rays hit anything");
}

#[test]
fn the_first_of_two_equal_surfaces_counts() {
    let mut doc = Document::default();
    for _ in 0..3 {
        doc.add(Object::new("box", Some(Shape::Box(Default::default())))).unwrap();
    }
    let scene = Evaluator::default().scene(&doc);
    let camera = Camera { target: Vec3::Y * 0.5, ..Default::default() };
    assert_eq!(pick(&camera.ray(Vec2::splat(0.5), 1.0), &scene).unwrap().id, ObjectId(1));
}
