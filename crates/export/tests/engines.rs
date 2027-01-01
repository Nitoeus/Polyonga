//! Files for game engines: merged models, pivots, versions for far away and collisions.

mod common;

use common::models::{compare, file, person, shown};
use common::{File, index};
use glam::{Mat4, Vec3, vec3};
use polyonga_core::geometry::Shape;
use polyonga_core::library::Library;
use polyonga_core::{Document, Lang, Object, ObjectId, Pattern, Stance, Texture, Transform};
use polyonga_export::{Collision, Engine, Options, Package, Pivot, Summary, export};
use std::sync::Arc;

type Triangles = Vec<[Vec3; 3]>;

/// A house and a mirrored car next to it.
fn street() -> Document {
    let library = Library::load_from("does-not-exist".into());
    let mut doc = Document::default();
    for (part, x) in [("building/house", 0.0), ("vehicles/car", 6.0)] {
        doc.add_part(library.find(part).unwrap(), Vec3::X * x, Lang::En).unwrap();
    }
    let car = doc.children(None).last().unwrap().id;
    let place =
        Transform { position: vec3(6.0, 0.0, 1.0), rotation: vec3(0.0, 30.0, 0.0), scale: vec3(-1.0, 1.0, 1.2) };
    doc.set_transform(car, place).unwrap();
    doc
}

fn moved(triangles: &Triangles, by: Mat4) -> Triangles {
    triangles.iter().map(|t| t.map(|p| by.transform_point3(p))).collect()
}

fn ends(triangles: impl IntoIterator<Item = [Vec3; 3]>) -> [Vec3; 2] {
    let points: Vec<Vec3> = triangles.into_iter().flatten().collect();
    [points.iter().copied().reduce(Vec3::min).unwrap(), points.iter().copied().reduce(Vec3::max).unwrap()]
}

fn mesh_nodes(file: &File) -> Vec<&str> {
    let nodes = file.list("nodes").iter().filter(|n| n.get("mesh").is_some());
    nodes.map(|n| n["name"].as_str().unwrap()).collect()
}

#[test]
fn a_merged_model_is_one_mesh_with_its_colors() {
    let doc = street();
    let split = file(&doc, Options::default());
    let one = file(&doc, Options { merge: true, ..Options::default() });
    compare(&one, None, &shown(&doc, Stance::Rest), 1e-4);
    assert_eq!((one.list("meshes").len(), one.list("nodes").len()), (1, 1));
    assert!(split.list("meshes").len() > 10);
    let primitives = one.list("meshes")[0]["primitives"].as_array().unwrap();
    assert_eq!(primitives.len(), one.list("materials").len(), "every color is drawn once");
    assert_eq!(one.list("materials").len(), split.list("materials").len());
}

#[test]
fn the_pivot_and_the_size_move_everything_alike() {
    let doc = street();
    let plain = shown(&doc, Stance::Rest);
    let [low, high] = ends(plain.iter().copied());
    let middle = (low + high) / 2.0;
    for (pivot, at) in [(Pivot::Bottom, middle.with_y(low.y)), (Pivot::Center, middle), (Pivot::Keep, Vec3::ZERO)] {
        let wanted = moved(&plain, Mat4::from_scale(Vec3::splat(2.0)) * Mat4::from_translation(-at));
        for merge in [false, true] {
            let options = Options { merge, pivot, scale: 2.0, ..Options::default() };
            compare(&file(&doc, options), None, &wanted, 3e-4);
        }
    }
}

#[test]
fn merged_skeletons_play_like_in_the_editor() {
    for scale in [vec3(1.5, 0.8, 1.2), vec3(-1.0, 1.0, 1.0)] {
        let (mut doc, root) = person(scale);
        let mut stone = Object::new("stone", Some(Shape::Box(Default::default())));
        stone.transform = Transform::at(Vec3::X * 5.0);
        doc.add(stone).unwrap();
        let rest = shown(&doc, Stance::Rest);
        let [low, high] = ends(rest.iter().copied());
        let place = Mat4::from_scale(Vec3::splat(0.5)) * Mat4::from_translation(-((low + high) / 2.0).with_y(low.y));
        let options = Options { scale: 0.5, collision: Collision::None, ..Options::preset(Engine::Unity) };
        let file = file(&doc, options);
        assert_eq!(file.list("skins").len(), 1);
        assert!(mesh_nodes(&file).contains(&doc.get(root).unwrap().name.as_str()));
        compare(&file, None, &moved(&rest, place), 2e-4);
        let rig = doc.rig_of(root).unwrap().1;
        let clip = &rig.clips()[1];
        let frame = (clip.length / 3) as f32;
        let pose = shown(&doc, Stance::As(Arc::new(rig.at_frame(clip, frame))));
        compare(&file, Some((&clip.name, frame / clip.rate as f32)), &moved(&pose, place), 2e-3);
    }
}

