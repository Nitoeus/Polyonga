//! Drawing an outline that becomes a solid: pulled out straight or turned around an axis.

mod canvas;

use crate::actions::Action;
use crate::dialogs::footer;
use crate::editor::Editor;
use crate::placing::shape_part;
use crate::widgets::{button_pair, number, primary_button, tabs, wide_button};
use eframe::egui::{self, vec2};
use glam::Vec2;
use polyonga_core::geometry::Shape;
use polyonga_core::geometry::shape::{Extrude, Lathe};
use polyonga_core::geometry::triangulate::is_simple;
use polyonga_core::{ObjectId, Session};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Extrude,
    Lathe,
}

pub struct Draw2d {
    pub kind: Kind,
    pub points: Vec<Vec2>,
    extrude: Extrude,
    lathe: Lathe,
    /// Existing object that gets the new outline.
    target: Option<ObjectId>,
    dragged: Option<usize>,
    history: Vec<Vec<Vec2>>,
}

impl Default for Draw2d {
    fn default() -> Self {
        Self {
            kind: Kind::Extrude,
            points: Vec::new(),
            extrude: Extrude::default(),
            lathe: Lathe::default(),
            target: None,
            dragged: None,
            history: Vec::new(),
        }
    }
}

impl Draw2d {
    /// Opens the outline of an existing shape.
    pub fn edit(id: ObjectId, shape: &Shape) -> Option<Self> {
        let base = Self { target: Some(id), ..Self::default() };
        match shape {
            Shape::Extrude(e) => Some(Self { points: e.points.clone(), extrude: e.clone(), ..base }),
            Shape::Lathe(l) => Some(Self { kind: Kind::Lathe, points: l.points.clone(), lathe: l.clone(), ..base }),
            _ => None,
        }
    }

    pub fn is_valid(&self) -> bool {
        match self.kind {
            Kind::Extrude => self.points.len() >= 3 && is_simple(&self.points),
            Kind::Lathe => self.points.len() >= 2 && self.points.iter().any(|p| p.x > 0.0),
        }
    }

    pub fn shape(&self) -> Shape {
        let points = self.points.clone();
        match self.kind {
            Kind::Extrude => Shape::Extrude(Extrude { points, ..self.extrude.clone() }),
            Kind::Lathe => Shape::Lathe(Lathe { points, ..self.lathe.clone() }),
        }
    }

    fn remember(&mut self) {
        self.history.push(self.points.clone());
    }

    fn set(&mut self, points: Vec<Vec2>) {
        self.remember();
        self.points = points;
    }

    /// Cuts every corner, which rounds the outline step by step.
    fn smooth(&mut self) {
        let n = self.points.len();
        let closed = self.kind == Kind::Extrude;
        let mut out = Vec::new();
        for i in 0..if closed { n } else { n.saturating_sub(1) } {
            let (a, b) = (self.points[i], self.points[(i + 1) % n]);
            // The ends of an open profile stay where they are.
            out.push(if !closed && i == 0 { a } else { a.lerp(b, 0.25) });
            out.push(if !closed && i + 2 == n { b } else { a.lerp(b, 0.75) });
        }
        if (3..=128).contains(&n) {
            self.set(out);
        }
    }

    fn preset(&mut self, sides: usize, inner: f32) {
        let count = if inner < 1.0 { sides * 2 } else { sides };
        let points = (0..count).map(|i| {
            // Four sides stand on an edge, everything else on a corner.
            let start = if count == 4 { 0.25 } else { 0.5 } * std::f32::consts::PI;
            let angle = start + i as f32 / count as f32 * std::f32::consts::TAU;
            let radius = if i % 2 == 1 { 0.5 * inner } else { 0.5 };
            Vec2::new(angle.cos() * radius, 0.5 + angle.sin() * radius)
        });
        self.set(points.collect());
    }
}

