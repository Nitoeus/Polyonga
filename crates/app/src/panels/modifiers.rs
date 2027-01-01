use super::section::heading;
use crate::actions::Action;
use crate::editor::Editor;
use crate::i18n::I18n;
use crate::icons::Icon;
use crate::theme::Theme;
use crate::widgets::{
    ToolCard, caption, check, inset, number, row, slider, small_icon_button, tabs, tool_card, vector, wide_button,
};
use eframe::egui::{self, RichText, Ui};
use polyonga_core::geometry::bevel::MAX_ROUNDS;
use polyonga_core::geometry::{Axis, BooleanOp, Modifier};
use polyonga_core::{Object, ObjectModifier, Session};

enum Change {
    Remove(usize),
    Swap(usize, usize),
}

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &mut Session, object: &mut Object) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let mut is_open = true;
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.menu_button(i18n.t("modifier.add"), |ui| {
                if let Some(modifier) = choice(ui, i18n, &theme) {
                    object.modifiers.push(ObjectModifier::Geometry(modifier));
                    ed.settings.closed.remove("prop.modifiers");
                    ui.close();
                }
            });
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                is_open = heading(ui, ed, "prop.modifiers");
            });
        });
    });
    if !is_open {
        return;
    }
    let count = object.modifiers.len();
    if count == 0 {
        caption(ui, i18n.t("tip.prop.modifiers"));
    }
    if count > 0 && wide_button(ui, i18n.t("action.apply_modifiers")).clicked() {
        ed.act(Action::ApplyModifiers);
    }
    // Only the last one that simplifies knows its numbers.
    let is_last = |m: &ObjectModifier| matches!(m, ObjectModifier::Geometry(Modifier::Decimate { .. }));
    let last = object.modifiers.iter().rposition(is_last);
    let reduced = last.and_then(|_| ed.evaluator.object(session.doc(), object.id).reduced);
    let mut change = None;
    let mut release = None;
    for (i, modifier) in object.modifiers.iter_mut().enumerate() {
        ui.push_id(("modifier", i), |ui| {
            inset(ui, &theme, |ui| {
                ui.horizontal(|ui| {
                    let heading = match modifier {
                        ObjectModifier::Geometry(m) => i18n.sub("modifier", m.kind()),
                        ObjectModifier::Boolean(_) => i18n.t("boolean.title"),
                    };
                    ui.label(heading);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        if small_icon_button(ui, &theme, Icon::Close, i18n.t("modifier.remove")).clicked() {
                            change = Some(Change::Remove(i));
                        }
                        if i + 1 < count && small_icon_button(ui, &theme, Icon::Down, i18n.t("modifier.down")).clicked()
                        {
                            change = Some(Change::Swap(i, i + 1));
                        }
                        if i > 0 && small_icon_button(ui, &theme, Icon::Up, i18n.t("modifier.up")).clicked() {
                            change = Some(Change::Swap(i - 1, i));
                        }
                    });
                });
                match modifier {
                    ObjectModifier::Geometry(m) => {
                        caption(ui, i18n.tip(&format!("modifier.{}", m.kind())).unwrap_or_default());
                        fields(ui, i18n, &theme, m);
                        if let Some((before, after)) = reduced.filter(|_| last == Some(i)) {
                            let (before, after) = (i18n.number(before), i18n.number(after));
                            let text = format!("{before} → {after} {}", i18n.t("check.triangles"));
                            ui.label(RichText::new(text).small().weak());
                        }
                    }
                    ObjectModifier::Boolean(b) => {
                        let operand = b.operand;
                        let name = session.doc().get(operand).map(|o| o.name.clone()).unwrap_or_default();
                        ui.horizontal_wrapped(|ui| {
                            for op in [BooleanOp::Subtract, BooleanOp::Union, BooleanOp::Intersect] {
                                ui.selectable_value(&mut b.op, op, i18n.sub("boolean", op.kind()));
                            }
                        });
                        number(ui, i18n.t("boolean.blend"), &mut b.blend, 0.005, 0.0..=100.0);
                        if b.blend > 0.0 {
                            number(ui, i18n.t("param.detail"), &mut b.detail, 0.001, 0.0..=100.0);
                            ui.label(RichText::new(i18n.t("boolean.auto_detail")).small().weak());
                        }
                        if ui.link(name).on_hover_text(i18n.t("boolean.select")).clicked() {
                            session.selection = vec![operand];
                        }
                        if matches!(change, Some(Change::Remove(r)) if r == i) {
                            release = Some(operand);
                        }
                    }
                }
            });
        });
    }
    match change {
        Some(Change::Remove(i)) => {
            object.modifiers.remove(i);
        }
        Some(Change::Swap(a, b)) => object.modifiers.swap(a, b),
        None => {}
    }
    if let Some(operand) = release {
        // The other shape becomes a normal, visible object again.
        let result = session.edit(|doc| {
            let parent = doc.require(object.id)?.parent;
            doc.reparent(operand, parent)
        });
        ed.report(result);
    }
}

