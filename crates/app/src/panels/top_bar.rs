use super::menus;
use crate::actions::Action;
use crate::commands::{Command, SEARCH};
use crate::dialogs::Dialog;
use crate::dialogs::ai::{AiDialog, AiTab};
use crate::editor::Editor;
use crate::icons::Icon;
use crate::logo;
use crate::theme::{RADIUS, bold};
use crate::updater::Updater;
use crate::widgets::{accent_button, icon_button, icon_chip, tabs};
use crate::workspace::Workspace;
use eframe::egui::{
    Align, Button, Color32, FontId, Layout, Rect, RichText, Role, Sense, Ui, WidgetInfo, containers::menu::MenuButton,
    pos2, vec2,
};
use polyonga_core::{Document, Lang, Session};

/// Width of the switch between the workspaces, also in a small window.
const SWITCH: [f32; 2] = [300.0, 236.0];

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &Session, updater: &mut Updater) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let bar = ui.max_rect();
    let is_narrow = bar.width() < 1000.0;
    ui.horizontal_centered(|ui| {
        logo::show(ui, 26.0);
        if !is_narrow {
            ui.label(RichText::new("Polyonga").font(bold(15.0)));
            ui.add_space(6.0);
        }
        menus::show(ui, ed, session, is_narrow);
        ui.spacing_mut().item_spacing.x = 2.0;
        for id in ["action.undo", "action.redo"] {
            let command = Command::get(id);
            ui.add_enabled_ui(command.needs.missing(ed, session).is_none(), |ui| {
                if icon_button(ui, &theme, command.icon, i18n.t(id), false).clicked() {
                    ed.act((command.action)(ed, session));
                }
            });
        }
        ui.spacing_mut().item_spacing.x = 6.0;
        workspaces(ui, ed, session, bar, is_narrow);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let has_model = !session.doc().is_empty();
            ui.add_enabled_ui(has_model, |ui| {
                let button = accent_button(&theme, i18n.t("action.export"));
                MenuButton::from_button(button).ui(ui, |ui| menus::exports(ui, ed, session));
            });
            ui.add_space(4.0);
            search(ui, ed);
            ui.add_space(4.0);
            programs(ui, ed);
            ui.add_space(4.0);
            if icon_button(ui, &theme, Icon::Settings, i18n.t("action.settings"), false).clicked() {
                ed.act(Action::Settings);
            }
            let other = if ed.settings.lang == Lang::Tr { ("EN", Lang::En) } else { ("TR", Lang::Tr) };
            let language = Button::new(RichText::new(other.0).color(theme.weak)).fill(Color32::TRANSPARENT);
            // The settings have it as well, for windows without room to spare.
            if bar.width() >= 900.0 && ui.add(language).on_hover_text(i18n.t("settings.language")).clicked() {
                ed.settings.lang = other.1;
            }
            updater.badge(ui, ed, session);
        });
    });
}

/// Switch in the middle of the bar, with the project name between it and the menus.
fn workspaces(ui: &mut Ui, ed: &mut Editor, session: &Session, bar: Rect, is_narrow: bool) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let start = ui.cursor().left();
    let width = SWITCH[usize::from(is_narrow)];
    let left = (bar.center().x - width / 2.0).max(start + 4.0);
    let space = Rect::from_min_max(pos2(start + 8.0, bar.top()), pos2(left - 16.0, bar.bottom()));
    if space.width() > 60.0 {
        let galley = ui.painter().layout_no_wrap(title(ed, session), bold(13.0), theme.weak);
        let place = pos2(space.left(), space.center().y - galley.size().y / 2.0);
        ui.painter().with_clip_rect(space).galley(place, galley, theme.weak);
    }
    ui.add_space(left - start);
    let mut current = ed.workspace;
    let names = Workspace::ALL.map(|w| (w, i18n.t(w.name())));
    ui.allocate_ui_with_layout(vec2(width, 28.0), Layout::top_down(Align::Min), |ui| {
        ui.set_width(width - 6.0);
        tabs(ui, &theme, &mut current, &names);
    });
    if current != ed.workspace {
        ed.act(Action::Enter(current));
    }
}

/// Looks like a field and opens the command search.
fn search(ui: &mut Ui, ed: &mut Editor) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let name = i18n.t("action.search");
    let keys = ui.ctx().format_shortcut(&SEARCH);
    let clicked = if ui.ctx().content_rect().width() < 1200.0 {
        icon_button(ui, &theme, Icon::Search, &format!("{name} ({keys})"), false).clicked()
    } else {
        let layout = |text: &str| ui.painter().layout_no_wrap(text.to_owned(), FontId::proportional(13.0), theme.weak);
        let (text, keys) = (layout(name), layout(&keys));
        let width = text.size().x + keys.size().x + 56.0;
        let (rect, response) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
        let fill = if response.hovered() { theme.hover } else { theme.field };
        ui.painter().rect_filled(rect, RADIUS, fill);
        let square = Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), vec2(15.0, 15.0));
        Icon::Search.paint_centered(ui.painter(), square, 14.0, theme.weak);
        let y = rect.center().y - text.size().y / 2.0;
        let end = pos2(rect.right() - 10.0 - keys.size().x, y);
        ui.painter().galley(pos2(rect.left() + 29.0, y), text, theme.weak);
        ui.painter().galley(end, keys, theme.weak);
        response.clicked()
    };
    if clicked {
        ed.act(Action::Search);
    }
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
    let is_narrow = ui.ctx().content_rect().width() < 1500.0;
    let button = if is_narrow {
        icon_button(ui, &theme, Icon::Plug, &label, false)
    } else {
        icon_chip(ui, &theme, Icon::Plug, color, &label)
    };
    if button.clicked() {
        ed.dialog = Some(Dialog::Ai(Box::new(AiDialog::new(AiTab::Programs))));
    }
}

/// Name of the file, or of an example that was not saved yet.
pub fn name(ed: &Editor, session: &Session) -> String {
    match session.path.as_deref().and_then(|p| p.file_stem()) {
        Some(stem) => stem.to_string_lossy().into_owned(),
        None if session.doc().name == Document::default().name => ed.i18n().t("file.untitled").into(),
        None => session.doc().name.clone(),
    }
}

pub fn title(ed: &Editor, session: &Session) -> String {
    let name = name(ed, session);
    if session.is_dirty() { format!("{name} •") } else { name }
}
