//! Shapes of a file as meshes of the project.

use super::Reader;
use super::file::{File, Result, damaged};
use super::format::Primitive;
use super::material::Look;
use super::morph::{Form, Ways, drop_idle};
use super::polygon::{Cutter, MOST_SIDES};
use super::{notes, quads};
use crate::obj_import::MAX_FACES;
use glam::{Mat4, Vec2, Vec3};
use polyonga_core::geometry::rig::{Influences, MAX_BONES};
use polyonga_core::geometry::{Mesh, Shape, shading};
use polyonga_core::{Document, ImageId, Object, ObjectId, Transform};
use std::collections::HashMap;

/// Place and joints of a point as bits, and what shape keys do to it.
type Point = ([u32; 3], [(u16, u32); MAX_BONES], u64);

/// A part of a shape with one picture, in triangles.
#[derive(Clone, Default)]
pub struct Piece {
    mesh: Mesh,
    colors: Vec<u16>,
    picture: Option<ImageId>,
    /// Place on the picture for every corner.
    layout: Vec<Vec2>,
    normals: Vec<Vec3>,
    /// Joints of the skin for every point.
    pub bones: Vec<Influences>,
    /// Shape keys of the file that change this part.
    pub forms: Vec<Form>,
    known: HashMap<Point, u32>,
}

impl Piece {
    pub fn transform(&mut self, by: Mat4) {
        self.mesh.transform(by);
        let moves = self.forms.iter_mut().flat_map(|f| &mut f.moves);
        moves.for_each(|m| *m = by.transform_vector3(*m));
        if by.determinant() < 0.0 {
            // Mirrored faces turn around, and their corners with them.
            let mut start = 0;
            for face in &self.mesh.faces {
                let corners = start..start + face.verts.len();
                self.layout[corners.clone()].reverse();
                self.normals[corners.clone()].reverse();
                start = corners.end;
            }
        }
    }

    pub fn add_to(
        mut self,
        doc: &mut Document,
        name: &str,
        parent: Option<ObjectId>,
        transform: Transform,
    ) -> Result<ObjectId> {
        if self.mesh.faces.iter().all(|f| f.verts.len() == 3) {
            quads::join(&mut self.mesh, &mut self.layout, &mut self.normals, &self.forms);
        }
        let smooth = shading::adopt(&mut self.mesh, &self.normals);
        let mut object = Object::new(name, Some(Shape::Mesh(self.mesh.into())));
        (object.parent, object.transform, object.colors, object.smooth) = (parent, transform, self.colors, smooth);
        let id = doc.add(object)?;
        // Many programs write a layout where everything lies on one spot.
        let is_used = self.layout.iter().any(|c| c.distance_squared(self.layout[0]) > 1e-10);
        if is_used || self.picture.is_some() {
            doc.set_layout(id, self.layout, self.picture)?;
        }
        for form in self.forms {
            let name = doc.insert_morph(id, &form.name, form.moves)?;
            doc.set_morph(id, &name, form.value)?;
        }
        Ok(id)
    }

    fn point(&mut self, position: Vec3, bones: Influences, ways: &Ways, v: u32) -> u32 {
        // Files repeat points where colors, normals or pictures change.
        let place = (position + Vec3::ZERO).to_array().map(f32::to_bits);
        let key = (place, bones.map(|(b, share)| (b, share.to_bits())), ways.mark(v));
        *self.known.entry(key).or_insert_with(|| {
            self.bones.push(bones);
            ways.add_to(&mut self.forms, v);
            self.mesh.push_vertex(position)
        })
    }
}

