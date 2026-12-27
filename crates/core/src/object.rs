use glam::{EulerRot, Mat4, Quat, Vec3};
use polyonga_geometry::{BooleanOp, DIRECT_SWATCH, Modifier, Shape};
use serde::{Deserialize, Serialize};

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
}

impl BooleanRef {
    pub fn new(op: BooleanOp, operand: ObjectId) -> Self {
        Self { tag: BooleanTag::Boolean, op, operand }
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
    /// Puts the origin in the middle of the shape instead of at its base.
    #[serde(default)]
    pub centered: bool,
    /// Palette index for each color slot of the shape.
    #[serde(default)]
    pub colors: Vec<u16>,
    #[serde(default)]
    pub modifiers: Vec<ObjectModifier>,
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
            centered: false,
            colors: vec![0],
            modifiers: Vec::new(),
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
        if let Some(Shape::Mesh(mesh)) = &mut self.shape {
            mesh.faces.iter_mut().filter(|f| f.slot & DIRECT_SWATCH != 0).for_each(|f| f.slot = 0);
        }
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
        if let Some(Shape::Mesh(mesh)) = &mut self.shape {
            for face in mesh.faces.iter_mut().filter(|f| f.slot & DIRECT_SWATCH != 0) {
                face.slot = DIRECT_SWATCH | map(face.slot & !DIRECT_SWATCH)?;
            }
        }
        Ok(())
    }

    pub fn boolean_operands(&self) -> impl Iterator<Item = ObjectId> + '_ {
        self.modifiers.iter().filter_map(ObjectModifier::operand)
    }

    /// True when both objects produce the same local mesh and colors.
    pub fn same_geometry(&self, other: &Self) -> bool {
        self.centered == other.centered
            && self.colors == other.colors
            && self.modifiers == other.modifiers
            && self.shape == other.shape
    }
}