#[test]
fn versions_for_far_away_keep_the_look() {
    let (mut doc, root) = person(Vec3::ONE);
    let mut ball = Object::new("ball", Some(Shape::all().into_iter().find(|s| s.kind() == "sphere").unwrap()));
    ball.smooth = 50.0;
    ball.transform = Transform { scale: vec3(-1.0, 1.0, 2.0), ..Transform::at(Vec3::X * 4.0) };
    let ball = doc.add(ball).unwrap();
    doc.set_texture(ball, Some(Texture::new(Pattern::Checker))).unwrap();
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("levels");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("scene.glb");
    let options = Options { levels: 2, merge: true, ..Options::default() };
    let summary = export(&doc, None, &path, options).unwrap();
    let paths = Package::paths(&path, options);
    assert!(paths[1].ends_with("scene_LOD1.glb") && paths[2].ends_with("scene_LOD2.glb"));

    let files: Vec<File> = paths.iter().map(|p| File::new(&std::fs::read(p).unwrap())).collect();
    let counts: Vec<usize> = files.iter().map(|f| f.triangles(None).len()).collect();
    assert_eq!((counts[0], &counts[1..]), (summary.triangles, &summary.levels[..]));
    assert!(counts[1] <= counts[0] / 2 && counts[2] <= counts[0] / 4 && counts[2] > 50, "{counts:?}");
    assert!(mesh_nodes(&files[1]).contains(&"scene_LOD1"));
    let clip = doc.rig_of(root).unwrap().1.clips()[1].name.clone();
    for moment in [None, Some((clip.as_str(), 0.3))] {
        let [low, high] = ends(files[0].triangles(moment).into_iter().map(|t| t.0));
        for far in &files[1..] {
            let found = far.triangles(moment);
            let [a, b] = ends(found.iter().map(|t| t.0));
            assert!(a.distance(low) < 0.2 && b.distance(high) < 0.2, "{moment:?}: {low} {a}, {high} {b}");
            let behind = found.iter().filter(|(t, n)| (t[1] - t[0]).cross(t[2] - t[0]).dot(*n) < 0.0).count();
            assert!(behind * 50 < found.len(), "{behind} triangles are seen from behind");
            assert_eq!(far.list("materials").len(), files[0].list("materials").len());
        }
    }
    let [low, high] = ends(files[2].triangles(None).into_iter().map(|t| t.0).filter(|t| t[0].x > 3.0));
    assert!((high - low).z > 0.6, "the ball is still there: {low} {high}");
}

fn box_at(doc: &mut Document, name: &str, transform: Transform) -> ObjectId {
    let mut object = Object::new(name, Some(Shape::Box(Default::default())));
    object.transform = transform;
    doc.add(object).unwrap()
}

#[test]
fn collision_shapes_have_names_that_engines_know() {
    let mut doc = Document::default();
    doc.name = "yard".into();
    box_at(&mut doc, "stone wall", Transform::default());
    let place = Transform { rotation: vec3(0.0, 30.0, 0.0), ..Transform::at(Vec3::X * 3.0) };
    box_at(&mut doc, "stone wall", place);
    let names = |engine: Engine, collision: Collision, merge: bool, collision_parts: bool| {
        let file = file(&doc, Options { engine, collision, merge, collision_parts, ..Options::default() });
        // Nothing may be seen of them in programs that do not know them.
        let all = file.list("materials");
        assert_eq!((&all[1]["name"], &all[1]["alphaMode"]), (&"collision".into(), &"MASK".into()));
        mesh_nodes(&file).into_iter().map(str::to_owned).collect::<Vec<_>>()
    };
    use Collision::{Box, Convex};
    assert_eq!(
        names(Engine::Unreal, Convex, false, true),
        ["UCX_stone_wall_00", "stone_wall", "UCX_stone_wall_2_00", "stone_wall_2"]
    );
    assert_eq!(names(Engine::Unreal, Box, false, true)[0], "UBX_stone_wall_00");
    assert_eq!(names(Engine::Unreal, Box, true, false), ["UBX_yard_00", "yard"]);
    let turned = names(Engine::Unreal, Box, true, true);
    assert!(turned.len() == 3 && turned[..2].iter().all(|n| n.starts_with("UCX_")), "{turned:?}");
    assert!(names(Engine::Godot, Convex, false, true)[0].ends_with("-convcolonly"));
    assert_eq!(names(Engine::Any, Convex, false, true)[..2], ["stone wall_collision_00", "stone wall"]);
}

