//! Pictures of skeletons and poses.

use glam::{Mat4, Quat, Vec3, vec3};
use polyonga_core::geometry::rig::fit::Template;
use polyonga_core::geometry::shape::Capsule;
use polyonga_core::geometry::{BooleanOp, Bounds, Shape};
use polyonga_core::library::Library;
use polyonga_core::{Document, Evaluator, Lang, Object, ObjectId, Transform};
use polyonga_render::{Backdrop, Camera, Frame, Light, Line, Renderer, headless};

const CELL: usize = 420;

fn renderer() -> Renderer {
    tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(headless::renderer()).unwrap()
}

fn picture(renderer: &mut Renderer, doc: &Document, root: ObjectId, yaw: f32, has_lines: bool) -> Vec<u8> {
    let mut evaluator = Evaluator::default();
    let bounds = evaluator.bounds(doc, &[root]);
    let scene: Vec<_> = evaluator.scene(doc).into_iter().filter(|i| !i.is_operand).collect();
    let mut camera = Camera { yaw, pitch: 0.12, ..Default::default() };
    camera.frame(bounds, 1.0);
    let space = doc.rig_space(root);
    let line = |s: polyonga_core::geometry::rig::Segment| {
        let [from, to] = [s.head, s.tail].map(|p| space.to_world.transform_point3(p));
        [
            Line { a: from, b: to, color: [1.0, 0.1, 0.4, 1.0], width: 3.0 },
            Line { a: from, b: from + Vec3::Y * 0.02, color: [0.0, 0.2, 1.0, 1.0], width: 9.0 },
        ]
    };
    let lines: Vec<Line> = doc.rig_of(root).unwrap().1.posed(space.unit).into_iter().flat_map(line).collect();
    let frame = Frame {
        camera,
        instances: &scene,
        palette: &doc.palette,
        backdrop: Backdrop { color: Some([0.93, 0.94, 0.96]), ground_shadow: 0.3, ..Backdrop::TRANSPARENT },
        light: Light::Day,
        fill: 0.0,
        lines: &[],
        lines_on_top: if has_lines { &lines } else { &[] },
        ghosts: &[],
        sheets: &[],
        pixels_per_point: 1.0,
    };
    renderer.render_image([CELL as u32; 2], &frame).unwrap()
}

/// A body in one piece with an even surface, like a sculpted one.
fn body(detail: f32) -> (Document, ObjectId) {
    let mut doc = Document::default();
    let mut add = |from: Vec3, to: Vec3, radius: f32| {
        let shape = Capsule { radius, height: from.distance(to) + radius * 2.0, segments: 20, rings: 6 };
        let mut object = Object::new("body", Some(Shape::Capsule(shape)));
        object.colors = vec![doc.palette.resolve("blue").unwrap()];
        let turn = Quat::from_rotation_arc(Vec3::Y, (to - from).normalize());
        let place = from - turn * Vec3::Y * radius;
        object.transform = Transform::from_matrix(Mat4::from_rotation_translation(turn, place));
        doc.add(object).unwrap()
    };
    let target = add(vec3(0.0, 0.85, 0.0), vec3(0.0, 1.2, 0.0), 0.17);
    let mut parts = vec![add(vec3(0.0, 1.3, 0.0), vec3(0.0, 1.62, 0.0), 0.07)];
    parts.push(add(vec3(0.0, 1.62, 0.02), vec3(0.0, 1.68, 0.02), 0.13));
    for side in [-1.0, 1.0] {
        parts.push(add(vec3(side * 0.1, 0.85, 0.0), vec3(side * 0.13, 0.08, 0.0), 0.08));
        parts.push(add(vec3(side * 0.13, 0.05, 0.0), vec3(side * 0.13, 0.05, 0.14), 0.05));
        parts.push(add(vec3(side * 0.15, 1.27, 0.0), vec3(side * 0.6, 0.95, 0.0), 0.055));
    }
    for part in parts {
        doc.boolean(target, part, BooleanOp::Union).unwrap();
        doc.soften(target, part, 0.05, 0.03).unwrap();
    }
    let whole = Evaluator::default().object(&doc, target);
    doc.make_editable(target, &whole).unwrap();
    doc.remesh(target, detail).unwrap();
    doc.get_mut(target).unwrap().smooth = 50.0;
    (doc, target)
}

