use crate::actions::Action;
use crate::dialogs::Dialog;
use crate::dialogs::ai::{AiDialog, AiTab};
use crate::editor::Editor;
use crate::icons::Icon;
use crate::logo;
use crate::shortcuts;
use crate::theme::bold;
use crate::updater::Updater;
use crate::widgets::{accent_button, icon_button, icon_chip};
use eframe::egui::{
    Align, Align2, Button, Color32, KeyboardShortcut, Layout, RichText, Ui, containers::menu::MenuButton,
};
use polyonga_core::geometry::Axis;
use polyonga_core::{Lang, Session};
use polyonga_export::Format;
use polyonga_render::Projection;

fn item(ui: &mut Ui, ed: &mut Editor, key: &str, shortcut: Option<&KeyboardShortcut>, enabled: bool, action: Action) {
    let mut button = Button::new(ed.i18n().t(key));
    if let Some(shortcut) = shortcut {
        button = button.shortcut_text(RichText::new(ui.ctx().format_shortcut(shortcut)).weak());
    }
    if ui.add_enabled(enabled, button).clicked() {
        ed.act(action);
        ui.close();
    }
}

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &Session, updater: &mut Updater) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let bar = ui.max_rect();
    if bar.width() > 1000.0 {
        ui.painter().text(bar.center(), Align2::CENTER_CENTER, title(ed, session), bold(13.5), theme.weak);
    }
    ui.horizontal_centered(|ui| {
        logo::show(ui, 26.0);
        ui.label(RichText::new("Polyonga").font(bold(15.0)));
        ui.add_space(6.0);
        ui.scope(|ui| {
            ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
            menus(ui, ed, session);
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let has_model = !session.doc().is_empty();
            ui.add_enabled_ui(has_model, |ui| {
                let button = accent_button(&theme, i18n.t("action.export"));
                MenuButton::from_button(button).ui(ui, |ui| exports(ui, ed, session));
            });
            ui.add_space(4.0);
            programs(ui, ed);
            ui.add_space(4.0);
            if icon_button(ui, &theme, Icon::Settings, i18n.t("action.settings"), false).clicked() {
                ed.act(Action::Settings);
            }
            let other = if ed.settings.lang == Lang::Tr { ("EN", Lang::En) } else { ("TR", Lang::Tr) };
            let language = Button::new(RichText::new(other.0).color(theme.weak)).fill(Color32::TRANSPARENT);
            if ui.add(language).on_hover_text(i18n.t("settings.language")).clicked() {
                ed.settings.lang = other.1;
            }
            ui.add_space(4.0);
            for (icon, key, enabled, action) in [
                (Icon::Redo, "action.redo", session.can_redo(), Action::Redo),
                (Icon::Undo, "action.undo", session.can_undo(), Action::Undo),
            ] {
                ui.add_enabled_ui(enabled, |ui| {
                    if icon_button(ui, &theme, icon, i18n.t(key), false).clicked() {
                        ed.act(action);
                    }
                });
            }
            updater.badge(ui, ed, session);
        });
    });
}

/// Shows whether an AI program is connected and opens the list of them.
fn programs(ui: &mut Ui, ed: &mut Editor) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let is_connected = !ed.connected.is_empty();
    let label = match &ed.connected[..] {
        [] => i18n.t("chat.connect_program").to_owned(),
        [name] => i18n.t("settings.connected_one").replace("{name}", name),
        names => i18n.t("settings.connected_many").replace("{count}", &names.len().to_string()),
    };
    let color = if is_connected { theme.good } else { theme.weak };
    let is_narrow = ui.ctx().content_rect().width() < 1200.0;
    let button = if is_narrow {
        icon_button(ui, &theme, Icon::Plug, &label, false)
    } else {
        icon_chip(ui, &theme, Icon::Plug, color, &label)
    };
    if button.clicked() {
        ed.dialog = Some(Dialog::Ai(Box::new(AiDialog::new(AiTab::Programs))));
    }
}

fn exports(ui: &mut Ui, ed: &mut Editor, session: &Session) {
    let any = !session.selection.is_empty();
    let formats = |ui: &mut Ui, ed: &mut Editor, selected: bool| {
        for format in Format::ALL {
            let key = format!("export.{}", format.extension());
            item(ui, ed, &key, None, true, Action::Export(format, selected));
        }
    };
    formats(ui, ed, false);
    ui.add_enabled_ui(any, |ui| {
        ui.menu_button(ed.i18n().t("export.selected"), |ui| formats(ui, ed, true));
    });
    ui.add_space(6.0);
    item(ui, ed, "action.picture", None, true, Action::Picture);
}