#[test]
fn collision_shapes_are_around_the_model() {
    let doc = street();
    for (collision, merge, collision_parts) in [
        (Collision::Box, false, true),
        (Collision::Convex, false, true),
        (Collision::Convex, true, true),
        (Collision::Convex, true, false),
        (Collision::Box, true, false),
    ] {
        let options =
            Options { collision, merge, collision_parts, pivot: Pivot::Bottom, scale: 3.0, ..Options::default() };
        let plain = file(&doc, Options { collision: Collision::None, ..options });
        let [low, high] = ends(plain.triangles(None).into_iter().map(|t| t.0));
        let file = file(&doc, options);
        // Only collision shapes are without normals.
        let bodies: Vec<_> = file.triangles(None).into_iter().filter(|t| t.1 == Vec3::ZERO).map(|t| t.0).collect();
        let [a, b] = ends(bodies.iter().copied());
        assert!(a.distance(low) < 0.05 && b.distance(high) < 0.05, "{options:?}: {low} {a}, {high} {b}");
        let inside = |t: &[Vec3; 3]| t[0].dot(t[1].cross(t[2])) / 6.0;
        assert!(bodies.iter().map(inside).sum::<f32>() > 0.0, "turned inside out");
    }
}

#[test]
fn models_with_a_skeleton_have_no_collision_shape() {
    let (doc, _) = person(Vec3::ONE);
    let package = Package::new(&doc, None, Options::preset(Engine::Unreal)).unwrap();
    assert!(package.bodies.is_empty());
    // In its current pose it is a model like any other.
    let options = Options { skeleton: false, ..Options::preset(Engine::Unreal) };
    assert!(!Package::new(&doc, None, options).unwrap().bodies.is_empty());
}

#[test]
fn godot_learns_which_clips_repeat() {
    let (mut doc, root) = person(Vec3::ONE);
    doc.duplicate(&[root]).unwrap();
    let file = file(&doc, Options::preset(Engine::Godot));
    let rig = doc.rig_of(root).unwrap().1;
    let names: Vec<&str> = file.list("animations").iter().map(|a| a["name"].as_str().unwrap()).collect();
    assert_eq!(names.len(), rig.clips().len() * 2);
    for (i, name) in names.iter().enumerate() {
        assert_eq!(name.ends_with("-loop"), rig.clips()[i % rig.clips().len()].loops, "{name}");
        assert!(!names[..i].contains(name));
    }
}

/// Writes models for other programs when `POLYONGA_SHEET` names a folder.
#[test]
fn samples_for_other_programs() {
    let Some(dir) = std::env::var_os("POLYONGA_SHEET") else { return };
    let dir = std::path::PathBuf::from(dir);
    let mut both = street();
    let (walker, _) = person(vec3(1.5, 0.8, 1.2));
    both.merge(&walker).unwrap();
    let wall = both.objects().iter().find(|o| !o.is_group()).unwrap().id;
    both.set_texture(wall, Some(Texture::new(Pattern::Checker))).unwrap();
    for engine in Engine::ALL {
        let options = Options { levels: 3, ..Options::preset(engine) };
        for ending in ["glb", "fbx"] {
            export(&both, None, &dir.join(format!("game_{}.{ending}", engine.id())), options).unwrap();
        }
    }
    let split = Options { merge: false, collision: Collision::Box, ..Options::preset(Engine::Unreal) };
    export(&both, None, &dir.join("game_split.glb"), split).unwrap();
}

#[test]
fn the_summary_counts_everything() {
    let doc = street();
    let package = Package::new(&doc, None, Options { levels: 9, ..Options::preset(Engine::Unity) }).unwrap();
    let Summary { triangles, bones, clips, levels, bodies } = package.summary();
    assert_eq!((bones, clips, levels.len()), (0, 0, 3), "there are never more than three");
    assert!(levels[0] < triangles && levels[2] < levels[1]);
    let file = file(&doc, Options::preset(Engine::Unity));
    assert_eq!(bodies, mesh_nodes(&file).len() - 1);
    let root = index(&file.json["scenes"][0]["nodes"][0]);
    assert_eq!(file.list("nodes")[root]["children"].as_array().unwrap().len(), bodies);
}