/// The size of the model decides where the cells lie that it is measured with.
#[test]
fn a_body_in_one_piece_is_measured_the_same_at_any_size() {
    let (doc, root) = body(0.03);
    let mesh = Evaluator::default().object(&doc, root).mesh.clone();
    let floor = Vec3::Y * Bounds::from_points(mesh.positions.iter().copied()).min.y;
    for step in 0..40 {
        let scale = 0.5 + step as f32 * 0.0371;
        let mut mesh = mesh.clone();
        mesh.positions.iter_mut().for_each(|p| *p *= scale);
        let fitted = Template::Person.fit(&mesh).unwrap();
        let place = |name: &str| fitted.bones.iter().find(|b| b.name == name).unwrap().head / scale - floor;
        let (neck, arm, leg) = (place("head"), place("left_upper_arm"), place("left_upper_leg"));
        assert!((1.3..1.55).contains(&neck.y), "neck at {neck} with scale {scale}");
        assert!((1.05..1.35).contains(&arm.y) && arm.x > 0.12, "shoulder at {arm} with scale {scale}");
        assert!((0.65..1.0).contains(&leg.y), "leg at {leg} with scale {scale}");
    }
}

/// An antenna is narrower than the neck.
#[test]
fn characters_have_their_neck_below_the_head() {
    let library = Library::load_from("does-not-exist".into());
    for (part, heights) in [("characters/person", 0.6..0.72), ("characters/robot", 0.52..0.64)] {
        let mut doc = Document::default();
        let root = doc.add_part(library.find(part).unwrap(), Vec3::ZERO, Lang::En).unwrap();
        let mut evaluator = Evaluator::default();
        let top = evaluator.bounds(&doc, &[root]).max.y;
        doc.add_rig(&[root], Template::Person, "model", &mut evaluator).unwrap();
        let rig = doc.rig_of(root).unwrap().1;
        let bone = rig.find("head").unwrap().id;
        let place = rig.segments(doc.rig_space(root).unit)[rig.index(bone).unwrap()].head.y / top;
        assert!(heights.contains(&place), "{part}: neck at {place}");
    }
}

/// Writes the characters with their skeletons when `POLYONGA_SHEET` names a folder.
#[test]
fn skeleton_sheet() {
    let Some(dir) = std::env::var_os("POLYONGA_SHEET") else { return };
    let library = Library::load_from("does-not-exist".into());
    let kit = library.kits.iter().find(|k| k.id == "characters").unwrap();
    let mut renderer = renderer();
    let columns = 4;
    let rows = kit.parts.len() + 1;
    let mut sheet = vec![255u8; CELL * columns * CELL * rows * 4];
    let characters = kit.parts.iter().map(|part| {
        let mut doc = Document::default();
        let root = doc.add_part(part, Vec3::ZERO, Lang::En).unwrap();
        (part.id.as_str(), doc, root)
    });
    let (whole, root) = body(0.025);
    let all = characters.chain([("body", whole, root)]);
    for (row, (id, mut doc, root)) in all.enumerate() {
        let template = match id {
            "cat" => Template::Animal,
            "slime" => Template::Chain(3),
            _ => Template::Person,
        };
        doc.add_rig(&[root], template, "Rig", &mut Evaluator::default()).unwrap();
        let mut pictures = vec![picture(&mut renderer, &doc, root, 0.0, true)];
        pictures.push(picture(&mut renderer, &doc, root, 1.57, true));
        let unit = doc.rig_space(root).unit;
        let size = Evaluator::default().bounds(&doc, &[root]).size().y;
        let mut pull = |name: &str, by: Vec3| {
            let change = |r: &mut polyonga_core::Rig| {
                let Some(id) = r.find(name).map(|b| b.id) else { return Ok(()) };
                let at = r.posed(unit)[r.index(id).unwrap()].tail;
                r.pull(id, at + by * size, unit, None, false).map(|_| ())
            };
            doc.edit_rig(root, change).unwrap();
        };
        pull("left_lower_arm", vec3(0.0, 0.4, 0.1));
        pull("right_lower_arm", vec3(0.1, 0.15, 0.2));
        pull("left_lower_leg", vec3(0.0, 0.12, 0.18));
        pull("left_front_lower_leg", vec3(0.0, 0.12, 0.15));
        pull("tail_1", vec3(0.2, 0.2, 0.0));
        pull("bone_3", vec3(0.4, -0.1, 0.1));
        if let Some(head) = doc.rig_of(root).unwrap().1.find("head").map(|b| b.id) {
            doc.edit_rig(root, |r| r.rotate(head, Quat::from_rotation_z(0.3), false)).unwrap();
        }
        pictures.push(picture(&mut renderer, &doc, root, 0.5, false));
        pictures.push(picture(&mut renderer, &doc, root, 1.3, false));
        for (column, pixels) in pictures.iter().enumerate() {
            for y in 0..CELL {
                let to = ((row * CELL + y) * CELL * columns + column * CELL) * 4;
                sheet[to..to + CELL * 4].copy_from_slice(&pixels[y * CELL * 4..(y + 1) * CELL * 4]);
            }
        }
    }
    let (width, height) = ((CELL * columns) as u32, (CELL * rows) as u32);
    let image = polyonga_export::image::Image { width, height, rgba: sheet };
    std::fs::write(std::path::Path::new(&dir).join("skeletons.png"), image.to_png().unwrap()).unwrap();
}
