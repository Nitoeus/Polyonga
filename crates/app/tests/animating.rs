//! Clips on the timeline, in the 3D view and in the panels.

mod common;

use common::{Ui, act, at, click, click_at, drag, open, shot, start};
use eframe::egui::{Event, Key, Modifiers, Pos2, pos2, vec2};
use egui_kittest::kittest::Queryable;
use glam::Quat;
use polyonga::actions::{Action, AnimAction, RigAction};
use polyonga::workspace::Workspace;
use polyonga_core::geometry::Shape;
use polyonga_core::{Clip, Easing, Lang, Object, ObjectId, Rig};
use std::sync::Arc;

/// A ball with the skeleton of a person.
fn rigged(ui: &mut Ui) -> ObjectId {
    let ball = Shape::all().into_iter().find(|s| s.kind() == "sphere");
    let shared = ui.state().shared.clone();
    let id = {
        let mut session = shared.lock();
        let id = session.edit(|doc| doc.add(Object::new("ball", ball))).unwrap();
        session.selection = vec![id];
        ui.state_mut().editor.frame(&session);
        id
    };
    act(ui, Action::Rig(RigAction::Create));
    id
}

fn rig(ui: &Ui) -> Arc<Rig> {
    let session = ui.state().shared.lock();
    let (_, rig) = ui.state().editor.rig_target(&session).unwrap();
    rig
}

fn clip(ui: &Ui) -> Arc<Clip> {
    let session = ui.state().shared.lock();
    ui.state().editor.chosen_clip(&session).unwrap().2
}

/// Turns a bone in the shown frame, as the handles do.
fn turn(ui: &mut Ui, frame: u32, bone: &str, angle: f32) {
    let bone = rig(ui).find(bone).unwrap().id;
    let shared = ui.state().shared.clone();
    let editor = &mut ui.state_mut().editor;
    editor.animating.seek(frame as f32);
    let turn = Quat::from_rotation_x(angle);
    editor.change_pose(&mut shared.lock(), false, |rig| rig.set_turn(bone, turn, false)).unwrap();
    ui.run();
}

/// Place on the timeline: a frame, and a line below the ruler. The first one has all keys.
fn place(ui: &Ui, frame: f32, line: usize) -> Pos2 {
    let label = if ui.state().editor.settings.lang == Lang::Tr { "Zaman çizelgesi" } else { "Timeline" };
    let rect = ui.get_by_label(label).rect();
    pos2(ui.state().editor.animating.timeline.axis.x(frame), rect.top() + 11.0 + 22.0 * line as f32)
}

fn hold(ui: &mut Ui, modifiers: Modifiers) {
    ui.event(Event::ModifiersChanged(modifiers));
    ui.step();
}

/// A clip in which the chest and an arm move.
fn waving(ui: &mut Ui) {
    rigged(ui);
    act(ui, Action::Enter(Workspace::Animate));
    act(ui, Action::Animate(AnimAction::Add));
    for (frame, angle) in [(0, 0.0), (10, 0.5), (20, -0.3)] {
        turn(ui, frame, "chest", angle);
    }
    turn(ui, 6, "left_upper_arm", 0.7);
    turn(ui, 24, "left_upper_arm", -0.4);
}

