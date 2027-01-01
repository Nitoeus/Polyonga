//! Ready movements, clips in a mirror, and the check of loops.

use glam::{Quat, Vec3, vec3};
use polyonga_core::clip::{Clip, Easing, Key, Starter};
use polyonga_core::geometry::Shape;
use polyonga_core::geometry::rig::fit::Template;
use polyonga_core::{Evaluator, Object, ObjectId, Rig, Session, project};
use std::sync::Arc;

/// Something with the skeleton of a person, at different sizes of its axes.
fn person(scale: f32, template: Template) -> (Session, ObjectId) {
    let mut session = Session::default();
    let shape = Shape::all().into_iter().find(|s| s.kind() == "sphere").unwrap();
    let mut object = Object::new("body", Some(shape));
    object.transform.scale = Vec3::splat(scale);
    let id = session.edit(|doc| doc.add(object)).unwrap();
    session.edit(|doc| doc.add_rig(&[id], template, "body", &mut Evaluator::default())).unwrap();
    (session, id)
}

fn all(session: &mut Session, id: ObjectId) -> Arc<Rig> {
    let (root, unit) = (session.doc().rig_of(id).unwrap().0, session.doc().rig_space(id).unit);
    let add = |rig: &mut Rig| Starter::ALL.into_iter().try_for_each(|s| rig.add_starter(s, s.kind(), unit));
    session.edit(|doc| doc.edit_rig(root, add)).unwrap();
    session.doc().rig_of(id).unwrap().1.clone()
}

#[test]
fn ready_clips_repeat_without_a_jump() {
    let (mut session, id) = person(1.0, Template::Person);
    let rig = all(&mut session, id);
    assert!(rig.is_person());
    for clip in rig.clips() {
        assert!(clip.keys().all(|k| k.1 <= clip.length), "{}", clip.name);
        assert_eq!(clip.loops, clip.name != "jump");
        assert!(clip.seam().is_smooth(), "{}: {:?}", clip.name, clip.seam());
    }
    // They are saved like all clips.
    let text = project::to_json(session.doc()).unwrap();
    assert_eq!(project::from_json(&text).unwrap().rig_of(id).unwrap().1.clips(), rig.clips());
}

#[test]
fn feet_stay_above_the_ground() {
    for scale in [1.0, 3.0] {
        let (mut session, id) = person(scale, Template::Person);
        let rig = all(&mut session, id);
        let unit = session.doc().rig_space(id).unit;
        let rest = rig.segments(unit);
        let feet = ["left_foot", "right_foot"].map(|name| rig.index(rig.find(name).unwrap().id).unwrap());
        let leg = rest[0].head.y - rest[feet[0]].head.y;
        let lowest = |clip: &Clip, frame: f32| {
            let posed = rig.at_frame(clip, frame).posed(unit);
            let rise = |i: usize| (posed[i].head.y - rest[i].head.y).min(posed[i].tail.y - rest[i].tail.y);
            rise(feet[0]).min(rise(feet[1])) / leg
        };
        for clip in rig.clips() {
            let heights: Vec<f32> = (0..=clip.length * 2).map(|f| lowest(clip, f as f32 / 2.0)).collect();
            let (low, high) = heights.iter().fold((f32::MAX, f32::MIN), |(l, h), &y| (l.min(y), h.max(y)));
            assert!(low > -0.07, "{} sinks by {low}", clip.name);
            let wanted = if clip.name == "jump" { 0.45..0.75 } else { 0.0..0.2 };
            assert!(wanted.contains(&high), "{} rises by {high}", clip.name);
        }
    }
}

#[test]
fn arms_come_down_and_swing_against_the_legs() {
    let (mut session, id) = person(1.0, Template::Person);
    let root = session.doc().rig_of(id).unwrap().0;
    // Arms that point to the side at rest.
    session
        .edit(|doc| {
            doc.edit_rig(root, |rig| {
                let at = |rig: &Rig, name: &str| rig.find(name).unwrap().id;
                let start = rig.find("left_upper_arm").unwrap().head;
                for (i, name) in ["left_upper_arm", "left_lower_arm", "left_hand"].into_iter().enumerate() {
                    let to = start + Vec3::X * 0.15 * (i + 1) as f32;
                    rig.move_joint(at(rig, name), polyonga_core::rig::End::Tail, to, true)?;
                }
                Ok(())
            })
        })
        .unwrap();
    let rig = all(&mut session, id);
    let walk = rig.at_frame(rig.clip("walk").unwrap(), 0.0);
    let posed = walk.posed(Vec3::ONE);
    let line = |name: &str| {
        let line = &posed[walk.index(walk.find(name).unwrap().id).unwrap()];
        (line.tail - line.head).normalize()
    };
    for (side, ahead) in [("left", 1.0), ("right", -1.0)] {
        let (arm, leg) = (line(&format!("{side}_upper_arm")), line(&format!("{side}_upper_leg")));
        assert!(arm.y < -0.8, "{side} {arm}");
        assert!(leg.z * ahead > 0.2 && arm.z * ahead < -0.2, "{side} arm {arm}, leg {leg}");
    }
}

