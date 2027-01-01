//! Surfaces. Every triangle knows its material, and every corner its normal.

use super::material::UV_NAME;
use super::morph::{Channel, Form, collect as collect_forms, forms};
use super::node::{Node, Value};
use super::place::CENTIMETERS;
use super::{Scene, Spot};
use crate::model::{Part, Piece};
use crate::skeleton::tidy;
use crate::triangles_by_swatch;
use glam::{Mat3, Vec2, Vec3};
use polyonga_core::geometry::Mesh;
use polyonga_core::geometry::rig::Influences;
use polyonga_core::{Document, Evaluated};
use std::collections::HashMap;

#[derive(Default)]
struct Surface {
    points: Vec<Vec3>,
    triangles: Vec<[u32; 3]>,
    /// Of every corner of every triangle, or of none.
    normals: Vec<Vec3>,
    /// Places on the picture, and which one each corner has.
    uvs: Vec<Vec2>,
    uv_of: Vec<i32>,
    has_uvs: bool,
    /// Of every triangle, by its place in `used`.
    materials: Vec<i32>,
    used: Vec<i64>,
    /// Whether each triangle belongs to a round surface.
    smooth: Vec<i32>,
    /// Bones of every point, or of none.
    bones: Vec<Influences>,
    forms: Vec<Form>,
}

/// A mesh that is in the file.
pub(super) struct Written {
    pub id: i64,
    /// Bones of its points, or none.
    pub bones: Vec<Influences>,
    /// Its shape keys.
    pub channels: Vec<Channel>,
}

/// Normal of a corner where the shape is turned.
pub(super) fn normal_of(mesh: &Evaluated, turn: Option<Mat3>, face: usize, vertex: u32) -> Vec3 {
    let normal = mesh.normal(face, vertex);
    turn.map_or(normal, |turn| (turn * normal).normalize_or_zero())
}

impl Scene {
    /// Gives an object one mesh of several shapes.
    pub(super) fn mesh(&mut self, doc: &Document, name: &str, spot: Spot, pieces: &[Piece]) -> Result<Written, String> {
        let mut surface = Surface { forms: forms(pieces), ..Surface::default() };
        for piece in pieces {
            self.collect(doc, piece, &mut surface)?;
        }
        let (bones, forms) = (std::mem::take(&mut surface.bones), std::mem::take(&mut surface.forms));
        let id = self.geometry(name, spot, surface);
        Ok(Written { id, bones, channels: self.forms(name, id, forms) })
    }

    /// Adds the triangles of a shape.
    fn collect(&mut self, doc: &Document, piece: &Piece, to: &mut Surface) -> Result<(), String> {
        let Part { mesh: evaluated, cover, hold, .. } = piece.part;
        let repeat = cover.as_ref().map_or(1.0, |c| c.repeat);
        let normal_turn = piece.place.map(|p| Mat3::from_mat4(p).inverse().transpose());
        let is_mirrored = piece.place.is_some_and(|p| p.determinant() < 0.0);
        to.has_uvs |= evaluated.uvs.is_some();
        let mut points: HashMap<u32, u32> = HashMap::new();
        let mut uvs: HashMap<[u32; 3], i32> = HashMap::new();
        for (swatch, triangles) in triangles_by_swatch(evaluated).into_iter().filter(|t| !t.1.is_empty()) {
            let id = self.material(swatch, doc.palette.get(swatch), cover.as_ref())?;
            let material = to.used.iter().position(|&m| m == id).unwrap_or_else(|| {
                to.used.push(id);
                to.used.len() - 1
            });
            for (face, [a, b, c]) in triangles {
                let corners = if is_mirrored { [a, c, b] } else { [a, b, c] };
                to.triangles.push(corners.map(|v| {
                    *points.entry(v).or_insert_with(|| {
                        let position = evaluated.mesh.positions[v as usize];
                        to.points.push(piece.place.map_or(position, |p| p.transform_point3(position)));
                        to.bones.extend(hold.as_ref().map(|h| tidy(&h.weights.0[v as usize])));
                        to.points.len() as u32 - 1
                    })
                }));
                for v in corners {
                    let normal = normal_of(evaluated, normal_turn, face, v);
                    to.normals.push(if normal == Vec3::ZERO { Vec3::Y } else { normal });
                    let uv = evaluated.uvs.as_ref().map_or(Vec2::ZERO, |u| u.at(&evaluated.mesh, face, v) * repeat);
                    to.uv_of.push(*uvs.entry([v, uv.x.to_bits(), uv.y.to_bits()]).or_insert_with(|| {
                        // Pictures begin at the bottom here.
                        to.uvs.push(Vec2::new(uv.x, 1.0 - uv.y));
                        to.uvs.len() as i32 - 1
                    }));
                }
                to.materials.push(material as i32);
                to.smooth.push(i32::from(evaluated.normals.is_some()));
            }
        }
        collect_forms(piece, normal_turn, &points, &mut to.forms);
        Ok(())
    }