#[test]
fn a_clip_is_made_in_its_workspace() {
    let mut ui = open();
    act(&mut ui, Action::Enter(Workspace::Animate));
    shot(&mut ui, "clip_empty_project");
    rigged(&mut ui);
    click(&mut ui, "Animation");
    assert_eq!(ui.state().editor.workspace, Workspace::Animate);
    shot(&mut ui, "clip_none");
    click(&mut ui, "New clip");
    assert_eq!((clip(&ui).name.as_str(), clip(&ui).keys().count()), ("Clip 1", 0));

    // Pulling the hand at another frame writes the first keys.
    ui.state_mut().editor.animating.seek(12.0);
    ui.run();
    let hand = {
        let session = ui.state().shared.lock();
        let (root, rig) = ui.state().editor.shown_rig(&session).unwrap();
        let space = session.doc().rig_space(root);
        let hand = rig.index(rig.find("left_hand").unwrap().id).unwrap();
        space.to_world.transform_point3(rig.posed(space.unit)[hand].tail)
    };
    let from = at(&ui, hand);
    drag(&mut ui, from, from + vec2(-20.0, -70.0));
    let frames: Vec<_> = clip(&ui).keys().map(|k| k.1).collect();
    assert!(!frames.is_empty() && frames.iter().all(|&f| f == 12 || f == 0), "{frames:?}");
    shot(&mut ui, "clip_first_key");
    // The project keeps its own pose, and the whole pull is one step.
    assert!(!rig(&ui).is_posed());
    act(&mut ui, Action::Undo);
    assert_eq!(clip(&ui).keys().count(), 0);
}

#[test]
fn playing_changes_nothing_in_the_project() {
    let mut ui = open();
    waving(&mut ui);
    let (revision, frame) = (ui.state().shared.lock().revision(), ui.state().editor.animating.frame);
    act_play(&mut ui);
    let mut seen = Vec::new();
    for _ in 0..12 {
        ui.step();
        seen.push(ui.state().editor.animating.frame);
    }
    assert!(seen.iter().any(|f| *f != frame) && seen.iter().all(|f| (0.0..=30.0).contains(f)), "{seen:?}");
    ui.key_press(Key::Space);
    ui.run();
    let state = &ui.state().editor.animating;
    assert!(!state.is_playing && state.frame.fract() == 0.0);
    assert_eq!(ui.state().shared.lock().revision(), revision);
    // Without repeating, it stops at the end by itself.
    let shared = ui.state().shared.clone();
    let editor = &mut ui.state_mut().editor;
    let stop = |clip: &mut Clip| {
        clip.loops = false;
        Ok(())
    };
    editor.edit_clip(&mut shared.lock(), stop).unwrap();
    ui.key_press(Key::Space);
    ui.run();
    assert!(!ui.state().editor.animating.is_playing && ui.state().editor.animating.frame == 30.0);
}

#[test]
fn keys_are_dragged_copied_and_deleted_on_the_timeline() {
    let mut ui = open();
    waving(&mut ui);
    let chest = rig(&ui).find("chest").unwrap().id;
    let frames = |ui: &Ui| clip(ui).track(chest).unwrap().keys().iter().map(|k| k.frame).collect::<Vec<_>>();
    assert_eq!(frames(&ui), [0, 10, 20]);
    shot(&mut ui, "clip_timeline");

    // The chest is on the second line, below all keys together.
    let (from, to) = (place(&ui, 10.0, 1), place(&ui, 14.0, 1));
    drag(&mut ui, from, to);
    assert_eq!(frames(&ui), [0, 14, 20]);
    assert_eq!(ui.state().editor.animating.keys, [(chest, 14)]);
    act(&mut ui, Action::Undo);
    assert_eq!(frames(&ui), [0, 10, 20]);

    // A click shows the frame, and Ctrl adds another key.
    let place_of = place(&ui, 10.0, 1);
    click_at(&mut ui, place_of);
    assert_eq!((ui.state().editor.animating.frame, ui.state().editor.rigging.bone), (10.0, Some(chest)));
    hold(&mut ui, Modifiers::COMMAND);
    let place_of = place(&ui, 20.0, 1);
    click_at(&mut ui, place_of);
    hold(&mut ui, Modifiers::NONE);
    assert_eq!(ui.state().editor.animating.keys, [(chest, 10), (chest, 20)]);
    click(&mut ui, "Holds");
    assert!([10, 20].iter().all(|&f| clip(&ui).track(chest).unwrap().key(f).unwrap().easing == Easing::Hold));
    shot(&mut ui, "clip_easing");

    // Copied keys go to the current frame.
    act(&mut ui, Action::Copy);
    let text = ui.state().editor.clipboard.clone();
    ui.state_mut().editor.animating.seek(2.0);
    act(&mut ui, Action::Paste(text));
    assert_eq!(frames(&ui), [0, 2, 10, 12, 20]);
    act(&mut ui, Action::Delete);
    assert_eq!(frames(&ui), [0, 10, 20]);
    // Without selected keys, the model is safe.
    act(&mut ui, Action::Delete);
    assert_eq!((rig(&ui).bones().len() > 10, ui.state().shared.lock().doc().is_empty()), (true, false));

    // A box around everything, starting next to the last frame.
    let (from, to) = (place(&ui, 29.0, 0) - vec2(0.0, 6.0), place(&ui, -0.4, 2) + vec2(0.0, 6.0));
    drag(&mut ui, from, to);
    assert_eq!(ui.state().editor.animating.keys.len(), clip(&ui).keys().count());
}

