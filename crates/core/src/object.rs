use crate::morph::Morphs;
use crate::painted::Painted;
use crate::rig::{BoneId, HandWeights, Rig};
use crate::row::Row;
use crate::texture::{Texture, Unwrap};
use glam::{EulerRot, Mat4, Quat, Vec3};
use polyonga_geometry::{BooleanOp, DIRECT_SWATCH, Modifier, Shape, SharedMesh};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ObjectId(pub u32);

/// Position, rotation in degrees (applied Z, X, Y) and scale.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Transform {
    pub position: Vec3,
    pub rotation: Vec3,
    pub scale: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Self { position: Vec3::ZERO, rotation: Vec3::ZERO, scale: Vec3::ONE }
    }
}

impl Transform {
    pub fn at(position: Vec3) -> Self {
        Self { position, ..Self::default() }
    }

    pub fn quat(&self) -> Quat {
        let [x, y, z] = self.rotation.to_array().map(f32::to_radians);
        Quat::from_euler(EulerRot::YXZ, y, x, z)
    }

    pub fn set_quat(&mut self, q: Quat) {
        let (y, x, z) = q.normalize().to_euler(EulerRot::YXZ);
        // Round away float noise so values stay readable in the inspector.
        self.rotation = Vec3::new(x, y, z).map(|a| (a.to_degrees() * 1000.0).round() / 1000.0 + 0.0);
    }

    pub fn matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.quat(), self.position)
    }

    pub fn from_matrix(matrix: Mat4) -> Self {
        let (scale, rotation, position) = matrix.to_scale_rotation_translation();
        let mut out = Self { position, rotation: Vec3::ZERO, scale };
        out.set_quat(rotation);
        out
    }

    pub fn is_usable(&self) -> bool {
        self.position.is_finite()
            && self.rotation.is_finite()
            && self.scale.is_finite()
            && self.scale.abs().min_element() > 1e-6
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum BooleanTag {
    #[default]
    #[serde(rename = "boolean")]
    Boolean,
}

/// Combines the object with one of its children.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BooleanRef {
    #[serde(rename = "type")]
    tag: BooleanTag,
    pub op: BooleanOp,
    pub operand: ObjectId,
    /// Length over which the shapes flow into each other; 0 leaves a sharp seam.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub blend: f32,
    /// Size of the faces that a soft transition makes; 0 picks one that suits the shape.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub detail: f32,
}

