//! List of all bones, with children below their parents.

use crate::editor::Editor;
use crate::rigging::bone_name;
use eframe::egui::{Align2, Color32, Role, ScrollArea, Sense, TextStyle, Ui, WidgetInfo, vec2};
use polyonga_core::rig::Bone;
use polyonga_core::{Rig, Session};

const STEP: f32 = 11.0;

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &Session) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let Some((_, rig)) = ed.rig_target(session) else {
        // A short text would make the panel narrow for good.
        ui.set_min_width(ui.available_width());
        ui.weak(i18n.t("rig.no_bones"));
        return;
    };
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        let mut rows = Vec::new();
        rig.bones().iter().filter(|b| b.parent.is_none()).for_each(|b| add(&rig, b, 0, &mut rows));
        for (bone, depth) in rows {
            let text = bone_name(i18n, &bone.name);
            let is_current = ed.rigging.bone == Some(bone.id);
            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
            response.widget_info(|| WidgetInfo::selected(Role::Button, true, is_current, &text));
            let fill = match (is_current, response.hovered()) {
                (true, _) => theme.tint,
                (false, true) => theme.raised,
                (false, false) => Color32::TRANSPARENT,
            };
            ui.painter().rect_filled(rect, 5.0, fill);
            let place = rect.left_center() + vec2(8.0 + depth as f32 * STEP, 0.0);
            let font = TextStyle::Body.resolve(ui.style());
            ui.painter_at(rect).text(place, Align2::LEFT_CENTER, &text, font, theme.text);
            if response.clicked() {
                ed.rigging.bone = Some(bone.id);
            }
        }
    });
}

fn add<'a>(rig: &'a Rig, bone: &'a Bone, depth: usize, out: &mut Vec<(&'a Bone, usize)>) {
    out.push((bone, depth));
    rig.children(bone.id).for_each(|child| add(rig, child, depth + 1, out));
}
