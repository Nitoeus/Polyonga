//! Shape keys in FBX files: what is written, compared with what the editor shows, and what is
//! read again.

mod common;

use common::fbx::{Fbx, Node};
use common::keys::{add, clips, head, key, mesh, talking, tall, wide};
use common::models::{compare_triangles, fbx_file, shown};
use glam::{DVec3, Vec3, vec3};
use polyonga_core::geometry::Shape;
use polyonga_core::{Document, Evaluator, Stance, Transform};
use polyonga_export::{Imported, Options, Package, Selection, export, fbx, fbx_import};
use std::sync::Arc;

fn plain() -> Options {
    Options { skeleton: true, ..Options::default() }
}

/// Objects of a kind of deformer.
fn deformers<'a>(file: &'a Fbx, detail: &str) -> Vec<(i64, &'a Node)> {
    file.all("Deformer").into_iter().filter(|d| d.1.text(2) == detail).collect()
}

fn vectors(node: &Node, name: &str) -> Vec<Vec3> {
    node.child(name).list().chunks(3).map(|v| DVec3::from_slice(v).as_vec3()).collect()
}

/// Moments of a clip: seconds and the triangles that the editor shows then.
fn moments(doc: &Document, root: polyonga_core::ObjectId, clip: &str) -> Vec<(f32, Vec<[Vec3; 3]>)> {
    let rig = doc.rig_of(root).unwrap().1;
    let clip = rig.clip(clip).unwrap();
    let frames = [0.0, 1.0, 2.9, 3.0, 7.0, 11.9, 12.0, 15.5, 19.9, 20.0, 24.0];
    let one = |frame: f32| {
        let pose = Arc::new(rig.at_frame(clip, frame));
        (frame / clip.rate as f32 + 1e-6, shown(doc, Stance::As(pose)))
    };
    frames.map(one).into()
}

#[test]
fn every_key_is_a_channel_with_a_shape() {
    let mut doc = Document::default();
    let id = head(&mut doc, "head", Transform::default());
    key(&mut doc, id, "nothing", 1.0, |_| Vec3::ZERO);
    key(&mut doc, id, "Head_Keys.x", 0.0, |_| Vec3::Y);
    let file = fbx_file(&doc, Options::default());
    let blends = deformers(&file, "BlendShape");
    let surface = file.all("Geometry").into_iter().find(|g| g.1.text(2) == "Mesh").unwrap();
    assert_eq!((blends.len(), file.below(surface.0, "Deformer")[0].0), (1, blends[0].0));
    // Unreal cuts the name of this one from those of the keys.
    assert_eq!(Fbx::name(blends[0].1), "head_keys_");

    let channels = file.below(blends[0].0, "Deformer");
    let names: Vec<&str> = channels.iter().map(|c| Fbx::name(c.1)).collect();
    assert_eq!(names, ["tall", "wide", "nothing", "Head_Keys.x"]);
    let values: Vec<f64> = channels.iter().map(|c| c.1.setting("DeformPercent")[0]).collect();
    assert_eq!(values, [25.0, 0.0, 100.0, 0.0]);
    let points = vectors(surface.1, "Vertices");
    for ((channel, node, _), way) in channels.iter().zip([tall, wide, |_| Vec3::ZERO, |_| Vec3::Y]) {
        assert_eq!(node.child("FullWeights").list(), [100.0]);
        let shape = file.below(*channel, "Geometry")[0].1;
        assert_eq!((shape.text(2), shape.child("Version").number(0)), ("Shape", 100.0));
        let listed: Vec<usize> = shape.child("Indexes").list().iter().map(|&i| i as usize).collect();
        let ways = vectors(shape, "Vertices");
        assert_eq!((listed.len(), vectors(shape, "Normals").len()), (ways.len(), ways.len()));
        for (i, point) in points.iter().enumerate() {
            let wanted = way(*point / 100.0) * 100.0;
            let found = listed.iter().position(|&l| l == i).map_or(Vec3::ZERO, |at| ways[at]);
            assert!(found.distance(wanted) < 1e-2, "{} {i}: {found} {wanted}", Fbx::name(node));
        }
    }
    let empty = file.below(channels[2].0, "Geometry")[0].1;
    assert_eq!(empty.child("Indexes").list(), [0.0], "some programs refuse a shape without points");

    let count = |kind: &str| {
        let all = &file.top.child("Definitions").children;
        all.iter().find(|d| d.name == "ObjectType" && d.text(0) == kind).unwrap().child("Count").number(0)
    };
    assert_eq!((count("Deformer"), count("Geometry")), (5.0, 5.0));
}

