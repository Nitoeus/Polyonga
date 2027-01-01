use crate::document::Document;
use crate::eval::Evaluator;
use crate::morph::Morphs;
use crate::object::{Object, ObjectId, ObjectModifier, Transform, is_zero};
use glam::Vec3;
use polyonga_geometry::{BooleanOp, DIRECT_SWATCH, Modifier, Shape};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Compact description of an object tree. Part files and AI tools use this format.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ObjectSpec {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Leave out for a group.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shape: Option<Shape>,
    pub position: Vec3,
    pub rotation: Vec3,
    pub scale: Vec3,
    #[serde(skip_serializing_if = "is_false")]
    pub centered: bool,
    /// Palette names or `#rrggbb`, one per color slot.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub colors: Vec<String>,
    /// Shorthand for a single color.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub modifiers: Vec<Modifier>,
    /// Angle in degrees up to which edges look smooth, 0 for flat. Every shape has its default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub smooth: Option<f32>,
    /// Shapes joined to, cut from or intersected with this one, in its local space.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub join: Vec<ObjectSpec>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cut: Vec<ObjectSpec>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub intersect: Vec<ObjectSpec>,
    /// Soft transition to the shape that this one is joined to, cut from or intersected with.
    #[serde(skip_serializing_if = "is_zero")]
    pub blend: f32,
    #[serde(skip_serializing_if = "is_zero")]
    pub blend_detail: f32,
    /// Shape keys of a mesh, in saved parts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub morphs: Option<Arc<Morphs>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<ObjectSpec>,
}

fn is_false(v: &bool) -> bool {
    !v
}

impl Default for ObjectSpec {
    fn default() -> Self {
        Self {
            name: String::new(),
            shape: None,
            position: Vec3::ZERO,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            centered: false,
            colors: Vec::new(),
            color: None,
            modifiers: Vec::new(),
            smooth: None,
            join: Vec::new(),
            cut: Vec::new(),
            intersect: Vec::new(),
            blend: 0.0,
            blend_detail: 0.0,
            morphs: None,
            children: Vec::new(),
        }
    }
}

impl Document {
    pub fn add_spec(&mut self, spec: &ObjectSpec, parent: Option<ObjectId>) -> Result<ObjectId, String> {
        let name = match (&spec.shape, spec.name.is_empty()) {
            (_, false) => spec.name.clone(),
            (Some(shape), true) => shape.kind().to_owned(),
            (None, true) => "group".to_owned(),
        };
        let booleans =
            [(BooleanOp::Union, &spec.join), (BooleanOp::Subtract, &spec.cut), (BooleanOp::Intersect, &spec.intersect)];
        if spec.shape.is_none() && booleans.iter().any(|(_, list)| !list.is_empty()) {
            return Err(format!("'{name}' is a group; join, cut and intersect need a shape"));
        }
        let result = match &spec.shape {
            Some(Shape::Mesh(mesh)) => mesh.validate(),
            Some(Shape::Text(text)) => text.letters.check(),
            _ => Ok(()),
        };
        result.map_err(|e| format!("'{name}': {e}"))?;
        let mut object = Object::new(name, spec.shape.clone());
        object.parent = parent;
        object.transform = Transform { position: spec.position, rotation: spec.rotation, scale: spec.scale };
        object.centered = spec.centered;
        object.smooth = spec.smooth.unwrap_or(spec.shape.as_ref().map_or(0.0, Shape::default_smooth)).clamp(0.0, 180.0);
        object.modifiers = spec.modifiers.iter().cloned().map(ObjectModifier::Geometry).collect();
        object.morphs.clone_from(&spec.morphs);
        object.validate_morphs();
        let colors = spec.color.iter().chain(&spec.colors).map(|c| self.palette.resolve(c));
        let colors = colors.collect::<Result<Vec<_>, _>>()?;
        if !colors.is_empty() {
            object.colors = colors;
        }
        let main_color = object.colors.first().copied();
        let id = self.add(object)?;
        for (op, list) in booleans {
            for spec in list {
                let operand = self.add_spec(spec, Some(id))?;
                // Cut surfaces show the color of the operand, so it has to match by default.
                if let Some(color) = main_color.filter(|_| spec.color.is_none() && spec.colors.is_empty()) {
                    self.get_mut(operand)?.recolor(vec![color]);
                }
                self.boolean(id, operand, op)?;
                self.soften(id, operand, spec.blend, spec.blend_detail)?;
            }
        }
        for child in &spec.children {
            self.add_spec(child, Some(id))?;
        }
        Ok(id)
    }

    /// Reverse of [`Document::add_spec`], used to save parts.
    pub fn to_spec(&self, id: ObjectId, evaluator: &mut Evaluator) -> Result<ObjectSpec, String> {
        if self.edited_morph().is_some() {
            return self.at_rest().to_spec(id, evaluator);
        }
        let object = self.require(id)?.clone();
        let Transform { position, rotation, scale } = object.transform;
        let color_name = |swatch: u16| self.palette.portable_name(swatch);
        let mut spec = ObjectSpec {
            name: object.name.clone(),
            position,
            rotation,
            scale,
            centered: object.centered,
            colors: object.colors.iter().map(|&c| color_name(c)).collect(),
            ..ObjectSpec::default()
        };
        let operands: Vec<ObjectId> = object.boolean_operands().collect();
        // The format applies booleans last, so any other order is stored as a finished mesh.
        let first_boolean = object.modifiers.iter().position(|m| m.operand().is_some());
        let mixed = first_boolean.is_some_and(|i| object.modifiers[i..].iter().any(|m| m.operand().is_none()));
        let order = |m: &ObjectModifier| match m {
            ObjectModifier::Boolean(b) => b.op as usize,
            ObjectModifier::Geometry(_) => 0,
        };
        let has_direct_colors =
            matches!(&object.shape, Some(Shape::Mesh(m)) if m.faces.iter().any(|f| f.slot & DIRECT_SWATCH != 0));
        if mixed || !object.modifiers.is_sorted_by_key(order) || has_direct_colors {
            let finished = evaluator.finished(self, id);
            let (mesh, colors) = finished.compact();
            spec.morphs.clone_from(&object.morphs);
            if let Some(morphs) = &mut spec.morphs {
                Arc::make_mut(morphs).replace_moves(&finished.moves);
            }
            spec.shape = Some(Shape::Mesh(mesh.into()));
            spec.colors = colors.into_iter().map(color_name).collect();
            spec.centered = false;
        } else {
            spec.shape = object.shape.clone();
            spec.morphs.clone_from(&object.morphs);
            for modifier in &object.modifiers {
                match modifier {
                    ObjectModifier::Geometry(m) => spec.modifiers.push(m.clone()),
                    ObjectModifier::Boolean(b) => {
                        let mut operand = self.to_spec(b.operand, evaluator)?;
                        (operand.blend, operand.blend_detail) = (b.blend, b.detail);
                        match b.op {
                            BooleanOp::Union => spec.join.push(operand),
                            BooleanOp::Subtract => spec.cut.push(operand),
                            BooleanOp::Intersect => spec.intersect.push(operand),
                        }
                    }
                }
            }
        }
        let default = spec.shape.as_ref().map_or(0.0, Shape::default_smooth);
        spec.smooth = (object.smooth != default).then_some(object.smooth);
        for child in self.children(Some(id)).filter(|c| !operands.contains(&c.id)) {
            spec.children.push(self.to_spec(child.id, evaluator)?);
        }
        Ok(spec)
    }
}
