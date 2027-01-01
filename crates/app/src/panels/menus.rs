//! Menus of the top bar. Their entries come from the list of commands.

use crate::actions::Action;
use crate::commands::Command;
use crate::editor::Editor;
use crate::icons::Icon;
use crate::widgets::{icon_button, icon_chip};
use eframe::egui::{Button, KeyboardShortcut, Popup, RichText, Ui};
use polyonga_core::Session;
use polyonga_export::Format;
use polyonga_render::{Light, Projection};

pub(crate) fn item(
    ui: &mut Ui,
    ed: &mut Editor,
    text: &str,
    shortcut: Option<&KeyboardShortcut>,
    enabled: bool,
    action: Action,
) {
    let mut button = Button::new(text);
    if let Some(shortcut) = shortcut {
        button = button.shortcut_text(RichText::new(ui.ctx().format_shortcut(shortcut)).weak());
    }
    if ui.add_enabled(enabled, button).clicked() {
        ed.act(action);
        ui.close();
    }
}

pub(crate) fn command(ui: &mut Ui, ed: &mut Editor, session: &Session, id: &str) {
    named(ui, ed, session, id, ed.i18n().t(id));
}

/// A command that needs fewer words inside of its menu.
pub(crate) fn named(ui: &mut Ui, ed: &mut Editor, session: &Session, id: &str, text: &str) {
    let command = Command::get(id);
    let enabled = command.needs.missing(ed, session).is_none();
    let action = (command.action)(ed, session);
    item(ui, ed, text, command.shortcut.as_ref(), enabled, action);
}

/// Groups of commands with some space between them.
pub(crate) fn commands(ui: &mut Ui, ed: &mut Editor, session: &Session, groups: &[&[&str]]) {
    for (i, group) in groups.iter().enumerate() {
        if i > 0 {
            ui.add_space(6.0);
        }
        group.iter().for_each(|id| command(ui, ed, session, id));
    }
}

/// One button for all menus, so that the project and the workspaces have room.
pub fn show(ui: &mut Ui, ed: &mut Editor, session: &Session, is_narrow: bool) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let text = i18n.t("menu.title");
    let button = if is_narrow {
        icon_button(ui, &theme, Icon::Menu, text, false)
    } else {
        icon_chip(ui, &theme, Icon::Menu, theme.text, text)
    };
    Popup::menu(&button).show(|ui| menus(ui, ed, session));
}

fn menus(ui: &mut Ui, ed: &mut Editor, session: &Session) {
    let i18n = ed.i18n();
    ui.menu_button(i18n.t("menu.file"), |ui| {
        commands(ui, ed, session, &[&["action.new", "action.open"]]);
        let recent = ed.settings.recent.clone();
        ui.add_enabled_ui(!recent.is_empty(), |ui| {
            ui.menu_button(i18n.t("action.recent"), |ui| {
                for path in recent {
                    let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                    if ui.button(name).on_hover_text(path.display().to_string()).clicked() {
                        ed.act(Action::OpenPath(path));
                        ui.close();
                    }
                }
            });
        });
        ui.menu_button(i18n.t("menu.examples"), |ui| {
            commands(ui, ed, session, &[&["example.village", "example.lantern", "example.walker"]]);
        });
        let groups: [&[&str]; 3] =
            [&["action.save", "action.save_as"], &["action.import_model", "action.import_kit"], &["action.quit"]];
        commands(ui, ed, session, &groups);
    });
    ui.menu_button(i18n.t("menu.edit"), |ui| {
        let groups: [&[&str]; 6] = [
            &["action.undo", "action.redo"],
            &["action.cut", "action.copy", "action.paste", "action.delete", "action.select_all"],
            &["action.duplicate", "action.duplicate_linked", "action.repeat", "action.scatter", "action.along"],
            &["look.copy", "look.paste", "look.paste_all"],
            &["action.select_linked", "action.unlink"],
            &["action.group", "action.ungroup", "action.drop"],
        ];
        commands(ui, ed, session, &groups);
        ui.menu_button(i18n.t("action.flip"), |ui| {
            for (id, key) in [("action.flip_x", "axis.x"), ("action.flip_y", "axis.y"), ("action.flip_z", "axis.z")] {
                named(ui, ed, session, id, i18n.t(key));
            }
        });
        ui.add_space(6.0);
        commands(ui, ed, session, &[&["action.edit_mesh", "action.hole", "action.save_part"]]);
    });
    ui.menu_button(i18n.t("menu.view"), |ui| {
        let views: &[&str] = &["view.front", "view.back", "view.left", "view.right", "view.top", "view.corner"];
        commands(ui, ed, session, &[&["view.frame", "view.alone"], views, &["view.reference"]]);
        ui.add_space(6.0);
        let mut flat = ed.camera.projection == Projection::Orthographic;
        if ui.checkbox(&mut flat, i18n.t("view.orthographic")).changed() {
            ed.act(Action::ToggleProjection);
        }
        ui.checkbox(&mut ed.settings.dark, i18n.t("view.dark"));
        ui.menu_button(i18n.t("light.title"), |ui| {
            for light in Light::ALL {
                let is_current = ed.settings.light == light;
                if ui.selectable_label(is_current, i18n.sub("light", light.id())).clicked() {
                    ed.act(Action::Light(light));
                }
            }
        });
        ui.add_space(6.0);
        commands(ui, ed, session, &[&["action.help", "action.tour"]]);
    });
}

pub fn exports(ui: &mut Ui, ed: &mut Editor, session: &Session) {
    let i18n = ed.i18n();
    commands(ui, ed, session, &[&["export.glb", "export.fbx", "export.obj", "export.stl"]]);
    ui.add_enabled_ui(!session.selection.is_empty(), |ui| {
        ui.menu_button(i18n.t("export.selected"), |ui| {
            for format in Format::ALL {
                let text = i18n.sub("export", format.extension());
                item(ui, ed, text, None, true, Action::Export(format, true));
            }
        });
    });
    ui.add_space(6.0);
    commands(ui, ed, session, &[&["action.picture", "action.turntable"]]);
}