#[test]
fn other_skeletons_get_no_ready_clips() {
    let (mut session, id) = person(1.0, Template::Chain(3));
    let root = session.doc().rig_of(id).unwrap().0;
    let before = session.revision();
    let error = session.edit(|doc| doc.edit_rig(root, |rig| rig.add_starter(Starter::Walk, "walk", Vec3::ONE)));
    assert!(error.unwrap_err().contains("skeleton of a person"));
    assert_eq!(session.revision(), before);
}

#[test]
fn a_clip_in_a_mirror_is_the_other_side() {
    let (mut session, id) = person(1.0, Template::Person);
    let mut rig = Rig::clone(&all(&mut session, id));
    let clip = rig.clip("walk").unwrap().clone();
    rig.mirror_clip("walk", &[]).unwrap();
    let mirrored = rig.clip("walk").unwrap().clone();
    assert_ne!(clip, mirrored);
    for frame in [0.0, 5.5, 20.0] {
        let mut wanted = rig.at_frame(&clip, frame);
        wanted.mirror_pose();
        let shown = rig.at_frame(&mirrored, frame);
        for (a, b) in wanted.bones().iter().zip(shown.bones()) {
            assert!(a.turn.dot(b.turn).abs() > 0.99999 && a.shift.abs_diff_eq(b.shift, 1e-5), "{} {frame}", a.name);
        }
    }
    // Twice is the same again, and other settings stay.
    rig.mirror_clip("walk", &[]).unwrap();
    let back = rig.clip("walk").unwrap();
    assert_eq!((back.length, back.keys().count()), (clip.length, clip.keys().count()));
    for track in clip.tracks() {
        assert_eq!(back.track(track.bone).unwrap().keys(), track.keys());
    }
}

fn turned(keys: &[(u32, f32)], easing: Easing) -> Clip {
    let mut clip = Clip::new("test");
    for &(frame, degrees) in keys {
        let turn = Quat::from_rotation_x(degrees.to_radians());
        clip.put(0, Key { frame, turn, shift: vec3(0.0, degrees / 100.0, 0.0), easing });
    }
    clip
}

#[test]
fn jumps_between_the_end_and_the_start_are_found() {
    // The end stands for the start, so a different pose there jumps.
    let mut clip = turned(&[(0, 0.0), (15, 40.0), (30, 12.0)], Easing::Smooth);
    let seam = clip.seam();
    let (turn, shift) = (seam.turn.unwrap(), seam.shift.unwrap());
    assert!(turn.0 == 0 && (turn.1 - 12.0).abs() < 0.1 && (shift.1 - 0.12).abs() < 1e-3, "{seam:?}");
    clip.loops = false;
    clip.join();
    assert!(clip.loops && clip.seam().is_smooth(), "{:?}", clip.seam());
    assert_eq!(clip.keys().collect::<Vec<_>>(), [(0, 0), (0, 15)]);

    // The same pose is fine, and so are steps.
    assert!(turned(&[(0, 5.0), (15, 40.0), (30, 5.0)], Easing::Smooth).seam().is_smooth());
    assert!(turned(&[(0, 5.0), (15, 40.0)], Easing::Hold).seam().is_smooth());
    // A key only at the end has nothing to jump to, and joining keeps it.
    let mut end = turned(&[(30, 20.0)], Easing::Smooth);
    end.join();
    assert!(end.seam().is_smooth() && end.keys().count() == 1);

    // Even speed that turns around at the start hits.
    let seam = turned(&[(0, 0.0), (15, 60.0)], Easing::Linear).seam();
    assert!(seam.turn.is_none() && (seam.jolt.unwrap().1 - 8.0).abs() < 0.3, "{seam:?}");
}
