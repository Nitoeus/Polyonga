//! Painting weights and keeping poses in the Skeleton workspace.

mod common;

use common::*;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, Role, vec2};
use egui_kittest::kittest::Queryable;
use glam::{Quat, Vec3, vec3};
use polyonga::actions::{Action, RigAction};
use polyonga::commands::Command;
use polyonga::rigging::RigMode;
use polyonga::workspace::Workspace;
use polyonga_core::geometry::Shape;
use polyonga_core::geometry::rig::WeightTool;
use polyonga_core::{Lang, Object, ObjectId, Rig};
use std::sync::Arc;

/// A character with its skeleton, seen from the front.
fn rigged(ui: &mut Ui, id: &str) -> ObjectId {
    let shared = ui.state().shared.clone();
    let mut session = shared.lock();
    let lang = ui.state().editor.settings.lang;
    let library = &ui.state().editor.library;
    let kit = library.kits.iter().find(|k| k.id == "characters").unwrap();
    let part = kit.parts.iter().find(|p| p.id == id).unwrap().clone();
    let root = session.edit(|doc| doc.add_part(&part, Vec3::ZERO, lang)).unwrap();
    session.selection = vec![root];
    ui.state_mut().editor.frame(&session);
    drop(session);
    act(ui, Action::Rig(RigAction::Create));
    act(ui, Action::Look(0.0, 0.0));
    root
}

fn rig(ui: &Ui) -> Arc<Rig> {
    let session = ui.state().shared.lock();
    ui.state().editor.rig_target(&session).expect("there is a skeleton").1
}

fn choose(ui: &mut Ui, bone: &str) {
    let id = rig(ui).find(bone).unwrap().id;
    ui.state_mut().editor.rigging.bone = Some(id);
    ui.run();
}

/// Middle of a bone in the world while nothing is posed.
fn middle(ui: &Ui, bone: &str) -> Vec3 {
    let session = ui.state().shared.lock();
    let (root, rig) = ui.state().editor.rig_target(&session).unwrap();
    let line = rig.segments(session.doc().rig_space(root).unit)[rig.index(rig.find(bone).unwrap().id).unwrap()];
    session.doc().rig_space(root).to_world.transform_point3(line.at(0.5))
}

/// Shares of a bone, added up over all points of the model.
fn sum(ui: &mut Ui, bone: &str) -> f32 {
    let rig = rig(ui);
    let index = rig.index(rig.find(bone).unwrap().id).unwrap() as u16;
    let shared = ui.state().shared.clone();
    let session = shared.lock();
    let ids: Vec<_> = session.doc().objects().iter().filter(|o| !o.is_group()).map(|o| o.id).collect();
    let evaluator = &mut ui.state_mut().editor.evaluator;
    let mut all = 0.0;
    for id in ids {
        let weights = evaluator.weights(session.doc(), id).unwrap();
        all += (0..weights.0.len()).map(|v| weights.share(v, index)).sum::<f32>();
    }
    all
}

fn painted(ui: &Ui) -> usize {
    let session = ui.state().shared.lock();
    session.doc().objects().iter().filter(|o| o.weights.is_some()).count()
}

/// Clicks while a key is held.
fn click_with(ui: &mut Ui, pos: Pos2, modifiers: Modifiers) {
    ui.event(Event::PointerMoved(pos));
    ui.run();
    ui.event(Event::ModifiersChanged(modifiers));
    for pressed in [true, false] {
        ui.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers });
        ui.run();
    }
    ui.event(Event::ModifiersChanged(Modifiers::NONE));
    ui.run();
}

#[test]
fn a_stroke_paints_both_sides_and_is_one_step() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    rigged(&mut ui, "person");
    click(&mut ui, "Ağırlık");
    shot(&mut ui, "weights_no_bone");
    // The first click chooses the bone below it instead of painting.
    let chest = middle(&ui, "chest") + vec3(0.03, 0.0, 0.0);
    let place = at(&ui, chest);
    click_at(&mut ui, place);
    assert!(ui.state().editor.rigging.bone.is_some() && painted(&ui) == 0);
    click(&mut ui, "sol üst kol");
    shot(&mut ui, "weights_arm");

    let before = [sum(&mut ui, "left_upper_arm"), sum(&mut ui, "right_upper_arm")];
    ui.state_mut().editor.weighting.strength = 1.0;
    let (from, to) = (at(&ui, chest), at(&ui, chest + vec3(0.08, 0.08, 0.0)));
    drag(&mut ui, from, to);
    let after = [sum(&mut ui, "left_upper_arm"), sum(&mut ui, "right_upper_arm")];
    assert!(after[0] > before[0] + 0.5 && after[1] > before[1] + 0.5, "{before:?} {after:?}");
    assert!((after[0] - after[1]).abs() < 0.2, "{after:?}");
    assert!(painted(&ui) > 0);
    shot(&mut ui, "weights_painted");
    act(&mut ui, Action::Undo);
    assert_eq!((painted(&ui), sum(&mut ui, "left_upper_arm")), (0, before[0]));
    act(&mut ui, Action::Redo);
    assert_eq!(sum(&mut ui, "left_upper_arm"), after[0]);
    click(&mut ui, "Otomatik ağırlık");
    assert_eq!((painted(&ui), sum(&mut ui, "left_upper_arm")), (0, before[0]));
}

