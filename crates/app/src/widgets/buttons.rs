use super::BUTTON;
use crate::icons::Icon;
use crate::theme::{RADIUS, Theme, bold};
use eframe::egui::{
    self, Align, Button, Color32, FontId, Response, RichText, Role, Sense, Stroke, TextStyle, Ui, Vec2, WidgetInfo,
    pos2, text::LayoutJob, vec2,
};

/// Square button with an icon. The tooltip is also its accessible name.
pub fn icon_button(ui: &mut Ui, theme: &Theme, icon: Icon, tip: &str, selected: bool) -> Response {
    sized_icon_button(ui, theme, icon, tip, selected, 30.0)
}

pub fn small_icon_button(ui: &mut Ui, theme: &Theme, icon: Icon, tip: &str) -> Response {
    sized_icon_button(ui, theme, icon, tip, false, 22.0)
}

pub fn sized_icon_button(ui: &mut Ui, theme: &Theme, icon: Icon, tip: &str, selected: bool, size: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, selected, tip));
    if ui.is_rect_visible(rect) {
        let fill = match (selected, response.hovered() && enabled) {
            (true, _) => theme.tint,
            (false, true) => theme.hover,
            (false, false) => Color32::TRANSPARENT,
        };
        ui.painter().rect_filled(rect, RADIUS, fill);
        let color = if selected { theme.on_tint } else { theme.text };
        let color = if enabled { color } else { theme.weak.gamma_multiply(0.5) };
        icon.paint_centered(ui.painter(), rect, size * 0.56, color);
    }
    response.on_hover_text(tip)
}

/// Button in the accent color for the main action of a window.
pub fn primary_button(ui: &mut Ui, theme: &Theme, text: &str) -> Response {
    ui.add(accent_button(theme, text))
}

pub fn accent_button<'a>(theme: &Theme, text: &str) -> Button<'a> {
    let text = RichText::new(text).font(bold(13.5)).color(theme.on_accent);
    Button::new(text).fill(theme.accent).min_size(vec2(0.0, BUTTON))
}

/// Main action of a panel, quieter than the one of a window.
pub fn tint_button<'a>(theme: &Theme, text: &str) -> Button<'a> {
    let text = RichText::new(text).font(bold(13.5)).color(theme.on_tint);
    Button::new(text).fill(theme.tint).min_size(vec2(0.0, BUTTON))
}

/// Button over the full width with centered text.
pub fn wide_button(ui: &mut Ui, text: &str) -> Response {
    let size = vec2(ui.available_width(), BUTTON);
    ui.add_sized(size, Button::new(text).truncate())
}

/// Button over the full width with an icon in front of the text.
pub fn wide_icon_button(ui: &mut Ui, theme: &Theme, icon: Icon, text: &str) -> Response {
    wide_colored_button(ui, theme, icon, text, theme.accent)
}

/// Button that takes something away.
pub fn delete_button(ui: &mut Ui, theme: &Theme, text: &str) -> Response {
    wide_colored_button(ui, theme, Icon::Trash, text, theme.danger)
}

fn wide_colored_button(ui: &mut Ui, theme: &Theme, icon: Icon, text: &str, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), BUTTON + 4.0), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, text));
    let fill = if response.hovered() && enabled { theme.hover } else { theme.raised };
    let faded = |color: Color32| if enabled { color } else { color.gamma_multiply(0.4) };
    ui.painter().rect_filled(rect, RADIUS, fill);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), TextStyle::Button.resolve(ui.style()), faded(theme.text));
    let left = rect.center().x - (galley.size().x + 24.0) / 2.0;
    let square = egui::Rect::from_center_size(pos2(left + 8.0, rect.center().y), vec2(16.0, 16.0));
    icon.paint_centered(ui.painter(), square, 15.0, faded(color));
    ui.painter().galley(pos2(left + 24.0, rect.center().y - galley.size().y / 2.0), galley, theme.text);
    response
}

/// Quiet button with an icon in its own color.
pub fn icon_chip(ui: &mut Ui, theme: &Theme, icon: Icon, color: Color32, text: &str) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), TextStyle::Button.resolve(ui.style()), theme.text);
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 38.0, BUTTON), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, text));
    let fill = if response.hovered() { theme.hover } else { theme.card };
    ui.painter().rect(rect, RADIUS, fill, Stroke::new(1.0, theme.card_edge), egui::StrokeKind::Inside);
    let square = egui::Rect::from_center_size(pos2(rect.left() + 17.0, rect.center().y), vec2(16.0, 16.0));
    icon.paint_centered(ui.painter(), square, 15.0, color);
    ui.painter().galley(pos2(rect.left() + 29.0, rect.center().y - galley.size().y / 2.0), galley, theme.text);
    response
}

