//! FBX files of Blender next to a GLB file of the same scene. foreign_fbx.py makes them.

mod common;

use common::models::shown;
use glam::{Quat, Vec3};
use polyonga_core::{Document, Rig, Stance};
use polyonga_export::{Imported, Options, import};
use std::path::Path;
use std::sync::Arc;

/// Middle and area of all triangles, which do not depend on how faces are cut.
fn body(triangles: &[[Vec3; 3]]) -> (Vec3, f32) {
    let area = |[a, b, c]: &[Vec3; 3]| (b - a).cross(c - a).length() * 0.5;
    let whole: f32 = triangles.iter().map(area).sum();
    let middle = triangles.iter().map(|t| (t[0] + t[1] + t[2]) / 3.0 * area(t)).sum::<Vec3>() / whole;
    (middle, whole)
}

/// Largest distance from a corner of one model to the closest corner of the other.
fn gap(from: &[[Vec3; 3]], to: &[[Vec3; 3]]) -> f32 {
    let near = |p: &Vec3| to.iter().flatten().map(|q| p.distance(*q)).fold(f32::MAX, f32::min);
    from.iter().flatten().map(near).fold(0.0, f32::max)
}

fn check(what: &str, a: &[[Vec3; 3]], b: &[[Vec3; 3]], allowed: f32) {
    let ((one, size), (other, other_size)) = (body(a), body(b));
    let gaps = [gap(a, b), gap(b, a)];
    println!("{what}: corners {gaps:?}, middle {}, area {size} {other_size}", one.distance(other));
    assert!(gaps.iter().all(|g| *g < allowed), "{what}: {gaps:?}");
    assert!((size - other_size).abs() < size * 0.01 && one.distance(other) < allowed * 2.0, "{what}");
}

fn tree(doc: &Document) {
    for o in doc.objects() {
        let faces = o.shape.as_ref().map_or(0, |s| s.build().faces.len());
        let color = o.colors.first().map(|&c| doc.palette.get(c).clone());
        println!("  {:?} {} in {:?}: {faces} faces, {:?} smooth {}", o.id, o.name, o.parent, o.transform, o.smooth);
        println!("      {color:?}");
        if let Some(rig) = &o.rig {
            for b in rig.bones() {
                println!("      bone {} in {:?} {} -> {}", b.name, b.parent, b.head, b.tail);
            }
            for c in rig.clips() {
                println!("      clip {} {} {} {}", c.name, c.rate, c.length, c.loops);
            }
        }
    }
}

/// Corners of the surface with a picture, each with its color in the picture.
fn rug(doc: &Document) -> Vec<([i32; 3], [i32; 2])> {
    let file = common::models::file(doc, Options::default());
    let node = file.list("nodes").iter().find(|n| n["name"] == "Rug").unwrap();
    let primitive = &file.list("meshes")[node["mesh"].as_u64().unwrap() as usize]["primitives"][0]["attributes"];
    let (points, places) = (file.vectors(&primitive["POSITION"]), file.numbers(&primitive["TEXCOORD_0"]));
    let turn = Quat::from_array(
        node["rotation"]
            .as_array()
            .map_or([0.0, 0.0, 0.0, 1.0], |r| std::array::from_fn(|i| r[i].as_f64().unwrap() as f32)),
    );
    let round = |n: f32| (n * 100.0).round() as i32;
    let one = |(p, c): (&Vec3, &[f32])| ((turn * *p).to_array().map(round), [round(c[0]), round(c[1])]);
    let mut out: Vec<_> = points.iter().zip(places.chunks(2)).map(one).collect();
    out.sort_unstable();
    out
}

#[test]
#[ignore = "needs a folder with files of Blender in POLYONGA_FOREIGN"]
fn scenes_of_blender_look_the_same() {
    let folder = std::env::var("POLYONGA_FOREIGN").unwrap();
    let folder = Path::new(&folder);
    let wanted = import(&folder.join("scene.glb")).unwrap().doc;
    println!("scene.glb");
    tree(&wanted);
    for name in ["plain", "units", "applied", "zup", "faces"] {
        let Imported { doc, notes } = import(&folder.join(format!("{name}.fbx"))).unwrap();
        let pictures = |doc: &Document| doc.images().iter().map(|i| i.name.clone()).collect::<Vec<_>>();
        println!("{name}: {notes:?}, pictures {:?} {:?}", pictures(&doc), pictures(&wanted));
        assert_eq!(rug(&doc), rug(&wanted), "{name}");
        tree(&doc);
        check(name, &shown(&doc, Stance::Own), &shown(&wanted, Stance::Own), 1e-3);
        let rig = |doc: &Document| doc.objects().iter().find_map(|o| o.rig.clone()).unwrap();
        let (rig, wanted_rig) = (rig(&doc), rig(&wanted));
        for clip in rig.clips() {
            let clip_name = clip.name.as_str();
            assert!(wanted_rig.clip(clip_name).is_some(), "{clip_name}");
            for frame in [0.0, 5.0, 12.0, 20.0] {
                let stance = |rig: &Rig| Stance::As(Arc::new(rig.at_frame(rig.clip(clip_name).unwrap(), frame)));
                check(clip_name, &shown(&doc, stance(&rig)), &shown(&wanted, stance(&wanted_rig)), 5e-3);
            }
        }
    }
}
