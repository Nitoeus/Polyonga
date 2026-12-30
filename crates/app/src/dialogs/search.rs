use crate::commands::search::{Entry, find};
use crate::editor::Editor;
use crate::theme::{RADIUS, Theme};
use crate::widgets::text_field;
use eframe::egui::{Align2, FontId, Key, Modifiers, Role, Sense, Ui, WidgetInfo, pos2, vec2};
use polyonga_core::Session;

const ROW: f32 = 34.0;
const ROWS: usize = 9;

#[derive(Default)]
pub struct Search {
    pub query: String,
    chosen: usize,
}

impl Search {
    /// Returns false when a command was chosen.
    pub fn show(&mut self, ui: &mut Ui, ed: &mut Editor, session: &Session) -> bool {
        let (i18n, theme) = (ed.i18n(), ed.theme());
        // Before the text field, which would use these keys for itself.
        let key = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        let (up, down, enter) = (key(Key::ArrowUp), key(Key::ArrowDown), key(Key::Enter));
        let field = text_field(ui, i18n.t("action.search"), &mut self.query, i18n.t("search.hint"));
        if !field.has_focus() {
            field.request_focus();
        }
        if field.changed() {
            self.chosen = 0;
        }
        ui.add_space(6.0);
        let found = find(&self.query, ed, session, ROWS);
        let last = found.len().saturating_sub(1);
        self.chosen = if down { self.chosen + 1 } else { self.chosen.saturating_sub(usize::from(up)) }.min(last);
        let mut action = None;
        ui.spacing_mut().item_spacing.y = 2.0;
        for (i, entry) in found.iter().enumerate() {
            let missing = entry.missing(ed, session);
            let clicked = row(ui, &theme, ed, entry, missing, i == self.chosen);
            if (clicked || (enter && i == self.chosen)) && missing.is_none() {
                action = Some(entry.action(ed, session));
            }
        }
        if found.is_empty() {
            ui.weak(i18n.t("parts.nothing"));
        }
        // The window keeps its size while the list gets shorter.
        ui.add_space((ROWS - found.len()) as f32 * (ROW + 2.0));
        drop(found);
        let Some(action) = action else { return true };
        ed.act(action);
        false
    }
}

/// Name on the left; its group, or what is missing, on the right. Returns whether it was
/// clicked.
fn row(ui: &mut Ui, theme: &Theme, ed: &Editor, entry: &Entry, missing: Option<&str>, chosen: bool) -> bool {
    let i18n = ed.i18n();
    let name = entry.name(i18n);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, missing.is_none(), chosen, name));
    let painter = ui.painter().with_clip_rect(rect);
    if chosen || response.hovered() {
        painter.rect_filled(rect, RADIUS, if chosen { theme.hover } else { theme.card });
    }
    let color = if missing.is_none() { theme.text } else { theme.weak };
    let y = rect.center().y;
    let square = eframe::egui::Rect::from_center_size(pos2(rect.left() + 19.0, y), vec2(18.0, 18.0));
    entry.icon().paint_centered(&painter, square, 16.0, color);
    painter.text(pos2(rect.left() + 38.0, y), Align2::LEFT_CENTER, name, FontId::proportional(13.5), color);

    let mut right = i18n.t(missing.unwrap_or(entry.group())).to_owned();
    if let (Entry::Command(command), None) = (entry, missing)
        && let Some(shortcut) = command.shortcut
    {
        right = format!("{right}   {}", ui.ctx().format_shortcut(&shortcut));
    }
    let small = FontId::proportional(12.0);
    painter.text(pos2(rect.right() - 12.0, y), Align2::RIGHT_CENTER, right, small, theme.weak);
    response.clicked()
}