#[test]
fn keys_change_the_brush_for_one_stroke() {
    let mut ui = open();
    rigged(&mut ui, "person");
    act(&mut ui, Action::Rig(RigAction::Brush(WeightTool::Add)));
    choose(&mut ui, "head");
    ui.state_mut().editor.weighting.strength = 1.0;
    let place = at(&ui, middle(&ui, "head"));
    let before = sum(&mut ui, "head");
    // Ctrl takes away what the brush would add.
    click_with(&mut ui, place, Modifiers::COMMAND);
    let less = sum(&mut ui, "head");
    assert!(less < before - 0.5, "{before} {less}");
    // Alt chooses the bone of the surface and paints nothing.
    choose(&mut ui, "left_foot");
    click_with(&mut ui, place, Modifiers::ALT);
    assert_eq!(sum(&mut ui, "head"), less);
    let bone = ui.state().editor.rigging.bone.unwrap();
    assert!(["head", "neck"].contains(&rig(&ui).get(bone).unwrap().name.as_str()));
}

#[test]
fn delete_does_not_remove_a_bone_while_painting() {
    let mut ui = open();
    rigged(&mut ui, "person");
    act(&mut ui, Action::Rig(RigAction::Mode(RigMode::Weights)));
    choose(&mut ui, "head");
    let count = object_count(&ui);
    ui.key_press(Key::Delete);
    ui.run();
    assert_eq!((rig(&ui).bones().len(), object_count(&ui)), (19, count));
}

#[test]
fn painting_goes_on_in_a_pose() {
    let mut ui = open();
    let root = rigged(&mut ui, "robot");
    let arm = rig(&ui).find("left_upper_arm").unwrap().id;
    let shared = ui.state().shared.clone();
    shared.lock().edit(|doc| doc.edit_rig(root, |r| r.set_turn(arm, Quat::from_rotation_z(1.1), false))).unwrap();
    act(&mut ui, Action::Rig(RigAction::Brush(WeightTool::Smooth)));
    choose(&mut ui, "left_upper_arm");
    shot(&mut ui, "weights_pose");
    act(&mut ui, Action::Rig(RigAction::Brush(WeightTool::Subtract)));
    ui.state_mut().editor.weighting.strength = 1.0;
    // The raised arm is painted where it is shown.
    let tail = {
        let session = shared.lock();
        let (_, rig) = ui.state().editor.rig_target(&session).unwrap();
        let space = session.doc().rig_space(root);
        space.to_world.transform_point3(rig.posed(space.unit)[rig.index(arm).unwrap()].at(0.5))
    };
    let before = sum(&mut ui, "left_upper_arm");
    let place = at(&ui, tail);
    drag(&mut ui, place, place + vec2(10.0, -10.0));
    assert!(sum(&mut ui, "left_upper_arm") < before - 0.5);
}

#[test]
fn poses_are_kept_in_a_list() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, false);
    rigged(&mut ui, "person");
    let shared = ui.state().shared.clone();
    let arm = rig(&ui).find("left_upper_arm").unwrap().id;
    let root = shared.lock().selection[0];
    act(&mut ui, Action::Rig(RigAction::Mode(RigMode::Pose)));
    let turn = Quat::from_rotation_z(2.0);
    shared.lock().edit(|doc| doc.edit_rig(root, |r| r.set_turn(arm, turn, false))).unwrap();
    ui.run();
    // Without a name the pose gets a number.
    click(&mut ui, "Pozu kaydet");
    assert_eq!(rig(&ui).poses()[0].name, "Poz 1");
    ui.state_mut().editor.rigging.pose_name = "Selam".into();
    ui.run();
    click(&mut ui, "Yeniden adlandır");
    act(&mut ui, Action::Rig(RigAction::ResetPose));
    ui.state_mut().editor.rigging.pose_name = "Dinlenme".into();
    ui.run();
    click(&mut ui, "Pozu kaydet");
    let names: Vec<_> = rig(&ui).poses().iter().map(|p| p.name.clone()).collect();
    assert_eq!(names, ["Selam", "Dinlenme"]);
    click(&mut ui, "Selam");
    assert!(rig(&ui).get(arm).unwrap().turn.angle_between(turn) < 1e-3);
    shot(&mut ui, "poses");
    click(&mut ui, "Aynalı uygula: Selam");
    assert!(rig(&ui).get(arm).unwrap().turn == Quat::IDENTITY);
    assert!(rig(&ui).find("right_upper_arm").unwrap().turn != Quat::IDENTITY);
    shot(&mut ui, "poses_mirrored");
    click(&mut ui, "Sağ ve solu değiştir");
    assert!(rig(&ui).get(arm).unwrap().turn.angle_between(turn) < 1e-3);
    click(&mut ui, "Pozu sil: Selam");
    assert_eq!(rig(&ui).poses().len(), 1);
    act(&mut ui, Action::Undo);
    assert_eq!(rig(&ui).poses().len(), 2);
}

