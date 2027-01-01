//! Small line icons, drawn in a 0..1 square so that they stay sharp at any scale.

mod choice;
mod lines;
mod mesh;
mod pictures;

pub use pictures::picture;

use eframe::egui::{Color32, Painter, Pos2, Rect, Stroke, pos2, vec2};
use polyonga_core::HoleKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Select,
    Move,
    Rotate,
    Scale,
    Paint,
    Undo,
    Redo,
    Eye,
    EyeOff,
    Lock,
    Unlock,
    Magnet,
    Vertex,
    Edge,
    Face,
    Trash,
    Plus,
    Minus,
    Up,
    Down,
    Close,
    Parts,
    Scene,
    Sparkle,
    Copy,
    Search,
    Palette,
    Picker,
    Settings,
    Pencil,
    Group,
    Shape,
    Right,
    Drop,
    Focus,
    Panel,
    Check,
    Plug,
    Chat,
    Terminal,
    Info,
    Measure,
    Symmetry,
    Align,
    Inflate,
    Flatten,
    Soften,
    Pinch,
    Grab,
    Even,
    Fill,
    Erase,
    Bake,
    Bone,
    Play,
    Pause,
    First,
    Last,
    /// A moment that is kept in a clip.
    Key,
    Record,
    /// The poses around the current one.
    Ghosts,
    Clip,
    Menu,
    Extrude,
    Inset,
    InsetTogether,
    Bevel,
    Bridge,
    FillHole,
    Sharp,
    Loop,
    LoopCut,
    Slide,
    Knife,
    MeasuredCut,
    Hole(HoleKind),
    Connect,
    Merge,
    Subdivide,
    Flip,
    Grow,
    Shrink,
    Linked,
    /// Copies on a surface.
    Scatter,
    /// Copies along a line.
    Along,
    /// The same step once more.
    Repeat,
    /// Only one part of the model is shown.
    Alone,
    /// A picture to model after.
    Reference,
    /// Another form of the same shape.
    Smile,
}

impl Icon {
    pub fn paint(self, painter: &Painter, rect: Rect, color: Color32) {
        let at = |(x, y): (f32, f32)| -> Pos2 { rect.min + vec2(x * rect.width(), y * rect.height()) };
        let width = (rect.width() / 11.0).clamp(1.2, 2.2);
        let stroke = Stroke::new(width, color);
        for line in self.lines() {
            painter.line(line.iter().map(|&p| at(p)).collect(), stroke);
        }
        let dot = |x: f32, y: f32, r: f32| {
            painter.circle_filled(at((x, y)), r * rect.width(), color);
        };
        match self {
            Icon::Rotate => {
                let arc = (0..=20).map(|i| {
                    let angle = (-35.0 - 285.0 * i as f32 / 20.0).to_radians();
                    at((0.5 + 0.36 * angle.cos(), 0.54 + 0.36 * angle.sin()))
                });
                painter.line(arc.collect(), stroke);
            }
            Icon::Bone => [(0.2, 0.8), (0.8, 0.2)].iter().for_each(|&(x, y)| dot(x, y, 0.11)),
            Icon::Record => {
                painter.circle_stroke(at((0.5, 0.5)), 0.4 * rect.width(), stroke);
                dot(0.5, 0.5, 0.2);
            }
            Icon::Connect => [(0.2, 0.8), (0.8, 0.2)].iter().for_each(|&(x, y)| dot(x, y, 0.13)),
            Icon::Alone | Icon::Grow => {
                let inner = Rect::from_min_max(at((0.38, 0.38)), at((0.62, 0.62)));
                painter.rect_filled(inner, 0.0, color);
            }
            Icon::Scatter => {
                [(0.5, 0.2, 0.1), (0.2, 0.44, 0.08), (0.8, 0.4, 0.08)].iter().for_each(|&(x, y, r)| dot(x, y, r))
            }
            Icon::Along => {
                [(0.1, 0.8), (0.36, 0.56), (0.62, 0.46), (0.9, 0.2)].iter().for_each(|&(x, y)| dot(x, y, 0.1))
            }
            Icon::Smile => {
                painter.circle_stroke(at((0.5, 0.5)), 0.42 * rect.width(), stroke);
                [(0.35, 0.4), (0.65, 0.4)].iter().for_each(|&(x, y)| dot(x, y, 0.07));
            }
            Icon::Merge => dot(0.5, 0.5, 0.11),
            Icon::Eye => dot(0.5, 0.5, 0.13),
            Icon::Vertex => [(0.2, 0.2), (0.8, 0.2), (0.8, 0.8), (0.2, 0.8)].iter().for_each(|&(x, y)| dot(x, y, 0.13)),
            Icon::Edge => {
                painter.line(vec![at((0.8, 0.12)), at((0.8, 0.88))], Stroke::new(width * 2.4, color));
            }
            Icon::Face => {
                painter.rect_filled(Rect::from_min_max(at((0.3, 0.3)), at((0.7, 0.7))), 0.0, color);
            }
            Icon::Scene => dot(0.18, 0.2, 0.09),
            Icon::Search => {
                painter.circle_stroke(at((0.42, 0.42)), 0.29 * rect.width(), stroke);
            }
            Icon::Palette => {
                painter.circle_stroke(at((0.5, 0.5)), 0.4 * rect.width(), stroke);
                [(0.32, 0.46), (0.5, 0.3), (0.68, 0.46)].iter().for_each(|&(x, y)| dot(x, y, 0.075));
            }
            Icon::Settings => [(0.35, 0.25), (0.66, 0.5), (0.42, 0.75)].iter().for_each(|&(x, y)| dot(x, y, 0.1)),
            Icon::Focus => dot(0.5, 0.5, 0.11),
            Icon::Info => {
                painter.circle_stroke(at((0.5, 0.5)), 0.42 * rect.width(), stroke);
                dot(0.5, 0.3, 0.06);
            }
            _ => {}
        }
    }

    /// Icon centered in a larger rectangle.
    pub fn paint_centered(self, painter: &Painter, rect: Rect, size: f32, color: Color32) {
        let center = pos2(rect.center().x.round(), rect.center().y.round());
        self.paint(painter, Rect::from_center_size(center, vec2(size, size)), color);
    }
}
