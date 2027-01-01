use super::section::heading;
use super::{
    along_panel, arrange, check as check_panel, clip_panel, color_page, hole_panel, link_panel, look_row, mesh_panel,
    modifiers, morph_panel, paint_panel, reference_panel, rig_panel, scatter_panel, sculpt_panel, shape_params,
    slot_colors, tool_cards::command_card, tools::light_choice,
};
use crate::actions::{Action, LookAction};
use crate::commands::Command;
use crate::editor::Editor;
use crate::icons::Icon;
use crate::theme::bold;
use crate::widgets::{
    axis_names, button_row, card, check, icon_button, row, sized_icon_button, slider, tabs, text_field, title, vector,
    wide_button,
};
use crate::workspace::Workspace;
use eframe::egui::{
    Align, Align2, Area, Context, FontId, Id, Label, Layout, Order, Rect, RichText, ScrollArea, Ui, UiBuilder, vec2,
};
use polyonga_core::geometry::{BooleanOp, DEFAULT_SMOOTH, Shape};
use polyonga_core::{Object, ObjectId, Session};

/// Width of the panel in a window of this width.
pub fn width(ed: &Editor, window: f32) -> f32 {
    // The numbers of a color need more room than the fields of a shape.
    let least = if ed.workspace == Workspace::Color { 270.0 } else { 200.0 };
    (window * 0.25).clamp(least, 300.0)
}

/// Editing points, sculpting and the like need their tools, so those are always shown.
pub fn is_shown(ed: &Editor) -> bool {
    let is_editing = ed.mesh_edit.is_some() || ed.sculpt.is_some() || ed.painting.is_some() || ed.is_placing();
    ed.settings.inspector || is_editing || ed.workspace.has_bones()
}

/// Brings the hidden panel back.
pub fn show_button(ctx: &Context, ed: &mut Editor, view: Rect) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let area = Area::new(Id::unique("show inspector")).order(Order::Middle).pivot(Align2::RIGHT_TOP);
    area.fixed_pos(view.right_top() + vec2(-12.0, 12.0)).show(ctx, |ui| {
        theme.float_frame().inner_margin(4).show(ui, |ui| {
            if icon_button(ui, &theme, Icon::Panel, i18n.t("view.show_panel"), false).clicked() {
                ed.settings.inspector = true;
            }
        });
    });
}

/// Settings of the selection. The panel stays when nothing is selected, because a view that
/// changes its size would move the clicked object away from the pointer.
pub fn show(ui: &mut Ui, ed: &mut Editor, session: &mut Session) {
    // Contents that are too wide are cut off instead of pushing the panel into the view.
    let rect = ui.available_rect_before_wrap();
    ui.advance_cursor_after_rect(rect);
    let ui = &mut ui.new_child(UiBuilder::new().max_rect(rect));
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        if ed.workspace == Workspace::Rig {
            rig_panel::show(ui, ed, session);
        } else if ed.workspace == Workspace::Animate {
            clip_panel::show(ui, ed, session);
        } else if ed.painting.is_some() {
            paint_panel::show(ui, ed, session);
        } else if ed.workspace == Workspace::Color {
            color_page::show(ui, ed, session);
        } else if ed.hole.is_some() {
            hole_panel::show(ui, ed);
        } else if ed.scatter.is_some() {
            scatter_panel::show(ui, ed, session);
        } else if ed.along.is_some() {
            along_panel::show(ui, ed, session);
        } else if ed.sculpt.is_some() {
            sculpt_panel::show(ui, ed);
        } else if ed.mesh_edit.is_some() {
            mesh_panel::show(ui, ed, session);
        } else {
            match session.selection[..] {
                [] => nothing(ui, ed, session),
                [id] => single(ui, ed, session, id),
                _ => several(ui, ed, session),
            }
        }
    });
}

fn nothing(ui: &mut Ui, ed: &mut Editor, session: &mut Session) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    header(ui, ed, false, |ui| {
        ui.label(RichText::new(i18n.t("prop.title")).font(bold(15.0)));
    });
    ui.add(Label::new(RichText::new(i18n.t("prop.nothing")).color(theme.weak)).wrap());
    ui.add_space(4.0);
    card(ui, &theme, |ui| {
        ui.label(title(i18n.t("light.title")));
        light_choice(ui, i18n, &mut ed.settings.light, (ui.available_width() - 4.0).max(60.0));
    });
    reference_panel::show(ui, ed, session);
}