impl Reader<'_> {
    /// The parts of a shape, one for each picture. Invisible ones are left out.
    pub fn pieces(&mut self, index: usize) -> Result<Vec<Piece>> {
        if let Some((faces, known)) = self.meshes.get(&index) {
            let (faces, mut known) = (*faces, known.clone());
            self.count_faces(faces)?;
            self.count_again(&mut known);
            return Ok(known);
        }
        let file = self.file;
        let before = self.faces;
        let mesh = file.parts.meshes.get(index).ok_or_else(|| damaged("a shape is missing"))?;
        let mut pieces: Vec<Piece> = Vec::new();
        let forms = self.forms(mesh);
        for primitive in &mesh.primitives {
            let look = self.materials.look(file, &mut self.doc, &mut self.notes, primitive.material)?;
            if look.is_hidden {
                self.notes.add(notes::HIDDEN);
                continue;
            }
            let mode = primitive.mode.unwrap_or(4);
            if !(4..=6).contains(&mode) {
                self.notes.add(notes::LINES);
                continue;
            }
            self.notes.add_if(primitive.attributes.contains_key("COLOR_0"), notes::VERTEX_COLORS);
            let position = primitive.attributes.get("POSITION").ok_or_else(|| damaged("a shape has no points"))?;
            let count = file.count(primitive.indices.unwrap_or(*position))?;
            self.count_faces(match (primitive.sides.len(), mode) {
                (0, 4) => count / 3,
                (0, _) => count.saturating_sub(2),
                // Large ones become triangles.
                _ => primitive.sides.iter().map(|&s| s as usize).map(|s| if s > MOST_SIDES { s - 2 } else { 1 }).sum(),
            })?;
            let i = pieces.iter().position(|p| p.picture == look.picture).unwrap_or_else(|| {
                pieces.push(Piece { picture: look.picture, forms: forms.clone(), ..Piece::default() });
                pieces.len() - 1
            });
            let more = fill(&mut pieces[i], file, primitive, &look, mode, &mut self.cutter)?;
            self.count_faces(more)?;
            self.notes.add_if(self.cutter.is_rough, notes::CORNERS);
        }
        pieces.retain(|p| !p.mesh.faces.is_empty());
        pieces.iter_mut().for_each(|p| p.known = HashMap::new());
        drop_idle(&mut pieces);
        self.meshes.insert(index, (self.faces - before, pieces.clone()));
        Ok(pieces)
    }

    fn count_faces(&mut self, more: usize) -> Result {
        self.faces = self.faces.saturating_add(more);
        if self.faces > MAX_FACES { Err(format!("the model has more than {MAX_FACES} faces")) } else { Ok(()) }
    }
}

