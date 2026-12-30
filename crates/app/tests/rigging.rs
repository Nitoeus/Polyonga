//! The Skeleton workspace: fitting bones, placing them and posing.

mod common;

use common::*;
use eframe::egui::{Key, Role, vec2};
use egui_kittest::kittest::Queryable;
use glam::{Vec3, vec3};
use polyonga::actions::{Action, RigAction};
use polyonga::rigging::{RigMode, TemplateKind, bone_name};
use polyonga::workspace::Workspace;
use polyonga_core::{Bone, Lang, ObjectId, Rig};
use std::sync::Arc;

fn add(ui: &mut Ui, id: &str) -> ObjectId {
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
    ui.run();
    root
}

fn rig(ui: &Ui) -> Arc<Rig> {
    let session = ui.state().shared.lock();
    ui.state().editor.rig_target(&session).expect("there is a skeleton").1
}

fn bone(ui: &Ui, name: &str) -> Bone {
    rig(ui).find(name).unwrap().clone()
}

/// End of a bone in the world, as it is drawn.
fn tail(ui: &Ui, name: &str) -> Vec3 {
    let session = ui.state().shared.lock();
    let editor = &ui.state().editor;
    let (root, rig) = editor.rig_target(&session).unwrap();
    let space = session.doc().rig_space(root);
    let is_pose = editor.rigging.mode == RigMode::Pose;
    let lines = if is_pose { rig.posed(space.unit) } else { rig.segments(space.unit) };
    let line = lines[rig.index(rig.find(name).unwrap().id).unwrap()];
    space.to_world.transform_point3(line.tail)
}

#[test]
fn a_person_is_rigged_corrected_and_posed() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    add(&mut ui, "person");
    shot(&mut ui, "rig_model");
    click(&mut ui, "İskelet");
    shot(&mut ui, "rig_empty");
    click(&mut ui, "İskeleti oturt");
    assert_eq!(rig(&ui).bones().len(), 19);
    act(&mut ui, Action::Look(0.0, 0.0));
    shot(&mut ui, "rig_joints");

    // Moves an elbow; the other one follows.
    let elbow = tail(&ui, "left_upper_arm");
    let (from, to) = (at(&ui, elbow), at(&ui, elbow + vec3(0.03, 0.05, 0.0)));
    drag(&mut ui, from, to);
    let (left, right) = (bone(&ui, "left_upper_arm").tail, bone(&ui, "right_upper_arm").tail);
    assert!(tail(&ui, "left_upper_arm").distance(elbow) > 0.04);
    assert!((left.x + right.x).abs() < 1e-4 && (left.y - right.y).abs() < 1e-4);
    assert_eq!(bone(&ui, "left_lower_arm").head, left);
    ui.get_by_role_and_label(Role::Button, "sol üst kol");
    shot(&mut ui, "rig_corrected");
    act(&mut ui, Action::Undo);
    assert!(tail(&ui, "left_upper_arm").distance(elbow) < 1e-4, "one drag is one step");

    // Pulls a hand up: the whole arm comes along.
    click(&mut ui, "Poz");
    let wrist = tail(&ui, "left_lower_arm");
    let goal = wrist + vec3(0.05, 0.45, 0.0);
    let (from, to) = (at(&ui, wrist), at(&ui, goal));
    drag(&mut ui, from, to);
    assert!(tail(&ui, "left_lower_arm").distance(goal) < 0.02);
    assert!(bone(&ui, "left_upper_arm").turn != glam::Quat::IDENTITY);
    assert!(bone(&ui, "right_upper_arm").turn == glam::Quat::IDENTITY);
    let ankle = tail(&ui, "right_lower_leg");
    act(&mut ui, Action::Look(-60.0, 12.0));
    let (from, to) = (at(&ui, ankle), at(&ui, ankle + vec3(0.0, 0.2, 0.3)));
    drag(&mut ui, from, to);
    shot(&mut ui, "rig_pose");

    // Numbers turn the selected bone.
    click(&mut ui, "baş");
    ui.state_mut().editor.rigging.mirrors_pose = false;
    shot(&mut ui, "rig_rings");
    click(&mut ui, "Bitti");
    assert_eq!(ui.state().editor.workspace, Workspace::Model);
    act(&mut ui, Action::Deselect);
    act(&mut ui, Action::Look(37.0, 14.0));
    shot(&mut ui, "rig_done");
}

#[test]
fn rings_turn_the_selected_bone() {
    let mut ui = open();
    add(&mut ui, "robot");
    act(&mut ui, Action::Rig(RigAction::Create));
    act(&mut ui, Action::Rig(RigAction::Mode(RigMode::Pose)));
    act(&mut ui, Action::Look(0.0, 0.0));
    click(&mut ui, "head");
    let center = {
        let session = ui.state().shared.lock();
        let (root, rig) = ui.state().editor.rig_target(&session).unwrap();
        let space = session.doc().rig_space(root);
        space.to_world.transform_point3(rig.find("head").unwrap().head * space.unit)
    };
    // The ring around the view direction is a circle.
    let middle = at(&ui, center);
    let radius = 92.0 * 0.9;
    let (from, to) = (middle + vec2(radius * 0.707, -radius * 0.707), middle + vec2(radius, 0.0));
    ui.state_mut().editor.settings.snap = false;
    drag(&mut ui, from, to);
    let (axis, angle) = bone(&ui, "head").turn.to_axis_angle();
    assert!((angle.to_degrees() - 45.0).abs() < 3.0 && axis.z < -0.99, "{axis} {angle}");
    act(&mut ui, Action::Rig(RigAction::ResetPose));
    assert!(!rig(&ui).is_posed());
}

