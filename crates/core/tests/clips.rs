//! Clips: keys, what happens between them, and where they are kept.

use glam::{Quat, Vec3, vec3};
use polyonga_core::clip::{Clip, Easing, Key, KeyId, MAX_LENGTH};
use polyonga_core::geometry::Shape;
use polyonga_core::geometry::rig::fit::Template;
use polyonga_core::{Evaluator, Object, ObjectId, Rig, Session, Stance, project};
use std::sync::Arc;

fn key(frame: u32, degrees: f32) -> Key {
    Key { frame, turn: Quat::from_rotation_x(degrees.to_radians()), shift: Vec3::ZERO, easing: Easing::Smooth }
}

fn clip(keys: &[(u32, f32)], loops: bool) -> Clip {
    let mut clip = Clip::new("test");
    clip.loops = loops;
    keys.iter().for_each(|&(frame, degrees)| clip.put(0, key(frame, degrees)));
    clip
}

fn degrees(clip: &Clip, frame: f32) -> f32 {
    let (turn, _) = clip.track(0).unwrap().at(frame, clip.length, clip.loops);
    assert!(turn.is_normalized());
    turn.to_scaled_axis().x.to_degrees()
}

/// A bar with a chain of three bones.
fn bar() -> (Session, ObjectId) {
    let mut session = Session::default();
    let mut evaluator = Evaluator::default();
    let shape = Shape::all().into_iter().find(|s| s.kind() == "cylinder").unwrap();
    let id = session.edit(|doc| doc.add(Object::new("bar", Some(shape)))).unwrap();
    session.edit(|doc| doc.add_rig(&[id], Template::Chain(3), "bar", &mut evaluator)).unwrap();
    (session, id)
}

fn rig(session: &Session, id: ObjectId) -> &Arc<Rig> {
    session.doc().rig_of(id).unwrap().1
}

#[test]
fn keys_are_met_exactly_with_every_easing() {
    for easing in Easing::ALL {
        for loops in [false, true] {
            let mut clip = clip(&[(0, 10.0), (10, 50.0), (18, -20.0)], loops);
            let keys: Vec<KeyId> = clip.keys().collect();
            clip.ease(&keys, easing);
            for (frame, wanted) in [(0.0, 10.0), (10.0, 50.0), (18.0, -20.0)] {
                assert!((degrees(&clip, frame) - wanted).abs() < 0.01, "{easing:?} {loops} {frame}");
            }
        }
    }
}

#[test]
fn easings_differ_between_the_keys() {
    let middle = |easing| {
        let mut clip = clip(&[(0, 0.0), (10, 40.0)], false);
        clip.ease(&[(0, 0)], easing);
        degrees(&clip, 5.0)
    };
    assert!((middle(Easing::Smooth) - 20.0).abs() < 0.5 && (middle(Easing::Linear) - 20.0).abs() < 0.01);
    assert!((middle(Easing::SpeedUp) - 10.0).abs() < 0.01 && (middle(Easing::SlowDown) - 30.0).abs() < 0.01);
    assert_eq!(middle(Easing::Hold), 0.0);
}

#[test]
fn smooth_keys_flow_without_stops_and_without_swinging_over() {
    let clip = clip(&[(0, 0.0), (10, 30.0), (20, 60.0), (25, 60.0), (30, 0.0)], false);
    let speed = |frame: f32| degrees(&clip, frame + 0.05) - degrees(&clip, frame - 0.05);
    // Goes through a key in the middle of a movement at full speed, from both sides.
    assert!(speed(10.0) > 0.2, "{}", speed(10.0));
    let (left, right) = (degrees(&clip, 10.0) - degrees(&clip, 9.9), degrees(&clip, 10.1) - degrees(&clip, 10.0));
    assert!((left - right).abs() < 0.02, "{left} {right}");
    for i in 0..=300 {
        let angle = degrees(&clip, i as f32 / 10.0);
        assert!((-0.1..=60.1).contains(&angle), "{i}: {angle}");
    }
    // Two equal keys keep still.
    assert!((degrees(&clip, 22.5) - 60.0).abs() < 0.05);
}

#[test]
fn a_clip_that_repeats_goes_on_over_its_end() {
    let turning = clip(&[(5, 0.0), (20, 60.0)], true);
    // From frame 20 over 30, which is 0 again, to the key at 5.
    assert!((degrees(&turning, 30.0) - degrees(&turning, 0.0)).abs() < 0.01);
    let middle = degrees(&turning, 27.5);
    assert!((middle - 30.0).abs() < 1.0, "{middle}");
    // Without repeating, the first and the last key stay.
    let once = clip(&[(5, 10.0), (20, 60.0)], false);
    assert!((degrees(&once, 0.0) - 10.0).abs() < 0.01 && (degrees(&once, 30.0) - 60.0).abs() < 0.01);
    // A key at the end closes the circle: the speed is the same on both sides.
    let closed = clip(&[(0, 0.0), (8, 30.0), (22, -30.0), (30, 0.0)], true);
    let before = degrees(&closed, 30.0) - degrees(&closed, 29.9);
    let after = degrees(&closed, 0.1) - degrees(&closed, 0.0);
    assert!((before - after).abs() < 0.02 && after > 0.1, "{before} {after}");
}

