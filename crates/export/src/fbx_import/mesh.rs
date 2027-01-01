//! Surfaces with faces of any number of corners.

use super::place::own_place;
use super::record::Record;
use super::scene::Object;
use super::{Reader, Result, damaged};
use crate::glb_import::format::{MeshPart, Primitive};
use crate::glb_import::names::short;
use crate::glb_import::notes;
use crate::obj_import::MAX_FACES;
use glam::{DMat3, DMat4, DVec3};
use std::collections::{BTreeMap, HashMap};

/// Bones that are kept for a point before the strongest are chosen.
const MOST_BONES: usize = 8;

/// Bones of every point of a surface with their shares.
pub type Shares = Vec<Vec<(u32, f32)>>;

/// Surface, materials and place of its points as bits.
type Key = (i64, Vec<i64>, [u64; 16]);

/// What was made of surfaces before: numbers of the mesh and the skin.
#[derive(Default)]
pub struct Shapes(HashMap<Key, Option<(usize, Option<usize>)>>);

/// Values that belong to the corners, points or faces of a surface.
#[derive(Clone, Copy)]
struct Layer<'a, const N: usize> {
    values: &'a [f64],
    /// Numbers of the values, when they are not simply in a row.
    indices: Option<&'a [i64]>,
    owner: &'a str,
}

/// A corner of a surface: its number, point and face.
#[derive(Clone, Copy)]
struct Corner {
    index: usize,
    point: usize,
    face: usize,
}

impl<'a, const N: usize> Layer<'a, N> {
    fn new(layer: &'a Record, [values, indices]: [&str; 2]) -> Self {
        let is_direct = layer.text_of("ReferenceInformationType") == "Direct";
        // Some files only say that there are numbers.
        let indices = Some(layer.wholes(indices)).filter(|all| !is_direct && !all.is_empty());
        Self { values: layer.reals(values), indices, owner: layer.text_of("MappingInformationType") }
    }

    fn at(&self, corner: Corner) -> Option<[f64; N]> {
        let i = owner(self.owner, corner)?;
        let i = self.indices.map_or(Some(i), |all| usize::try_from(*all.get(i)?).ok())?;
        self.values.get(i.checked_mul(N)?..)?.first_chunk().copied()
    }
}

fn owner(kind: &str, corner: Corner) -> Option<usize> {
    match kind {
        "ByPolygonVertex" => Some(corner.index),
        "ByVertice" | "ByVertex" => Some(corner.point),
        "ByPolygon" => Some(corner.face),
        "AllSame" => Some(0),
        _ => None,
    }
}

/// The faces of one material.
#[derive(Default)]
struct Group {
    points: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    layout: Vec<[f32; 2]>,
    /// Number of each corner's point in the file.
    sources: Vec<usize>,
    sides: Vec<u32>,
    /// Whether any corner has a place on the picture.
    has_layout: bool,
}

