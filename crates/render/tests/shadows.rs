//! Shadows are only drawn again when they change, and objects only when they can be seen.

use glam::Vec3;
use polyonga_core::geometry::shape::BoxShape;
use polyonga_core::geometry::{Bounds, Shape};
use polyonga_core::{Document, Evaluator, Instance, Object, ObjectId, Palette};
use polyonga_render::{Backdrop, Camera, Frame, Light, Renderer, headless};
use std::sync::Arc;

const SIZE: [u32; 2] = [240, 180];

fn renderer() -> Renderer {
    let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
    runtime.block_on(headless::renderer()).unwrap()
}

fn draw(renderer: &mut Renderer, camera: Camera, scene: &[Instance], palette: &Palette) -> Vec<u8> {
    let frame = Frame {
        camera,
        instances: scene,
        palette,
        backdrop: Backdrop { color: Some([0.8; 3]), grid: [0.0; 4], ground_shadow: 0.6 },
        light: Light::Day,
        fill: 0.0,
        lines: &[],
        lines_on_top: &[],
        ghosts: &[],
        sheets: &[],
        pixels_per_point: 1.0,
    };
    renderer.render_image(SIZE, &frame).unwrap()
}

fn add(doc: &mut Document, size: Vec3, place: Vec3) -> ObjectId {
    let mut object = Object::new("box", Some(Shape::Box(BoxShape { size })));
    object.colors = vec![doc.palette.resolve("red").unwrap()];
    object.transform.position = place;
    doc.add(object).unwrap()
}

/// A plate above a floor, which throws a shadow on it.
fn plate() -> (Document, ObjectId) {
    let mut doc = Document::default();
    add(&mut doc, Vec3::new(5.0, 0.1, 5.0), Vec3::ZERO);
    let plate = add(&mut doc, Vec3::new(1.0, 0.1, 1.0), Vec3::new(0.0, 1.5, 0.0));
    (doc, plate)
}

#[test]
fn a_kept_shadow_never_gets_old() {
    let (mut doc, plate) = plate();
    let mut evaluator = Evaluator::default();
    let mut camera = Camera::default();
    camera.frame(Bounds { min: Vec3::splat(-2.0), max: Vec3::splat(2.0) }, 4.0 / 3.0);
    let mut used = renderer();
    let mut last = Vec::new();
    let mut check = |name: &str, camera: Camera, scene: &[Instance], palette: &Palette, used: &mut Renderer| {
        let image = draw(used, camera, scene, palette);
        assert!(image == draw(&mut renderer(), camera, scene, palette), "{name}: not like a new picture");
        assert!(image != last, "{name}: nothing changed");
        last = image;
    };
    check("first", camera, &evaluator.scene(&doc), &doc.palette, &mut used);
    camera.yaw += 0.5;
    check("turned", camera, &evaluator.scene(&doc), &doc.palette, &mut used);
    doc.get_mut(plate).unwrap().transform.position.x += 0.8;
    check("moved", camera, &evaluator.scene(&doc), &doc.palette, &mut used);
    doc.get_mut(plate).unwrap().shape = Some(Shape::Box(BoxShape { size: Vec3::new(2.0, 0.1, 0.4) }));
    check("other shape", camera, &evaluator.scene(&doc), &doc.palette, &mut used);
    let red = usize::from(doc.palette.resolve("red").unwrap());
    doc.palette.swatches[red].opacity = 0.3;
    check("glass", camera, &evaluator.scene(&doc), &doc.palette, &mut used);
    doc.palette.swatches[red].opacity = 1.0;
    check("solid", camera, &evaluator.scene(&doc), &doc.palette, &mut used);

    // A brush changes a mesh that keeps its address.
    let scene = evaluator.scene(&doc);
    let shown = &scene.iter().find(|i| i.id == plate).unwrap().mesh;
    let mut mesh = shown.mesh.clone();
    mesh.positions.iter_mut().for_each(|p| p.z *= 4.0);
    let faces: Vec<u32> = (0..mesh.faces.len() as u32).collect();
    used.patch(shown, &mesh, None, &faces);
    let patched = draw(&mut used, camera, &scene, &doc.palette);
    let mut wide = scene.clone();
    let finished = polyonga_core::Evaluated::finished(mesh, shown.swatches.clone(), None);
    wide.iter_mut().find(|i| i.id == plate).unwrap().mesh = Arc::new(finished);
    assert!(patched == draw(&mut renderer(), camera, &wide, &doc.palette), "the shadow follows the brush");
    assert!(patched != last, "the brush changed something");
    used.forget(shown);
    assert!(draw(&mut used, camera, &scene, &doc.palette) == last, "a stroke that was given up leaves nothing");
}

#[test]
fn only_what_is_out_of_sight_is_left_out() {
    let mut camera = Camera::default();
    camera.frame(Bounds { min: Vec3::splat(-1.0), max: Vec3::splat(1.0) }, 4.0 / 3.0);
    let red = |image: &[u8]| image.chunks(4).filter(|p| p[0] > 90 && p[1] < p[0] / 2 && p[2] < p[0] / 2).count();
    let mut renderer = renderer();
    let mut count = |size: Vec3, place: Vec3| {
        let mut doc = Document::default();
        add(&mut doc, size, place);
        red(&draw(&mut renderer, camera, &Evaluator::default().scene(&doc), &doc.palette))
    };
    let all = (SIZE[0] * SIZE[1]) as usize;
    assert!(count(Vec3::splat(0.5), Vec3::ZERO) > 100, "in the middle");
    assert_eq!(count(Vec3::splat(0.5), Vec3::X * 500.0), 0, "far away to the side");
    // None of the corners of a huge floor are in the picture.
    assert!(count(Vec3::new(400.0, 0.1, 400.0), Vec3::NEG_Y) > all / 2, "below everything");
    // One that reaches in from the side.
    assert!(count(Vec3::new(100.0, 0.5, 0.5), Vec3::X * 50.0) > 100, "half of it");
}