#[test]
fn rotations_take_the_short_way() {
    let mut clip = Clip::new("test");
    let turn = Quat::from_rotation_y(0.2);
    clip.put(0, Key { frame: 0, turn, shift: Vec3::ZERO, easing: Easing::Smooth });
    // The same rotation, written with the other sign.
    clip.put(0, Key { frame: 10, turn: -turn, shift: Vec3::ZERO, easing: Easing::Smooth });
    for frame in 0..30 {
        let (now, _) = clip.track(0).unwrap().at(frame as f32, 30, true);
        assert!(now.dot(turn).abs() > 0.9999, "{frame}");
    }
}

#[test]
fn keys_are_moved_copied_and_deleted() {
    let mut clip = clip(&[(0, 0.0), (10, 10.0), (20, 20.0)], false);
    // Not further than the start.
    assert_eq!(clip.move_keys(&[(0, 10), (0, 20)], -30), -10);
    assert_eq!(clip.keys().collect::<Vec<_>>(), [(0, 0), (0, 10)]);
    assert!((degrees(&clip, 0.0) - 10.0).abs() < 0.01, "the moved key replaces the other one");
    assert_eq!(clip.move_keys(&[(0, 10)], 100), 20);
    let copied = clip.copy_keys(&[(0, 0), (0, 30)]);
    assert_eq!(clip.paste_keys(&copied, 5), [(0, 5), (0, 35)]);
    // The key after the end is kept, but it does not take part.
    assert!((degrees(&clip, 30.0) - 20.0).abs() < 0.01);
    assert_eq!((clip.next_key(5, true), clip.next_key(30, true), clip.next_key(5, false)), (Some(30), None, Some(0)));
    let all: Vec<_> = clip.keys().collect();
    clip.delete_keys(&all);
    assert!(clip.tracks().is_empty() && clip.next_key(3, true).is_none());
}

#[test]
fn a_new_clip_starts_with_the_pose_and_moves_the_model() {
    let (mut session, id) = bar();
    let mut evaluator = Evaluator::default();
    let bone = rig(&session, id).bones()[1].id;
    let turn = Quat::from_rotation_x(0.8);
    session.edit(|doc| doc.edit_rig(id, |r| r.set_turn(bone, turn, false))).unwrap();
    session.edit(|doc| doc.edit_rig(id, |r| r.add_clip(" bend "))).unwrap();
    let own = rig(&session, id).clone();
    let clip = own.clip("bend").unwrap().clone();
    assert_eq!(clip.keys().collect::<Vec<_>>(), [(bone, 0)]);

    // Another pose at frame 15, through what was changed in it.
    let mut pose = own.at_frame(&clip, 15.0);
    assert_eq!(pose.get(bone).unwrap().turn, turn);
    pose.set_turn(bone, Quat::IDENTITY, false).unwrap();
    let changed = own.at_frame(&clip, 15.0).changed_bones(&pose);
    assert_eq!(changed, [bone]);
    session.edit(|doc| doc.edit_rig(id, |r| r.key_bones("bend", 15, &pose, &changed))).unwrap();
    let own = rig(&session, id).clone();
    let clip = own.clip("bend").unwrap().clone();
    let doc = session.doc();
    let mut shape = |frame: f32| {
        let stance = Stance::As(Arc::new(own.at_frame(&clip, frame)));
        evaluator.scene_with(doc, |_| stance.clone())[0].mesh.clone()
    };
    let (start, end) = (shape(0.0), shape(15.0));
    assert!(start.rest.is_some() && end.rest.is_none());
    let distance = |a: &[Vec3], b: &[Vec3]| a.iter().zip(b).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max);
    assert!(distance(&start.mesh.positions, &end.mesh.positions) > 0.1);
    // The project itself keeps its pose.
    assert!(evaluator.posed(doc, id).rest.is_some());
}

