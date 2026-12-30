//! Settings of the weight brush.

use super::rig_panel::{command, selected};
use crate::editor::Editor;
use crate::rigging::bone_name;
use crate::widgets::{card, check, number, percent, title};
use eframe::egui::{Align, Color32, Layout, Mesh, RichText, Sense, Shape, Ui, pos2, vec2};
use polyonga_core::geometry::rig::WeightTool;
use polyonga_core::{Rig, Session};
use polyonga_render::weights::color;

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &Session, rig: &Rig) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    card(ui, &theme, |ui| {
        if let Some(bone) = selected(ui, ed, rig) {
            ui.label(title(&bone_name(i18n, &bone.name)));
        }
        scale(ui);
        ui.horizontal(|ui| {
            ui.label(RichText::new("0 %").small().weak());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new("100 %").small().weak());
            });
        });
    });
    if ed.weighting.body.is_none() {
        ui.label(RichText::new(i18n.t("weights.no_parts")).small().color(theme.danger));
        return;
    }
    let weighting = &mut ed.weighting;
    card(ui, &theme, |ui| {
        ui.label(title(i18n.sub("weights", weighting.tool.kind())));
        if weighting.tool == WeightTool::Smooth {
            ui.label(RichText::new(i18n.t("weights.smooth_tip")).small().weak());
        }
        number(ui, i18n.t("painting.radius"), &mut weighting.radius, 0.005, 0.001..=100.0);
        percent(ui, i18n.t("painting.strength"), &mut weighting.strength, 1);
        percent(ui, i18n.t("painting.softness"), &mut weighting.softness, 0);
        check(ui, &theme, &mut weighting.is_symmetric, i18n.t("mesh.symmetry"));
    });
    command(ui, ed, session, "weights.reset");
}

/// What the colors on the model mean.
fn scale(ui: &mut Ui) {
    const STEPS: u32 = 32;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 10.0), Sense::hover());
    let mut strip = Mesh::default();
    for i in 0..=STEPS {
        let part = i as f32 / STEPS as f32;
        let [r, g, b] = color(part);
        let x = rect.left() + rect.width() * part;
        strip.colored_vertex(pos2(x, rect.top()), Color32::from_rgb(r, g, b));
        strip.colored_vertex(pos2(x, rect.bottom()), Color32::from_rgb(r, g, b));
        if i > 0 {
            let first = i * 2;
            strip.add_triangle(first - 2, first - 1, first);
            strip.add_triangle(first - 1, first, first + 1);
        }
    }
    ui.painter().add(Shape::mesh(strip));
}
