//! Settings of the measured cut.

use crate::actions::Action;
use crate::commands::Command;
use crate::editor::Editor;
use crate::i18n::I18n;
use crate::mesh_edit::{Extent, MeasuredCut};
use crate::widgets::{about_tool, caption, card, check, number, tabs, tint_button, title, wide_button};
use eframe::egui::{Ui, vec2};
use polyonga_core::Session;
use polyonga_core::geometry::Axis;

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &Session) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let Some(edit) = &mut ed.mesh_edit else { return };
    let (doc, has_faces) = (session.doc(), !edit.faces.is_empty());
    let world = edit.world(doc);
    let axes = Axis::ALL;
    let Some(extents) = edit.mesh(doc).map(|mesh| axes.map(|axis| Extent::new(mesh, world, axis))) else { return };
    let Some(cut) = &mut edit.cut else { return };
    let command = Command::get("mesh.measured_cut");
    let (mut is_done, mut is_cancelled) = (false, false);
    card(ui, &theme, |ui| {
        about_tool(ui, &theme, command.id, command.icon, command.name(i18n), command.about(i18n));
        ui.add_space(4.0);

        ui.label(title(i18n.t("cut.direction")));
        let before = cut.axis;
        tabs(ui, &theme, &mut cut.axis, &[(Axis::X, "X"), (Axis::Y, "Y"), (Axis::Z, "Z")]);
        caption(ui, i18n.t(["axis.x", "axis.y", "axis.z"][cut.axis as usize]));
        let extent = extents[cut.axis as usize];
        if cut.axis != before {
            cut.divide_evenly(extent);
        }

        ui.label(title(i18n.t("cut.from")));
        let ends = match cut.axis {
            Axis::X => ["cut.left", "cut.right"],
            Axis::Y => ["cut.bottom", "cut.top"],
            Axis::Z => ["cut.back", "cut.front"],
        };
        tabs(ui, &theme, &mut cut.from_end, &[(false, i18n.t(ends[0])), (true, i18n.t(ends[1]))]);

        ui.add_space(2.0);
        number(ui, i18n.t("cut.distance"), &mut cut.distance, 0.01, 0.001..=extent.meters().max(0.002));
        let most = cut.most(extent);
        cut.count = cut.count.min(most);
        // Dividing evenly makes room for more, so the field allows what fits then.
        let mut count = cut.count;
        if number(ui, i18n.t("cut.count"), &mut count, 0.05, 1..=crate::mesh_edit::MAX_CUTS) {
            cut.count = count;
            if count > most {
                cut.divide_evenly(extent);
            }
        }
        if wide_button(ui, i18n.t("cut.evenly")).on_hover_text(i18n.t("cut.evenly_tip")).clicked() {
            cut.divide_evenly(extent);
        }
        if has_faces {
            check(ui, &theme, &mut cut.only_selected, i18n.t("cut.only_selected"));
        } else {
            cut.only_selected = false;
        }
        caption(ui, &pieces(i18n, cut, extent));

        ui.add_space(4.0);
        let size = vec2(ui.available_width(), 32.0);
        is_done = ui.add_sized(size, tint_button(&theme, i18n.t("mesh.knife_cut"))).clicked();
        is_cancelled = wide_button(ui, i18n.t("action.cancel")).clicked();
    });
    if is_done {
        ed.act(Action::FinishKnife);
    } else if is_cancelled {
        ed.act(Action::ToggleCut);
    }
}

/// Such as "Pieces: 2 × 0.3 m + 0.4 m".
fn pieces(i18n: I18n, cut: &MeasuredCut, extent: Extent) -> String {
    let short = |meters: f32| (meters * 1000.0).round() / 1000.0;
    let count = cut.places(extent).len();
    let rest = short(extent.meters() - cut.distance * count as f32);
    let distance = short(cut.distance);
    let text = i18n.t("cut.pieces");
    if (rest - distance).abs() < 0.002 {
        format!("{text}: {} × {distance} m", count + 1)
    } else if count == 1 {
        format!("{text}: {distance} m + {rest} m")
    } else {
        format!("{text}: {count} × {distance} m + {rest} m")
    }
}