pub fn show(ctx: &egui::Context, ed: &mut Editor, session: &mut Session) {
    let Some(mut draw) = ed.draw2d.take() else { return };
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let mut open = true;
    let size = ctx.content_rect().size();
    let modal = egui::Modal::new(egui::Id::unique("draw2d")).frame(theme.dialog_frame());
    let response = modal.show(ctx, |ui| {
        ui.set_width((size.x - 80.0).min(820.0));
        ui.heading(i18n.t("draw.title"));
        ui.label(egui::RichText::new(i18n.t("draw.hint")).weak());
        ui.horizontal_top(|ui| {
            let side = 210.0;
            let area = vec2(ui.available_width() - side - 12.0, (size.y - 190.0).clamp(260.0, 520.0));
            canvas::show(ui, &mut draw, area, &theme);
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.set_width(side);
                let kinds = [(Kind::Extrude, i18n.t("draw.extrude")), (Kind::Lathe, i18n.t("draw.lathe"))];
                tabs(ui, &theme, &mut draw.kind, &kinds);
                options(ui, &mut draw, ed);
            });
        });
        footer(ui, |ui| {
            ui.add_enabled_ui(draw.is_valid(), |ui| {
                let label = if draw.target.is_some() { "action.apply" } else { "draw.create" };
                if primary_button(ui, &theme, i18n.t(label)).clicked() {
                    finish(ed, session, &draw);
                    open = false;
                }
            });
            open &= !ui.button(i18n.t("action.cancel")).clicked();
        });
    });
    // A click outside must not throw the drawing away, but Escape may, unless it ends typing.
    let escaped = !ed.left_field && ctx.input(|i| i.key_pressed(egui::Key::Escape));
    if open && !(response.should_close() && escaped) {
        ed.draw2d = Some(draw);
    }
}

fn options(ui: &mut egui::Ui, draw: &mut Draw2d, ed: &Editor) {
    let i18n = ed.i18n();
    match draw.kind {
        Kind::Extrude => {
            number(ui, i18n.t("param.depth"), &mut draw.extrude.depth, 0.01, 0.01..=50.0);
            number(ui, i18n.t("param.taper"), &mut draw.extrude.taper, 0.01, 0.0..=4.0);
            let presets =
                [("draw.square", 4, 1.0), ("draw.hexagon", 6, 1.0), ("draw.circle", 16, 1.0), ("draw.star", 5, 0.45)];
            ui.add_space(6.0);
            for pair in presets.chunks(2) {
                if let Some(i) = button_pair(ui, [i18n.t(pair[0].0), i18n.t(pair[1].0)], [true, true]) {
                    draw.preset(pair[i].1, pair[i].2);
                }
            }
        }
        Kind::Lathe => {
            number(ui, i18n.t("param.segments"), &mut draw.lathe.segments, 0.1, 3..=64);
        }
    }
    ui.add_space(6.0);
    if wide_button(ui, i18n.t("draw.smooth")).clicked() {
        draw.smooth();
    }
    let texts = [i18n.t("action.undo"), i18n.t("draw.clear")];
    match button_pair(ui, texts, [!draw.history.is_empty(), !draw.points.is_empty()]) {
        Some(0) => draw.points = draw.history.pop().unwrap_or_default(),
        Some(_) => draw.set(Vec::new()),
        None => {}
    }
    if draw.kind == Kind::Extrude && draw.points.len() >= 3 && !draw.is_valid() {
        ui.colored_label(ed.theme().danger, i18n.t("draw.crossing"));
    }
}

fn finish(ed: &mut Editor, session: &mut Session, draw: &Draw2d) {
    match draw.target {
        Some(id) => {
            let result = session.edit(|doc| {
                doc.get_mut(id)?.shape = Some(draw.shape());
                Ok(())
            });
            ed.report(result);
        }
        None => {
            let color = session.doc().palette.get(ed.active_swatch(session)).name.clone();
            let part = shape_part(draw.shape(), ed.i18n(), &color);
            ed.act(Action::Place(part));
        }
    }
}