pub fn title(ed: &Editor, session: &Session) -> String {
    let name = session.path.as_deref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().into_owned());
    let name = name.unwrap_or_else(|| ed.i18n().t("file.untitled").into());
    if session.is_dirty() { format!("{name} •") } else { name }
}

fn menus(ui: &mut Ui, ed: &mut Editor, session: &Session) {
    let i18n = ed.i18n();
    let any = !session.selection.is_empty();
    let has_model = !session.doc().is_empty();
    ui.menu_button(i18n.t("menu.file"), |ui| {
        item(ui, ed, "action.new", Some(&shortcuts::NEW), true, Action::New);
        item(ui, ed, "action.open", Some(&shortcuts::OPEN), true, Action::Open);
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
        item(ui, ed, "action.save", Some(&shortcuts::SAVE), true, Action::Save);
        item(ui, ed, "action.save_as", Some(&shortcuts::SAVE_AS), true, Action::SaveAs);
        ui.add_space(6.0);
        item(ui, ed, "action.import_model", None, true, Action::ImportModel);
        item(ui, ed, "action.import_kit", None, true, Action::ImportKit);
        ui.add_space(6.0);
        item(ui, ed, "action.quit", None, true, Action::Quit);
    });
    ui.menu_button(i18n.t("menu.edit"), |ui| {
        item(ui, ed, "action.undo", Some(&shortcuts::UNDO), session.can_undo(), Action::Undo);
        item(ui, ed, "action.redo", Some(&shortcuts::REDO), session.can_redo(), Action::Redo);
        ui.add_space(6.0);
        let can_paste = !ed.clipboard.is_empty();
        item(ui, ed, "action.cut", Some(&shortcuts::CUT), any, Action::Cut);
        item(ui, ed, "action.copy", Some(&shortcuts::COPY), any, Action::Copy);
        item(ui, ed, "action.paste", Some(&shortcuts::PASTE), can_paste, Action::Paste(ed.clipboard.clone()));
        item(ui, ed, "action.duplicate", Some(&shortcuts::DUPLICATE), any, Action::Duplicate);
        item(ui, ed, "action.delete", Some(&shortcuts::DELETE), any, Action::Delete);
        item(ui, ed, "action.select_all", Some(&shortcuts::SELECT_ALL), has_model, Action::SelectAll);
        ui.add_space(6.0);
        item(ui, ed, "action.group", Some(&shortcuts::GROUP), any, Action::Group);
        item(ui, ed, "action.ungroup", Some(&shortcuts::UNGROUP), any, Action::Ungroup);
        item(ui, ed, "action.drop", None, any, Action::DropToGround);
        ui.menu_button(i18n.t("action.flip"), |ui| {
            for (key, axis) in [("axis.x", Axis::X), ("axis.y", Axis::Y), ("axis.z", Axis::Z)] {
                item(ui, ed, key, None, any, Action::Flip(axis));
            }
        });
        ui.add_space(6.0);
        item(ui, ed, "action.edit_mesh", Some(&shortcuts::EDIT_MESH), any, Action::ToggleMeshEdit);
        item(ui, ed, "action.save_part", None, any, Action::SavePart);
    });
    ui.menu_button(i18n.t("menu.view"), |ui| {
        item(ui, ed, "view.frame", Some(&shortcuts::FRAME), true, Action::Frame);
        ui.add_space(6.0);
        for (key, shortcut, yaw, pitch) in [
            ("view.front", Some(&shortcuts::FRONT), 0.0, 0.0),
            ("view.back", None, 180.0, 0.0),
            ("view.left", None, -90.0, 0.0),
            ("view.right", Some(&shortcuts::RIGHT), 90.0, 0.0),
            ("view.top", Some(&shortcuts::TOP), 0.0, 89.0),
            ("view.corner", None, 37.0, 26.0),
        ] {
            item(ui, ed, key, shortcut, true, Action::Look(yaw, pitch));
        }
        ui.add_space(6.0);
        let mut flat = ed.camera.projection == Projection::Orthographic;
        if ui.checkbox(&mut flat, i18n.t("view.orthographic")).changed() {
            ed.act(Action::ToggleProjection);
        }
        ui.checkbox(&mut ed.settings.dark, i18n.t("view.dark"));
        ui.add_space(6.0);
        item(ui, ed, "action.help", None, true, Action::Help);
    });
}
