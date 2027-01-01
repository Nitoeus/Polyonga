use crate::actions::{Action, LinkAction};
use crate::editor::Editor;
use crate::icons::Icon;
use crate::viewport::View;
use crate::widgets::icon_button;
use eframe::egui::{Align2, Area, Context, Id, Order, Rect, pos2, vec2};
use glam::Vec3;
use polyonga_core::Session;

/// Room for the arrows and rings of the tools around the origin.
const TOOL: f32 = 108.0;
const HALF_WIDTH: f32 = 114.0;
const HEIGHT: f32 = 46.0;

/// The most common commands, right above the selected objects. Stays inside of `area` and
/// beside or below the `card` in its left corner.
pub fn show(ctx: &Context, ed: &mut Editor, session: &Session, view: &View, area: Rect, card: Option<Rect>) {
    // It would be in the way while something moves or while single faces are edited.
    let is_dragging = ctx.input(|i| i.pointer.is_decidedly_dragging());
    let is_editing = ed.mesh_edit.is_some() || ed.sculpt.is_some() || ed.painting.is_some() || ed.workspace.has_bones();
    if session.selection.is_empty() || is_editing || ed.is_placing() || is_dragging {
        return;
    }
    let bounds = ed.selection_bounds(session);
    if bounds.is_empty() || area.width() < HALF_WIDTH * 2.0 || area.height() < HEIGHT {
        return;
    }
    let Some(center) = view.project(bounds.center()) else { return };
    let corners = (0..8).filter_map(|i| {
        let pick = |bit: usize, low: f32, high: f32| if i & bit == 0 { low } else { high };
        let (min, max) = (bounds.min, bounds.max);
        view.project(Vec3::new(pick(1, min.x, max.x), pick(2, min.y, max.y), pick(4, min.z, max.z)))
    });
    let top = corners.map(|c| c.y).fold(f32::INFINITY, f32::min);
    let origin = session.selection.first().map(|&id| session.doc().world_matrix(id).w_axis.truncate());
    let tool = origin.and_then(|o| view.project(o)).map_or(f32::INFINITY, |o| o.y - TOOL);
    if !view.rect.contains(center) {
        return;
    }
    let mut y = (top.min(tool) - 8.0).clamp(area.top() + HEIGHT, area.bottom());
    let mut left = area.left() + HALF_WIDTH;
    if let Some(card) = card.filter(|c| y - HEIGHT < c.bottom() + 8.0) {
        if card.right() + 8.0 + HALF_WIDTH * 2.0 < area.right() {
            left = card.right() + 8.0 + HALF_WIDTH;
        } else {
            y = (card.bottom() + 8.0 + HEIGHT).min(area.bottom());
        }
    }
    let x = center.x.clamp(left, (area.right() - HALF_WIDTH).max(left));

    let (i18n, theme) = (ed.i18n(), ed.theme());
    let bar = Area::new(Id::unique("quick bar")).order(Order::Middle).pivot(Align2::CENTER_BOTTOM);
    bar.fixed_pos(pos2(x.round(), y.round())).show(ctx, |ui| {
        theme.float_frame().inner_margin(4).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 0.0);
                let buttons = [
                    (Icon::Copy, "action.duplicate", Action::Duplicate),
                    (Icon::Linked, "action.duplicate_linked", Action::Link(LinkAction::Duplicate)),
                    (Icon::Drop, "action.drop", Action::DropToGround),
                    (Icon::Focus, "view.frame", Action::Frame),
                    (Icon::Alone, "view.alone", Action::ToggleAlone),
                    (Icon::Trash, "action.delete", Action::Delete),
                ];
                for (icon, name, action) in buttons {
                    if icon_button(ui, &theme, icon, i18n.t(name), false).clicked() {
                        ed.act(action);
                    }
                }
            });
        });
    });
}