#[test]
fn steps_and_scrubbing_move_through_the_frames() {
    let mut ui = open();
    waving(&mut ui);
    let frame = |ui: &Ui| ui.state().editor.animating.frame;
    for (key, wanted) in [
        (Key::Home, 0.0),
        (Key::ArrowRight, 1.0),
        (Key::ArrowUp, 6.0),
        (Key::ArrowUp, 10.0),
        (Key::ArrowDown, 6.0),
        (Key::ArrowLeft, 5.0),
        (Key::End, 30.0),
        (Key::ArrowRight, 0.0),
    ] {
        ui.key_press(key);
        ui.run();
        assert_eq!(frame(&ui), wanted, "{key:?}");
    }
    let ruler = place(&ui, 17.2, 0) - vec2(0.0, 24.0);
    click_at(&mut ui, ruler);
    assert_eq!(frame(&ui), 17.0);
}

#[test]
fn poses_wait_for_a_key_when_that_is_wanted() {
    let mut ui = open();
    waving(&mut ui);
    click(&mut ui, "Poses become keys at once");
    let count = clip(&ui).keys().count();
    turn(&mut ui, 15, "head", 0.6);
    let is_loose = |ui: &Ui| ui.state().editor.has_loose_pose(&ui.state().shared.lock());
    assert!(is_loose(&ui) && clip(&ui).keys().count() == count);
    shot(&mut ui, "clip_loose_pose");
    ui.key_press(Key::K);
    ui.run();
    let head = rig(&ui).find("head").unwrap().id;
    assert!(!is_loose(&ui) && clip(&ui).track(head).unwrap().key(15).is_some());
    // Another frame gives an unwanted pose up.
    turn(&mut ui, 18, "head", 0.6);
    ui.key_press(Key::ArrowLeft);
    ui.run();
    assert!(!is_loose(&ui));
}

#[test]
fn saved_poses_become_keys() {
    let mut ui = open();
    rigged(&mut ui);
    act(&mut ui, Action::Rig(RigAction::Mode(polyonga::rigging::RigMode::Pose)));
    let chest = rig(&ui).find("chest").unwrap().id;
    let shared = ui.state().shared.clone();
    let bow = |rig: &mut Rig| rig.set_turn(chest, Quat::from_rotation_x(0.8), false);
    ui.state_mut().editor.change_pose(&mut shared.lock(), false, bow).unwrap();
    act(&mut ui, Action::Rig(RigAction::SavePose));
    act(&mut ui, Action::Rig(RigAction::ResetPose));
    act(&mut ui, Action::Animate(AnimAction::Add));
    ui.state_mut().editor.animating.seek(8.0);
    ui.run();
    click(&mut ui, "Pose 1");
    assert_eq!(clip(&ui).keys().collect::<Vec<_>>(), [(chest, 0), (chest, 8)]);
    // Saving takes what is shown, and not the pose of the project.
    ui.state_mut().editor.rigging.pose_name = "again".into();
    act(&mut ui, Action::Rig(RigAction::SavePose));
    let mut rig = Rig::clone(&rig(&ui));
    rig.apply_pose("again", false).unwrap();
    assert!(rig.is_posed());
}

