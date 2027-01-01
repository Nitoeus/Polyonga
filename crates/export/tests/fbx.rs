//! FBX files, compared with what the editor shows.

mod common;

use common::fbx::{Fbx, Node, Value};
use common::models::{compare_triangles, fbx_file, person, shown};
use glam::{DVec3, Mat4, Quat, Vec3, vec3};
use polyonga_core::clip::Key;
use polyonga_core::geometry::Shape;
use polyonga_core::image::Image;
use polyonga_core::{Document, Easing, Object, ObjectId, Pattern, Stance, Texture, Transform};
use polyonga_export::{Collision, Engine, Options, Package, Selection, export, fbx};
use std::sync::Arc;

fn compare(file: &Fbx, moment: Option<(&str, f32)>, wanted: &[[Vec3; 3]], allowed: f32) {
    compare_triangles(&file.triangles(moment), moment, wanted, allowed);
}

fn add_box(doc: &mut Document, name: &str, color: &str, transform: Transform) -> ObjectId {
    let mut object = Object::new(name, Some(Shape::Box(Default::default())));
    object.colors = vec![doc.palette.resolve(color).unwrap()];
    object.transform = transform;
    doc.add(object).unwrap()
}

#[test]
fn clips_play_like_in_the_editor() {
    for scale in [Vec3::ONE, vec3(1.5, 0.8, 1.2), vec3(-1.0, 1.0, 1.0), vec3(1.0, 1.0, -2.0)] {
        let (doc, root) = person(scale);
        let file = fbx_file(&doc, Options::default());
        compare(&file, None, &shown(&doc, Stance::Rest), 1e-4);
        let rig = doc.rig_of(root).unwrap().1;
        for clip in rig.clips() {
            for part in [0.0, 0.2, 0.55, 1.0] {
                let frame = (clip.length as f32 * part).round();
                let pose = Arc::new(rig.at_frame(clip, frame));
                let moment = (clip.name.as_str(), frame / clip.rate as f32);
                compare(&file, Some(moment), &shown(&doc, Stance::As(pose)), 2e-3);
            }
        }
    }
}

#[test]
fn whole_turns_and_held_poses_are_kept() {
    let (mut doc, root) = person(Vec3::ONE);
    let find = |name: &str| doc.rig_of(root).unwrap().1.find(name).unwrap().id;
    let (arm, hips) = (find("left_upper_arm"), doc.rig_of(root).unwrap().1.bones()[0].id);
    doc.edit_rig(root, |rig| {
        rig.add_clip("spin")?;
        rig.edit_clip("spin", |clip| {
            (clip.length, clip.loops, clip.rate) = (24, false, 24);
            for frame in (0..=24).step_by(4) {
                // Goes through the angles where one rotation can be written in many ways.
                let turn = Quat::from_rotation_y(frame as f32 / 24.0 * std::f32::consts::TAU);
                clip.put(hips, Key { frame, turn, shift: Vec3::Y * frame as f32 * 0.02, easing: Easing::Linear });
            }
            for (frame, angle) in [(0, 0.0), (8, 1.5), (16, 0.5)] {
                let turn = Quat::from_rotation_z(angle);
                clip.put(arm, Key { frame, turn, shift: Vec3::ZERO, easing: Easing::Hold });
            }
            Ok(())
        })
    })
    .unwrap();
    let file = fbx_file(&doc, Options::default());
    let rig = doc.rig_of(root).unwrap().1;
    for frame in [0.0, 5.0, 5.5, 6.0, 7.9, 8.0, 12.0, 15.9, 17.5, 18.0, 24.0] {
        let pose = Arc::new(rig.at_frame(rig.clip("spin").unwrap(), frame));
        compare(&file, Some(("spin", frame / 24.0 + 1e-6)), &shown(&doc, Stance::As(pose)), 4e-3);
    }
}