/// All modifiers with their pictures. Returns the one that was clicked.
fn choice(ui: &mut Ui, i18n: I18n, theme: &Theme) -> Option<Modifier> {
    ui.set_width(270.0);
    ui.spacing_mut().item_spacing.y = 4.0;
    let height = (ui.ctx().content_rect().height() * 0.7).max(200.0);
    let mut chosen = None;
    egui::ScrollArea::vertical().max_height(height).show(ui, |ui| {
        for modifier in Modifier::all() {
            let key = format!("modifier.{}", modifier.kind());
            let about = i18n.tip(&key).unwrap_or_default();
            let name = i18n.t(&key);
            let card = ToolCard { id: &key, icon: Icon::Shape, name, about, key: None, is_on: false };
            if tool_card(ui, theme, &card).clicked() {
                chosen = Some(modifier);
            }
        }
    });
    chosen
}

fn axes(ui: &mut Ui, i18n: I18n, axis: &mut Axis) {
    row(ui, i18n.t("param.axis"), |ui| {
        for (value, name) in Axis::ALL.into_iter().zip(["X", "Y", "Z"]) {
            ui.selectable_value(axis, value, name);
        }
    });
}

fn fields(ui: &mut Ui, i18n: I18n, theme: &Theme, modifier: &mut Modifier) {
    let t = |name: &str| i18n.sub("param", name);
    match modifier {
        Modifier::Bevel { width, rounds, classic } => {
            number(ui, t("width"), width, 0.002, 0.0..=10.0);
            slider(ui, t("rounds"), rounds, 1..=if *classic { 3 } else { MAX_ROUNDS });
            if *classic {
                ui.label(RichText::new(i18n.t("modifier.classic")).small().weak());
                if wide_button(ui, i18n.t("modifier.upgrade")).clicked() {
                    *classic = false;
                }
            }
        }
        Modifier::Mirror { axis, offset } => {
            axes(ui, i18n, axis);
            number(ui, t("offset"), offset, 0.01, -100.0..=100.0);
        }
        Modifier::Array { count, offset } => {
            number(ui, t("count"), count, 0.05, 1..=100);
            vector(ui, t("offset"), offset, 0.01, -100.0..=100.0);
        }
        Modifier::RadialArray { count, axis, radius } => {
            number(ui, t("count"), count, 0.05, 1..=100);
            axes(ui, i18n, axis);
            number(ui, t("radius"), radius, 0.01, 0.0..=100.0);
        }
        Modifier::Taper { amount } => {
            slider(ui, t("amount"), amount, 0.0..=5.0);
        }
        Modifier::Twist { angle } | Modifier::Bend { angle } => {
            number(ui, t("angle"), angle, 0.5, -720.0..=720.0);
        }
        Modifier::Jitter { amount, seed } => {
            number(ui, t("amount"), amount, 0.002, 0.0..=10.0);
            number(ui, t("seed"), seed, 0.1, 0..=9999);
        }
        Modifier::Subdivide { levels, smooth, crease } => {
            tabs(ui, theme, smooth, &[(false, i18n.t("look.flat")), (true, i18n.t("look.smooth"))]);
            slider(ui, t("levels"), levels, 1..=4);
            if *smooth {
                slider(ui, t("crease"), crease, 0.0..=180.0);
            }
        }
        Modifier::Decimate { ratio, keep_colors } => {
            let mut percent = *ratio * 100.0;
            if slider(ui, t("left"), &mut percent, 1.0..=100.0) {
                *ratio = percent / 100.0;
            }
            check(ui, theme, keep_colors, t("keep_colors"));
        }
    }
}
