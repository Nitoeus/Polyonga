//! Settings of the skeleton of the selected model.

use super::mesh_panel::done_bar;
use super::{pose_panel, weight_panel};
use crate::actions::{Action, RigAction};
use crate::commands::Command;
use crate::editor::Editor;
use crate::rigging::{RigMode, TemplateKind, bone_name, turn_of};
use crate::widgets::{
    button_pair, caption, card, check, name, name_field, number, row, tabs, tint_button, title, vector, wide_button,
};
use crate::workspace::Workspace;
use eframe::egui::{ComboBox, RichText, Ui, vec2};
use polyonga_core::{Bone, BoneId, ObjectId, Rig, Session};

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &mut Session) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    if done_bar(ui, ed, "rig.title") {
        ed.act(Action::Enter(Workspace::Model));
    }
    let Some((root, rig)) = ed.rig_target(session) else {
        template(ui, ed, session, "rig.create");
        return;
    };
    let hint = match ed.rigging.mode {
        RigMode::Joints => "rig.joints_hint",
        RigMode::Pose => "rig.pose_hint",
        RigMode::Weights => "weights.hint",
    };
    ui.label(RichText::new(i18n.t(hint)).small().weak());
    if ed.rigging.mode == RigMode::Weights {
        weight_panel::show(ui, ed, session, &rig);
        return;
    }
    card(ui, &theme, |ui| match ed.rigging.mode {
        RigMode::Weights => {}
        RigMode::Joints => {
            check(ui, &theme, &mut ed.rigging.is_symmetric, i18n.t("mesh.symmetry"));
            joints(ui, ed, session, root, &rig);
        }
        RigMode::Pose => {
            check(ui, &theme, &mut ed.rigging.mirrors_pose, i18n.t("rig.mirrors_pose"));
            pose(ui, ed, session, &rig);
        }
    });
    if ed.rigging.mode == RigMode::Pose {
        pose_panel::show(ui, ed, session, &rig);
    }
    if let Some(part) = ed.rig_part(session) {
        card(ui, &theme, |ui| binding(ui, ed, session, part, &rig));
    }
    if ed.rigging.mode == RigMode::Joints {
        template(ui, ed, session, "rig.again");
        command(ui, ed, session, "rig.remove");
    }
}

pub(super) fn command(ui: &mut Ui, ed: &mut Editor, session: &Session, id: &str) {
    let command = Command::get(id);
    let is_ready = command.needs.missing(ed, session).is_none();
    if ui.add_enabled_ui(is_ready, |ui| wide_button(ui, ed.i18n().t(id))).inner.clicked() {
        ed.act((command.action)(ed, session));
    }
}

pub(super) fn pair(ui: &mut Ui, ed: &mut Editor, session: &Session, ids: [&str; 2]) {
    // Narrow panels would cut the texts off.
    if ui.available_width() < 210.0 {
        ids.iter().for_each(|id| command(ui, ed, session, id));
        return;
    }
    let commands = ids.map(Command::get);
    let enabled = commands.map(|c| c.needs.missing(ed, session).is_none());
    if let Some(i) = button_pair(ui, ids.map(|id| ed.i18n().t(id)), enabled) {
        ed.act((commands[i].action)(ed, session));
    }
}

fn template(ui: &mut Ui, ed: &mut Editor, session: &Session, button: &str) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let is_new = button == "rig.create";
    card(ui, &theme, |ui| {
        ui.label(title(i18n.t("rig.template")));
        caption(ui, i18n.t("tip.rig.template"));
        let kinds = [
            (TemplateKind::Person, i18n.t("rig.person")),
            (TemplateKind::Animal, i18n.t("rig.animal")),
            (TemplateKind::Chain, i18n.t("rig.chain")),
        ];
        tabs(ui, &theme, &mut ed.rigging.kind, &kinds);
        if ed.rigging.kind == TemplateKind::Chain {
            number(ui, i18n.t("rig.count"), &mut ed.rigging.count, 0.1, 1..=32);
        }
        if is_new {
            ui.label(RichText::new(i18n.t("rig.facing")).small().weak());
        }
        let missing = Command::get("rig.create").needs.missing(ed, session);
        if let Some(missing) = missing {
            ui.label(RichText::new(i18n.t(missing)).small().color(theme.danger));
        }
        let clicked = ui.add_enabled_ui(missing.is_none(), |ui| {
            if is_new {
                let size = vec2(ui.available_width(), 32.0);
                return ui.add_sized(size, tint_button(&theme, i18n.t(button))).clicked();
            }
            wide_button(ui, i18n.t(button)).on_hover_text(i18n.t("rig.again_tip")).clicked()
        });
        if clicked.inner {
            ed.act(Action::Rig(RigAction::Create));
        }
    });
}