#[test]
fn everything_fits_into_a_small_window() {
    let mut ui = start(vec2(800.0, 540.0), Lang::Tr, false);
    rigged(&mut ui, "robot");
    click(&mut ui, "Ağırlık");
    choose(&mut ui, "left_lower_arm");
    shot(&mut ui, "small_weights");
    // The tools must not hide each other.
    let brush = ui.get_by_role_and_label(Role::Button, "Yumuşat").rect();
    let mode = ui.get_by_role_and_label(Role::Button, "Ağırlık").rect();
    assert!(brush.right() < 800.0 && mode.right() < brush.left(), "{mode} {brush}");
    act(&mut ui, Action::Rig(RigAction::SavePose));
    click(&mut ui, "Poz");
    shot(&mut ui, "small_poses");
}

#[test]
fn a_painted_part_can_go_back_to_automatic() {
    let mut ui = open();
    rigged(&mut ui, "person");
    let reset = Command::get("weights.reset").needs;
    let is_missing = |ui: &Ui| reset.missing(&ui.state().editor, &ui.state().shared.lock()).is_some();
    assert!(is_missing(&ui));
    act(&mut ui, Action::Rig(RigAction::Brush(WeightTool::Add)));
    choose(&mut ui, "left_hand");
    let place = at(&ui, middle(&ui, "head"));
    drag(&mut ui, place, place + vec2(4.0, 0.0));
    assert!(painted(&ui) == 1 && !is_missing(&ui));
    let shared = ui.state().shared.clone();
    let id = shared.lock().doc().objects().iter().find(|o| o.weights.is_some()).unwrap().id;
    shared.lock().selection = vec![id];
    act(&mut ui, Action::Rig(RigAction::Mode(RigMode::Joints)));
    ui.get_by_role_and_label(Role::Button, "Painted");
    shot(&mut ui, "weights_binding");
    click(&mut ui, "Automatic");
    assert_eq!(painted(&ui), 0);
    act(&mut ui, Action::Enter(Workspace::Model));
}

#[test]
#[ignore = "measures time; run it alone in a release build"]
fn strokes_on_a_large_model_are_quick() {
    use std::time::Instant;
    for detail in [0.012, 0.0068] {
        let mut ui = open();
        let ball = Shape::all().into_iter().find(|s| s.kind() == "sphere");
        let shared = ui.state().shared.clone();
        {
            let mut session = shared.lock();
            let id = session.edit(|doc| doc.add(Object::new("ball", ball))).unwrap();
            session.selection = vec![id];
            ui.state_mut().editor.frame(&session);
        }
        act(&mut ui, Action::ToggleSculpt);
        ui.state_mut().editor.sculpt.as_mut().unwrap().detail = detail;
        act(&mut ui, Action::Remesh);
        act(&mut ui, Action::ToggleSculpt);
        act(&mut ui, Action::Rig(RigAction::Create));
        let ms = |start: Instant| start.elapsed().as_secs_f32() * 1000.0;
        let start = Instant::now();
        act(&mut ui, Action::Rig(RigAction::Brush(WeightTool::Add)));
        let enter = ms(start);
        choose(&mut ui, "chest");
        let points = {
            let session = shared.lock();
            let id = session.doc().objects().iter().find(|o| !o.is_group()).unwrap().id;
            ui.state_mut().editor.evaluator.weights(session.doc(), id).unwrap().0.len()
        };
        for tool in WeightTool::ALL {
            act(&mut ui, Action::Rig(RigAction::Brush(tool)));
            let from = in_view(&ui, 0.45, 0.45);
            ui.hover_at(from);
            ui.run();
            ui.drag_at(from);
            ui.step();
            let mut times = Vec::new();
            for i in 1..=30 {
                ui.hover_at(from + vec2(4.0 * i as f32, 2.0 * i as f32));
                let start = Instant::now();
                ui.step();
                times.push(ms(start));
            }
            let start = Instant::now();
            ui.drop_at(from + vec2(120.0, 60.0));
            ui.step();
            let end = ms(start);
            ui.run();
            times.sort_by(f32::total_cmp);
            eprintln!(
                "{points} points, {tool:?}: enter {enter:.0} ms, median {:.1} ms, longest {:.1} ms, release {end:.0} ms",
                times[15], times[29]
            );
        }
        assert!(painted(&ui) > 0);
    }
}
