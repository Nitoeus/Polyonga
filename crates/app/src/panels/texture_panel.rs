//! Settings for laying objects flat and for the pictures on them.

use super::bake_panel;
use crate::actions::{Action, shapes};
use crate::editor::Editor;
use crate::i18n::I18n;
use crate::widgets::{card, number, tabs, tint_button, title, wide_button};
use eframe::egui::{RichText, Ui, vec2};
use polyonga_core::geometry::Uvs;
use polyonga_core::{ObjectId, Pattern, Session, Texture};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Nothing,
    Checker,
    Image,
}

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &mut Session) {
    let theme = ed.theme();
    if ed.baking.is_some() {
        bake_panel::show(ui, ed, session);
        return;
    }
    let ids = shapes(session).unwrap_or_default();
    if ids.is_empty() {
        ui.label(RichText::new(ed.i18n().t("uv.select")).weak());
        if !session.selection.is_empty() {
            bake_button(ui, ed);
        }
        return;
    }
    card(ui, &theme, |ui| layout(ui, ed, session, &ids));
    card(ui, &theme, |ui| texture(ui, ed, session, &ids));
    let size = vec2(ui.available_width(), 32.0);
    let paint = |ui: &mut Ui| ui.add_sized(size, tint_button(&theme, ed.i18n().t("action.paint")));
    if ui.add_enabled_ui(ids.len() == 1, paint).inner.clicked() {
        ed.act(Action::TogglePainting);
    }
    bake_button(ui, ed);
}

fn bake_button(ui: &mut Ui, ed: &mut Editor) {
    if wide_button(ui, ed.i18n().t("action.bake")).clicked() {
        ed.act(Action::ToggleBaking);
    }
}

fn layout(ui: &mut Ui, ed: &mut Editor, session: &mut Session, ids: &[ObjectId]) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    ui.label(title(i18n.t("uv.layout")));
    let first = session.doc().get(ids[0]).and_then(|o| o.unwrap);
    let mut plan = first.unwrap_or(ed.uv.plan);
    let mut is_changed = number(ui, i18n.t("uv.angle"), &mut plan.angle, 0.5, 1.0..=85.0);
    is_changed |= number(ui, i18n.t("uv.gap"), &mut plan.gap, 0.1, 0.0..=64.0);
    if is_changed {
        ed.uv.plan = plan;
        let flat = |id: &&ObjectId| session.doc().get(**id).is_some_and(|o| o.unwrap.is_some());
        let flat: Vec<_> = ids.iter().filter(flat).copied().collect();
        if !flat.is_empty() {
            let result = session.edit(|doc| flat.iter().try_for_each(|&id| doc.unwrap_object(id, plan)));
            ed.report(result);
        }
    }
    let meshes: Vec<_> = ids.iter().map(|&id| ed.evaluator.object(session.doc(), id)).collect();
    let uvs: Vec<&Uvs> = meshes.iter().filter_map(|m| m.uvs.as_ref()).collect();
    if uvs.len() < ids.len() {
        let size = vec2(ui.available_width(), 30.0);
        if ui.add_sized(size, tint_button(&theme, i18n.t("uv.unwrap"))).clicked() {
            ed.act(Action::Unwrap);
        }
    }
    if uvs.is_empty() {
        return;
    }
    ui.label(RichText::new(summary(i18n, &uvs)).small().weak());
    if wide_button(ui, i18n.t("uv.remove")).clicked() {
        ed.act(Action::RemoveUnwrap);
    }
}

/// Such as "6 pieces · no overlap · stretched up to 1.2×".
fn summary(i18n: I18n, uvs: &[&Uvs]) -> String {
    let pieces: usize = uvs.iter().map(|u| u.pieces).sum();
    let overlaps: usize = uvs.iter().map(|u| u.overlaps).sum();
    let stretch = uvs.iter().map(|u| u.most_stretch()).fold(1.0, f32::max);
    let word = i18n.t(if pieces == 1 { "uv.piece" } else { "uv.pieces" });
    let overlap = if overlaps == 0 {
        i18n.t("uv.no_overlap").to_owned()
    } else {
        format!("{overlaps} {}", i18n.t("uv.overlaps"))
    };
    let stretch = if stretch < 1.01 {
        i18n.t("uv.exact").to_owned()
    } else {
        format!("{} {stretch:.2}×", i18n.t("uv.stretched"))
    };
    format!("{} {word} · {overlap} · {stretch}", i18n.number(pieces))
}

fn texture(ui: &mut Ui, ed: &mut Editor, session: &mut Session, ids: &[ObjectId]) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    ui.label(title(i18n.t("texture.title")));
    let current = session.doc().get(ids[0]).and_then(|o| o.texture);
    let before = match current.map(|t| t.pattern) {
        None => Kind::Nothing,
        Some(Pattern::Checker) => Kind::Checker,
        Some(Pattern::Image(_)) => Kind::Image,
    };
    let mut kind = before;
    let names = [
        (Kind::Nothing, i18n.t("texture.nothing")),
        (Kind::Checker, i18n.t("texture.squares")),
        (Kind::Image, i18n.t("texture.picture")),
    ];
    tabs(ui, &theme, &mut kind, &names);
    if kind != before {
        // What was painted on the object comes before any other picture.
        let painted = session.doc().own_picture(ids[0]);
        let latest = painted.or(session.doc().images().last().map(|p| p.id));
        ed.act(match (kind, latest) {
            (Kind::Nothing, _) => Action::Texture(None),
            (Kind::Checker, _) => Action::Texture(Some(Pattern::Checker)),
            (Kind::Image, Some(id)) => Action::Texture(Some(Pattern::Image(id))),
            (Kind::Image, None) => Action::TextureFile,
        });
    }
    if let Some(Texture { pattern: Pattern::Image(id), .. }) = current
        && let Some(picture) = session.doc().image(id)
    {
        let size = &picture.image;
        ui.label(RichText::new(format!("{} · {} × {}", picture.name, size.width, size.height)).small().weak());
    }
    if wide_button(ui, i18n.t("texture.image")).clicked() {
        ed.act(Action::TextureFile);
    }
    let Some(mut texture) = current else { return };
    if number(ui, i18n.t("texture.repeat"), &mut texture.repeat, 0.01, 0.01..=1000.0) {
        let result = session.edit(|doc| {
            ids.iter().try_for_each(|&id| {
                if let Some(own) = &mut doc.get_mut(id)?.texture {
                    own.repeat = texture.repeat;
                }
                Ok(())
            })
        });
        ed.report(result);
    }
}
