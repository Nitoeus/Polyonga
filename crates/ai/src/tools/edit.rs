use super::{ToolOutput, Toolbox};
use glam::Vec3;
use polyonga_core::geometry::{BooleanOp, MeshOp, Modifier, Shape};
use polyonga_core::library::Library;
use polyonga_core::palette::Rgb;
use polyonga_core::{Lang, ObjectId, ObjectModifier, ObjectSpec};
use serde::{Deserialize, Deserializer};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddObjects {
    objects: Vec<ObjectSpec>,
    parent: Option<ObjectId>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddPart {
    part: String,
    #[serde(default)]
    position: Vec3,
    rotation: Option<Vec3>,
    scale: Option<Vec3>,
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
    shape: Option<Shape>,
    centered: Option<bool>,
    color: Option<String>,
    colors: Option<Vec<String>>,
    modifiers: Option<Vec<Modifier>>,
    visible: Option<bool>,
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
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Boolean {
    target: ObjectId,
    operand: ObjectId,
    op: BooleanOp,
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
pub struct EditMesh {
    id: ObjectId,
    ops: Vec<MeshOp>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetPalette {
    preset: Option<String>,
    #[serde(default)]
    swatches: Vec<SwatchUpdate>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SwatchUpdate {
    name: String,
    color: Option<Rgb>,
    metallic: Option<f32>,
    roughness: Option<f32>,
    emissive: Option<f32>,
}

impl Toolbox {
    pub(super) fn add_objects(&mut self, args: AddObjects) -> Result<ToolOutput, String> {
        let ids =
            self.edit(|doc| args.objects.iter().map(|s| doc.add_spec(s, args.parent)).collect::<Result<Vec<_>, _>>())?;
        self.session.lock().selection.clone_from(&ids);
        self.report(&ids)
    }

    pub(super) fn add_part(&mut self, args: AddPart) -> Result<ToolOutput, String> {
        let library = Library::load();
        let part = library.find(&args.part).ok_or_else(|| format!("unknown part '{}'; see get_catalog", args.part))?;
        let id = self.edit(|doc| {
            let id = doc.add_part(part, args.position, Lang::En)?;
            let mut transform = doc.require(id)?.transform;
            transform.rotation = args.rotation.unwrap_or(transform.rotation);
            transform.scale = args.scale.unwrap_or(transform.scale);
            doc.set_transform(id, transform)?;
            Ok(id)
        })?;
        self.session.lock().selection = vec![id];
        self.report(&[id])
    }

    pub(super) fn update_objects(&mut self, args: UpdateObjects) -> Result<ToolOutput, String> {
        let ids: Vec<_> = args.updates.iter().map(|u| u.id).collect();
        self.edit(|doc| {
            for update in args.updates {
                let id = update.id;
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
                let object = doc.get_mut(id)?;
                if update.shape.is_some() {
                    if object.is_group() {
                        return Err(format!("object {} is a group and cannot get a shape", id.0));
                    }
                    object.shape = update.shape;
                }
                if !colors.is_empty() {
                    object.recolor(colors);
                }
                object.name = update.name.unwrap_or(std::mem::take(&mut object.name));
                object.centered = update.centered.unwrap_or(object.centered);
                object.visible = update.visible.unwrap_or(object.visible);
                if let Some(modifiers) = update.modifiers {
                    let booleans: Vec<_> = object.modifiers.drain(..).filter(|m| m.operand().is_some()).collect();
                    object.modifiers = modifiers.into_iter().map(ObjectModifier::Geometry).chain(booleans).collect();
                }
            }
            doc.validate()
        })?;
        self.report(&ids)
    }

    pub(super) fn delete_objects(&mut self, args: Ids) -> Result<ToolOutput, String> {
        self.edit(|doc| doc.delete(&args.ids))?;
        Ok(ToolOutput::text("deleted"))
    }

    pub(super) fn duplicate_objects(&mut self, args: Duplicate) -> Result<ToolOutput, String> {
        let ids = self.edit(|doc| {
            let ids = doc.duplicate(&args.ids)?;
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
        self.edit(|doc| doc.boolean(args.target, args.operand, args.op))?;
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

    pub(super) fn edit_mesh(&mut self, args: EditMesh) -> Result<ToolOutput, String> {
        let doc = self.session.lock().doc().clone();
        let evaluated = self.evaluator.object(&doc, args.id);
        self.edit(|doc| {
            doc.make_editable(args.id, &evaluated)?;
            for (i, op) in args.ops.iter().enumerate() {
                doc.edit_mesh(args.id, op).map_err(|e| format!("operation {}: {e}", i + 1))?;
            }
            Ok(())
        })?;
        self.report(&[args.id])
    }

    pub(super) fn set_palette(&mut self, args: SetPalette) -> Result<ToolOutput, String> {
        self.edit(|doc| {
            if let Some(preset) = &args.preset {
                doc.palette.apply_preset(preset)?;
            }
            for update in args.swatches {
                let index =
                    doc.palette.find(&update.name).ok_or_else(|| format!("unknown palette color '{}'", update.name))?;
                let swatch = &mut doc.palette.swatches[index as usize];
                swatch.color = update.color.unwrap_or(swatch.color);
                swatch.metallic = update.metallic.unwrap_or(swatch.metallic).clamp(0.0, 1.0);
                swatch.roughness = update.roughness.unwrap_or(swatch.roughness).clamp(0.0, 1.0);
                swatch.emissive = update.emissive.unwrap_or(swatch.emissive).clamp(0.0, 4.0);
            }
            Ok(())
        })?;
        Ok(ToolOutput::text("palette changed"))
    }

    pub(super) fn undo(&mut self) -> Result<ToolOutput, String> {
        if self.session.lock().undo() { Ok(ToolOutput::text("undone")) } else { Err("there is nothing to undo".into()) }
    }
}