/// Two buttons that share the width. Returns which one was clicked.
pub fn button_pair(ui: &mut Ui, texts: [&str; 2], enabled: [bool; 2]) -> Option<usize> {
    let gap = ui.spacing().item_spacing.x;
    let size = vec2((ui.available_width() - gap) / 2.0, BUTTON);
    let mut clicked = None;
    ui.horizontal(|ui| {
        for i in 0..2 {
            let button = Button::new(texts[i]).truncate();
            let response = ui.add_enabled_ui(enabled[i], |ui| ui.add_sized(size, button)).inner;
            if response.clicked() {
                clicked = Some(i);
            }
        }
    });
    clicked
}

/// Buttons in one line that share the width by the length of their texts, or one below the
/// other where they do not fit.
pub fn button_row(ui: &mut Ui, texts: &[&str]) -> Option<usize> {
    let gap = 4.0;
    let font = TextStyle::Button.resolve(ui.style());
    let width = |text: &&str| ui.painter().layout_no_wrap((*text).to_owned(), font.clone(), Color32::WHITE).size().x;
    let widths: Vec<f32> = texts.iter().map(width).collect();
    let room = ui.available_width() - gap * (texts.len() as f32 - 1.0) - widths.iter().sum::<f32>();
    if room < 0.0 {
        return texts.iter().map(|text| wide_button(ui, text).clicked()).collect::<Vec<_>>().iter().position(|c| *c);
    }
    let extra = room / texts.len() as f32;
    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        ui.spacing_mut().button_padding.x = 4.0;
        for (i, text) in texts.iter().enumerate() {
            let button = Button::new(*text).truncate();
            if ui.add_sized(vec2((widths[i] + extra).max(24.0), BUTTON), button).clicked() {
                clicked = Some(i);
            }
        }
    });
    clicked
}

/// Size of the names on tiles.
const NAME: f32 = 11.0;

/// Icon with its name below it, which may take two lines.
pub fn tile(ui: &mut Ui, theme: &Theme, icon: Icon, [text, tip]: [&str; 2], selected: bool, size: Vec2) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, selected, tip));
    let (fill, color) = match (selected, response.hovered() && enabled) {
        (true, _) => (theme.tint, theme.on_tint),
        (false, true) => (theme.hover, theme.text),
        (false, false) => (Color32::TRANSPARENT, theme.weak),
    };
    let color = if enabled { color } else { theme.weak.gamma_multiply(0.5) };
    ui.painter().rect_filled(rect, RADIUS, fill);
    let room = rect.width() - 4.0;
    let mut job = LayoutJob::simple(text.to_owned(), FontId::proportional(name_size(ui, text, room)), color, room);
    job.wrap.max_rows = 2;
    job.halign = Align::Center;
    let galley = ui.painter().layout_job(job);
    let top = rect.center().y - (galley.size().y + 22.0) / 2.0;
    let square = egui::Rect::from_center_size(pos2(rect.center().x, top + 9.0), vec2(18.0, 18.0));
    icon.paint_centered(ui.painter(), square, 18.0, color);
    ui.painter().galley(pos2(rect.center().x, top + 22.0), galley, color);
    response.on_hover_text(tip)
}

/// Letters get smaller where a word would be broken in two.
fn name_size(ui: &Ui, text: &str, room: f32) -> f32 {
    let widest = text.split_whitespace().map(|word| tile_text_width(ui, word)).fold(1.0, f32::max);
    (NAME * (room / widest)).clamp(8.0, NAME)
}

/// Width of a tile that shows this name in one line.
pub fn tile_width(ui: &Ui, text: &str) -> f32 {
    (tile_text_width(ui, text) + 12.0).max(46.0).ceil()
}

pub fn tile_text_width(ui: &Ui, text: &str) -> f32 {
    ui.painter().layout_no_wrap(text.to_owned(), FontId::proportional(NAME), Color32::WHITE).size().x
}

/// Small button of a row where one is chosen.
pub fn chip(ui: &mut Ui, theme: &Theme, text: &str, selected: bool) -> Response {
    let (fill, color) = if selected { (theme.tint, theme.on_tint) } else { (theme.raised, theme.text) };
    let button = Button::selectable(selected, RichText::new(text).size(12.0).color(color));
    ui.add(button.fill(fill).corner_radius(12).min_size(vec2(0.0, 24.0)))
}
