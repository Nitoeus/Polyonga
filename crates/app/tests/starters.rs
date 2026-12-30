//! Ready movements, the check of loops, and the poses around the current frame.

mod common;

use common::{Ui, act, click, open, shot, start};
use eframe::egui::vec2;
use egui_kittest::kittest::Queryable;
use glam::Vec3;
use polyonga::actions::{Action, AnimAction, RigAction};
use polyonga::rigging::TemplateKind;
use polyonga::workspace::Workspace;
use polyonga_core::{Clip, Lang, Rig, Starter};
use polyonga_export::Format;
use std::sync::Arc;

fn person(ui: &mut Ui, kind: TemplateKind) {
    let shared = ui.state().shared.clone();
    let mut session = shared.lock();
    let kit = ui.state().editor.library.kits.iter().find(|k| k.id == "characters").unwrap();
    let part = kit.parts.iter().find(|p| p.id == "person").unwrap().clone();
    let root = session.edit(|doc| doc.add_part(&part, Vec3::ZERO, Lang::En)).unwrap();
    session.selection = vec![root];
    ui.state_mut().editor.frame(&session);
    drop(session);
    ui.state_mut().editor.rigging.kind = kind;
    act(ui, Action::Rig(RigAction::Create));
    act(ui, Action::Enter(Workspace::Animate));
}

fn rig(ui: &Ui) -> Arc<Rig> {
    let session = ui.state().shared.lock();
    ui.state().editor.rig_target(&session).unwrap().1
}

fn clip(ui: &Ui) -> Arc<Clip> {
    let session = ui.state().shared.lock();
    ui.state().editor.chosen_clip(&session).unwrap().2
}

fn look_from_the_side(ui: &mut Ui) {
    let camera = &mut ui.state_mut().editor.camera;
    (camera.yaw, camera.pitch) = (1.2, 0.12);
    ui.run();
}

fn seek(ui: &mut Ui, frame: f32) {
    ui.state_mut().editor.animating.seek(frame);
    ui.run();
}

#[test]
fn ready_movements_are_added_with_one_click() {
    let mut ui = open();
    person(&mut ui, TemplateKind::Person);
    shot(&mut ui, "starter_none");
    for (name, length) in [("Idle", 60), ("Walk", 32), ("Run", 20), ("Jump", 36)] {
        click(&mut ui, name);
        assert_eq!((clip(&ui).name.as_str(), clip(&ui).length), (name, length));
        assert_eq!(ui.query_by_label("Repeats without a jump").is_some(), name != "Jump");
    }
    // The button has the same name as the clip in the list, so this goes past the list.
    act(&mut ui, Action::Animate(AnimAction::Starter(Starter::Walk)));
    assert_eq!((clip(&ui).name.as_str(), rig(&ui).clips().len()), ("Walk 1", 5));
    act(&mut ui, Action::Undo);
    assert_eq!(rig(&ui).clips().len(), 4);
}

#[test]
fn other_skeletons_show_no_ready_movements() {
    let mut ui = open();
    person(&mut ui, TemplateKind::Chain);
    assert!(ui.query_by_label("Walk").is_none());
    act(&mut ui, Action::Animate(AnimAction::Add));
    assert!(ui.query_by_label("Walk").is_none());
}

#[test]
fn a_clip_is_mirrored_and_joined() {
    let mut ui = open();
    person(&mut ui, TemplateKind::Person);
    click(&mut ui, "Walk");
    let before = clip(&ui);
    click(&mut ui, "Mirror the clip");
    assert_ne!(before, clip(&ui));
    act(&mut ui, Action::Undo);
    assert_eq!(before, clip(&ui));

    // The first pose at the end is fine, and another one jumps.
    let shared = ui.state().shared.clone();
    let editor = &mut ui.state_mut().editor;
    let add = |clip: &mut Clip| {
        let keys: Vec<_> = clip.keys().filter(|k| k.1 == 8).collect();
        let copied = clip.copy_keys(&keys);
        Ok(clip.paste_keys(&copied, 32))
    };
    editor.edit_clip(&mut shared.lock(), add).unwrap();
    ui.run();
    assert!(!clip(&ui).seam().is_smooth() && ui.query_by_label("Repeats without a jump").is_none());
    shot(&mut ui, "starter_jumps");
    click(&mut ui, "Join the end to the start");
    ui.get_by_label("Repeats without a jump");
    assert_eq!(clip(&ui), before);
}

