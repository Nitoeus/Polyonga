//! Shape keys with different values in one file: their names, the place of the model, its
//! collision shapes and its versions for far away.

mod common;

use common::fbx::Fbx;
use common::keys::{add, clips, head, key};
use common::models::{compare, compare_triangles, fbx_file, file, shown};
use common::{File, index};
use glam::{Vec3, vec3};
use polyonga_core::geometry::rig::fit::Template;
use polyonga_core::geometry::shape::BoxShape;
use polyonga_core::geometry::{Mesh, Shape};
use polyonga_core::{Document, Evaluator, Stance, Transform};
use polyonga_export::{Collision, Engine, Options, Package, Pivot, export};
use serde_json::json;
use std::sync::Arc;

const MERGED: Options = Options { merge: true, ..USUAL };
const USUAL: Options = Options {
    engine: Engine::Any,
    merge: false,
    scale: 1.0,
    pivot: Pivot::Keep,
    collision: Collision::None,
    collision_parts: false,
    levels: 0,
    skeleton: true,
};

fn names(file: &Fbx) -> Vec<String> {
    let channels = file.all("Deformer").into_iter().filter(|d| d.1.text(2) == "BlendShapeChannel");
    channels.map(|c| Fbx::name(c.1).to_owned()).collect()
}

fn block() -> Shape {
    Shape::Box(BoxShape { size: Vec3::splat(2.0) })
}

#[test]
fn keys_with_other_values_get_other_names() {
    let mut doc = Document::default();
    for (i, value) in [1.0, 0.0, 1.0, 0.5].into_iter().enumerate() {
        let id = add(&mut doc, "eye", block(), Transform::at(Vec3::X * 5.0 * i as f32));
        key(&mut doc, id, "closed", value, |p| vec3(0.0, p.y * -0.4, 0.0));
        if i == 2 {
            // The first name with a number is not free.
            key(&mut doc, id, "closed_2", 0.25, |p| Vec3::Z * p.z);
        }
    }
    let wanted = shown(&doc, Stance::Rest);
    let glb = file(&doc, MERGED);
    let mesh = &glb.list("meshes")[0];
    assert_eq!(mesh["extras"]["targetNames"], json!(["closed", "closed_3", "closed_2", "closed_4"]));
    assert_eq!(mesh["weights"], json!([1.0, 0.0, 0.25, 0.5]));
    compare(&glb, None, &wanted, 1e-4);
    let fbx = fbx_file(&doc, MERGED);
    assert_eq!(names(&fbx), ["closed", "closed_3", "closed_2", "closed_4"]);
    compare_triangles(&fbx.triangles(None), None, &wanted, 1e-4);
}

#[test]
fn clips_move_all_keys_with_their_name() {
    let mut doc = Document::default();
    let one = head(&mut doc, "one", Transform::default());
    let two = head(&mut doc, "two", Transform::at(Vec3::X * 3.0));
    doc.set_morph(two, "tall", 0.75).unwrap();
    let group = doc.group(&[one, two], "pair", Vec3::ZERO).unwrap();
    doc.add_rig(&[group], Template::Chain(2), "pair", &mut Evaluator::default()).unwrap();
    clips(&mut doc, group);
    let (glb, fbx) = (file(&doc, MERGED), fbx_file(&doc, MERGED));
    assert_eq!(names(&fbx), ["tall", "wide", "tall_2"]);
    let rig = doc.rig_of(group).unwrap().1;
    // No clip moves "tall" in the first and the last of them, so both heads keep their value.
    for name in ["bend", "talk", "both"] {
        for frame in [0.0, 3.0, 9.0, 15.0, 24.0] {
            let pose = Stance::As(Arc::new(rig.at_frame(rig.clip(name).unwrap(), frame)));
            let (wanted, moment) = (shown(&doc, pose), Some((name, frame / 24.0 + 1e-6)));
            compare(&glb, moment, &wanted, 4e-3);
            compare_triangles(&fbx.triangles(moment), moment, &wanted, 4e-3);
        }
    }
}

/// Lowest and highest point.
fn heights(points: impl Iterator<Item = Vec3>) -> (f32, f32) {
    points.fold((f32::MAX, f32::MIN), |(low, high), p| (low.min(p.y), high.max(p.y)))
}

#[test]
fn place_and_collisions_know_the_shown_form() {
    let mut doc = Document::default();
    let id = add(&mut doc, "block", block(), Transform::at(Vec3::Y * 7.0));
    key(&mut doc, id, "long", 1.0, |p| if p.y < 0.5 { Vec3::Y * -1.0 } else { Vec3::ZERO });
    for collision in [Collision::Convex, Collision::Box] {
        for (merge, collision_parts) in [(true, false), (true, true), (false, false)] {
            let options = Options { merge, collision, collision_parts, pivot: Pivot::Bottom, ..USUAL };
            let package = Package::new(&doc, None, options).unwrap();
            let body = &package.bodies[0];
            let (low, high) = heights(body.mesh.positions.iter().map(|&p| body.world.transform_point3(p)));
            assert!((low - 6.0).abs() < 1e-4 && (high - 9.0).abs() < 1e-4, "{merge} {collision_parts}: {low} {high}");
            let plain = Options { collision: Collision::None, ..options };
            let (low, high) = heights(file(&doc, plain).triangles(None).into_iter().flat_map(|t| t.0));
            assert!(low.abs() < 1e-4 && (high - 3.0).abs() < 1e-4, "{low} {high}");
        }
    }
}