/// Name or summary of the selection, with buttons for it and the one that hides the panel.
pub(super) fn header(ui: &mut Ui, ed: &mut Editor, has_selection: bool, add: impl FnOnce(&mut Ui)) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_button(ui, &theme, Icon::Panel, i18n.t("view.hide_panel"), false).clicked() {
                ed.settings.inspector = false;
            }
            // Only pages about objects have something to copy.
            if ed.workspace == Workspace::Model && has_selection {
                ui.spacing_mut().item_spacing.x = 2.0;
                let buttons = [
                    (Icon::Trash, "action.delete", Action::Delete),
                    (Icon::Copy, "action.duplicate", Action::Duplicate),
                ];
                for (icon, name, action) in buttons {
                    if sized_icon_button(ui, &theme, icon, i18n.t(name), false, 28.0).clicked() {
                        ed.act(action);
                    }
                }
            }
            ui.with_layout(Layout::left_to_right(Align::Center), add);
        });
    });
}

fn single(ui: &mut Ui, ed: &mut Editor, session: &mut Session, id: ObjectId) {
    let Some(before) = session.doc().get(id).cloned() else { return };
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let mut object = Object::clone(&before);
    header(ui, ed, true, |ui| {
        text_field(ui, i18n.t("prop.name"), &mut object.name, "");
    });
    if object.name.trim().is_empty() {
        object.name.clone_from(&before.name);
    }
    let kind = object.shape.as_ref().map_or(i18n.t("object.group"), |s| i18n.sub("shape", s.kind()));
    let edited =
        object.source.as_ref().map(|s| format!("{}, {}", i18n.sub("shape", s.shape.kind()), i18n.t("mesh.edited")));
    let kind = edited.as_deref().unwrap_or(kind);
    // Shapes with settings show their kind next to those.
    let has_settings = object.shape.as_ref().is_some_and(|s| !matches!(s, Shape::Mesh(_)));
    if !has_settings {
        ui.label(RichText::new(kind).small().weak());
    }
    if before.source.is_some() && wide_button(ui, i18n.t("action.back_to_shape")).clicked() {
        ed.act(Action::BackToShape);
    }
    if crate::along::selected_row(session).is_some() {
        card(ui, &theme, |ui| command_card(ui, ed, session, "action.edit_row", "action.edit_row"));
    }
    link_panel::show(ui, ed, session);
    // The words of a text are what most people want to change.
    let is_text = matches!(object.shape, Some(Shape::Text(_)));
    if is_text {
        shape_card(ui, ed, &mut object, kind);
    }

    if before.shape.is_some() {
        card(ui, &theme, |ui| {
            if heading(ui, ed, "prop.do") {
                command_card(ui, ed, session, "action.edit_mesh", "action.edit_points");
                command_card(ui, ed, session, "action.hole", "action.hole");
                command_card(ui, ed, session, "mesh.measured_cut", "mesh.measured_cut");
                command_card(ui, ed, session, "action.sculpt", "action.sculpt");
                copies(ui, ed, session);
            }
        });
    } else {
        card(ui, &theme, |ui| copies(ui, ed, session));
    }

    let current = ed.size(session, id);
    let mut size = current;
    card(ui, &theme, |ui| {
        if !heading(ui, ed, "prop.transform") {
            return;
        }
        axis_names(ui);
        vector(ui, i18n.t("prop.position"), &mut object.transform.position, 0.01, -10_000.0..=10_000.0);
        vector(ui, i18n.t("prop.rotation"), &mut object.transform.rotation, 0.5, -3600.0..=3600.0);
        vector(ui, i18n.t("prop.size"), &mut size, 0.01, 0.0..=10_000.0);
    });

    if object.shape.is_some() {
        if !is_text {
            shape_card(ui, ed, &mut object, kind);
        }
        card(ui, &theme, |ui| {
            slot_colors::show(ui, ed, session, &mut object);
            look_row::show(ui, ed, session);
        });
        card(ui, &theme, |ui| modifiers::show(ui, ed, session, &mut object));
        morphs(ui, ed, session, &mut object);
    }
    card(ui, &theme, |ui| advanced(ui, ed, &mut object));
    if object.shape.is_some() {
        check_panel::show(ui, ed, session, id);
        if let Some(error) = &ed.evaluator.object(session.doc(), id).error {
            ui.colored_label(theme.danger, i18n.error(error));
        }
    }
    if size != current {
        let result = session.edit(|doc| doc.set_size(id, current, size));
        ed.report(result);
    } else if object != *before {
        let result = session.edit(|doc| {
            doc.set_transform(id, object.transform)?;
            *doc.get_mut(id)? = object;
            Ok(())
        });
        ed.report(result);
    }
    let keys: &[&str] = if before.is_group() { &["action.ungroup", "action.make_part"] } else { &["action.make_part"] };
    let texts: Vec<_> = keys.iter().map(|k| i18n.t(k)).collect();
    if let Some(i) = button_row(ui, &texts) {
        ed.act(match keys[i] {
            "action.ungroup" => Action::Ungroup,
            _ => Action::SavePart,
        });
    }
}

