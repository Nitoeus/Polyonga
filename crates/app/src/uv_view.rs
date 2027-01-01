//! Shows next to the model how its surface was laid flat.

use crate::actions::shapes;
use crate::editor::{Editor, Tool};
use crate::painting::Painting;
use crate::theme::{GAP, PANEL_RADIUS, Theme};
use crate::workspace::Workspace;
use eframe::egui::{
    self, Align2, Color32, ColorImage, FontId, Id, Painter, Rect, Sense, Shape, Stroke, TextureHandle, TextureOptions,
    TextureWrapMode, Ui, epaint, lerp, pos2, vec2,
};
use glam::Vec2;
use polyonga_core::geometry::triangulate::triangulate;
use polyonga_core::geometry::{Mesh, Uvs};
use polyonga_core::{BakeOptions, Cover, Evaluated, Picture, Session, Unwrap};
use std::collections::HashMap;
use std::sync::Arc;

/// Below this width the model is shown above its surface instead of beside it.
const SIDE_BY_SIDE: f32 = 560.0;
/// Larger meshes would only show a gray area instead of lines between their faces.
const MAX_LINES: usize = 6000;

/// Pixels of a painted picture that are brought up to date in one frame.
const PART: usize = 512 * 256;

const OPTIONS: TextureOptions = TextureOptions { wrap_mode: TextureWrapMode::Repeat, ..TextureOptions::LINEAR };

/// The page about surfaces and pictures in the Color workspace.
#[derive(Default)]
pub struct UvPage {
    pub is_open: bool,
    /// Shows the flat surface next to the model.
    pub is_split: bool,
    /// Settings for objects that are not laid flat yet.
    pub plan: Unwrap,
    pub bake: BakeOptions,
    was_split: bool,
    drawn: Option<Drawn>,
    texture: Option<(Arc<Picture>, TextureHandle)>,
    /// Who painted what the texture shows beyond its picture.
    painted: Option<Arc<()>>,
}

/// Finished drawing, used again until something changes.
struct Drawn {
    mesh: Arc<Evaluated>,
    square: Rect,
    is_dark: bool,
    has_picture: bool,
    shapes: Vec<Shape>,
}

impl Editor {
    /// Opens the page about surfaces, or the one about colors.
    pub fn open_uv(&mut self, is_open: bool) {
        self.uv.is_open = is_open;
        // Clicks have to select objects there instead of painting them.
        if is_open && matches!(self.tool, Tool::Paint | Tool::Pick | Tool::Canvas) {
            self.tool = Tool::Select;
        }
    }

    pub fn shows_uv(&self) -> bool {
        self.workspace == Workspace::Color && self.uv.is_split && (self.uv.is_open || self.painting.is_some())
    }
}

/// Divides the middle of the window into the 3D view and the flat surface.
pub fn split(ed: &Editor, all: Rect) -> (Rect, Option<Rect>) {
    if !ed.shows_uv() {
        return (all, None);
    }
    let half = GAP / 2.0;
    let center = all.center();
    if all.width() > SIDE_BY_SIDE {
        (all.with_max_x(center.x - half), Some(all.with_min_x(center.x + half)))
    } else {
        (all.with_max_y(center.y - half), Some(all.with_min_y(center.y + half)))
    }
}

/// Keeps the model in sight when its view gets smaller.
pub fn follow(ed: &mut Editor, session: &Session) {
    let is_split = ed.shows_uv();
    if is_split && !ed.uv.was_split {
        ed.frame(session);
    }
    ed.uv.was_split = is_split;
}

pub fn show(ui: &Ui, ed: &mut Editor, session: &Session, rect: Rect) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let response = ui.interact(rect, Id::unique("uv view"), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "UV view"));
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, PANEL_RADIUS, theme.panel);
    let write = |key: &str, at: egui::Pos2, align: Align2| {
        let galley =
            painter.layout(i18n.t(key).to_owned(), FontId::proportional(12.0), theme.weak, rect.width() - GAP * 2.0);
        painter.galley(align.anchor_size(at, galley.size()).min, galley, theme.weak);
    };
    let Some(&id) = shapes(session).ok().as_ref().and_then(|ids| ids.first()) else {
        return write("uv.select", rect.center(), Align2::CENTER_CENTER);
    };
    let mesh = ed.evaluator.object(session.doc(), id);
    let Some(uvs) = &mesh.uvs else {
        return write("uv.start", rect.center(), Align2::CENTER_CENTER);
    };
    write("uv.legend", rect.center_bottom() - vec2(0.0, 8.0), Align2::CENTER_BOTTOM);

    let cover = session.doc().get(id).and_then(|o| ed.evaluator.cover(session.doc(), o));
    // The checker pattern would hide the colors that matter here.
    let cover = cover.filter(|c| session.doc().image(c.picture.id).is_some());
    let page = cover
        .as_ref()
        .map_or(vec2(1.0, 1.0), |c| vec2(c.picture.image.width.max(1) as f32, c.picture.image.height.max(1) as f32));
    let room = rect.shrink2(vec2(16.0, 16.0)).with_max_y(rect.bottom() - 32.0);
    if room.width() < 20.0 || room.height() < 20.0 {
        return;
    }
    let square = Rect::from_center_size(room.center(), page * (room.size() / page).min_elem());
    painter.rect_filled(square, 0.0, theme.sunken);
    if let Some(cover) = &cover {
        ed.uv.follow_paint(ed.painting.as_mut());
        paint_picture(&painter, &mut ed.uv.texture, cover, square);
        if ed.painting.as_ref().is_some_and(|p| p.body.in_uv_view.changes.is_some()) {
            ui.ctx().request_repaint();
        }
    }
    let has_picture = cover.is_some();
    let is_known = |d: &Drawn| {
        Arc::ptr_eq(&d.mesh, &mesh) && (d.square, d.is_dark, d.has_picture) == (square, theme.dark, has_picture)
    };
    if !ed.uv.drawn.as_ref().is_some_and(is_known) {
        let shapes = draw(&mesh.mesh, uvs, square, &theme, has_picture);
        ed.uv.drawn = Some(Drawn { mesh: mesh.clone(), square, is_dark: theme.dark, has_picture, shapes });
    }
    if let Some(drawn) = &ed.uv.drawn {
        painter.extend(drawn.shapes.iter().cloned());
    }
}

