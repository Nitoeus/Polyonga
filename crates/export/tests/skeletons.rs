//! Skeletons and clips in exported models, compared with what the editor shows.

mod common;

use common::models::{compare, file, person, shown};
use common::{File, index};
use glam::{Quat, Vec3, vec3};
use polyonga_core::clip::Key;
use polyonga_core::geometry::Shape;
use polyonga_core::library::Library;
use polyonga_core::{Document, Easing, Lang, Object, ObjectId, Stance, Starter, Transform};
use polyonga_export::{Options, Selection, Summary, export, glb};
use std::sync::Arc;

#[test]
fn clips_play_like_in_the_editor() {
    // Stretched models bend differently, because their bones are measured in meters.
    for scale in [Vec3::ONE, vec3(1.5, 0.8, 1.2), vec3(-1.0, 1.0, 1.0), vec3(1.0, 1.0, -2.0)] {
        let (doc, root) = person(scale);
        let file = file(&doc, Options::default());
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
fn every_clip_sets_the_same_bones_with_few_keys() {
    let (doc, root) = person(Vec3::ONE);
    let file = file(&doc, Options::default());
    let targets = |name: &str| -> Vec<(usize, String)> {
        let channels = file.animation(name)["channels"].as_array().unwrap();
        let target = |c: &serde_json::Value| (index(&c["target"]["node"]), c["target"]["path"].to_string());
        channels.iter().map(target).collect()
    };
    let idle = targets("idle");
    let (mut all, mut possible) = (0, 0);
    for starter in Starter::ALL {
        assert_eq!(targets(starter.kind()), idle);
        let clip = doc.rig_of(root).unwrap().1.clip(starter.kind()).unwrap().clone();
        let samplers = file.animation(starter.kind())["samplers"].as_array().unwrap();
        all += samplers.iter().map(|s| file.numbers(&s["input"]).len()).sum::<usize>();
        possible += samplers.len() * (clip.length as usize + 1);
        for sampler in samplers {
            let times = file.numbers(&sampler["input"]);
            assert_eq!((times[0], *times.last().unwrap()), (0.0, clip.seconds()));
        }
    }
    assert!(all * 4 < possible * 3, "{all} of {possible}");
}

#[test]
fn a_held_pose_jumps_to_the_next_key() {
    let (mut doc, root) = person(Vec3::ONE);
    let arm = doc.rig_of(root).unwrap().1.find("left_upper_arm").unwrap().id;
    doc.edit_rig(root, |rig| {
        rig.add_clip("steps")?;
        rig.edit_clip("steps", |clip| {
            (clip.length, clip.loops) = (20, false);
            for (frame, angle) in [(0, 0.0), (8, 1.5), (16, 0.5)] {
                let turn = Quat::from_rotation_z(angle);
                clip.put(arm, Key { frame, turn, shift: Vec3::ZERO, easing: Easing::Hold });
            }
            Ok(())
        })
    })
    .unwrap();
    let file = file(&doc, Options::default());
    let rig = doc.rig_of(root).unwrap().1;
    for frame in [0.0, 5.0, 7.9, 8.0, 12.0, 15.9, 16.0, 20.0] {
        let pose = Arc::new(rig.at_frame(rig.clip("steps").unwrap(), frame));
        compare(&file, Some(("steps", frame / 30.0 + 1e-6)), &shown(&doc, Stance::As(pose)), 2e-3);
    }
}

#[test]
fn without_the_skeleton_the_current_pose_is_written() {
    let (mut doc, root) = person(Vec3::ONE);
    let arm = doc.rig_of(root).unwrap().1.find("left_upper_arm").unwrap().id;
    doc.edit_rig(root, |rig| rig.set_turn(arm, Quat::from_rotation_z(1.2), false)).unwrap();
    let plain = file(&doc, Options { skeleton: false, ..Options::default() });
    assert!(plain.list("skins").is_empty() && plain.list("animations").is_empty());
    compare(&plain, None, &shown(&doc, Stance::Own), 1e-4);
    // The pose of the moment does not change a file with a skeleton.
    compare(&file(&doc, Options::default()), None, &shown(&doc, Stance::Rest), 1e-4);
}

#[test]
fn parts_and_neighbors_of_a_model_stay_in_place() {
    let (mut doc, root) = person(Vec3::ONE);
    let mut stone = Object::new("stone", Some(Shape::Box(Default::default())));
    stone.transform = Transform::at(Vec3::X * 5.0);
    let stone = doc.add(stone).unwrap();
    let group = doc.group(&[root, stone], "level", Vec3::Y).unwrap();
    let place = Transform { position: vec3(0.0, 0.0, 3.0), rotation: vec3(0.0, 40.0, 0.0), scale: Vec3::splat(2.0) };
    doc.set_transform(group, place).unwrap();
    let all = file(&doc, Options::default());
    compare(&all, None, &shown(&doc, Stance::Rest), 2e-4);
    assert_eq!(all.list("skins").len(), 1);

    // The model alone keeps its place, and a single part has no skeleton of its own.
    let only = |id: ObjectId| {
        let selection = Selection::new(&doc, Some(&[id])).unwrap();
        File::new(&glb::encode(&doc, &selection, Options::default()).unwrap())
    };
    let alone = only(root).triangles(None);
    let whole = all.triangles(None);
    let is_there = |t: &([Vec3; 3], Vec3)| whole.iter().any(|w| w.0[0].distance(t.0[0]) < 1e-3);
    assert!(!alone.is_empty() && alone.iter().all(is_there));
    let part = doc.children(Some(root)).next().unwrap().id;
    assert!(only(part).list("skins").is_empty());
}

#[test]
fn two_models_keep_their_clips_apart() {
    let (mut doc, root) = person(Vec3::ONE);
    let copy = doc.duplicate(&[root]).unwrap()[0];
    doc.set_transform(copy, Transform::at(Vec3::X * 3.0)).unwrap();
    let file = file(&doc, Options::default());
    assert_eq!((file.list("skins").len(), file.list("animations").len()), (2, 8));
    let mut names: Vec<_> = file.list("animations").iter().map(|a| a["name"].as_str().unwrap()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), 8, "{names:?}");
}

#[test]
fn the_summary_tells_what_is_in_the_file() {
    let (doc, _) = person(Vec3::ONE);
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("skeletons");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("person.glb");
    let with = export(&doc, None, &path, Options::default()).unwrap();
    assert_eq!((with.clips, with.bones > 15), (4, true));
    let without = export(&doc, None, &path, Options { skeleton: false, ..Options::default() }).unwrap();
    assert_eq!(without, Summary { triangles: with.triangles, ..Summary::default() });
    let stl = export(&doc, None, &path.with_extension("stl"), Options::default()).unwrap();
    assert_eq!(stl, without);
}

/// Writes models for other programs, with the size they have to have at some moments, when
/// `POLYONGA_SHEET` names a folder.
#[test]
fn samples_for_other_programs() {
    let Some(dir) = std::env::var_os("POLYONGA_SHEET") else { return };
    let dir = std::path::PathBuf::from(dir);
    let stretched = person(vec3(1.5, 0.8, 1.2)).0;
    let mirrored = person(vec3(-1.0, 1.0, 1.0)).0;
    let (mut level, root) = person(Vec3::ONE);
    let copy = level.duplicate(&[root]).unwrap()[0];
    level.set_transform(copy, Transform::at(Vec3::X * 4.0)).unwrap();
    let library = Library::load_from("does-not-exist".into());
    let mut parts = Document::default();
    for (i, part) in library.kits.iter().flat_map(|k| &k.parts).enumerate() {
        parts.add_part(part, vec3((i % 8) as f32 * 6.0, 0.0, (i / 8) as f32 * 6.0), Lang::En).unwrap();
    }
    let person = person(Vec3::ONE).0;
    let all =
        [("person", person), ("stretched", stretched), ("mirrored", mirrored), ("level", level), ("parts", parts)];
    for (name, doc) in all {
        for ending in ["glb", "fbx"] {
            export(&doc, None, &dir.join(format!("{name}.{ending}")), Options::default()).unwrap();
        }
        let mut sizes = Vec::new();
        for rig in doc.objects().iter().filter_map(|o| o.rig.as_ref()).take(1) {
            for (clip, part) in rig.clips().iter().flat_map(|c| [(c, 0.25), (c, 0.5), (c, 0.8)]) {
                let frame = (clip.length as f32 * part).round();
                let points = || shown(&doc, Stance::As(Arc::new(rig.at_frame(clip, frame)))).into_iter().flatten();
                let (low, high) = (points().reduce(Vec3::min).unwrap(), points().reduce(Vec3::max).unwrap());
                sizes.push(serde_json::json!({ "clip": clip.name, "frame": frame, "low": low, "high": high }));
            }
        }
        std::fs::write(dir.join(format!("{name}.json")), serde_json::to_vec(&sizes).unwrap()).unwrap();
    }
}
