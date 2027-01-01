//! Shows in the panel what a stroke of the paint brush looks like.

use super::palette::color32;
use crate::painting::Painting;
use crate::theme::{RADIUS, Theme};
use eframe::egui::{Color32, Mesh, Pos2, Rect, Sense, Shape, Ui, Vec2, pos2, vec2};
use polyonga_core::geometry::paint::PaintTool;
use std::f32::consts::{FRAC_PI_2, PI};

const HEIGHT: f32 = 56.0;
/// Steps from the middle of a stroke to its edge.
const RINGS: usize = 14;
/// Corners of one round end.
const CORNERS: usize = 16;

pub fn show(ui: &mut Ui, theme: &Theme, painting: &Painting) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::hover());
    let color = color32(painting.color);
    // Erasing takes a color away, so there has to be one.
    let (ground, stroke) = match painting.tool {
        PaintTool::Erase => (color, theme.sunken),
        PaintTool::Smooth => (theme.sunken, theme.weak),
        PaintTool::Brush | PaintTool::Fill => (theme.sunken, color),
    };
    ui.painter().rect_filled(rect, RADIUS, ground);
    let radius = size(painting) * (HEIGHT / 2.0 - 5.0);
    ui.painter().add(Shape::mesh(stripe(rect, radius, painting.strength, painting.softness, stroke)));
}

/// Radius as a part of the largest one that is shown. Small brushes stay visible.
fn size(painting: &Painting) -> f32 {
    let sizes = painting.sizes();
    let part = (painting.radius / sizes.start()).ln() / (sizes.end() / sizes.start()).ln();
    0.08 + 0.92 * part.clamp(0.0, 1.0)
}

/// How much color a place gets, from the middle at 0 to the edge at 1.
fn weight(distance: f32, softness: f32) -> f32 {
    let inside = ((1.0 - distance) / softness.max(0.04)).clamp(0.0, 1.0);
    inside * inside * (3.0 - 2.0 * inside)
}

/// A straight stroke with round ends.
fn stripe(rect: Rect, radius: f32, strength: f32, softness: f32, color: Color32) -> Mesh {
    let half = (rect.width() / 2.0 - HEIGHT / 2.0).max(0.0);
    let ends = [(half, -FRAC_PI_2), (-half, FRAC_PI_2)];
    let around: Vec<(Pos2, Vec2)> = ends
        .into_iter()
        .flat_map(|(x, from)| {
            let middle = pos2(rect.center().x + x, rect.center().y);
            (0..=CORNERS).map(move |i| (middle, Vec2::angled(from + PI * i as f32 / CORNERS as f32)))
        })
        .collect();
    let (mut mesh, count) = (Mesh::default(), around.len() as u32);
    for ring in 0..=RINGS {
        let distance = ring as f32 / RINGS as f32;
        let shade = color.gamma_multiply(weight(distance, softness) * strength);
        around.iter().for_each(|&(middle, way)| mesh.colored_vertex(middle + way * radius * distance, shade));
    }
    for ring in 0..RINGS as u32 {
        for i in 0..count {
            let (a, b) = (ring * count + i, ring * count + (i + 1) % count);
            mesh.add_triangle(a, b, a + count);
            mesh.add_triangle(b, b + count, a + count);
        }
    }
    mesh
}