#[test]
fn shapes_say_how_the_normals_change() {
    let mut doc = Document::default();
    let id = head(&mut doc, "head", Transform::default());
    let file = fbx_file(&doc, Options::default());
    let channel = deformers(&file, "BlendShapeChannel")[0].0;
    let shape = file.below(channel, "Geometry")[0].1;
    let surface = file.all("Geometry").into_iter().find(|g| g.1.text(2) == "Mesh").unwrap().1;
    // The same model in the whole form.
    doc.set_morph(id, "tall", 1.0).unwrap();
    let whole = Evaluator::default().posed(&doc, id);
    let (points, normals) = (vectors(surface, "Vertices"), vectors(surface.child("LayerElementNormal"), "Normals"));
    let corners: Vec<f64> = surface.child("PolygonVertexIndex").list().to_vec();
    let rest = mesh(&doc, id);
    let mut largest = 0.0_f32;
    for (&i, bend) in shape.child("Indexes").list().iter().zip(vectors(shape, "Normals")) {
        let corner = corners.iter().position(|&c| c == i || -c - 1.0 == i).unwrap();
        let point = points[i as usize] / 100.0;
        let vertex = rest.positions.iter().position(|p| p.distance(point) < 1e-5).unwrap() as u32;
        let face = rest.faces.iter().position(|f| f.verts.contains(&vertex)).unwrap();
        let wanted = whole.normal(face, vertex);
        assert!((normals[corner] + bend).distance(wanted) < 1e-3, "{point}: {bend}");
        largest = largest.max(bend.length());
    }
    assert!(largest > 0.1, "{largest}");
}

#[test]
fn clips_move_bones_and_shape_keys() {
    for scale in [Vec3::ONE, vec3(1.5, 0.8, 1.2), vec3(-1.0, 1.0, 1.0)] {
        let (doc, root) = talking(scale);
        for merge in [false, true] {
            let file = fbx_file(&doc, Options { merge, ..plain() });
            assert_eq!((deformers(&file, "Skin").len(), deformers(&file, "BlendShape").len()), (1, 1));
            compare_triangles(&file.triangles(None), None, &shown(&doc, Stance::Rest), 1e-4);
            for clip in ["bend", "talk", "both"] {
                for (seconds, wanted) in moments(&doc, root, clip) {
                    let moment = Some((clip, seconds));
                    compare_triangles(&file.triangles(moment), moment, &wanted, 4e-3);
                }
            }
            // Every clip sets every key, so that nothing stays from the clip before.
            let nodes = file.all("AnimationCurveNode").into_iter().filter(|n| Fbx::name(n.1) == "DeformPercent");
            assert_eq!(nodes.count(), 6);
        }
    }
}

#[test]
fn clips_with_only_shape_keys_are_written() {
    let (mut doc, root) = talking(Vec3::ONE);
    doc.edit_rig(root, |rig| {
        rig.delete_clip("bend")?;
        rig.delete_clip("both")
    })
    .unwrap();
    let file = fbx_file(&doc, plain());
    assert_eq!(file.all("AnimationStack").len(), 1);
    assert!(file.all("AnimationCurveNode").iter().all(|n| Fbx::name(n.1) == "DeformPercent"));
    for (seconds, wanted) in moments(&doc, root, "talk") {
        let moment = Some(("talk", seconds));
        compare_triangles(&file.triangles(moment), moment, &wanted, 1e-3);
    }
}

#[test]
fn merged_shapes_share_their_keys() {
    let mut doc = Document::default();
    let turned =
        Transform { rotation: vec3(0.0, 90.0, 20.0), scale: vec3(-2.0, 1.0, 1.0), ..Transform::at(Vec3::X * 4.0) };
    head(&mut doc, "one", Transform::default());
    let other = add(&mut doc, "two", Shape::Box(Default::default()), turned);
    key(&mut doc, other, "tall", 0.25, tall);
    key(&mut doc, other, "own", 0.6, |p| p * 0.5);
    add(&mut doc, "three", Shape::Box(Default::default()), Transform::at(Vec3::X * -4.0));
    let file = fbx_file(&doc, Options { merge: true, scale: 2.0, ..Options::default() });
    let names: Vec<&str> = deformers(&file, "BlendShapeChannel").iter().map(|c| Fbx::name(c.1)).collect();
    assert_eq!(names, ["tall", "wide", "own"]);
    let wanted: Vec<_> = shown(&doc, Stance::Rest).iter().map(|t| t.map(|p| p * 2.0)).collect();
    compare_triangles(&file.triangles(None), None, &wanted, 1e-3);
}

