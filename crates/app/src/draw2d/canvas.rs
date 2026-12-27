//! Drawing area: input, grid and outline.

use super::{Draw2d, Kind};
use crate::theme::Theme;
use eframe::egui::{
    self, Align2, Color32, FontId, Painter, PointerButton, Pos2, Rect, Sense, Shape as Paint, Stroke, Ui, pos2, vec2,
};
use glam::Vec2;
use polyonga_core::geometry::triangulate::triangulate_2d;

const STEP: f32 = 0.05;
const GRAB: f32 = 10.0;

/// Maps between the canvas and the drawing, whose origin is the middle of the bottom.
struct Canvas {
    rect: Rect,
    scale: f32,
}

impl Canvas {
    fn origin(&self) -> Pos2 {
        pos2(self.rect.center().x, self.rect.bottom() - 36.0)
    }

    fn to_screen(&self, p: Vec2) -> Pos2 {
        self.origin() + vec2(p.x, -p.y) * self.scale
    }

    fn to_drawing(&self, p: Pos2, kind: Kind, snap: bool) -> Vec2 {
        let d = (p - self.origin()) / self.scale;
        let mut out = Vec2::new(d.x, -d.y);
        if snap {
            out = (out / STEP).round() * STEP;
        }
        if kind == Kind::Lathe { Vec2::new(out.x.max(0.0), out.y) } else { out }
    }
}

pub(super) fn show(ui: &mut Ui, draw: &mut Draw2d, size: egui::Vec2, theme: &Theme) {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Drawing area"));
    let canvas = Canvas { rect, scale: ((rect.height() - 70.0) / 1.5).min((rect.width() - 40.0) / 2.0) };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 8.0, theme.sunken);
    paint_grid(&painter, &canvas, theme);

    let snap = !ui.input(|i| i.modifiers.command);
    let near = |points: &[Vec2], pos: Pos2| {
        let distances = points.iter().enumerate().map(|(i, &p)| (i, canvas.to_screen(p).distance(pos)));
        distances.filter(|(_, d)| *d < GRAB).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
    };
    if let Some(pos) = response.interact_pointer_pos() {
        if response.drag_started_by(PointerButton::Primary) {
            let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
            draw.dragged = near(&draw.points, origin);
            if draw.dragged.is_some() {
                draw.remember();
            }
        }
        if let Some(i) = draw.dragged.filter(|&i| i < draw.points.len()) {
            draw.points[i] = canvas.to_drawing(pos, draw.kind, snap);
        }
        if response.clicked() && near(&draw.points, pos).is_none() {
            let point = canvas.to_drawing(pos, draw.kind, snap);
            let index = insert_index(draw, &canvas, pos);
            draw.remember();
            draw.points.insert(index, point);
        }
        if response.clicked_by(PointerButton::Secondary)
            && let Some(i) = near(&draw.points, pos)
        {
            draw.remember();
            draw.points.remove(i);
        }
    }
    if !ui.input(|i| i.pointer.primary_down()) {
        draw.dragged = None;
    }
    paint_outline(&painter, &canvas, draw, theme);
    if let Some(pos) = response.hover_pos() {
        let p = canvas.to_drawing(pos, draw.kind, snap);
        let text = format!("{:.2}, {:.2}", p.x, p.y);
        let corner = rect.right_bottom() - vec2(10.0, 8.0);
        painter.text(corner, Align2::RIGHT_BOTTOM, text, FontId::proportional(12.0), theme.weak);
    }
}

/// Clicking on a line splits it; anywhere else continues the outline.
fn insert_index(draw: &Draw2d, canvas: &Canvas, pos: Pos2) -> usize {
    let n = draw.points.len();
    let screen: Vec<Pos2> = draw.points.iter().map(|&p| canvas.to_screen(p)).collect();
    let lines = if draw.kind == Kind::Extrude && n > 2 { n } else { n.saturating_sub(1) };
    let on_line = |i: &usize| {
        let (a, b) = (screen[*i], screen[(*i + 1) % n]);
        let t = ((pos - a).dot(b - a) / (b - a).length_sq().max(1e-6)).clamp(0.0, 1.0);
        pos.distance(a + (b - a) * t) < 6.0
    };
    (0..lines).find(on_line).map_or(n, |i| i + 1)
}

fn paint_grid(painter: &Painter, canvas: &Canvas, theme: &Theme) {
    let reach = |length: f32| (length / canvas.scale * 4.0) as i32 + 1;
    let line = |strong: bool| Stroke::new(1.0, theme.weak.gamma_multiply(if strong { 0.4 } else { 0.13 }));
    let origin = canvas.origin();
    for i in -reach(canvas.rect.width())..=reach(canvas.rect.width()) {
        painter.vline(origin.x + i as f32 * 0.25 * canvas.scale, canvas.rect.y_range(), line(i == 0));
    }
    for i in -4..=reach(canvas.rect.height()) {
        painter.hline(canvas.rect.x_range(), origin.y - i as f32 * 0.25 * canvas.scale, line(i == 0));
    }
}

fn paint_outline(painter: &Painter, canvas: &Canvas, draw: &Draw2d, theme: &Theme) {
    let fill = theme.accent.gamma_multiply(0.25);
    let mut fills: Vec<Vec<Vec2>> = Vec::new();
    if draw.kind == Kind::Extrude && draw.is_valid() {
        fills.extend(triangulate_2d(&draw.points).into_iter().map(|t| t.map(|i| draw.points[i]).to_vec()));
    } else if draw.kind == Kind::Lathe {
        // Shows both sides of the turned body.
        for pair in draw.points.windows(2) {
            let mirror = |p: Vec2| Vec2::new(-p.x, p.y);
            fills.push(vec![pair[0], pair[1], mirror(pair[1]), mirror(pair[0])]);
        }
    }
    for polygon in fills {
        let points = polygon.into_iter().map(|p| canvas.to_screen(p)).collect();
        painter.add(Paint::convex_polygon(points, fill, Stroke::NONE));
    }
    let mut line: Vec<Pos2> = draw.points.iter().map(|&p| canvas.to_screen(p)).collect();
    let dots = line.clone();
    if draw.kind == Kind::Extrude && line.len() > 2 {
        line.push(line[0]);
    }
    painter.line(line, Stroke::new(2.0, theme.accent));
    for (i, dot) in dots.into_iter().enumerate() {
        let color = if draw.dragged == Some(i) { Color32::WHITE } else { theme.accent };
        painter.circle_filled(dot, 5.0, color);
    }
}