impl UvPage {
    /// Brings the texture up to date with the picture that is being painted.
    fn follow_paint(&mut self, painting: Option<&mut Painting>) {
        let body = painting.map(|p| &mut p.body);
        if self.painted.take_if(|t| !body.as_ref().is_some_and(|b| Arc::ptr_eq(&b.token, t))).is_some() {
            self.texture = None;
        }
        let (Some(body), Some((known, texture))) = (body, &mut self.texture) else { return };
        let shown = &mut body.in_uv_view;
        if !Arc::ptr_eq(known, &shown.picture) && !Arc::ptr_eq(known, &body.picture) {
            return;
        }
        if let Some(area) = shown.take_part(PART) {
            let size = std::array::from_fn(|i| area.max[i] - area.min[i]);
            let rows = body.painter.pixels().chunks(body.picture.image.size()[0]);
            let rows = rows.take(area.max[1]).skip(area.min[1]).map(|row| &row[area.min[0]..area.max[0]]);
            let rgba: Vec<u8> = rows.flatten().flatten().copied().collect();
            texture.set_partial(area.min, ColorImage::from_rgba_unmultiplied(size, &rgba), OPTIONS);
            self.painted = Some(body.token.clone());
        }
        if !Arc::ptr_eq(&shown.picture, &body.picture) {
            (*known, shown.picture) = (body.picture.clone(), body.picture.clone());
        }
        if shown.changes.is_none() && body.is_stored {
            self.painted = None;
        }
    }
}

fn paint_picture(painter: &Painter, known: &mut Option<(Arc<Picture>, TextureHandle)>, cover: &Cover, square: Rect) {
    let image = &cover.picture.image;
    let size = [image.width as usize, image.height as usize];
    if size[0].max(size[1]) > painter.ctx().input(|i| i.max_texture_side) {
        return;
    }
    let is_known = |k: &(Arc<Picture>, TextureHandle)| Arc::ptr_eq(&k.0, &cover.picture);
    if !known.as_ref().is_some_and(is_known) {
        let pixels = ColorImage::from_rgba_unmultiplied(size, &image.rgba);
        *known = Some((cover.picture.clone(), painter.ctx().load_texture("uv picture", pixels, OPTIONS)));
    }
    if let Some((_, texture)) = known {
        let all = Rect::from_min_max(pos2(0.0, 0.0), pos2(cover.repeat, cover.repeat));
        painter.image(texture.id(), square, all, Color32::WHITE);
    }
}

/// Green where the surface keeps its form, red where it had to be stretched to double.
fn heat(theme: &Theme, stretch: f32) -> Color32 {
    let t = (stretch - 1.0).clamp(0.0, 1.0);
    let mix = |a: u8, b: u8| lerp(f32::from(a)..=f32::from(b), t) as u8;
    let (from, to) = (theme.good, theme.danger);
    Color32::from_rgb(mix(from.r(), to.r()), mix(from.g(), to.g()), mix(from.b(), to.b()))
}

fn draw(mesh: &Mesh, uvs: &Uvs, square: Rect, theme: &Theme, has_picture: bool) -> Vec<Shape> {
    let place = |uv: Vec2| square.min + vec2(uv.x, uv.y) * square.size();
    let mut surface = epaint::Mesh::default();
    for (f, face) in mesh.faces.iter().enumerate() {
        let color = heat(theme, uvs.stretch[f]).gamma_multiply(if has_picture { 0.35 } else { 0.7 });
        for v in triangulate(mesh, &face.verts).into_iter().flatten() {
            surface.indices.push(surface.vertices.len() as u32);
            surface.colored_vertex(place(uvs.at(mesh, f, v)), color);
        }
    }
    let (borders, inner) = lines(mesh, uvs);
    let mut out = vec![Shape::mesh(surface)];
    for (edges, width, strength) in [(inner, 1.0, 0.25), (borders, 1.5, 0.9)] {
        if edges.len() <= MAX_LINES {
            let stroke = Stroke::new(width, theme.text.gamma_multiply(strength));
            out.extend(edges.into_iter().map(|e| Shape::line_segment(e.map(place), stroke)));
        }
    }
    out
}

type Lines = Vec<[Vec2; 2]>;

/// Edges around the pieces, and those between two faces of one piece.
fn lines(mesh: &Mesh, uvs: &Uvs) -> (Lines, Lines) {
    let mut edges: HashMap<(u32, u32), [Vec2; 2]> = HashMap::new();
    for (f, face) in mesh.faces.iter().enumerate() {
        let corners = uvs.of(f);
        for (i, edge) in face.edges().enumerate() {
            edges.insert(edge, [corners[i], corners[(i + 1) % corners.len()]]);
        }
    }
    let (mut borders, mut inner) = (Vec::new(), Vec::new());
    for (&(a, b), &[start, end]) in &edges {
        let touches = |[from, to]: &[Vec2; 2]| from.distance(end).max(to.distance(start)) < 1e-4;
        if !edges.get(&(b, a)).is_some_and(touches) {
            borders.push([start, end]);
        } else if a < b {
            inner.push([start, end]);
        }
    }
    (borders, inner)
}