pub(super) fn selected(ui: &mut Ui, ed: &Editor, rig: &Rig) -> Option<Bone> {
    let bone = ed.rigging.bone.and_then(|b| rig.get(b)).cloned();
    if bone.is_none() {
        ui.label(RichText::new(ed.i18n().t("need.bone")).small().weak());
    }
    bone
}

fn joints(ui: &mut Ui, ed: &mut Editor, session: &mut Session, root: ObjectId, rig: &Rig) {
    let i18n = ed.i18n();
    if let Some(bone) = selected(ui, ed, rig) {
        ui.label(title(&bone_name(i18n, &bone.name)));
        let field = ui.scope(|ui| name_field(ui, i18n.t("rig.name"), root, &bone.name));
        field.response.on_hover_text(i18n.t("rig.name_tip"));
        if let Some(name) = field.inner {
            let result = session.edit_apart(|doc| doc.edit_rig(root, |rig| rig.rename_bone(bone.id, &name)));
            ed.report(result);
        }
    }
    pair(ui, ed, session, ["rig.add_bone", "rig.delete_bone"]);
    command(ui, ed, session, "rig.mirror");
}

/// Angles of the selected bone in the pose that is shown.
pub(super) fn pose(ui: &mut Ui, ed: &mut Editor, session: &mut Session, rig: &Rig) {
    let i18n = ed.i18n();
    if let Some(bone) = selected(ui, ed, rig) {
        ui.label(title(&bone_name(i18n, &bone.name)));
        let mut angles = ed.rigging.angles(bone.id, bone.turn);
        if vector(ui, i18n.t("prop.rotation"), &mut angles, 0.5, -360.0..=360.0) {
            let is_mirrored = ed.rigging.mirrors_pose;
            let turn = turn_of(angles);
            let result = ed.change_pose(session, false, |rig| {
                rig.set_turn(bone.id, turn, is_mirrored)?;
                Ok(rig.get(bone.id).map_or(turn, |b| b.turn))
            });
            if let Some(turn) = ed.report(result) {
                ed.rigging.keep_angles(bone.id, turn, angles);
            }
        }
    }
    pair(ui, ed, session, ["rig.reset_bone", "rig.reset"]);
    command(ui, ed, session, "rig.mirror_pose");
}

#[derive(Clone, Copy, PartialEq)]
enum Binding {
    Automatic,
    Single,
    Painted,
}

/// Whether a part bends with several bones or goes along with a single one.
fn binding(ui: &mut Ui, ed: &mut Editor, session: &mut Session, part: ObjectId, rig: &Rig) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let Some(object) = session.doc().get(part) else { return };
    let (label, follows, is_painted) = (object.name.clone(), object.follows, object.weights.is_some());
    ui.label(title(i18n.t("rig.binding")));
    caption(ui, i18n.t("tip.rig.binding"));
    ui.label(RichText::new(format!("{}: {label}", i18n.t("rig.part"))).small().weak());
    let before = match (follows, is_painted) {
        (Some(_), _) => Binding::Single,
        (None, true) => Binding::Painted,
        (None, false) => Binding::Automatic,
    };
    let mut binding = before;
    let choices = [
        (Binding::Automatic, i18n.t("rig.auto")),
        (Binding::Single, i18n.t("rig.single")),
        (Binding::Painted, i18n.t("rig.painted")),
    ];
    // Painting is how a part becomes painted.
    tabs(ui, &theme, &mut binding, &choices[..if is_painted { 3 } else { 2 }]);
    let mut bone = follows;
    if binding != before {
        let first = ed.rigging.bone.or(rig.bones().first().map(|b| b.id));
        bone = first.filter(|_| binding == Binding::Single);
    }
    if let Some(bone) = &mut bone {
        row(ui, i18n.t("rig.bone"), |ui| bone_choice(ui, ed, rig, bone));
    }
    if bone != follows || binding != before {
        let result = session.edit(|doc| doc.follow(&[part], bone));
        ed.report(result);
    }
}

fn bone_choice(ui: &mut Ui, ed: &Editor, rig: &Rig, current: &mut BoneId) {
    let i18n = ed.i18n();
    let shown = rig.get(*current).map_or(String::new(), |b| bone_name(i18n, &b.name));
    let list = ComboBox::from_id_salt("bone").selected_text(shown).width(ui.available_width()).truncate();
    let list = list.height(300.0).show_ui(ui, |ui| {
        for bone in rig.bones() {
            ui.selectable_value(current, bone.id, bone_name(i18n, &bone.name));
        }
    });
    name(ui, &list.response, i18n.t("rig.bone"));
}