#[test]
fn clips_are_listed_renamed_and_removed() {
    let mut ui = open();
    waving(&mut ui);
    click(&mut ui, "Duplicate: Clip 1");
    assert_eq!(clip(&ui).name, "Clip 2");
    let field = ui.get_by_label("Name of the clip");
    field.click();
    ui.run();
    ui.key_press_modifiers(Modifiers::COMMAND, Key::A);
    ui.get_by_label("Name of the clip").type_text("Wave");
    ui.run();
    assert_eq!(clip(&ui).name, "Clip 2", "the name is not complete yet");
    ui.key_press(Key::Enter);
    ui.run();
    assert_eq!((clip(&ui).name.as_str(), rig(&ui).clips().len()), ("Wave", 2));
    click(&mut ui, "Clip 1");
    assert_eq!(clip(&ui).name, "Clip 1");
    click(&mut ui, "Delete: Clip 1");
    assert_eq!((clip(&ui).name.as_str(), rig(&ui).clips().len()), ("Wave", 1));
    click(&mut ui, "Delete: Wave");
    assert!(rig(&ui).clips().is_empty());
}

#[test]
fn looks_right_in_turkish_light_and_small() {
    for (name, size, dark) in
        [("clip_tr_light", vec2(1360.0, 840.0), false), ("clip_tr_small", vec2(820.0, 600.0), true)]
    {
        let mut ui = start(size, Lang::Tr, dark);
        waving(&mut ui);
        let place_of = place(&ui, 10.0, 1);
        click_at(&mut ui, place_of);
        shot(&mut ui, name);
    }
}
#[test]
#[ignore = "measures time; run it alone in a release build"]
fn playing_a_large_model_is_smooth() {
    use std::time::Instant;
    for detail in [0.0133] {
        let mut ui = open();
        rigged(&mut ui);
        act(&mut ui, Action::Rig(RigAction::Remove));
        act(&mut ui, Action::Enter(Workspace::Model));
        act(&mut ui, Action::ToggleSculpt);
        ui.state_mut().editor.sculpt.as_mut().unwrap().detail = detail;
        act(&mut ui, Action::Remesh);
        act(&mut ui, Action::ToggleSculpt);
        act(&mut ui, Action::Rig(RigAction::Create));
        act(&mut ui, Action::Animate(AnimAction::Add));
        for (frame, bone, angle) in
            [(0, "chest", 0.0), (15, "chest", 0.5), (0, "left_upper_leg", 0.4), (15, "left_upper_leg", -0.4)]
        {
            let bone = rig(&ui).find(bone).unwrap().id;
            let shared = ui.state().shared.clone();
            let editor = &mut ui.state_mut().editor;
            editor.animating.seek(frame as f32);
            let turn = Quat::from_rotation_x(angle);
            editor.change_pose(&mut shared.lock(), true, |rig| rig.set_turn(bone, turn, false)).unwrap();
        }
        ui.run();
        let triangles: usize = {
            let session = ui.state().shared.lock().doc().clone();
            ui.state_mut().editor.evaluator.scene(&session).iter().map(|i| i.mesh.mesh.triangle_count()).sum()
        };
        act_play(&mut ui);
        let mut times: Vec<f32> = (0..60)
            .map(|_| {
                let start = Instant::now();
                ui.step();
                start.elapsed().as_secs_f32() * 1000.0
            })
            .collect();
        times.sort_by(f32::total_cmp);
        eprintln!("{triangles} triangles: middle {:.1} ms, slowest {:.1} ms", times[30], times[59]);
    }
}

/// Without waiting for the end, which never comes.
fn act_play(ui: &mut Ui) {
    ui.state_mut().editor.act(Action::Animate(AnimAction::Play));
    ui.step();
    ui.step();
    assert!(ui.state().editor.animating.is_playing);
}
