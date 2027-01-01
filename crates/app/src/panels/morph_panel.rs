//! Shape keys of an object, and their values in a clip.

use super::section::{extra, heading};
use super::tool_cards::command_card;
use crate::actions::Action;
use crate::editor::Editor;
use crate::icons::Icon;
use crate::morphing::{MorphAction, free_side};
use crate::widgets::{caption, card, inset, name_field, percent, small_icon_button, tint_button, title};
use eframe::egui::{Align, Layout, RichText, Ui, vec2};
use polyonga_core::{Morph, ObjectId, Rig, Session};

/// Keys of the selected shape, each with its name, its value and its buttons.
pub fn show(ui: &mut Ui, ed: &mut Editor, session: &mut Session, id: ObjectId) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let Some(object) = session.doc().get(id).cloned() else { return };
    card(ui, &theme, |ui| {
        let keys = object.morphs();
        // Few models need them, so they are closed until there is one.
        let is_open = if keys.is_empty() { extra(ui, ed, "morph.title") } else { heading(ui, ed, "morph.title") };
        if !is_open {
            return;
        }
        caption(ui, i18n.t("morph.about"));
        for i in 0..keys.len() {
            inset(ui, &theme, |ui| key(ui, ed, session, id, keys, i, object.active_morph()));
        }
        command_card(ui, ed, session, "morph.add", "morph.add");
    });
}

fn key(
    ui: &mut Ui,
    ed: &mut Editor,
    session: &mut Session,
    id: ObjectId,
    keys: &[Morph],
    i: usize,
    active: Option<&str>,
) {
    let (i18n, theme, old) = (ed.i18n(), ed.theme(), &keys[i]);
    let is_active = active == Some(&old.name);
    let mut new_name = None;
    ui.spacing_mut().item_spacing.x = 2.0;
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let tip = |key: &str| format!("{}: {}", i18n.t(key), old.name);
            if small_icon_button(ui, &theme, Icon::Trash, &tip("morph.delete")).clicked() {
                ed.act(Action::Morph(MorphAction::Remove(i)));
            }
            if let Some(other) = free_side(keys, &old.name) {
                let tip = format!("{}: {other}", i18n.t("morph.mirror"));
                if small_icon_button(ui, &theme, Icon::Symmetry, &tip).clicked() {
                    ed.act(Action::Morph(MorphAction::Mirror(i)));
                }
            }
            if !is_active && small_icon_button(ui, &theme, Icon::Pencil, &tip("morph.edit")).clicked() {
                ed.act(Action::Morph(MorphAction::Edit(i)));
            }
            new_name = name_field(ui, i18n.t("morph.rename"), id, &old.name);
        });
    });
    ui.spacing_mut().item_spacing.x = 8.0;
    let mut name = old.name.clone();
    if let Some(new) = new_name {
        let result = session.edit_apart(|doc| doc.rename_morph(id, &old.name, &new));
        if ed.report(result).is_some() {
            name = new;
        }
    }
    if is_active {
        ui.label(RichText::new(i18n.t("morph.editing")).small().color(theme.accent));
        let size = vec2(ui.available_width(), 30.0);
        if ui.add_sized(size, tint_button(&theme, i18n.t("morph.finish"))).clicked() {
            ed.act(Action::Morph(MorphAction::Finish));
        }
        return;
    }
    let mut value = old.value;
    // While one of them is edited, the object has its form alone.
    ui.add_enabled_ui(active.is_none(), |ui| percent(ui, i18n.t("morph.value"), &mut value, 0));
    if value != old.value {
        let result = session.edit(|doc| doc.set_morph(id, &name, value));
        ed.report(result);
    }
}

/// Values of all shape keys of a model in the shown frame. Moving one makes a key of the clip.
pub fn in_clip(ui: &mut Ui, ed: &mut Editor, session: &mut Session, root: ObjectId, shown: &Rig) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let own = session.doc().morph_names(root).into_iter().map(|(name, value)| (name.to_owned(), value));
    let keys: Vec<(String, f32)> = own.collect();
    if keys.is_empty() {
        return;
    }
    card(ui, &theme, |ui| {
        ui.label(title(i18n.t("morph.title")));
        caption(ui, i18n.t("morph.in_clip"));
        for (name, own) in keys {
            let old = shown.shape_value(&name).unwrap_or(own);
            let mut value = old;
            percent(ui, &name, &mut value, 0);
            if value != old {
                let result = ed.change_pose(session, false, |rig| rig.set_shape(&name, value));
                ed.report(result);
            }
        }
    });
}
