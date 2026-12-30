//! Buttons for playing and for adding keys.

use crate::commands::Command;
use crate::editor::Editor;
use crate::icons::Icon;
use crate::widgets::{name, sized_icon_button, tint_button};
use eframe::egui::{Align, DragValue, Layout, RichText, Ui, vec2};
use polyonga_core::{Clip, Session};

fn button(ui: &mut Ui, ed: &mut Editor, session: &Session, id: &str, icon: Icon, tip: &str, is_on: bool) {
    let theme = ed.theme();
    if sized_icon_button(ui, &theme, icon, tip, is_on, 28.0).clicked() {
        ed.act((Command::get(id).action)(ed, session));
    }
}

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &Session, clip: &Clip) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let is_playing = ed.animating.is_playing;
        button(ui, ed, session, "anim.start", Icon::First, i18n.t("anim.start"), false);
        let (icon, key) = if is_playing { (Icon::Pause, "anim.pause") } else { (Icon::Play, "anim.play") };
        button(ui, ed, session, "anim.play", icon, i18n.t(key), is_playing);
        button(ui, ed, session, "anim.end", Icon::Last, i18n.t("anim.end"), false);
        ui.add_space(6.0);
        let mut frame = ed.animating.frame.round() as u32;
        let field = DragValue::new(&mut frame).range(0..=clip.length).speed(0.2);
        let field = ui.add_sized(vec2(48.0, 26.0), field).on_hover_text(i18n.t("anim.frame"));
        name(ui, &field, i18n.t("anim.frame"));
        if field.changed() {
            ed.animating.seek(frame as f32);
        }
        ui.label(RichText::new(format!("/ {}", clip.length)).color(theme.weak));
        if ui.available_width() > 330.0 {
            let now = ed.animating.frame / clip.rate as f32;
            ui.add_space(6.0);
            let text = format!("{} / {}", seconds(ed, now), seconds(ed, clip.seconds()));
            ui.label(RichText::new(text).small().color(theme.weak));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // An unsaved pose makes this the next step.
            let is_loose = ed.has_loose_pose(session);
            if is_loose && ui.available_width() > 150.0 {
                if ui.add(tint_button(&theme, i18n.t("anim.key"))).clicked() {
                    ed.act((Command::get("anim.key").action)(ed, session));
                }
            } else {
                button(ui, ed, session, "anim.key", Icon::Key, i18n.t("anim.key"), is_loose);
            }
            let is_auto = ed.animating.is_auto;
            button(ui, ed, session, "anim.auto", Icon::Record, i18n.t("anim.auto"), is_auto);
            let is_on = ed.animating.shows_ghosts;
            button(ui, ed, session, "anim.ghosts", Icon::Ghosts, i18n.t("anim.ghosts"), is_on);
        });
    });
}

/// With two decimals, as they are written in the language of the window.
pub fn seconds(ed: &Editor, seconds: f32) -> String {
    let i18n = ed.i18n();
    let number = format!("{seconds:.2}");
    let number = if ed.settings.lang == polyonga_core::Lang::Tr { number.replace('.', ",") } else { number };
    format!("{number} {}", i18n.t("anim.seconds"))
}