#[test]
fn groups_and_skewed_places_stay_as_they_are() {
    let mut doc = Document::default();
    let turned = Transform { position: vec3(1.0, 2.0, 0.0), rotation: vec3(30.0, 50.0, 10.0), scale: Vec3::ONE };
    let a = add_box(&mut doc, "a", "red", turned);
    let b = add_box(&mut doc, "b", "blue", Transform::at(Vec3::X * 3.0));
    let group = doc.group(&[a, b], "pair", Vec3::ZERO).unwrap();
    let stretched = Transform { scale: vec3(1.0, 3.0, -0.5), ..Transform::at(Vec3::Z) };
    doc.set_transform(group, stretched).unwrap();
    compare(&fbx_file(&doc, Options::default()), None, &shown(&doc, Stance::Own), 1e-4);
    // Alone, the first box is a skewed one without a group.
    let alone = Fbx::new(&fbx::encode(&doc, &Selection::new(&doc, Some(&[a])).unwrap(), Options::default()).unwrap());
    let all = shown(&doc, Stance::Own);
    compare(&alone, None, &all[..12], 1e-4);
    let merged = fbx_file(&doc, Options { merge: true, scale: 2.0, ..Options::default() });
    let wanted: Vec<_> = all.iter().map(|t| t.map(|p| p * 2.0)).collect();
    compare(&merged, None, &wanted, 2e-4);
    assert_eq!((merged.all("Model").len(), merged.all("Material").len()), (1, 2));
}

#[test]
fn merged_skeletons_stand_next_to_the_rest() {
    let (mut doc, root) = person(vec3(-1.0, 1.0, 1.0));
    add_box(&mut doc, "stone", "red", Transform::at(Vec3::X * 5.0));
    let options = Options { collision: Collision::None, scale: 0.5, ..Options::preset(Engine::Unity) };
    let file = fbx_file(&doc, options);
    let points = || shown(&doc, Stance::Rest).into_iter().flatten();
    let (low, high) = (points().reduce(Vec3::min).unwrap(), points().reduce(Vec3::max).unwrap());
    let place = Mat4::from_scale(Vec3::splat(0.5)) * Mat4::from_translation(-((low + high) / 2.0).with_y(low.y));
    let moved = |t: &[Vec3; 3]| t.map(|p| place.transform_point3(p));
    compare(&file, None, &shown(&doc, Stance::Rest).iter().map(moved).collect::<Vec<_>>(), 2e-4);
    let rig = doc.rig_of(root).unwrap().1;
    let clip = &rig.clips()[1];
    let frame = (clip.length / 3) as f32;
    let pose = shown(&doc, Stance::As(Arc::new(rig.at_frame(clip, frame))));
    let moment = (clip.name.as_str(), frame / clip.rate as f32);
    compare(&file, Some(moment), &pose.iter().map(moved).collect::<Vec<_>>(), 2e-3);
}