/// The shape keys change the project themselves, apart from the other settings.
fn morphs(ui: &mut Ui, ed: &mut Editor, session: &mut Session, object: &mut Object) {
    let id = object.id;
    let before = session.revision();
    morph_panel::show(ui, ed, session, id);
    if let Some(new) = session.doc().get(id).filter(|_| session.revision() != before) {
        object.morphs.clone_from(&new.morphs);
        // A new name also goes into the clips.
        object.rig.clone_from(&new.rig);
    }
}

/// Tools that make many copies.
fn copies(ui: &mut Ui, ed: &mut Editor, session: &Session) {
    for id in ["action.scatter", "action.along"] {
        command_card(ui, ed, session, id, id);
    }
}

/// Settings of the shape and how its edges look. `kind` is its name.
fn shape_card(ui: &mut Ui, ed: &mut Editor, object: &mut Object, kind: &str) {
    let theme = ed.theme();
    let Some(shape) = &mut object.shape else { return };
    card(ui, &theme, |ui| {
        if !matches!(shape, Shape::Mesh(_)) {
            let corner = ui.max_rect().right_top() + vec2(0.0, 12.0);
            ui.painter().text(corner, Align2::RIGHT_CENTER, kind, FontId::proportional(12.0), theme.weak);
            if heading(ui, ed, "prop.shape") {
                shape_params::show(ui, ed, object.id, shape);
            }
        }
        look(ui, ed, &mut object.smooth);
    });
}

/// What only a few models need.
fn advanced(ui: &mut Ui, ed: &mut Editor, object: &mut Object) {
    if !heading(ui, ed, "prop.advanced") {
        return;
    }
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let mut scale = object.transform.scale;
    if vector(ui, i18n.t("prop.scale"), &mut scale, 0.01, -1000.0..=1000.0) {
        // Zero would flatten the object for good.
        object.transform.scale = scale.map(|s| if s.abs() < 0.001 { 0.001 } else { s });
    }
    if object.shape.is_some() {
        check(ui, &theme, &mut object.centered, i18n.t("prop.centered"));
    }
}

/// Flat or smooth, and up to which angle.
fn look(ui: &mut Ui, ed: &Editor, smooth: &mut f32) {
    let i18n = ed.i18n();
    let mut is_smooth = *smooth > 0.0;
    let names = [(false, i18n.t("look.flat")), (true, i18n.t("look.smooth"))];
    // Both names do not fit beside the label in a small window.
    if ui.available_width() < 220.0 {
        ui.label(RichText::new(i18n.t("look.title")).weak());
        tabs(ui, &ed.theme(), &mut is_smooth, &names);
    } else {
        row(ui, i18n.t("look.title"), |ui| tabs(ui, &ed.theme(), &mut is_smooth, &names));
    }
    if is_smooth != (*smooth > 0.0) {
        *smooth = if is_smooth { DEFAULT_SMOOTH } else { 0.0 };
    }
    if is_smooth {
        slider(ui, i18n.t("look.angle"), smooth, 1.0..=180.0);
    }
}

fn several(ui: &mut Ui, ed: &mut Editor, session: &Session) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let count = session.selection.len();
    header(ui, ed, true, |ui| {
        ui.label(RichText::new(format!("{count} {}", i18n.t("prop.selected"))).font(bold(15.0)));
    });
    link_panel::show(ui, ed, session);
    let doc = session.doc();
    let only_shapes = session.selection.iter().all(|&id| doc.get(id).is_some_and(|o| !o.is_group()));
    if only_shapes {
        card(ui, &theme, |ui| {
            ui.label(title(i18n.t("boolean.title")));
            let first = doc.get(session.selection[0]).map_or("", |o| o.name.as_str());
            ui.label(RichText::new(format!("{} {first}", i18n.t("boolean.target"))).small().weak());
            for op in [BooleanOp::Subtract, BooleanOp::Union, BooleanOp::Intersect] {
                let id = format!("boolean.{}", op.kind());
                command_card(ui, ed, session, &id, &id);
            }
        });
    }
    card(ui, &theme, |ui| copies(ui, ed, session));
    let can_paste = Command::get("look.paste").needs.missing(ed, session).is_none();
    if can_paste && wide_button(ui, i18n.t("look.paste")).clicked() {
        ed.act(Action::CopyLook(LookAction::Paste));
    }
    arrange::show(ui, ed, session);
    if wide_button(ui, i18n.t("action.group")).clicked() {
        ed.act(Action::Group);
    }
    if wide_button(ui, i18n.t("action.make_part")).clicked() {
        ed.act(Action::SavePart);
    }
}
