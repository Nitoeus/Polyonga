use super::text_params;
use crate::actions::Action;
use crate::draw2d::Draw2d;
use crate::editor::Editor;
use crate::i18n::I18n;
use crate::icons::Icon;
use crate::widgets::{number, slider, small_icon_button, vector, wide_button};
use eframe::egui::Ui;
use glam::Vec3;
use polyonga_core::ObjectId;
use polyonga_core::geometry::Shape;

struct Fields<'a> {
    ui: &'a mut Ui,
    i18n: I18n,
}

impl Fields<'_> {
    fn length(&mut self, name: &str, value: &mut f32) {
        number(self.ui, self.i18n.sub("param", name), value, 0.01, 0.001..=1000.0);
    }

    /// A value that may also be zero.
    fn free(&mut self, name: &str, value: &mut f32, max: f32) {
        let label = self.i18n.sub("param", name);
        if max <= 100.0 {
            slider(self.ui, label, value, 0.0..=max);
        } else {
            number(self.ui, label, value, 0.01, 0.0..=max);
        }
    }

    fn count(&mut self, name: &str, value: &mut u32, min: u32, max: u32) {
        let label = self.i18n.sub("param", name);
        if max <= 64 {
            slider(self.ui, label, value, min..=max);
        } else {
            number(self.ui, label, value, 0.08, min..=max);
        }
    }

    fn size(&mut self, value: &mut Vec3) {
        vector(self.ui, self.i18n.t("param.size"), value, 0.01, 0.001..=1000.0);
    }
}

pub fn show(ui: &mut Ui, ed: &mut Editor, id: ObjectId, shape: &mut Shape) {
    let i18n = ed.i18n();
    if let Some(draw) = Draw2d::edit(id, shape)
        && wide_button(ui, i18n.t("draw.edit")).clicked()
    {
        ed.act(Action::Draw(Box::new(draw)));
    }
    let mut f = Fields { ui, i18n };
    match shape {
        Shape::Box(s) => f.size(&mut s.size),
        Shape::RoundedBox(s) => {
            f.size(&mut s.size);
            let widest = s.size.min_element() / 2.0;
            f.free("radius", &mut s.radius, widest);
            f.count("rounds", &mut s.rounds, 1, 8);
        }
        Shape::Cylinder(s) => {
            f.length("radius", &mut s.radius);
            f.free("top_radius", &mut s.top_radius, 1000.0);
            f.length("height", &mut s.height);
            f.count("sides", &mut s.sides, 3, 64);
        }
        Shape::Tube(s) => {
            f.length("radius", &mut s.radius);
            f.length("thickness", &mut s.thickness);
            f.length("height", &mut s.height);
            f.count("sides", &mut s.sides, 3, 64);
        }
        Shape::Sphere(s) => {
            f.length("radius", &mut s.radius);
            f.count("segments", &mut s.segments, 3, 64);
            f.count("rings", &mut s.rings, 2, 32);
            slider(f.ui, i18n.t("param.coverage"), &mut s.coverage, 0.1..=1.0);
        }
        Shape::Icosphere(s) => {
            f.length("radius", &mut s.radius);
            f.count("detail", &mut s.detail, 0, 4);
        }
        Shape::Capsule(s) => {
            f.length("radius", &mut s.radius);
            f.length("height", &mut s.height);
            f.count("segments", &mut s.segments, 3, 64);
            f.count("rings", &mut s.rings, 1, 16);
        }
        Shape::Torus(s) => {
            f.length("radius", &mut s.radius);
            f.length("tube", &mut s.tube);
            f.count("segments", &mut s.segments, 3, 64);
            f.count("sides", &mut s.sides, 3, 32);
            slider(f.ui, i18n.t("param.arc"), &mut s.arc, 5.0..=360.0);
        }
        Shape::Wedge(s) => f.size(&mut s.size),
        Shape::Roof(s) => {
            f.size(&mut s.size);
            f.free("ridge", &mut s.ridge, 1.0);
        }
        Shape::Stairs(s) => {
            f.size(&mut s.size);
            f.count("steps", &mut s.steps, 1, 64);
        }
        Shape::Arch(s) => {
            f.size(&mut s.size);
            f.length("thickness", &mut s.thickness);
            f.count("segments", &mut s.segments, 2, 32);
        }
        Shape::Rock(s) => {
            f.length("radius", &mut s.radius);
            f.count("detail", &mut s.detail, 0, 3);
            f.free("roughness", &mut s.roughness, 0.9);
            f.count("seed", &mut s.seed, 0, 9999);
        }
        Shape::Gear(s) => {
            f.length("radius", &mut s.radius);
            f.length("height", &mut s.height);
            f.count("teeth", &mut s.teeth, 3, 64);
            f.length("depth", &mut s.depth);
            f.free("hole", &mut s.hole, 1000.0);
        }
        Shape::Extrude(s) => {
            f.length("depth", &mut s.depth);
            f.free("taper", &mut s.taper, 4.0);
        }
        Shape::Lathe(s) => f.count("segments", &mut s.segments, 3, 64),
        Shape::Pipe(s) => {
            f.length("radius", &mut s.radius);
            f.free("end_radius", &mut s.end_radius, 1000.0);
            f.count("sides", &mut s.sides, 3, 32);
            path(ui, ed, &mut s.points);
        }
        Shape::Text(s) => text_params::show(ui, ed, id, s),
        Shape::Mesh(_) => {}
    }
}

fn path(ui: &mut Ui, ed: &Editor, points: &mut Vec<Vec3>) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let mut remove = None;
    for (i, point) in points.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            let label = format!("{} {}", i18n.t("param.point"), i + 1);
            vector(ui, &label, point, 0.01, -1000.0..=1000.0);
        });
    }
    ui.horizontal(|ui| {
        if small_icon_button(ui, &theme, Icon::Plus, i18n.t("param.add_point")).clicked() {
            // Continues in the direction of the last piece.
            let next = match points[..] {
                [.., a, b] => b + (b - a),
                [a] => a + Vec3::Y * 0.5,
                [] => Vec3::ZERO,
            };
            points.push(next);
        }
        if points.len() > 2 && small_icon_button(ui, &theme, Icon::Trash, i18n.t("param.remove_point")).clicked() {
            remove = Some(points.len() - 1);
        }
    });
    if let Some(i) = remove {
        points.remove(i);
    }
}
