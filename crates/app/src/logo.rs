//! The logo: a folded shaving in the shape of a P. `assets/logo` holds the same picture as files.

use eframe::egui::{Color32, CornerRadius, IconData, Pos2, Sense, Shape, Stroke, Ui, pos2, vec2};

const TILE: Color32 = Color32::from_rgb(0x1f, 0x22, 0x29);

/// Faces in a square of 100 units.
const FACES: [([u8; 3], [[f32; 2]; 4]); 6] = [
    ([0x0f, 0x7f, 0x6b], [[22.0, 10.0], [40.0, 28.0], [40.0, 92.0], [22.0, 78.0]]),
    ([0x7f, 0xe3, 0xc4], [[22.0, 10.0], [62.0, 10.0], [56.0, 28.0], [40.0, 28.0]]),
    ([0x45, 0xc9, 0xa5], [[62.0, 10.0], [84.0, 28.0], [66.0, 34.0], [56.0, 28.0]]),
    ([0x1f, 0xa5, 0x85], [[84.0, 28.0], [84.0, 46.0], [66.0, 40.0], [66.0, 34.0]]),
    ([0x15, 0x90, 0x77], [[84.0, 46.0], [62.0, 64.0], [56.0, 46.0], [66.0, 40.0]]),
    ([0x5a, 0xd6, 0xb3], [[62.0, 64.0], [40.0, 64.0], [40.0, 46.0], [56.0, 46.0]]),
];
const CENTER: Pos2 = pos2(53.0, 51.0);

pub fn show(ui: &mut Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same((size * 0.22) as u8), TILE);
    let scale = size * 0.78 / 100.0;
    for ([r, g, b], corners) in FACES {
        let color = Color32::from_rgb(r, g, b);
        let points = corners.map(|[x, y]| rect.center() + (pos2(x, y) - CENTER) * scale);
        // The thin line closes the gaps that smoothing leaves between the faces.
        painter.add(Shape::convex_polygon(points.to_vec(), color, Stroke::new(0.4, color)));
    }
}

pub fn window_icon() -> Result<IconData, String> {
    let png = include_bytes!("../../../assets/logo/polyonga.png");
    eframe::icon_data::from_png_bytes(png).map_err(|e| format!("window icon: {e}"))
}