/// Adds the faces to a piece. Returns how many more there are than were counted before, because
/// some had to be cut.
fn fill(
    piece: &mut Piece,
    file: &File,
    primitive: &Primitive,
    look: &Look,
    mode: u32,
    cutter: &mut Cutter,
) -> Result<usize> {
    let find = |name: &str| primitive.attributes.get(name).copied();
    let positions = file.vectors(find("POSITION").unwrap_or(usize::MAX))?;
    let normals = find("NORMAL").map(|i| file.vectors(i)).transpose()?;
    let layout = find(&format!("TEXCOORD_{}", look.layout));
    let layout = layout.map(|i| file.numbers(i, &[("VEC2", 2)])).transpose()?;
    let layout = layout.map(|l| l.as_chunks::<2>().0.iter().map(|&c| look.warp.transform_point2(c.into())).collect());
    let layout: Option<Vec<Vec2>> = layout;
    let bones = bones(file, primitive, positions.len())?;
    let is_short = |length: Option<usize>| length.is_some_and(|l| l < positions.len());
    if is_short(normals.as_ref().map(Vec::len)) || is_short(layout.as_ref().map(Vec::len)) {
        return Err(damaged("numbers are missing"));
    }
    let slot = piece.colors.iter().position(|&c| c == look.swatch).unwrap_or_else(|| {
        piece.colors.push(look.swatch);
        piece.colors.len() - 1
    }) as u16;
    let indices = match primitive.indices {
        Some(i) => file.indices(i, ("SCALAR", 1))?,
        None => (0..positions.len() as u32).collect(),
    };
    let ways = Ways::read(file, primitive, &indices, positions.len(), piece.forms.len())?;
    let mut add = |corners: &[u32]| -> Result {
        if corners.iter().any(|&v| v as usize >= positions.len()) {
            return Err(damaged("a face uses a point that does not exist"));
        }
        let point = |v: u32| piece.point(positions[v as usize], bones[v as usize], &ways, v);
        let verts: Vec<u32> = corners.iter().copied().map(point).collect();
        let is_twice = |i: usize| verts[..i].contains(&verts[i]);
        if (1..verts.len()).any(is_twice) {
            return Ok(());
        }
        let flat = piece.mesh.area_vector(&verts);
        piece.mesh.push_face(verts, slot);
        let corners = || corners.iter().map(|&v| v as usize);
        piece.normals.extend(corners().map(|v| normals.as_ref().map_or(flat, |n| n[v])));
        piece.layout.extend(corners().map(|v| layout.as_ref().map_or(Vec2::ZERO, |l| l[v])));
        Ok(())
    };
    if primitive.sides.is_empty() {
        triangles(&indices, mode).iter().try_for_each(|t| add(t))?;
        return Ok(0);
    }
    let mut more = 0;
    let mut rest = &indices[..];
    for &sides in &primitive.sides {
        let (corners, others) = rest.split_at_checked(sides as usize).ok_or_else(|| damaged("numbers are missing"))?;
        rest = others;
        let faces = cutter.cut(corners, &positions);
        if sides as usize <= MOST_SIDES {
            more += faces.len().saturating_sub(1);
        }
        faces.iter().try_for_each(|face| add(face))?;
    }
    Ok(more)
}

/// Corners of all triangles, however they are listed: one by one, as a strip or as a fan.
fn triangles(indices: &[u32], mode: u32) -> Vec<[u32; 3]> {
    if mode == 4 {
        return indices.as_chunks::<3>().0.to_vec();
    }
    let one = |(i, w): (usize, &[u32])| match (mode, i % 2) {
        (6, _) => [w[1], w[2], indices[0]],
        (_, 0) => [w[0], w[1], w[2]],
        _ => [w[0], w[2], w[1]],
    };
    indices.windows(3).enumerate().map(one).collect()
}

/// The strongest joints of every point.
fn bones(file: &File, primitive: &Primitive, points: usize) -> Result<Vec<Influences>> {
    let mut all: Vec<Vec<(u16, f32)>> = vec![Vec::new(); points];
    for set in 0.. {
        let find = |name: &str| primitive.attributes.get(&format!("{name}_{set}")).copied();
        let Some((joints, shares)) = find("JOINTS").zip(find("WEIGHTS")) else { break };
        let (joints, shares) = (file.indices(joints, ("VEC4", 4))?, file.numbers(shares, &[("VEC4", 4)])?);
        if joints.len() < points * 4 || shares.len() < points * 4 {
            return Err(damaged("numbers are missing"));
        }
        for (i, (&joint, &share)) in joints.iter().zip(&shares).enumerate().take(points * 4).filter(|(_, s)| *s.1 > 0.0)
        {
            let joint = u16::try_from(joint).map_err(|_| damaged("a bone is missing"))?;
            match all[i / 4].iter_mut().find(|s| s.0 == joint) {
                Some(known) => known.1 += share,
                None => all[i / 4].push((joint, share)),
            }
        }
    }
    let strongest = |mut shares: Vec<(u16, f32)>| {
        shares.sort_by(|a, b| b.1.total_cmp(&a.1));
        shares.truncate(MAX_BONES);
        let sum: f32 = shares.iter().map(|s| s.1).sum();
        let mut out = Influences::default();
        out[0].1 = 1.0;
        out.iter_mut().zip(shares).for_each(|(slot, (joint, share))| *slot = (joint, share / sum));
        out
    };
    Ok(all.into_iter().map(strongest).collect())
}