impl Reader<'_> {
    /// Gives a node its surface.
    pub(super) fn shape(&mut self, node: usize) -> Result {
        let (scene, model) = (self.scene, &self.models[node]);
        let object = model.object;
        let mut all = scene.below(object.id, "Geometry").peekable();
        if all.peek().is_none() {
            return Ok(());
        }
        let Some(geometry) = all.find(|g| g.detail == "Mesh") else {
            self.notes.add(notes::LINES);
            return Ok(());
        };
        let is_off = |setting: &str| object.number(setting).is_some_and(|n| n == 0.0);
        if is_off("Visibility") || is_off("Show") {
            self.notes.add(notes::HIDDEN);
            return Ok(());
        }
        let place = DMat4::from_scale(DVec3::splat(model.inside)) * own_place(&object);
        let materials: Vec<i64> = scene.below(object.id, "Material").map(|m| m.id).collect();
        let key = (geometry.id, materials, place.to_cols_array().map(f64::to_bits));
        let made = match self.shapes.0.get(&key) {
            Some(&known) => known,
            None => {
                let made = self.surface(node, geometry, &key.1, place)?;
                self.shapes.0.insert(key, made);
                made
            }
        };
        if let Some((mesh, skin)) = made {
            let node = &mut self.parts.gltf.nodes[node];
            (node.mesh, node.skin) = (Some(mesh), skin);
        }
        Ok(())
    }

    fn surface(
        &mut self,
        node: usize,
        geometry: Object,
        materials: &[i64],
        place: DMat4,
    ) -> Result<Option<(usize, Option<usize>)>> {
        let record = geometry.record;
        self.count(record.wholes("PolygonVertexIndex").len() + record.reals("Vertices").len() / 3)?;
        self.faces += record.wholes("PolygonVertexIndex").split_inclusive(|v| *v < 0).filter(|f| f.len() > 2).count();
        if self.faces > MAX_FACES {
            return Err(format!("the model has more than {MAX_FACES} faces"));
        }
        let points: Vec<DVec3> = record.reals("Vertices").as_chunks::<3>().0.iter().map(|&p| p.into()).collect();
        let corners = record.wholes("PolygonVertexIndex");
        if points.is_empty() || corners.is_empty() {
            return Ok(None);
        }
        self.notes.add_if(record.child("LayerElementColor").is_some(), notes::VERTEX_COLORS);
        let normals = record.child("LayerElementNormal").map(|l| Layer::<3>::new(l, ["Normals", "NormalsIndex"]));
        let layouts: Vec<(&str, Layer<2>)> =
            record.all("LayerElementUV").map(|l| (l.text_of("Name"), Layer::new(l, ["UV", "UVIndex"]))).collect();
        let slots = record.child("LayerElementMaterial");
        let slots = slots.map(|l| (l.wholes("Materials"), l.text_of("MappingInformationType")));
        // Every material with the layout that its picture needs.
        let mut looks = Vec::new();
        for &id in materials {
            let (index, wanted) = self.material(self.scene.objects[&id])?;
            looks.push((index, layouts.iter().find(|l| l.0 == wanted).or(layouts.first()).map(|l| l.1)));
        }
        let plain = (None, layouts.first().map(|l| l.1));

        let turn = DMat3::from_mat4(place).inverse().transpose();
        let is_mirrored = place.determinant() < 0.0;
        let mut groups: BTreeMap<usize, Group> = BTreeMap::new();
        let (mut start, mut face) = (0, 0);
        for end in 0..corners.len() {
            if corners[end] >= 0 {
                continue;
            }
            let mut own = Vec::with_capacity(end + 1 - start);
            for (index, &number) in (start..).zip(&corners[start..=end]) {
                // The last corner of a face is told by its sign.
                let point = usize::try_from(if number < 0 { !number } else { number }).ok();
                let point = point.filter(|&p| p < points.len());
                own.push(Corner {
                    index,
                    point: point.ok_or_else(|| damaged("a face uses a point that does not exist"))?,
                    face,
                });
            }
            if is_mirrored {
                own.reverse();
            }
            let slot = slots.and_then(|(all, kind)| usize::try_from(*all.get(owner(kind, own[0])?)?).ok());
            (start, face) = (end + 1, face + 1);
            if own.len() < 3 {
                self.notes.add(notes::LINES);
                continue;
            }
            let slot = slot.unwrap_or(0).min(looks.len());
            let layout = looks.get(slot).map_or(plain.1, |l| l.1);
            let group = groups.entry(slot).or_default();
            group.sides.push(own.len() as u32);
            for corner in own {
                group.points.push(place.transform_point3(points[corner.point]).as_vec3().to_array());
                group.sources.push(corner.point);
                if let Some(normal) = normals.and_then(|n| n.at(corner)) {
                    group.normals.push((turn * DVec3::from(normal)).normalize_or_zero().as_vec3().to_array());
                }
                // Some corners can be without a place. Pictures begin at the top here.
                let place = layout.and_then(|l| l.at(corner));
                group.has_layout |= place.is_some();
                group.layout.push(place.map_or([0.0; 2], |[x, y]| [x as f32, (1.0 - y) as f32]));
            }
        }
        let skin = self.skin(node, geometry, points.len())?;
        let mut mesh = MeshPart { name: short(geometry.name()).to_owned(), ..Default::default() };
        let mut corners = Vec::new();
        for (slot, group) in groups {
            corners.push(group.sources.clone());
            let material = looks.get(slot).map_or(plain.0, |l| Some(l.0));
            mesh.primitives.push(self.primitive(group, material, skin.as_ref().map(|s| &s.1)));
        }
        self.forms(geometry.id, points.len(), &corners, DMat3::from_mat4(place), &mut mesh);
        if let Some((skin, _)) = skin.as_ref().filter(|_| !mesh.weights.is_empty()) {
            self.channels.skins.push(*skin);
        }
        self.parts.gltf.meshes.push(mesh);
        Ok(Some((self.parts.gltf.meshes.len() - 1, skin.map(|s| s.0))))
    }

    fn primitive(&mut self, group: Group, material: Option<usize>, shares: Option<&Shares>) -> Primitive {
        let Group { points, normals, layout, sources, sides, has_layout } = group;
        let count = points.len();
        let mut attributes = BTreeMap::from([("POSITION".to_owned(), self.parts.reals(points))]);
        // Lists with holes are of no use.
        if normals.len() == count {
            attributes.insert("NORMAL".into(), self.parts.reals(normals));
        }
        if has_layout {
            attributes.insert("TEXCOORD_0".into(), self.parts.reals(layout));
        }
        if let Some(shares) = shares {
            let most = sources.iter().map(|&p| shares[p].len()).max().unwrap_or(0).clamp(1, MOST_BONES);
            for set in 0..most.div_ceil(4) {
                let one = |&point: &usize| -> [(u32, f32); 4] {
                    std::array::from_fn(|i| shares[point].get(set * 4 + i).copied().unwrap_or_default())
                };
                let four: Vec<_> = sources.iter().map(one).collect();
                let bones = self.parts.wholes(four.iter().map(|f| f.map(|s| s.0)));
                attributes.insert(format!("JOINTS_{set}"), bones);
                let shares = self.parts.reals(four.iter().map(|f| f.map(|s| s.1)));
                attributes.insert(format!("WEIGHTS_{set}"), shares);
            }
        }
        Primitive { attributes, material, sides, ..Primitive::default() }
    }
}