/// Two bent sheets that touch each other at y = 0 without being connected.
fn lips() -> Mesh {
    const SIDES: u32 = 12;
    let mut mesh = Mesh::default();
    for side in [1.0, -1.0] {
        let base = mesh.positions.len() as u32;
        for i in 0..(SIDES + 1) * (SIDES + 1) {
            let (x, y) = ((i % (SIDES + 1)) as f32 / SIDES as f32, (i / (SIDES + 1)) as f32 / SIDES as f32);
            mesh.push_vertex(vec3(x, y * side, (x * 3.0).sin() * 0.3 - y * y * 0.4));
        }
        for i in (0..SIDES * SIDES).map(|i| base + i / SIDES * (SIDES + 1) + i % SIDES) {
            let (near, far) = ([i, i + 1], [i + SIDES + 2, i + SIDES + 1]);
            let mut verts = [near, far].concat();
            if side < 0.0 {
                verts.reverse();
            }
            mesh.push_face(verts, 0);
        }
    }
    mesh
}

#[test]
fn lips_stay_apart_far_away() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("lips");
    std::fs::create_dir_all(&dir).unwrap();
    let turned = Transform { position: vec3(7.3, 1.1, -3.7), rotation: vec3(20.0, 50.0, 5.0), scale: Vec3::splat(1.3) };
    for place in [Transform::default(), turned] {
        let mut doc = Document::default();
        let id = add(&mut doc, "mouth", Shape::Mesh(lips().into()), place);
        let count = lips().positions.len();
        // Only the lower lip moves.
        let moves = (0..count).map(|v| if v >= count / 2 { Vec3::Y * -0.5 } else { Vec3::ZERO }).collect();
        doc.insert_morph(id, "open", moves).unwrap();
        export(&doc, None, &dir.join("lips.glb"), Options { levels: 3, ..USUAL }).unwrap();
        for level in 1..=3 {
            let far = File::new(&std::fs::read(dir.join(format!("lips_LOD{level}.glb"))).unwrap());
            let part = &far.list("meshes")[0]["primitives"][0];
            let (points, ways) =
                (far.vectors(&part["attributes"]["POSITION"]), far.vectors(&part["targets"][0]["POSITION"]));
            let indices = far.numbers(&part["indices"]);
            assert!(indices.len() < lips().triangle_count() * 3 * 2 / 3, "{level}");
            assert_eq!(indices.len(), index(&far.list("accessors")[index(&part["indices"])]["count"]));
            for corners in indices.chunks(3).map(|t| [t[0], t[1], t[2]].map(|i| i as usize)) {
                let is_lower = corners.iter().map(|&i| points[i].y).sum::<f32>() < 0.0;
                let wanted = if is_lower { Vec3::Y * -0.5 } else { Vec3::ZERO };
                let found = corners.map(|i| ways[i]);
                assert!(found.iter().all(|w| w.distance(wanted) < 1e-4), "{level}: {found:?} instead of {wanted}");
            }
        }
    }
}

#[test]
fn keys_after_the_end_do_not_play() {
    let mut doc = Document::default();
    let id = head(&mut doc, "head", Transform::default());
    doc.set_morph(id, "tall", 0.6).unwrap();
    doc.add_rig(&[id], Template::Chain(1), "head", &mut Evaluator::default()).unwrap();
    doc.edit_rig(id, |rig| {
        rig.add_clip("short")?;
        rig.key_shape("short", 0, "wide", 0.0)?;
        rig.key_shape("short", 10, "wide", 1.0)?;
        rig.key_shape("short", 20, "tall", 0.0)?;
        rig.edit_clip("short", |clip| {
            clip.length = 15;
            Ok(())
        })
    })
    .unwrap();
    let (glb, fbx) = (file(&doc, USUAL), fbx_file(&doc, USUAL));
    let rig = doc.rig_of(id).unwrap().1;
    for frame in [0.0, 5.0, 10.0, 15.0] {
        let pose = Stance::As(Arc::new(rig.at_frame(rig.clip("short").unwrap(), frame)));
        let (wanted, moment) = (shown(&doc, pose), Some(("short", frame / 30.0 + 1e-6)));
        compare(&glb, moment, &wanted, 4e-3);
        compare_triangles(&fbx.triangles(moment), moment, &wanted, 4e-3);
    }
}
