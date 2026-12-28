use super::palette::swatch_button;
use super::section::heading;
use super::{mesh_panel, modifiers, shape_params};
use crate::actions::Action;
use crate::editor::Editor;
use crate::icons::Icon;
use crate::theme::{GAP, bold};
use crate::widgets::{card, check, icon_button, text_field, title, vector, wide_button};
use eframe::egui::{
    Align, Align2, Area, Context, Id, Label, Layout, Order, Popup, Rect, RichText, ScrollArea, Ui, vec2,
};
use polyonga_core::geometry::{BooleanOp, Shape};
use polyonga_core::{Object, ObjectId, Session};

/// Width of the panel in a view of this size.
pub fn width(view: Rect) -> f32 {
    (view.width() * 0.38).clamp(200.0, 300.0)
}

/// Settings of the selection. Floats over the view, because a view that changes its size
/// would move the clicked object away from the pointer. Returns the used area.
pub fn show(ctx: &Context, ed: &mut Editor, session: &mut Session, view: Rect) -> Option<Rect> {
    if session.selection.is_empty() && ed.mesh_edit.is_none() {
        return None;
    }
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let area = Area::new(Id::unique("inspector")).order(Order::Middle).pivot(Align2::RIGHT_TOP);
    let area = area.fixed_pos(view.right_top() + vec2(-GAP, GAP)).show(ctx, |ui| {
        // Editing points and faces needs its tools, so they are always shown.
        if !ed.settings.inspector && ed.mesh_edit.is_none() {
            theme.float_frame().inner_margin(4).show(ui, |ui| {
                if icon_button(ui, &theme, Icon::Panel, i18n.t("view.show_panel"), false).clicked() {
                    ed.settings.inspector = true;
                }
            });
            return;
        }
        theme.float_frame().inner_margin(10).show(ui, |ui| {
            ui.set_width(width(view) - 22.0);
            let height = (view.height() - GAP * 2.0 - 22.0).max(80.0);
            // Without the smallest height, the panel could never grow beyond its last size.
            ScrollArea::vertical().auto_shrink([false, true]).max_height(height).min_scrolled_height(height).show(
                ui,
                |ui| {
                    if ed.mesh_edit.is_some() {
                        mesh_panel::show(ui, ed, session);
                        return;
                    }
                    match session.selection[..] {
                        [] => {}
                        [id] => single(ui, ed, session, id),
                        _ => several(ui, ed, session),
                    }
                },
            );
        });
    });
    Some(area.response.rect)
}

/// Name or summary of the selection, with the button that hides the panel.
fn header(ui: &mut Ui, ed: &mut Editor, add: impl FnOnce(&mut Ui)) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_button(ui, &theme, Icon::Panel, i18n.t("view.hide_panel"), false).clicked() {
                ed.settings.inspector = false;
            }
            ui.with_layout(Layout::left_to_right(Align::Center), add);
        });
    });
}
fn single(ui: &mut Ui, ed: &mut Editor, session: &mut Session, id: ObjectId) {
    let Some(before) = session.doc().get(id).cloned() else { return };
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let mut object = Object::clone(&before);
    header(ui, ed, |ui| {
        text_field(ui, i18n.t("prop.name"), &mut object.name, "");
    });
    if object.name.trim().is_empty() {
        object.name.clone_from(&before.name);
    }
    let kind = object.shape.as_ref().map_or(i18n.t("object.group"), |s| i18n.sub("shape", s.kind()));
    ui.label(RichText::new(kind).small().weak());

    card(ui, &theme, |ui| {
        if !heading(ui, ed, "prop.transform") {
            return;
        }
        vector(ui, i18n.t("prop.position"), &mut object.transform.position, 0.01, -10_000.0..=10_000.0);
        vector(ui, i18n.t("prop.rotation"), &mut object.transform.rotation, 0.5, -3600.0..=3600.0);
        let mut scale = object.transform.scale;
        if vector(ui, i18n.t("prop.scale"), &mut scale, 0.01, -1000.0..=1000.0) {
            // Zero would flatten the object for good.
            object.transform.scale = scale.map(|s| if s.abs() < 0.001 { 0.001 } else { s });
        }
        if object.shape.is_some() {
            check(ui, &theme, &mut object.centered, i18n.t("prop.centered"));
        }
    });

    if let Some(shape) = &mut object.shape {
        if !matches!(shape, Shape::Mesh(_)) {
            card(ui, &theme, |ui| {
                if heading(ui, ed, "prop.shape") {
                    shape_params::show(ui, ed, id, shape);
                }
            });
        }
        card(ui, &theme, |ui| colors(ui, ed, session, &mut object));
        card(ui, &theme, |ui| modifiers::show(ui, ed, session, &mut object));
        if let Some(error) = &ed.evaluator.object(session.doc(), id).error {
            ui.colored_label(theme.danger, i18n.error(error));
        }
    }
    if object != *before {
        let result = session.edit(|doc| {
            doc.set_transform(id, object.transform)?;
            *doc.get_mut(id)? = object;
            Ok(())
        });
        ed.report(result);
    }
    let (key, action) = if before.is_group() {
        ("action.ungroup", Action::Ungroup)
    } else {
        ("action.edit_mesh", Action::ToggleMeshEdit)
    };
    if wide_button(ui, i18n.t(key)).clicked() {
        ed.act(action);
    }
    footer(ui, ed);
}

