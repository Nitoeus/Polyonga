use super::{ToolOutput, Toolbox, limits, shape_keys};
use glam::Vec3;
use polyonga_core::geometry::{BooleanOp, Modifier, Shape};
use polyonga_core::{ObjectId, ObjectModifier, ObjectSpec};
use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddObjects {
    objects: Vec<ObjectSpec>,
    parent: Option<ObjectId>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateObjects {
    updates: Vec<Update>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Update {
    id: ObjectId,
    name: Option<String>,
    position: Option<Vec3>,
    rotation: Option<Vec3>,
    scale: Option<Vec3>,
    size: Option<Vec3>,
    shape: Option<Shape>,
    centered: Option<bool>,
    color: Option<String>,
    colors: Option<Vec<String>>,
    modifiers: Option<Vec<Modifier>>,
    smooth: Option<f32>,
    visible: Option<bool>,
    linked: Option<bool>,
    /// Values of shape keys by their names.
    #[serde(default)]
    shape_values: BTreeMap<String, f32>,
    /// Outer `None`: unchanged. Inner `None`: move to the top level.
    #[serde(default, deserialize_with = "present")]
    parent: Option<Option<ObjectId>>,
}

fn present<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<ObjectId>>, D::Error> {
    Option::deserialize(d).map(Some)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ids {
    ids: Vec<ObjectId>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Duplicate {
    ids: Vec<ObjectId>,
    #[serde(default)]
    offset: Vec3,
    #[serde(default)]
    linked: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Boolean {
    target: ObjectId,
    operand: ObjectId,
    op: BooleanOp,
    #[serde(default)]
    blend: f32,
    #[serde(default)]
    detail: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    ids: Vec<ObjectId>,
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ungroup {
    id: ObjectId,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Undo {
    #[serde(default)]
    redo: bool,
}

impl Toolbox {
    pub(super) fn add_objects(&mut self, args: AddObjects) -> Result<ToolOutput, String> {
        args.objects.iter().try_for_each(limits::check_spec)?;
        let ids =
            self.edit(|doc| args.objects.iter().map(|s| doc.add_spec(s, args.parent)).collect::<Result<Vec<_>, _>>())?;
        self.session.lock().selection.clone_from(&ids);
        self.report(&ids)
    }

    pub(super) fn update_objects(&mut self, args: UpdateObjects) -> Result<ToolOutput, String> {
        for update in &args.updates {
            update.shape.iter().try_for_each(limits::check_shape)?;
            update.modifiers.iter().try_for_each(|m| limits::check_modifiers(m))?;
        }
        let ids: Vec<_> = args.updates.iter().map(|u| u.id).collect();
        let sizes: Vec<_> = args.updates.iter().filter_map(|u| Some((u.id, u.size?))).collect();
        // Borrowed from the toolbox while the project is changed.
        let mut evaluator = std::mem::take(&mut self.evaluator);
        let result = self.edit(|doc| {
            for update in args.updates {
                let id = update.id;
                match update.linked {
                    Some(true) => return Err("duplicate_objects makes linked copies".into()),
                    // First, so that the copies do not follow what comes next.
                    Some(false) => doc.unlink(&[id])?,
                    None => {}
                }
                if let Some(parent) = update.parent {
                    doc.reparent(id, parent)?;
                }
                let mut transform = doc.require(id)?.transform;
                transform.position = update.position.unwrap_or(transform.position);
                transform.rotation = update.rotation.unwrap_or(transform.rotation);
                transform.scale = update.scale.unwrap_or(transform.scale);
                doc.set_transform(id, transform)?;
                let names = update.color.into_iter().chain(update.colors.into_iter().flatten());
                let colors = names.map(|c| doc.palette.resolve(&c)).collect::<Result<Vec<_>, _>>()?;
                shape_keys::set_values(doc, id, &update.shape_values)?;
                let object = doc.get_mut(id)?;
                if update.shape.is_some() {
                    if !update.shape_values.is_empty() {
                        return Err("a new shape has no shape keys; change either shape or shape_values".into());
                    }
                    if object.is_group() {
                        return Err(format!("object {} is a group and cannot get a shape", id.0));
                    }
                    object.shape = update.shape;
                    object.source = None;
                }
                if !colors.is_empty() {
                    object.recolor(colors);
                }
                object.name = update.name.unwrap_or(std::mem::take(&mut object.name));
                object.centered = update.centered.unwrap_or(object.centered);
                object.smooth = update.smooth.unwrap_or(object.smooth);
                object.visible = update.visible.unwrap_or(object.visible);
                if let Some(modifiers) = update.modifiers {
                    let booleans: Vec<_> = object.modifiers.drain(..).filter(|m| m.operand().is_some()).collect();
                    object.modifiers = modifiers.into_iter().map(ObjectModifier::Geometry).chain(booleans).collect();
                }
            }
            for (id, size) in sizes {
                let current = evaluator.size(doc, id);
                doc.set_size(id, current, size)?;
            }
            doc.validate()
        });
        self.evaluator = evaluator;
        result?;
        self.report(&ids)
    }

    pub(super) fn delete_objects(&mut self, args: Ids) -> Result<ToolOutput, String> {
        self.edit(|doc| doc.delete(&args.ids))?;
        Ok(ToolOutput::text("deleted"))
    }

    pub(super) fn duplicate_objects(&mut self, args: Duplicate) -> Result<ToolOutput, String> {
        let ids = self.edit(|doc| {
            let ids = if args.linked { doc.duplicate_linked(&args.ids) } else { doc.duplicate(&args.ids) }?;
            for &id in &ids {
                let mut transform = doc.require(id)?.transform;
                transform.position += args.offset;
                doc.set_transform(id, transform)?;
            }
            Ok(ids)
        })?;
        self.report(&ids)
    }

    pub(super) fn boolean(&mut self, args: Boolean) -> Result<ToolOutput, String> {
        self.edit(|doc| {
            doc.boolean(args.target, args.operand, args.op)?;
            doc.soften(args.target, args.operand, args.blend, args.detail)
        })?;
        self.report(&[args.target])
    }

    pub(super) fn group_objects(&mut self, args: Group) -> Result<ToolOutput, String> {
        let doc = self.session.lock().doc().clone();
        let bounds = self.evaluator.bounds(&doc, &args.ids);
        let origin =
            Vec3::new(bounds.center().x, if bounds.is_empty() { 0.0 } else { bounds.min.y }, bounds.center().z);
        let id = self.edit(|doc| doc.group(&args.ids, &args.name, origin))?;
        self.report(&[id])
    }

    pub(super) fn ungroup(&mut self, args: Ungroup) -> Result<ToolOutput, String> {
        let ids = self.edit(|doc| doc.ungroup(args.id))?;
        self.report(&ids)
    }

    pub(super) fn undo(&mut self, args: Undo) -> Result<ToolOutput, String> {
        let mut session = self.session.lock();
        match args.redo {
            true if session.redo() => Ok(ToolOutput::text("done again")),
            true => Err("there is nothing to redo".into()),
            false if session.undo() => Ok(ToolOutput::text("undone")),
            false => Err("there is nothing to undo".into()),
        }
    }
}
