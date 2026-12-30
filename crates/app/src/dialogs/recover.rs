use super::buttons;
use crate::editor::Editor;
use crate::i18n::I18n;
use crate::recovery::{Copy, Offer, Recovery};
use crate::system::local_time;
use crate::theme::{RADIUS, Theme, bold};
use eframe::egui::{Align2, FontId, Role, ScrollArea, Sense, Ui, WidgetInfo, pos2, vec2};
use polyonga_core::Session;
use std::time::{SystemTime, UNIX_EPOCH};

const ROW: f32 = 44.0;

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &mut Session, offer: &mut Offer) -> bool {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    ui.heading(i18n.t("recover.title"));
    ui.label(i18n.t("recover.text"));
    ui.add_space(6.0);
    ScrollArea::vertical().max_height(ROW * 4.5).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        for (i, copy) in offer.copies.iter().enumerate() {
            if row(ui, &theme, i18n, copy, i == offer.chosen) {
                offer.chosen = i;
            }
        }
    });
    match buttons(ui, &theme, i18n.t("recover.restore"), &[i18n.t("recover.discard")]) {
        Some(0) => Recovery::restore(ed, session, &offer.copies[offer.chosen]),
        Some(_) => {
            ed.report(Recovery::discard());
        }
        None => return true,
    }
    false
}

/// Time, name and size of one copy. Returns whether it was clicked.
fn row(ui: &mut Ui, theme: &Theme, i18n: I18n, copy: &Copy, is_chosen: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    let time = time(copy.time);
    let name = copy.source.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned());
    let name = name.unwrap_or_else(|| i18n.t("file.untitled").to_owned());
    let count = format!("{} {}", copy.doc.objects().len(), i18n.t("recover.objects"));
    let label = format!("{time}, {name}, {count}");
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, is_chosen, &label));
    let fill = if is_chosen || response.hovered() { theme.hover } else { theme.field };
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, RADIUS, fill);
    let y = rect.center().y;
    let dot = pos2(rect.left() + 18.0, y);
    painter.circle_filled(dot, 7.0, if is_chosen { theme.accent } else { theme.card });
    if is_chosen {
        painter.circle_filled(dot, 3.0, theme.on_accent);
    }
    let used = painter.text(pos2(rect.left() + 36.0, y), Align2::LEFT_CENTER, time, bold(13.5), theme.text);
    let small = FontId::proportional(12.5);
    painter.text(pos2(used.right() + 14.0, y), Align2::LEFT_CENTER, name, small.clone(), theme.weak);
    painter.text(pos2(rect.right() - 12.0, y), Align2::RIGHT_CENTER, count, small, theme.weak);
    response.clicked()
}

/// Local time, with the date when it was not today.
fn time(unix: u64) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let (then, today) = (local_time(unix), local_time(now));
    let clock = format!("{:02}:{:02}", then.hour, then.minute);
    if then.date == today.date { clock } else { format!("{:02}.{:02}. {clock}", then.date[2], then.date[1]) }
}
