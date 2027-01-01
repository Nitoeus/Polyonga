//! Shape keys: other forms of a surface, which these files call blend shapes. Every one is a
//! channel with a value in percent, and a shape that says how far the points move.

use super::Scene;
use super::mesh::normal_of;
use super::node::Node;
use super::place::CENTIMETERS;
use super::setting::number;
use crate::curve::{Curve, needed};
use crate::keys::Joined;
use crate::model::Piece;
use crate::skeleton::Skeleton;
use glam::{Mat3, Vec3};
use polyonga_core::Clip;
use std::collections::{BTreeMap, HashMap};

/// The value of the whole form.
const WHOLE: f64 = 100.0;
/// How far a value may be off, where 1 is the whole form.
const VALUE_ERROR: f32 = 1e-3;
/// Changes of normals that nobody sees.
const SMALLEST_BEND: f32 = 1e-4;

/// What a shape key does to the points of a surface.
pub(super) struct Form {
    key: Joined,
    /// Ways of the points that move, and how their normals change.
    moves: BTreeMap<u32, [Vec3; 2]>,
}

/// A shape key in the file, which clips can move.
pub(super) struct Channel {
    pub id: i64,
    key: Joined,
}

/// The shape keys of a surface, which do not move any points yet.
pub(super) fn forms(pieces: &[Piece]) -> Vec<Form> {
    Joined::of(pieces).into_iter().map(|key| Form { key, moves: BTreeMap::new() }).collect()
}

/// Adds the movements of a shape to the shape keys of the surface. `points` tells where the points of the shape are in the surface.
pub(super) fn collect(piece: &Piece, normal_turn: Option<Mat3>, points: &HashMap<u32, u32>, to: &mut [Form]) {
    for form in to {
        let Some(key) = piece.part.keys.iter().find(|k| form.key.has(k)) else { continue };
        if key.moves.iter().all(|m| *m == Vec3::ZERO) {
            continue;
        }
        let bends = bends(piece, &key.whole, normal_turn);
        for (&from, &point) in points {
            let way = key.moves.get(from as usize).copied().unwrap_or_default();
            let way = piece.place.map_or(way, |p| p.transform_vector3(way));
            let bend = bends[from as usize];
            if way != Vec3::ZERO || bend != Vec3::ZERO {
                form.moves.insert(point, [way, bend]);
            }
        }
    }
}

/// How the normal of every point changes. Files have one for each point here, so points at
/// edges get the middle of what their corners do.
fn bends(piece: &Piece, whole: &polyonga_core::Evaluated, normal_turn: Option<Mat3>) -> Vec<Vec3> {
    let rest = &piece.part.mesh;
    let mut sums = vec![(Vec3::ZERO, 0.0); rest.mesh.positions.len()];
    for (i, face) in rest.mesh.faces.iter().enumerate() {
        for &v in &face.verts {
            let bend = normal_of(whole, normal_turn, i, v) - normal_of(rest, normal_turn, i, v);
            let (sum, count) = &mut sums[v as usize];
            (*sum, *count) = (*sum + bend, *count + 1.0);
        }
    }
    let middle = |(sum, count): (Vec3, f32)| sum / count.max(1.0);
    sums.into_iter().map(middle).map(|b| if b.length() > SMALLEST_BEND { b } else { Vec3::ZERO }).collect()
}

impl Scene {
    /// Gives a surface its shape keys.
    pub(super) fn forms(&mut self, name: &str, mesh: i64, forms: Vec<Form>) -> Vec<Channel> {
        if forms.is_empty() {
            return Vec::new();
        }
        // Unreal cuts this name off from those of keys that begin with it.
        let mut title = format!("{name}_keys");
        while forms.iter().any(|f| f.key.name.to_lowercase().starts_with(&title.to_lowercase())) {
            title.push('_');
        }
        let all = self
            .add(|id| Node::object("Deformer", id, &title, "Deformer", "BlendShape").with([Node::of("Version", 100)]));
        self.link(all, mesh);
        forms.into_iter().map(|form| self.form(all, form)).collect()
    }

    fn form(&mut self, all: i64, form: Form) -> Channel {
        let Form { key, mut moves } = form;
        let name = &key.name;
        if moves.is_empty() {
            // Some programs refuse a shape without points.
            moves.insert(0, [Vec3::ZERO; 2]);
        }
        let list = |which: usize, by: f64| -> Vec<f64> {
            moves.values().flat_map(|m| m[which].to_array().map(|n| f64::from(n) * by)).collect()
        };
        let shape = self.add(|id| {
            Node::object("Geometry", id, name, "Geometry", "Shape").with([
                Node::of("Version", 100),
                Node::of("Indexes", moves.keys().map(|&point| point as i32).collect::<Vec<_>>()),
                Node::of("Vertices", list(0, CENTIMETERS)),
                Node::of("Normals", list(1, 1.0)),
            ])
        });
        let percent = f64::from(key.value) * WHOLE;
        // Some programs read the value from the settings, and others from next to them.
        let id = self.add(|id| {
            Node::object("Deformer", id, name, "SubDeformer", "BlendShapeChannel")
                .with([
                    Node::of("Version", 100),
                    Node::of("DeformPercent", percent),
                    Node::of("FullWeights", vec![WHOLE]),
                ])
                .settings([number("DeformPercent", percent as f32)])
        });
        self.link(id, all);
        self.link(shape, id);
        Channel { id, key }
    }

    /// Moves the shape keys in a clip. Every clip sets all of them that move in any clip.
    pub(super) fn form_curves(&mut self, skeleton: &Skeleton, clip: &Clip, layer: i64, channels: &[Channel]) {
        for channel in channels.iter().filter(|c| skeleton.rig.find_shape(&c.key.own).is_some()) {
            let keys = percents(skeleton, clip, channel);
            let target = ["DeformPercent"; 2];
            self.curves(clip, layer, channel.id, target, ["d|DeformPercent"], &keys);
        }
    }
}

/// Values of a shape key in a clip. Without keys in this one it has its own value.
fn percents(skeleton: &Skeleton, clip: &Clip, channel: &Channel) -> Curve<[f64; 1]> {
    let percent = |value: f32| [f64::from(value) * WHOLE];
    let shape = skeleton.rig.find_shape(&channel.key.own).filter(|s| clip.shape_track(s.id).is_some());
    let Some(shape) = shape else { return [0, clip.length].map(|f| (f as f32, percent(channel.key.value))).to_vec() };
    // Their tracks are like those of bones, which turn around in mirrored models.
    let values = skeleton.measure(clip, shape.id).1;
    let values: Curve<f32> = values.into_iter().map(|(frame, v)| (frame, skeleton.direction(v, false).x)).collect();
    let error = |[a, b]: [f32; 2], part: f32, wanted: f32| (a + (b - a) * part - wanted).abs() / VALUE_ERROR;
    needed(&values, error).into_iter().map(|k| (values[k].0, percent(values[k].1))).collect()
}
