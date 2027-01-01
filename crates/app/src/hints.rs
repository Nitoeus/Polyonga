//! Short texts that tell what to do next.

use crate::actions::Action;
use crate::editor::{Editor, Tool};
use crate::reference::movable;
use crate::rigging::RigMode;
use crate::tour::examples;
use crate::workspace::Workspace;
use eframe::egui::{self, Align2, FontId, Rect};
use polyonga_core::Session;
use polyonga_core::geometry::paint::PaintTool;

/// Tells how to begin while the project is empty.
pub fn welcome(ui: &egui::Ui, ed: &mut Editor, rect: Rect) {
    let (painter, theme, i18n) = (ui.painter_at(rect), ed.theme(), ed.i18n());
    let first = match ed.workspace {
        Workspace::Model => "hint.add",
        Workspace::Color => "hint.no_model",
        Workspace::Rig | Workspace::Animate => "hint.no_body",
    };
    let text = format!("{}\n{}", i18n.t(first), i18n.t("hint.ai"));
    let galley = painter.layout(text, FontId::proportional(14.0), theme.weak, (rect.width() - 40.0).min(380.0));
    let area = Align2::CENTER_CENTER.anchor_size(rect.center(), galley.size());
    painter.rect_filled(area.expand(12.0), 10.0, theme.sky.gamma_multiply(0.85));
    painter.galley(area.min, galley, theme.weak);
    if ed.workspace != Workspace::Model {
        return;
    }
    let below = egui::Area::new(egui::Id::unique("welcome")).order(egui::Order::Middle).constrain_to(rect);
    below.pivot(Align2::CENTER_TOP).fixed_pos(area.center_bottom() + egui::vec2(0.0, 24.0)).show(ui.ctx(), |ui| {
        ui.set_max_width(rect.width() - 40.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(i18n.t("welcome.examples")).color(theme.weak));
            examples(ui, ed);
            if ui.button(egui::RichText::new(i18n.t("action.tour")).color(theme.accent)).clicked() {
                ed.act(Action::Tour);
            }
        });
    });
}

/// Key of the line about what the mouse does right now.
pub fn hint(ui: &egui::Ui, ed: &Editor, session: &Session) -> &'static str {
    if ui.input(|i| !i.raw.hovered_files.is_empty()) {
        "hint.drop"
    } else if ed.typing.is_open {
        "hint.typing"
    } else if ed.placing.is_some() {
        "hint.placing"
    } else if ed.hole.is_some() {
        "hint.hole"
    } else if ed.scatter.is_some() {
        "hint.scatter"
    } else if let Some(tool) = &ed.along {
        if tool.adds { "hint.along" } else { "hint.edit_row" }
    } else if ed.tool == Tool::Measure {
        "hint.measure"
    } else if ed.workspace == Workspace::Rig {
        match (ed.rig_target(session), ed.rigging.mode) {
            (None, _) => "hint.view",
            (_, RigMode::Joints) => "hint.rig_joints",
            (_, RigMode::Pose) => "hint.rig_pose",
            (_, RigMode::Weights) if ed.rigging.bone.is_none() => "need.bone",
            (_, RigMode::Weights) => "hint.rig_weights",
        }
    } else if ed.workspace == Workspace::Animate {
        if ed.chosen_clip(session).is_some() { "hint.animate" } else { "hint.view" }
    } else if ed.sculpt.is_some() {
        "hint.sculpt"
    } else if let Some(painting) = &ed.painting {
        if painting.tool == PaintTool::Fill { "hint.painting_fill" } else { "hint.painting" }
    } else if ed.mesh_edit.as_ref().is_some_and(|e| e.knife.is_some()) {
        "hint.knife"
    } else if ed.mesh_edit.as_ref().is_some_and(|e| e.cut.is_some()) {
        "hint.cut"
    } else if ed.mesh_edit.as_ref().and_then(|e| e.adjust.as_ref()).is_some_and(|a| a.grip.is_some()) {
        "hint.amount"
    } else if ed.mesh_edit.is_some() {
        "hint.mesh"
    } else if ed.tool == Tool::Paint {
        "hint.paint"
    } else if ed.tool == Tool::Pick {
        "hint.pick"
    } else if ed.tool == Tool::Canvas {
        "hint.canvas"
    } else if movable(ed, session).is_some() {
        "hint.reference"
    } else if ed.repeat.is_offered(session) {
        "hint.repeat"
    } else {
        "hint.view"
    }
}