#[test]
fn playing_writes_over_old_poses_without_mixing_them() {
    let (mut session, id) = bar();
    session.edit(|doc| doc.get_mut(id).map(|o| o.smooth = 50.0)).unwrap();
    let bones: Vec<_> = rig(&session, id).bones().iter().map(|b| b.id).collect();
    let add = |r: &mut Rig| {
        r.add_clip("sway")?;
        r.edit_clip("sway", |c| {
            bones.iter().for_each(|&b| [(0, 10.0), (15, -30.0)].iter().for_each(|&(f, d)| c.put(b, key(f, d))));
            Ok(())
        })
    };
    session.edit(|doc| doc.edit_rig(id, add)).unwrap();
    let own = rig(&session, id).clone();
    let clip = own.clip("sway").unwrap().clone();
    let doc = session.doc();
    let mut playing = Evaluator::default();
    let mut shown = Vec::new();
    let mut places = std::collections::HashSet::new();
    for step in 0..12 {
        let stance = Stance::As(Arc::new(own.at_frame(&clip, step as f32 * 2.3)));
        // The view shows the last scene until there is a new one.
        shown = playing.scene_with(doc, |_| stance.clone());
        let fresh = Evaluator::default().scene_with(doc, |_| stance.clone());
        let (mesh, fresh) = (&shown[0].mesh, &fresh[0].mesh);
        assert!(mesh.mesh == fresh.mesh && mesh.normals == fresh.normals && mesh.normals.is_some(), "{step}");
        assert_eq!(mesh.edges(), fresh.edges());
        places.insert(Arc::as_ptr(mesh));
    }
    assert!(places.len() <= 3, "{} copies for 12 poses", places.len());
    // A pose that somebody still uses stays as it is.
    let kept = shown[0].mesh.clone();
    let positions = kept.mesh.positions.clone();
    for step in 0..4 {
        let stance = Stance::As(Arc::new(own.at_frame(&clip, step as f32 * 3.1)));
        playing.scene_with(doc, |_| stance.clone());
    }
    assert_eq!(kept.mesh.positions, positions);
}

#[test]
fn clips_are_saved_and_older_versions_stay() {
    let (mut session, id) = bar();
    let version = |session: &Session| {
        let text = project::to_json(session.doc()).unwrap();
        let at = text.find("\"version\":").unwrap() + 10;
        (text[at..].trim_start().chars().next().unwrap(), text)
    };
    assert_eq!(version(&session).0, '4');
    session.edit(|doc| doc.edit_rig(id, |r| r.save_pose("rest"))).unwrap();
    assert_eq!(version(&session).0, '5');
    session
        .edit(|doc| {
            doc.edit_rig(id, |r| {
                r.add_clip("walk")?;
                r.edit_clip("walk", |c| {
                    c.put(1, Key { shift: vec3(0.0, 0.5, 0.0), easing: Easing::Hold, ..key(4, 30.0) });
                    (c.rate, c.length) = (24, 48);
                    Ok(())
                })
            })
        })
        .unwrap();
    let (number, text) = version(&session);
    assert_eq!(number, '6');
    assert_eq!(&project::from_json(&text).unwrap(), session.doc());
    assert!(session.undo() && rig(&session, id).clips().is_empty());
    assert!(session.redo() && rig(&session, id).clips()[0].seconds() == 2.0);
}

#[test]
fn clips_follow_their_bones() {
    let (mut session, id) = bar();
    let bones: Vec<_> = rig(&session, id).bones().iter().map(|b| b.id).collect();
    let add = |r: &mut Rig| {
        r.add_clip("sway")?;
        r.edit_clip("sway", |c| {
            bones.iter().for_each(|&b| c.put(b, key(3, 20.0)));
            Ok(())
        })
    };
    session.edit(|doc| doc.edit_rig(id, add)).unwrap();
    session.edit(|doc| doc.edit_rig(id, |r| r.remove_bone(bones[2], false))).unwrap();
    assert_eq!(rig(&session, id).clips()[0].tracks().len(), 2);
    // Another skeleton with bones of the same names keeps them.
    let mut evaluator = Evaluator::default();
    session.edit(|doc| doc.add_rig(&[id], Template::Chain(5), "bar", &mut evaluator)).unwrap();
    assert_eq!(rig(&session, id).clips()[0].tracks().len(), 2);
}

#[test]
fn mistakes_are_reported() {
    let (mut session, id) = bar();
    session.edit(|doc| doc.edit_rig(id, |r| r.add_clip("a"))).unwrap();
    let mut fail = |change: &dyn Fn(&mut Rig) -> Result<(), String>| {
        let before = session.doc().clone();
        let error = session.edit(|doc| doc.edit_rig(id, change)).unwrap_err();
        assert_eq!(&before, session.doc());
        error
    };
    assert!(fail(&|r| r.add_clip(" ")).contains("needs a name"));
    assert!(fail(&|r| r.add_clip("a")).contains("already"));
    assert!(fail(&|r| r.copy_clip("b", "c")).contains("does not exist"));
    let set = |f: fn(&mut Clip)| {
        move |r: &mut Rig| {
            r.edit_clip("a", |c| {
                f(c);
                Ok(())
            })
        }
    };
    assert!(fail(&set(|c| c.length = 0)).contains("frames"));
    assert!(fail(&set(|c| c.length = MAX_LENGTH + 1)).contains("frames"));
    assert!(fail(&set(|c| c.rate = 1000)).contains("frames"));
    assert!(
        fail(&set(|c| c.put(0, Key { turn: Quat::from_xyzw(0.0, 0.0, 0.0, 5.0), ..key(0, 0.0) }))).contains("damaged")
    );
}