#[test]
fn colors_and_pictures_are_in_the_file() {
    let mut doc = Document::default();
    let glass = doc.palette.resolve("blue").unwrap();
    let swatch = &mut doc.palette.swatches[usize::from(glass)];
    (swatch.opacity, swatch.metallic, swatch.roughness, swatch.emissive) = (0.4, 0.7, 0.5, 2.0);
    let linear = swatch.color.linear();
    add_box(&mut doc, "glass", "blue", Transform::default());
    let solid = add_box(&mut doc, "solid", "red", Transform::at(Vec3::X * 2.0));
    let clear = add_box(&mut doc, "clear", "red", Transform::at(Vec3::X * 4.0));
    let green = Image { width: 3, height: 5, rgba: [0, 255, 0, 255].repeat(15) };
    let half = Image { width: 2, height: 2, rgba: [0, 255, 0, 0].repeat(4) };
    for (id, name, image) in [(solid, "a picture.png", green), (clear, "a picture.png", half)] {
        let image = doc.add_image(name, image);
        doc.set_texture(id, Some(Texture { pattern: Pattern::Image(image), repeat: 3.0 })).unwrap();
    }
    let file = fbx_file(&doc, Options::default());

    let materials = file.all("Material");
    let names: Vec<&str> = materials.iter().map(|m| Fbx::name(m.1)).collect();
    assert_eq!(names, ["blue", "red", "red_2"], "programs mix up equal names");
    let glass = materials[0].1;
    let near = |a: f64, b: f64| (a - b).abs() < 1e-5;
    assert!(glass.setting("DiffuseColor").iter().zip(linear).all(|(a, b)| near(*a, b.into())));
    for (name, value) in [
        ("Opacity", 0.4),
        ("TransparencyFactor", 0.6),
        ("ReflectionFactor", 0.7),
        ("Shininess", 25.0),
        ("EmissiveFactor", 2.0),
    ] {
        assert!(near(glass.setting(name)[0], value), "{name}: {:?}", glass.setting(name));
    }
    assert_eq!(materials[1].1.setting("TransparentColor"), [0.0; 3]);

    let picture = |material: i64| {
        let (texture, node, setting) = file.below(material, "Texture")[0];
        assert_eq!(setting, "DiffuseColor");
        let video = file.below(texture, "Video")[0].1;
        assert_eq!(video.child("RelativeFilename").text(0), node.child("RelativeFilename").text(0));
        let Value::Bytes(png) = &video.child("Content").values[0] else { panic!("no picture") };
        (node.child("RelativeFilename").text(0).to_owned(), Image::from_png(png).unwrap())
    };
    assert!(file.below(materials[0].0, "Texture").is_empty());
    let (solid, clear) = (picture(materials[1].0), picture(materials[2].0));
    assert_eq!(solid.1.rgba[..4], [0, 255, 0, 255]);
    let red = doc.palette.get(doc.palette.find("red").unwrap()).color.0;
    assert_eq!(clear.1.rgba[..4], [red[0], red[1], red[2], 255], "the color is below a clear picture");
    assert!(solid.0.ends_with("_a_picture.png") && clear.0.ends_with("_a_picture_2.png"), "{} {}", solid.0, clear.0);

    let geometry = file.all("Geometry");
    assert!(geometry[0].1.find("LayerElementUV").is_none());
    let uvs = geometry[1].1.child("LayerElementUV");
    let (places, corners) = (uvs.child("UV").list(), uvs.child("UVIndex").list());
    assert_eq!(corners.len(), 36);
    assert!(corners.iter().all(|&i| (i as usize) < places.len() / 2));
    let lowest = places.chunks(2).map(|p| p[1]).fold(1.0, f64::min);
    assert!((-2.0..-1.5).contains(&lowest), "the picture repeats downwards: {lowest}");
}