fn colors(ui: &mut Ui, ed: &mut Editor, session: &Session, object: &mut Object) {
    let i18n = ed.i18n();
    let Some(shape) = &object.shape else { return };
    if !heading(ui, ed, "prop.colors") {
        return;
    }
    // Meshes made from other shapes can have any number of colors, which have no names.
    if matches!(shape, Shape::Mesh(_)) && object.colors.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            for slot in 0..object.colors.len() {
                color(ui, ed, session, object, slot);
            }
        });
        return;
    }
    let slots = shape.slots().to_vec();
    let width = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
    for (line, names) in slots.chunks(2).enumerate() {
        ui.horizontal(|ui| {
            for (column, name) in names.iter().enumerate() {
                let (rect, _) = ui.allocate_exact_size(vec2(width, 28.0), eframe::egui::Sense::hover());
                let cell = Rect::from_min_size(rect.min, rect.size());
                let layout = Layout::left_to_right(Align::Center);
                let mut ui = ui.new_child(eframe::egui::UiBuilder::new().max_rect(cell).layout(layout));
                color(&mut ui, ed, session, object, line * 2 + column);
                ui.add(Label::new(RichText::new(i18n.sub("slot", name)).weak()).truncate());
            }
        });
    }
}

/// Color of one slot, with the palette as a menu.
fn color(ui: &mut Ui, ed: &Editor, session: &Session, object: &mut Object, slot: usize) {
    let theme = ed.theme();
    let palette = &session.doc().palette;
    let current = object.swatch(slot as u16);
    let response = swatch_button(ui, &theme, palette.get(current), 24.0, false);
    Popup::menu(&response).show(|ui| {
        ui.set_max_width(228.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            for (i, swatch) in palette.swatches.iter().enumerate() {
                if swatch_button(ui, &theme, swatch, 24.0, i == current as usize).clicked() {
                    object.set_slot_color(slot, i as u16);
                    ui.close();
                }
            }
        });
    });
}

fn several(ui: &mut Ui, ed: &mut Editor, session: &Session) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let count = session.selection.len();
    header(ui, ed, |ui| {
        ui.label(RichText::new(format!("{count} {}", i18n.t("prop.selected"))).font(bold(15.0)));
    });
    let doc = session.doc();
    let only_shapes = session.selection.iter().all(|&id| doc.get(id).is_some_and(|o| !o.is_group()));
    if only_shapes {
        card(ui, &theme, |ui| {
            ui.label(title(i18n.t("boolean.title")));
            let first = doc.get(session.selection[0]).map_or("", |o| o.name.as_str());
            ui.label(RichText::new(format!("{} {first}", i18n.t("boolean.target"))).small().weak());
            for op in [BooleanOp::Subtract, BooleanOp::Union, BooleanOp::Intersect] {
                if wide_button(ui, i18n.sub("boolean", op.kind())).clicked() {
                    ed.act(Action::Boolean(op));
                }
            }
        });
    }
    if wide_button(ui, i18n.t("action.group")).clicked() {
        ed.act(Action::Group);
    }
    footer(ui, ed);
}

fn footer(ui: &mut Ui, ed: &mut Editor) {
    if wide_button(ui, ed.i18n().t("action.make_part")).clicked() {
        ed.act(Action::SavePart);
    }
}