#[test]
fn versions_for_far_away_keep_their_keys() {
    let (doc, root) = talking(Vec3::ONE);
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("morphs_fbx");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("head.fbx");
    let options = Options { levels: 1, ..plain() };
    let summary = export(&doc, None, &path, options).unwrap();
    assert_eq!(summary.clips, 3);
    let far = Fbx::new(&std::fs::read(&Package::paths(&path, options)[1]).unwrap());
    let height = |triangles: &[[Vec3; 3]]| triangles.iter().flatten().map(|p| p.y).fold(f32::MIN, f32::max);
    let found = |seconds: f32| {
        let all: Vec<_> = far.triangles(Some(("talk", seconds))).into_iter().map(|t| t.0).collect();
        height(&all)
    };
    let all = moments(&doc, root, "talk");
    for (seconds, wanted) in [&all[0], &all[4]] {
        assert!((found(*seconds) - height(wanted)).abs() < 0.03, "{} {}", found(*seconds), height(wanted));
    }
}

fn again(doc: &Document, options: Options) -> Imported {
    let bytes = fbx::encode(doc, &Selection::new(doc, None).unwrap(), options).unwrap();
    let copy = fbx_import::read(&bytes, "copy", None).unwrap();
    assert!(copy.notes.is_empty(), "{:?}", copy.notes);
    copy
}

// From here on the reader of GLB files has to know shape keys as well.

#[test]
fn keys_come_back() {
    for scale in [Vec3::ONE, vec3(-1.5, 1.0, 1.0)] {
        let (doc, _) = talking(scale);
        let copy = again(&doc, plain()).doc;
        let id = copy.objects().iter().find(|o| !o.morphs().is_empty()).expect("shape keys").id;
        let keys = copy.get(id).unwrap().morphs();
        let found: Vec<(&str, f32)> = keys.iter().map(|k| (k.name.as_str(), k.value)).collect();
        assert_eq!(found, [("tall", 0.25), ("wide", 0.0)]);
        let rig = copy.rig_of(id).unwrap().1.clone();
        for clip in doc.rig_of(doc.objects()[0].id).unwrap().1.clips() {
            let new = rig.clip(&clip.name).unwrap();
            assert_eq!((new.rate, new.length, new.loops), (clip.rate, clip.length, false), "{}", clip.name);
            for (seconds, wanted) in moments(&doc, doc.objects()[0].id, &clip.name) {
                let pose = Arc::new(rig.at_frame(new, seconds * clip.rate as f32));
                let found: Vec<_> = shown(&copy, Stance::As(pose)).into_iter().map(|t| (t, Vec3::ZERO)).collect();
                compare_triangles(&found, Some((&clip.name, seconds)), &wanted, 5e-3);
            }
        }
        let held = rig.find_shape("wide").map(|s| rig.clip("both").unwrap().track(s.id).unwrap().keys().len());
        assert!(held.unwrap() <= 4, "a jump needs no more keys: {held:?}");
    }
}

#[test]
fn keys_of_models_without_a_skeleton_come_back() {
    let mut doc = Document::default();
    head(&mut doc, "one", Transform::default());
    let box_id = add(&mut doc, "two", Shape::Box(Default::default()), Transform::at(Vec3::X * 3.0));
    key(&mut doc, box_id, "own", 0.6, |p| p * 0.5);
    let copy = again(&doc, Options::default()).doc;
    // Bent faces can be cut in two ways, so only the corners are compared.
    let (found, wanted) = (shown(&copy, Stance::Own), shown(&doc, Stance::Own));
    let has = |all: &[[Vec3; 3]], point: &Vec3| all.iter().flatten().any(|p| p.distance(*point) < 1e-4);
    assert_eq!(found.len(), wanted.len());
    assert!(found.iter().flatten().all(|p| has(&wanted, p)) && wanted.iter().flatten().all(|p| has(&found, p)));
    let values: Vec<f32> = copy.objects().iter().flat_map(|o| o.morphs()).map(|k| k.value).collect();
    assert!([0.25, 0.0, 0.6].iter().zip(&values).all(|(a, b)| (a - b).abs() < 1e-5), "{values:?}");
}

#[test]
fn several_parts_of_a_model_share_a_clip() {
    let mut doc = Document::default();
    let one = head(&mut doc, "one", Transform::default());
    let two = head(&mut doc, "two", Transform::at(Vec3::X * 3.0));
    let group = doc.group(&[one, two], "pair", Vec3::ZERO).unwrap();
    doc.add_rig(&[group], polyonga_core::geometry::rig::fit::Template::Chain(2), "pair", &mut Evaluator::default())
        .unwrap();
    clips(&mut doc, group);
    let copy = again(&doc, plain()).doc;
    let rig = copy.objects().iter().find_map(|o| o.rig.clone()).unwrap();
    let names: Vec<&str> = rig.shapes().iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["tall", "wide"]);
    for (seconds, wanted) in moments(&doc, group, "both") {
        let pose = Arc::new(rig.at_frame(rig.clip("both").unwrap(), seconds * 24.0));
        let found: Vec<_> = shown(&copy, Stance::As(pose)).into_iter().map(|t| (t, Vec3::ZERO)).collect();
        compare_triangles(&found, Some(("both", seconds)), &wanted, 5e-3);
    }
}