#[test]
fn collisions_and_clips_have_names_that_engines_know() {
    let mut doc = Document::default();
    add_box(&mut doc, "stone wall", "red", Transform::default());
    let file = fbx_file(&doc, Options { merge: false, ..Options::preset(Engine::Unreal) });
    let models = file.all("Model");
    assert_eq!([Fbx::name(models[0].1), Fbx::name(models[1].1)], ["stone_wall", "UCX_stone_wall_00"]);
    let hidden = file.below(models[1].0, "Material")[0].1;
    assert_eq!((Fbx::name(hidden), &hidden.setting("Opacity")[..]), ("collision", &[0.0][..]));
    let is_hidden = |model: &Node| {
        let settings = &model.child("Properties70").children;
        settings.iter().any(|s| s.text(0) == "Visibility" && model.setting("Visibility") == [0.0])
    };
    assert!(models.iter().all(|m| !is_hidden(m.1)), "Unreal knows them by their names");

    // Unity only leaves out what the file hides, and complains about surfaces without normals.
    let file = fbx_file(&doc, Options { merge: false, ..Options::preset(Engine::Unity) });
    let models = file.all("Model");
    assert_eq!(Fbx::name(models[1].1), "stone_wall_collision_00");
    assert_eq!([is_hidden(models[0].1), is_hidden(models[1].1)], [false, true]);
    let hull = file.below(models[1].0, "Geometry")[0].1;
    let points: Vec<DVec3> = hull.child("Vertices").list().chunks(3).map(DVec3::from_slice).collect();
    let normals = hull.child("LayerElementNormal").child("Normals").list();
    let corners = hull.child("PolygonVertexIndex").list();
    assert_eq!(normals.len(), corners.len() * 3);
    let middle = points.iter().sum::<DVec3>() / points.len() as f64;
    for (&corner, normal) in corners.iter().zip(normals.chunks(3)) {
        let point = points[if corner < 0.0 { -corner - 1.0 } else { corner } as usize];
        assert!((point - middle).dot(DVec3::from_slice(normal)) > 0.0, "a side looks inwards");
    }

    let file = fbx_file(&person(Vec3::ONE).0, Options::preset(Engine::Godot));
    let clips: Vec<&str> = file.all("AnimationStack").iter().map(|s| Fbx::name(s.1)).collect();
    assert_eq!(clips.len(), 4);
    assert!(clips.iter().any(|c| c.ends_with("-loop")) && clips.iter().any(|c| !c.ends_with("-loop")));
    let takes = file.top.child("Takes").children.iter().filter(|c| c.name == "Take").count();
    assert_eq!(takes, clips.len());
}

#[test]
fn versions_for_far_away_are_fbx_files_too() {
    let (doc, _) = person(Vec3::ONE);
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("fbx");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("person.fbx");
    let options = Options { levels: 2, merge: true, ..Options::default() };
    let summary = export(&doc, None, &path, options).unwrap();
    assert_eq!((summary.clips, summary.levels.len()), (4, 2));
    let paths = Package::paths(&path, options);
    assert!(paths[2].ends_with("person_LOD2.fbx"));
    let counts = paths.iter().map(|p| Fbx::new(&std::fs::read(p).unwrap()).triangles(None).len());
    assert!(counts.eq(std::iter::once(summary.triangles).chain(summary.levels)));
}

/// Writes surfaces and skewed places for other programs when `POLYONGA_SHEET` names a folder.
#[test]
fn samples_for_other_programs() {
    let Some(dir) = std::env::var_os("POLYONGA_SHEET") else { return };
    let mut doc = Document::default();
    for (i, (color, values)) in
        [("blue", [0.0, 0.1, 0.0, 0.4]), ("yellow", [0.9, 0.3, 0.0, 1.0]), ("green", [0.0, 0.85, 2.0, 1.0])]
            .into_iter()
            .enumerate()
    {
        let index = doc.palette.resolve(color).unwrap();
        let swatch = &mut doc.palette.swatches[usize::from(index)];
        [swatch.metallic, swatch.roughness, swatch.emissive, swatch.opacity] = values;
        add_box(&mut doc, color, color, Transform::at(Vec3::X * i as f32 * 2.0));
    }
    let turned = Transform { rotation: vec3(30.0, 50.0, 10.0), ..Transform::at(Vec3::Z * 3.0) };
    let inner = add_box(&mut doc, "skewed", "red", turned);
    let group = doc.group(&[inner], "group", Vec3::ZERO).unwrap();
    doc.set_transform(group, Transform { scale: vec3(1.0, 3.0, 0.5), ..Transform::default() }).unwrap();
    let ids: Vec<ObjectId> = doc.objects().iter().filter(|o| !o.is_group()).map(|o| o.id).collect();
    for ending in ["glb", "fbx"] {
        let path = std::path::Path::new(&dir).join(format!("looks.{ending}"));
        let options = Options { collision: Collision::Box, ..Options::default() };
        export(&doc, Some(&ids), &path, options).unwrap();
    }
}
