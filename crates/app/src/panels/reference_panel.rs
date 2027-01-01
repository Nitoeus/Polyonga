//! Settings of the pictures that a model is made after.

use super::section::extra;
use crate::actions::Action;
use crate::editor::Editor;
use crate::reference::{CARD, look_at};
use crate::widgets::{button_row, caption, card, check, number, percent, tabs, tint_button};
use eframe::egui::{RichText, Ui, vec2};
use polyonga_core::{Session, Side};

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &mut Session) {
    let theme = ed.theme();
    card(ui, &theme, |ui| {
        if extra(ui, ed, CARD) {
            settings(ui, ed, session);
        }
    });
}

fn settings(ui: &mut Ui, ed: &mut Editor, session: &mut Session) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    caption(ui, i18n.t("reference.about"));
    let before = ed.reference;
    let names = Side::ALL.map(|side| (side, i18n.sub("reference", side.id())));
    tabs(ui, &theme, &mut ed.reference, &names);
    let side = ed.reference;
    if side != before {
        look_at(ed, session.doc(), side);
    }
    let Some(&old) = session.doc().reference(side) else {
        let size = vec2(ui.available_width(), 30.0);
        if ui.add_sized(size, tint_button(&theme, i18n.t("reference.choose"))).clicked() {
            ed.act(Action::ReferenceFile(side));
        }
        return;
    };
    if let Some(picture) = session.doc().image(old.picture) {
        let size = &picture.image;
        ui.label(RichText::new(format!("{} · {} × {}", picture.name, size.width, size.height)).small().weak());
    }
    let mut new = old;
    if number(ui, i18n.t("reference.height"), &mut new.height, 0.01, 0.01..=1000.0) && side != Side::Top {
        // The lower edge stays where the model stands.
        new.center.y += (new.height - old.height) * 0.5;
    }
    let mut clear = 1.0 - new.opacity;
    percent(ui, i18n.t("reference.clear"), &mut clear, 0);
    if (1.0 - clear - new.opacity).abs() > 1e-3 {
        new.opacity = 1.0 - clear;
    }
    check(ui, &theme, &mut new.in_front, i18n.t("reference.in_front"));
    check(ui, &theme, &mut new.locked, i18n.t("reference.locked"));
    if new != old {
        let result = session.edit(|doc| doc.set_reference(new));
        ed.report(result);
    }
    if !new.locked {
        caption(ui, i18n.t("reference.drag"));
    }
    match button_row(ui, &[i18n.t("reference.look"), i18n.t("reference.change"), i18n.t("reference.remove")]) {
        Some(0) => look_at(ed, session.doc(), side),
        Some(1) => ed.act(Action::ReferenceFile(side)),
        Some(_) => {
            let result = session.edit(|doc| {
                doc.remove_reference(side);
                Ok(())
            });
            ed.report(result);
        }
        None => {}
    }
}