#[test]
fn the_poses_around_a_frame_are_shown() {
    let mut ui = open();
    person(&mut ui, TemplateKind::Person);
    click(&mut ui, "Walk");
    look_from_the_side(&mut ui);
    seek(&mut ui, 8.0);
    let revision = ui.state().shared.lock().revision();
    let plain = ui.render().unwrap();
    click(&mut ui, "Show the poses before and after");
    shot(&mut ui, "ghosts");
    let ghosts = ui.render().unwrap();
    let width = plain.width() as usize;
    let changed = plain.as_raw().chunks(4).zip(ghosts.as_raw().chunks(4)).enumerate().filter(|(i, (a, b))| {
        // Only the 3D view, between the panels.
        let (x, y) = (i % width, i / width);
        (400..1030).contains(&x) && (70..600).contains(&y) && a != b
    });
    let (mut warm, mut cold) = (0, 0);
    for (_, (a, b)) in changed {
        let shift = (b[0] as i32 - a[0] as i32) - (b[2] as i32 - a[2] as i32);
        warm += usize::from(shift > 20);
        cold += usize::from(shift < -20);
    }
    assert!(warm > 200 && cold > 200, "{warm} pixels of the past, {cold} of the future");
    // While it plays, only the model is there.
    ui.state_mut().editor.act(Action::Animate(AnimAction::Play));
    ui.step();
    ui.step();
    assert!(ui.state().editor.animating.is_playing && ui.state().editor.animating.shows_ghosts);
    act(&mut ui, Action::Animate(AnimAction::Play));
    assert_eq!(ui.state().shared.lock().revision(), revision);
    act(&mut ui, Action::Enter(Workspace::Model));
}

#[test]
fn looks_right_in_turkish_light_and_small() {
    for (name, size, dark) in
        [("starter_tr_light", vec2(1360.0, 840.0), false), ("starter_tr_small", vec2(820.0, 600.0), true)]
    {
        let mut ui = start(size, Lang::Tr, dark);
        person(&mut ui, TemplateKind::Person);
        click(&mut ui, "Koşma");
        ui.state_mut().editor.animating.shows_ghosts = true;
        look_from_the_side(&mut ui);
        seek(&mut ui, 8.0);
        shot(&mut ui, name);
    }
}

#[test]
fn the_export_window_asks_for_the_skeleton() {
    let label = "Skeleton and clips";
    let mut ui = open();
    person(&mut ui, TemplateKind::Person);
    click(&mut ui, "Walk");
    act(&mut ui, Action::Export(Format::Glb, false));
    assert!(ui.state().editor.settings.export.skeleton);
    ui.get_by_label("Clips: 1");
    shot(&mut ui, "export_skeleton");
    click(&mut ui, label);
    assert!(!ui.state().editor.settings.export.skeleton);
    assert!(ui.query_by_label("Clips: 1").is_none());
}

#[test]
fn the_export_window_shows_all_files() {
    for (name, size, lang, dark, part) in [
        ("export_house", vec2(1360.0, 840.0), Lang::En, true, "building/house"),
        ("export_house_tr", vec2(820.0, 600.0), Lang::Tr, false, "building/house"),
        ("export_tree", vec2(1360.0, 840.0), Lang::Tr, true, "nature/tree"),
    ] {
        let mut ui = start(size, lang, dark);
        let part = ui.state().editor.library.find(part).unwrap().clone();
        ui.state().shared.lock().edit(|doc| doc.add_part(&part, glam::Vec3::ZERO, lang)).unwrap();
        ui.run();
        act(&mut ui, Action::Export(Format::Glb, false));
        for engine in ["Unreal", "Godot", "Unity"] {
            click(&mut ui, engine);
        }
        for look in ["LOD1", "LOD2"] {
            click(&mut ui, look);
            shot(&mut ui, &format!("{name}_{look}"));
        }
        let collision = if lang == Lang::Tr { "Çarpışma" } else { "Collision" };
        click(&mut ui, collision);
        shot(&mut ui, name);
    }
}