    /// A shape that nobody sees.
    pub(super) fn body(&mut self, name: &str, spot: Spot, mesh: &Mesh) {
        let triangles: Vec<[u32; 3]> = mesh.faces.iter().map(|f| [f.verts[0], f.verts[1], f.verts[2]]).collect();
        let count = triangles.len();
        // Unity complains about every surface without them.
        let normal = |corners: &[u32; 3]| {
            let [a, b, c] = corners.map(|v| mesh.positions[v as usize]);
            let normal = (b - a).cross(c - a).normalize_or_zero();
            [if normal == Vec3::ZERO { Vec3::Y } else { normal }; 3]
        };
        let surface = Surface {
            normals: triangles.iter().flat_map(normal).collect(),
            points: mesh.positions.clone(),
            triangles,
            materials: vec![0; count],
            smooth: vec![0; count],
            used: vec![self.hidden_material()],
            ..Surface::default()
        };
        self.geometry(name, spot, surface);
    }

    fn geometry(&mut self, name: &str, spot: Spot, surface: Surface) -> i64 {
        let Surface { points, triangles, normals, uvs, uv_of, has_uvs, materials, used, smooth, .. } = surface;
        let many = |all: &[Vec3], by: f64| -> Vec<f64> {
            all.iter().flat_map(|v| v.to_array().map(|n| f64::from(n) * by)).collect()
        };
        // The last corner of a face is told by its sign.
        let corners: Vec<i32> = triangles.iter().flat_map(|&[a, b, c]| [a as i32, b as i32, !(c as i32)]).collect();
        let mut layers = Vec::new();
        if !normals.is_empty() {
            let values = [("Normals", many(&normals, 1.0).into())];
            layers.push(layer("LayerElementNormal", 101, "", ["ByPolygonVertex", "Direct"], values));
        }
        if has_uvs {
            let places: Vec<f64> = uvs.iter().flat_map(|v| v.to_array().map(f64::from)).collect();
            let values = [("UV", places.into()), ("UVIndex", uv_of.into())];
            layers.push(layer("LayerElementUV", 101, UV_NAME, ["ByPolygonVertex", "IndexToDirect"], values));
        }
        let values = [("Smoothing", smooth.into())];
        layers.push(layer("LayerElementSmoothing", 102, "", ["ByPolygon", "Direct"], values));
        let values = [("Materials", materials.into())];
        layers.push(layer("LayerElementMaterial", 101, "", ["ByPolygon", "IndexToDirect"], values));
        let all = layers
            .iter()
            .map(|l| Node::new("LayerElement").with([Node::of("Type", l.name), Node::of("TypedIndex", 0)]));
        let all = Node::of("Layer", 0).with([Node::of("Version", 100)]).with(all.collect::<Vec<_>>());
        let id = self.add(|id| {
            Node::object("Geometry", id, name, "Geometry", "Mesh")
                .with([
                    Node::of("GeometryVersion", 124),
                    Node::of("Vertices", many(&points, CENTIMETERS)),
                    Node::of("PolygonVertexIndex", corners),
                ])
                .with(layers)
                .with([all])
        });
        self.link(id, spot.id);
        for material in used {
            self.link(material, spot.id);
        }
        id
    }
}

/// Values of a surface, and what each of them belongs to.
fn layer<const N: usize>(
    kind: &'static str,
    version: i32,
    name: &str,
    [mapping, reference]: [&str; 2],
    values: [(&'static str, Value); N],
) -> Node {
    Node::of(kind, 0)
        .with([
            Node::of("Version", version),
            Node::of("Name", name),
            Node::of("MappingInformationType", mapping),
            Node::of("ReferenceInformationType", reference),
        ])
        .with(values.map(|(name, value)| Node::of(name, value)))
}