#[test]
fn clicking_the_model_finds_its_bone() {
    let mut ui = open();
    add(&mut ui, "person");
    act(&mut ui, Action::Rig(RigAction::Create));
    act(&mut ui, Action::Look(0.0, 0.0));
    let cheek = tail(&ui, "head").lerp(tail(&ui, "neck"), 0.5) + vec3(0.17, 0.0, 0.0);
    let place = at(&ui, cheek);
    click_at(&mut ui, place);
    let head = bone(&ui, "head").id;
    assert_eq!(ui.state().editor.rigging.bone, Some(head));
    // The part under the pointer can follow a single bone.
    click(&mut ui, "One bone");
    let shared = ui.state().shared.clone();
    let part = shared.lock().selection[0];
    assert_eq!(shared.lock().doc().get(part).unwrap().follows, Some(head));
    shot(&mut ui, "rig_binding");
    click(&mut ui, "Automatic");
    assert_eq!(shared.lock().doc().get(part).unwrap().follows, None);
    ui.key_press(Key::Escape);
    ui.run();
    assert_eq!(ui.state().editor.rigging.bone, None);
}

#[test]
fn bones_are_added_and_deleted() {
    let mut ui = open();
    add(&mut ui, "person");
    act(&mut ui, Action::Rig(RigAction::Create));
    click(&mut ui, "left hand");
    click(&mut ui, "Add bone");
    assert_eq!(rig(&ui).bones().len(), 21);
    ui.key_press(Key::Delete);
    ui.run();
    assert_eq!(rig(&ui).bones().len(), 19);
    assert_eq!(object_count(&ui), polyonga_objects(&ui), "the model itself stays");
    click(&mut ui, "Remove skeleton");
    let session = ui.state().shared.lock();
    assert!(session.doc().objects().iter().all(|o| o.rig.is_none()));
}

fn polyonga_objects(ui: &Ui) -> usize {
    let session = ui.state().shared.lock();
    session.doc().subtree(session.doc().objects()[0].id).len()
}

#[test]
fn parts_of_a_posed_model_are_edited_at_rest() {
    let mut ui = open();
    let root = add(&mut ui, "person");
    act(&mut ui, Action::Rig(RigAction::Create));
    let arm = bone(&ui, "left_upper_arm").id;
    let shared = ui.state().shared.clone();
    let turn = glam::Quat::from_rotation_z(1.0);
    shared.lock().edit(|doc| doc.edit_rig(root, |r| r.set_turn(arm, turn, false))).unwrap();
    act(&mut ui, Action::Enter(Workspace::Model));
    let top = |ui: &mut Ui| {
        let session = shared.lock();
        ui.state_mut().editor.model_bounds(&session).max.x
    };
    let posed = top(&mut ui);
    let part = shared.lock().doc().objects().iter().find(|o| !o.is_group()).unwrap().id;
    shared.lock().selection = vec![part];
    ui.run();
    let rest = top(&mut ui);
    assert!(posed > rest + 0.1, "{posed} {rest}");
    shared.lock().selection = vec![root];
    ui.run();
    assert_eq!(top(&mut ui), posed);
}

#[test]
fn animals_and_chains_get_their_bones() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, false);
    add(&mut ui, "cat");
    act(&mut ui, Action::Enter(Workspace::Rig));
    click(&mut ui, "Dört ayak");
    click(&mut ui, "İskeleti oturt");
    act(&mut ui, Action::Look(55.0, 15.0));
    shot(&mut ui, "rig_cat");
    ui.state_mut().editor.rigging.kind = TemplateKind::Chain;
    act(&mut ui, Action::Rig(RigAction::Create));
    assert_eq!(rig(&ui).bones().len(), 4);
}

#[test]
fn the_skeleton_fits_into_a_small_window() {
    let mut ui = start(vec2(800.0, 540.0), Lang::Tr, false);
    add(&mut ui, "robot");
    let switch = ui.get_by_role_and_label(Role::Button, "İskelet").rect();
    let undo = ui.get_by_role_and_label(Role::Button, "Geri al").rect();
    assert!(undo.right() < switch.left(), "{undo} {switch}");
    click(&mut ui, "İskelet");
    shot(&mut ui, "small_rig_empty");
    click(&mut ui, "İskeleti oturt");
    click(&mut ui, "sol ön kol");
    shot(&mut ui, "small_rig_joints");
    click(&mut ui, "Poz");
    shot(&mut ui, "small_rig_pose");
    let button = ui.get_by_role_and_label(Role::Button, "Pozu sıfırla").rect();
    assert!(button.right() < 800.0 && button.bottom() < 540.0, "{button:?}");
}

#[test]
fn bones_are_named_in_both_languages() {
    let tr = polyonga::i18n::I18n(Lang::Tr);
    assert_eq!(bone_name(tr, "left_upper_arm"), "sol üst kol");
    assert_eq!(bone_name(tr, "right_hind_foot"), "sağ arka ayak");
    assert_eq!(bone_name(tr, "tail_2"), "kuyruk 2");
    assert_eq!(bone_name(tr, "left_thumb"), "left_thumb");
}
