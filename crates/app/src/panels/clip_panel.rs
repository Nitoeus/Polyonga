//! Settings of the chosen clip, its keys and the pose of the current frame.

use super::mesh_panel::done_bar;
use super::rig_panel;
use crate::actions::Action;
use crate::commands::Command;
use crate::editor::Editor;
use crate::rigging::bone_name;
use crate::theme::Theme;
use crate::widgets::{card, check, number, text_field, tint_button, title};
use crate::workspace::Workspace;
use eframe::egui::{FontId, Pos2, Rect, RichText, Role, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};
use polyonga_core::clip::{MAX_LENGTH, MAX_RATE};
use polyonga_core::{Clip, Easing, ObjectId, Rig, Session};

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &mut Session) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    if done_bar(ui, ed, "workspace.animate") {
        ed.act(Action::Enter(Workspace::Model));
    }
    let has_rig = ed.rig_target(session).is_some();
    let Some((root, rig, clip)) = ed.chosen_clip(session) else {
        ui.label(RichText::new(i18n.t(if has_rig { "anim.no_clip" } else { "anim.no_rig" })).small().weak());
        // Without bones, the next step is in the other workspace.
        let id = if has_rig { "anim.add" } else { "workspace.rig" };
        let text = i18n.t(if has_rig { id } else { "anim.to_rig" });
        let size = vec2(ui.available_width(), 32.0);
        if ui.add_sized(size, tint_button(&theme, text)).clicked() {
            ed.act((Command::get(id).action)(ed, session));
        }
        return;
    };
    card(ui, &theme, |ui| settings(ui, ed, session, root, &rig, &clip));
    card(ui, &theme, |ui| keys(ui, ed, session, &clip));
    let Some((_, shown)) = ed.shown_rig(session) else { return };
    card(ui, &theme, |ui| {
        check(ui, &theme, &mut ed.rigging.mirrors_pose, i18n.t("rig.mirrors_pose"));
        rig_panel::pose(ui, ed, session, &shown);
    });
}

fn settings(ui: &mut Ui, ed: &mut Editor, session: &mut Session, root: ObjectId, rig: &Rig, clip: &Clip) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let mut name = clip.name.clone();
    let field = text_field(ui, i18n.t("anim.name"), &mut name, "");
    // Neither an empty field nor a used name is a new name yet.
    if field.changed() && !name.trim().is_empty() && rig.clip(name.trim()).is_none() {
        let result = session.edit(|doc| doc.edit_rig(root, |rig| rig.rename_clip(&clip.name, &name)));
        if ed.report(result).is_some() {
            ed.animating.follow_name(name.trim());
        }
        return;
    }
    let (mut length, mut rate, mut loops) = (clip.length, clip.rate, clip.loops);
    number(ui, i18n.t("anim.length"), &mut length, 0.2, 1..=MAX_LENGTH);
    number(ui, i18n.t("anim.rate"), &mut rate, 0.1, 1..=MAX_RATE);
    check(ui, &theme, &mut loops, i18n.t("anim.loops"));
    if (length, rate, loops) != (clip.length, clip.rate, clip.loops) {
        let result = ed.edit_clip(session, |clip| {
            (clip.length, clip.rate, clip.loops) = (length, rate, loops);
            Ok(())
        });
        ed.report(result);
    }
    let after = clip.keys().filter(|k| k.1 > clip.length).count();
    if after > 0 {
        ui.label(RichText::new(format!("{after} {}", i18n.t("anim.after_end"))).small().weak());
    }
    if clip.loops {
        seam(ui, ed, session, rig, clip);
    }
    rig_panel::command(ui, ed, session, "anim.mirror");
}

/// Tells whether the clip repeats without a visible jump.
fn seam(ui: &mut Ui, ed: &mut Editor, session: &Session, rig: &Rig, clip: &Clip) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let seam = clip.seam();
    let name = |bone| rig.get(bone).map_or(String::new(), |b| bone_name(i18n, &b.name));
    let (text, color) = match (seam.turn, seam.shift, seam.jolt) {
        (Some((bone, turn)), ..) => (format!("{} {}, {turn:.0}°", i18n.t("anim.jumps"), name(bone)), theme.danger),
        (_, Some((bone, _)), _) => (format!("{} {}", i18n.t("anim.jumps"), name(bone)), theme.danger),
        (.., Some((bone, _))) => (format!("{} {}", i18n.t("anim.jolts"), name(bone)), theme.weak),
        _ => (i18n.t("anim.seamless").to_owned(), theme.weak),
    };
    ui.label(RichText::new(text).small().color(color));
    if seam.turn.is_some() || seam.shift.is_some() {
        rig_panel::command(ui, ed, session, "anim.join");
    }
}

fn keys(ui: &mut Ui, ed: &mut Editor, session: &Session, clip: &Clip) {
    let i18n = ed.i18n();
    ui.label(title(i18n.t("anim.easing")));
    let count = ed.animating.keys.len();
    let text = if count == 0 { i18n.t("need.keys").to_owned() } else { format!("{count} {}", i18n.t("anim.selected")) };
    ui.label(RichText::new(text).small().weak());
    let of = |&(bone, frame)| clip.track(bone).and_then(|t| t.key(frame)).map(|k| k.easing);
    let mut used = ed.animating.keys.iter().filter_map(of);
    let first = used.next();
    let current = first.filter(|first| used.all(|e| e == *first));
    ui.add_enabled_ui(count > 0, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let width = ((ui.available_width() - 16.0) / 5.0).floor();
            for easing in Easing::ALL {
                if curve(ui, &ed.theme(), easing, i18n.sub("easing", easing.kind()), current == Some(easing), width) {
                    let id = format!("easing.{}", easing.kind());
                    ed.act((Command::get(&id).action)(ed, session));
                }
            }
        });
    });
    if let Some(current) = current {
        ui.label(RichText::new(i18n.sub("easing", current.kind())).small());
    }
}

/// Button that shows how a movement goes on.
fn curve(ui: &mut Ui, theme: &Theme, easing: Easing, name: &str, is_current: bool, width: f32) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 34.0), Sense::click());
    let is_enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(Role::Button, is_enabled, is_current, name));
    let fill = match (is_current, response.hovered() && is_enabled) {
        (true, _) => theme.tint,
        (false, true) => theme.hover,
        (false, false) => theme.field,
    };
    ui.painter().rect_filled(rect, 6.0, fill);
    let color = if is_current { theme.on_tint } else { theme.text };
    let color = if is_enabled { color } else { theme.weak.gamma_multiply(0.5) };
    let inner = Rect::from_center_size(rect.center(), vec2((width - 14.0).min(26.0), 18.0));
    let at = |t: f32, value: f32| pos2(inner.left() + t * inner.width(), inner.bottom() - value * inner.height());
    let value = |t: f32| match easing {
        Easing::Smooth => t * t * (3.0 - 2.0 * t),
        Easing::Linear | Easing::Hold => t,
        Easing::SpeedUp => t * t,
        Easing::SlowDown => t * (2.0 - t),
    };
    let points: Vec<Pos2> = if easing == Easing::Hold {
        vec![at(0.0, 0.0), at(0.7, 0.0), at(0.7, 1.0), at(1.0, 1.0)]
    } else {
        (0..=16).map(|i| i as f32 / 16.0).map(|t| at(t, value(t))).collect()
    };
    ui.painter().line(points, Stroke::new(2.0, color));
    response.on_hover_text(RichText::new(name).font(FontId::proportional(13.0))).clicked()
}