impl BooleanRef {
    pub fn new(op: BooleanOp, operand: ObjectId) -> Self {
        Self { tag: BooleanTag::Boolean, op, operand, blend: 0.0, detail: 0.0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ObjectModifier {
    Boolean(BooleanRef),
    Geometry(Modifier),
}

impl ObjectModifier {
    pub fn operand(&self) -> Option<ObjectId> {
        match self {
            Self::Boolean(b) => Some(b.operand),
            Self::Geometry(_) => None,
        }
    }
}

/// Parametric shape that an edited mesh was made of.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub shape: Shape,
    #[serde(default)]
    pub centered: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Object {
    pub id: ObjectId,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<ObjectId>,
    #[serde(default = "yes")]
    pub visible: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub transform: Transform,
    /// `None` for a group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<Shape>,
    /// Only for meshes that were a shape before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<Box<Source>>,
    /// Puts the origin in the middle of the shape instead of at its base.
    #[serde(default)]
    pub centered: bool,
    /// Palette index for each color slot of the shape.
    #[serde(default)]
    pub colors: Vec<u16>,
    #[serde(default)]
    pub modifiers: Vec<ObjectModifier>,
    /// Largest angle in degrees between faces that are shaded as one surface; 0 is flat.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub smooth: f32,
    /// Lays the surface flat for pictures.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unwrap: Option<Unwrap>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture: Option<Texture>,
    /// Surface that the texture was painted on, only for painted ones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub painted: Option<Arc<Painted>>,
    /// Bones that move the object and everything below it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rig: Option<Arc<Rig>>,
    /// The only bone that moves the object. Without it, every point finds its own bones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows: Option<BoneId>,
    /// How much every bone moves every point, where that was painted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weights: Option<Arc<HandWeights>>,
    /// Objects with the same number are linked copies: a change of one changes all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<u32>,
    /// Tells which objects below linked copies belong together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<u32>,
    /// The line that the copies in this group stand along.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row: Option<Arc<Row>>,
    /// Other forms of the mesh, such as a smile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub morphs: Option<Arc<Morphs>>,
}

pub(crate) fn is_zero(value: &f32) -> bool {
    *value == 0.0
}

fn yes() -> bool {
    true
}

impl Object {
    pub fn new(name: impl Into<String>, shape: Option<Shape>) -> Self {
        Self {
            id: ObjectId(0),
            name: name.into(),
            parent: None,
            visible: true,
            locked: false,
            transform: Transform::default(),
            shape,
            source: None,
            centered: false,
            colors: vec![0],
            modifiers: Vec::new(),
            smooth: 0.0,
            unwrap: None,
            texture: None,
            painted: None,
            rig: None,
            follows: None,
            weights: None,
            link: None,
            part: None,
            row: None,
            morphs: None,
        }
    }

    pub fn is_group(&self) -> bool {
        self.shape.is_none()
    }

    /// Palette index of a face slot. Slots without their own color use the first one.
    pub fn swatch(&self, slot: u16) -> u16 {
        if slot & DIRECT_SWATCH != 0 {
            return slot & !DIRECT_SWATCH;
        }
        self.colors.get(slot as usize).or(self.colors.first()).copied().unwrap_or(0)
    }

    pub fn set_slot_color(&mut self, slot: usize, swatch: u16) {
        if self.colors.len() <= slot {
            let first = self.colors.first().copied().unwrap_or(0);
            self.colors.resize(slot + 1, first);
        }
        self.colors[slot] = swatch;
    }

    /// Colors the whole object, including faces that were painted one by one.
    pub fn recolor(&mut self, colors: Vec<u16>) {
        self.colors = colors;
        if let Some(mesh) = self.painted_mesh() {
            mesh.faces.iter_mut().filter(|f| f.slot & DIRECT_SWATCH != 0).for_each(|f| f.slot = 0);
        }
    }

    /// The mesh, if any face has a color of its own. Others are better left alone, because
    /// they may be shared.
    fn painted_mesh(&mut self) -> Option<&mut SharedMesh> {
        let is_painted = |mesh: &SharedMesh| mesh.faces.iter().any(|f| f.slot & DIRECT_SWATCH != 0);
        if let Some(Shape::Mesh(mesh)) = &mut self.shape { Some(mesh).filter(|m| is_painted(m)) } else { None }
    }

    /// Palette indices of all slots and painted faces.
    pub(crate) fn used_swatches(&self) -> impl Iterator<Item = u16> + '_ {
        let faces = if let Some(Shape::Mesh(mesh)) = &self.shape { &mesh.faces[..] } else { &[] };
        let painted = faces.iter().filter(|f| f.slot & DIRECT_SWATCH != 0).map(|f| f.slot & !DIRECT_SWATCH);
        self.colors.iter().copied().chain(painted)
    }

    /// Replaces every palette index, for example to move an object into another project.
    pub(crate) fn map_swatches(&mut self, mut map: impl FnMut(u16) -> Result<u16, String>) -> Result<(), String> {
        for color in &mut self.colors {
            *color = map(*color)?;
        }
        if let Some(mesh) = self.painted_mesh() {
            for face in mesh.faces.iter_mut().filter(|f| f.slot & DIRECT_SWATCH != 0) {
                face.slot = DIRECT_SWATCH | map(face.slot & !DIRECT_SWATCH)?;
            }
        }
        Ok(())
    }

    pub fn boolean_operands(&self) -> impl Iterator<Item = ObjectId> + '_ {
        self.modifiers.iter().filter_map(ObjectModifier::operand)
    }

    /// Lets a copied object use the objects that were copied with it.
    pub(crate) fn remap(&mut self, copies: &HashMap<ObjectId, ObjectId>) {
        for modifier in &mut self.modifiers {
            if let ObjectModifier::Boolean(b) = modifier {
                b.operand = copies.get(&b.operand).copied().unwrap_or(b.operand);
            }
        }
        if let Some(row) = &mut self.row {
            Arc::make_mut(row).remap(copies);
        }
    }

    /// True when at most the shape is different.
    pub(crate) fn same_settings(&self, other: &Self) -> bool {
        // Without "..", so that a new field cannot be forgotten here.
        let Self {
            id,
            name,
            parent,
            visible,
            locked,
            transform,
            shape: _,
            source,
            centered,
            colors,
            modifiers,
            smooth,
            unwrap,
            texture,
            painted,
            rig,
            follows,
            weights,
            link,
            part,
            row,
            morphs,
        } = self;
        (id, name, parent, visible) == (&other.id, &other.name, &other.parent, &other.visible)
            && (locked, transform, source) == (&other.locked, &other.transform, &other.source)
            && (centered, colors) == (&other.centered, &other.colors)
            && (modifiers, smooth) == (&other.modifiers, &other.smooth)
            && (unwrap, texture, painted) == (&other.unwrap, &other.texture, &other.painted)
            && (rig, follows, weights) == (&other.rig, &other.follows, &other.weights)
            && (link, part, row) == (&other.link, &other.part, &other.row)
            && *morphs == other.morphs
    }

    /// True when both are equal in what linked copies share.
    pub(crate) fn same_form(&self, other: &Self) -> bool {
        (self.centered, self.smooth) == (other.centered, other.smooth)
            && self.modifiers == other.modifiers
            && self.source == other.source
            && self.row == other.row
            && self.morphs == other.morphs
            && self.shape == other.shape
    }

    /// True when both are equal in what an object inside of linked copies shares besides.
    pub(crate) fn same_place(&self, other: &Self) -> bool {
        (self.transform, self.visible, self.link) == (other.transform, other.visible, other.link)
            && self.name == other.name
    }

    /// True when both objects produce the same local mesh, shading and colors while none of
    /// their shape keys is shown.
    pub fn same_geometry(&self, other: &Self) -> bool {
        self.centered == other.centered
            && self.colors == other.colors
            && self.modifiers == other.modifiers
            && self.smooth == other.smooth
            && self.unwrap == other.unwrap
            && self.painted == other.painted
            && self.shape == other.shape
    }
}
