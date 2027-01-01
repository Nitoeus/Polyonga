//! What the AI is told about the tools. Every conversation starts with all of it, so it is short;
//! long explanations are in `topics.rs`.

use super::preview::{MAX_VIEWS, VIEWS};
use serde_json::{Value, json};

/// A tool as it is announced to the AI.
pub struct ToolDef {
    pub name: &'static str,
    pub description: &'static str,
    /// Every field; calls are checked against it.
    pub input: Value,
    /// Fields that are only announced by their name, because they are rarely needed.
    pub more: &'static [&'static str],
    pub read_only: bool,
    /// Reads or writes files, so it is not offered to the assistant inside of the editor.
    pub uses_files: bool,
}

impl ToolDef {
    pub fn edits(name: &'static str, description: &'static str, input: Value) -> Self {
        Self { name, description, input, more: &[], read_only: false, uses_files: false }
    }

    pub fn reads(name: &'static str, description: &'static str, input: Value) -> Self {
        Self { read_only: true, ..Self::edits(name, description, input) }
    }

    pub fn more(self, more: &'static [&'static str]) -> Self {
        Self { more, ..self }
    }

    /// Description and schema as the AI gets them. Entries of lists are only shown as an
    /// example; the topic of the tool has all of their fields.
    pub fn announced(&self) -> (String, Value) {
        let mut schema = self.input.clone();
        if let Some(fields) = schema["properties"].as_object_mut() {
            fields.retain(|name, _| !self.more.contains(&name.as_str()));
        }
        for field in schema["properties"].as_object_mut().into_iter().flat_map(|fields| fields.values_mut()) {
            if let Some(entry) = field.get_mut("items").and_then(Value::as_object_mut) {
                entry.retain(|key, _| key == "type" || key == "enum");
                if entry.get("type").is_some_and(|t| t == "array") {
                    entry.insert("items".into(), number());
                }
            }
        }
        let description = match self.more {
            [] => self.description.to_owned(),
            more => format!("{} More fields: {}.", self.description, more.join(", ")),
        };
        (description, schema)
    }

    pub fn files(name: &'static str, description: &'static str, input: Value) -> Self {
        Self { uses_files: true, ..Self::edits(name, description, input) }
    }
}

pub(super) fn object(properties: Value, required: &[&str]) -> Value {
    let mut out = json!({ "type": "object", "properties": properties });
    if !required.is_empty() {
        out["required"] = json!(required);
    }
    out
}

pub(super) fn list(items: Value) -> Value {
    json!({ "type": "array", "items": items })
}

/// A schema with an explanation, for what its name does not tell.
pub(super) fn about(mut schema: Value, description: &str) -> Value {
    schema["description"] = json!(description);
    schema
}

pub(super) fn text() -> Value {
    json!({ "type": "string" })
}

pub(super) fn number() -> Value {
    json!({ "type": "number" })
}

pub(super) fn flag() -> Value {
    json!({ "type": "boolean" })
}

pub(super) fn id() -> Value {
    json!({ "type": "integer" })
}

pub(super) fn ids() -> Value {
    list(id())
}

/// Three numbers. A wrong count is reported when the call is read.
pub(super) fn vec3() -> Value {
    list(number())
}

pub(super) fn range(low: impl Into<Value>, high: impl Into<Value>) -> Value {
    json!({ "type": "number", "minimum": low.into(), "maximum": high.into() })
}

pub(super) fn whole(low: u32, high: u32) -> Value {
    json!({ "type": "integer", "minimum": low, "maximum": high })
}

pub(super) fn one_of(values: &[&str]) -> Value {
    json!({ "enum": values })
}

pub(super) fn axis() -> Value {
    one_of(&["x", "y", "z"])
}

/// Steps with a kind, whose other fields are explained by a topic of the catalog.
pub(super) fn steps(key: &str, kinds: &[&str]) -> Value {
    list(object(json!({ key: one_of(kinds) }), &[key]))
}

pub(super) fn light() -> Value {
    one_of(&["day", "studio", "sunset", "night"])
}

fn new_objects() -> Value {
    let objects = || list(json!({ "type": "object" }));
    let fields = json!({
        "name": text(),
        "shape": about(json!({ "type": "object" }), "Such as {\"type\":\"cylinder\",\"radius\":0.5,\"sides\":8}. Left out for a group."),
        "position": about(vec3(), "[x, y, z] in meters, y up. Shapes stand on their origin."),
        "rotation": about(vec3(), "Degrees."),
        "scale": vec3(),
        "centered": about(flag(), "Origin in the middle of the shape, as for wheels."),
        "color": about(text(), "Palette name or #rrggbb."),
        "colors": about(list(text()), "One per color slot."),
        "smooth": about(range(0, 180), "Edges up to this angle look round; 0 is flat, 50 suits round shapes."),
        "modifiers": about(objects(), "Done in order, such as {\"type\":\"bevel\",\"width\":0.03}."),
        "cut": about(objects(), "Objects cut out of this one, relative to it."),
        "join": about(objects(), "Objects merged into it. blend on one of them, in meters, makes a soft seam."),
        "intersect": objects(),
        "children": about(objects(), "Objects relative to this one."),
    });
    let list = json!({ "type": "array", "items": object(fields, &[]), "minItems": 1 });
    about(
        list,
        "Such as {\"name\":\"leg\",\"shape\":{\"type\":\"cylinder\",\"radius\":0.1},\"position\":[x,y,z],\"color\":\"wood\"}. Also rotation (degrees), scale, colors (one per slot), smooth (edges up to this angle look round; 0 is flat), centered, modifiers, children (relative to it), and cut, join and intersect with lists of objects. A group has no shape.",
    )
}

fn updates() -> Value {
    let fields = json!({
        "id": id(),
        "name": text(),
        "shape": json!({ "type": "object" }),
        "position": vec3(),
        "rotation": vec3(),
        "scale": vec3(),
        "size": about(vec3(), "Real size in meters; changes the scale."),
        "centered": flag(),
        "color": text(),
        "colors": list(text()),
        "smooth": range(0, 180),
        "modifiers": list(json!({ "type": "object" })),
        "visible": flag(),
        "shape_values": about(json!({ "type": "object" }), "Values of shape keys, such as {\"smile\":0.5}; 0 is the rest, 1 the whole form."),
        "parent": json!({ "type": ["integer", "null"], "description": "null is the top level." }),
    });
    let list = json!({ "type": "array", "items": object(fields, &["id"]), "minItems": 1 });
    about(
        list,
        "id with the fields to change: those of add_objects, size (real, in meters), visible, parent (null: top level), linked (false: no longer), shape_values.",
    )
}

pub fn definitions() -> Vec<ToolDef> {
    let mut tools = vec![
        ToolDef::reads(
            "get_catalog",
            "Shapes, modifiers, palette and ready-made parts; call it before modeling. topic is the name of a tool: explains all of its fields.",
            object(json!({ "topic": text() }), &[]),
        ),
        ToolDef::reads("get_scene", "All objects, and what the user selected.", object(json!({}), &[])),
        ToolDef::reads(
            "get_object",
            "Everything about one object; include_mesh adds points and faces.",
            object(json!({ "id": id(), "include_mesh": flag() }), &["id"]),
        ),
        ToolDef::edits(
            "add_objects",
            "Adds objects. Build models from many small, named shapes in one group. Meters, y up; shapes stand on their origin.",
            object(json!({ "objects": new_objects(), "parent": id() }), &["objects"]),
        ),
        ToolDef::edits(
            "add_part",
            "Adds a ready-made part, such as \"nature/tree\".",
            object(json!({ "part": text(), "position": vec3(), "rotation": vec3(), "scale": vec3() }), &["part"]),
        )
        .more(&["rotation", "scale"]),
        ToolDef::edits(
            "update_objects",
            "Changes objects. New modifiers replace the old ones.",
            object(json!({ "updates": updates() }), &["updates"]),
        ),
        ToolDef::edits(
            "delete_objects",
            "Deletes objects and what is below them.",
            object(json!({ "ids": ids() }), &["ids"]),
        ),
        ToolDef::edits(
            "duplicate_objects",
            "Copies objects; offset moves the copies. Linked ones share shape, modifiers and children.",
            object(json!({ "ids": ids(), "offset": vec3(), "linked": flag() }), &["ids"]),
        ),
        ToolDef::edits(
            "boolean",
            "Combines two closed shapes; the operand becomes a hidden child of the target.",
            object(
                json!({
                    "target": id(),
                    "operand": id(),
                    "op": one_of(&["subtract", "union", "intersect"]),
                    "blend": about(number(), "Soft seam in meters."),
                    "detail": number(),
                }),
                &["target", "operand", "op"],
            ),
        )
        .more(&["blend", "detail"]),
        super::opening::definition(),
        super::scatter::definition(),
        ToolDef::edits(
            "group_objects",
            "Puts objects into a new group.",
            object(json!({ "ids": ids(), "name": text() }), &["ids", "name"]),
        ),
        ToolDef::edits("ungroup", "Removes a group and keeps its objects.", object(json!({ "id": id() }), &["id"])),
        super::arrange::arrange_definition(),
        super::arrange::measure_definition(),
        super::mesh::definition(),
        super::sculpt::definition(),
    ];
    tools.extend(super::texture::definitions());
    tools.extend([
        super::reference::definition(),
        super::paint::definition(),
        super::bake::definition(),
        super::rig::definition(),
        super::weights::definition(),
        super::animate::definition(),
        ToolDef::edits(
            "check_mesh",
            "Finds holes and other faults; use it before exporting. repair fixes simple ones.",
            object(json!({ "ids": ids(), "repair": flag() }), &[]),
        ),
        super::palette::definition(),
        ToolDef::edits(
            "undo",
            "Undoes the last change, or brings it back.",
            object(json!({ "redo": flag() }), &[]),
        ),
        ToolDef::reads(
            "render_preview",
            "Shows the model from several sides, or from one direction with yaw and pitch. Use it after each step and fix what is wrong.",
            object(
                json!({
                    "views": { "type": "array", "items": one_of(&VIEWS), "maxItems": MAX_VIEWS },
                    "yaw": about(number(), "Degrees; 0 is the front (+z), 90 from +x."),
                    "pitch": range(-90, 90),
                    "ids": ids(),
                    "light": light(),
                }),
                &[],
            ),
        )
        .more(&["pitch", "light"]),
    ]);
    tools.extend(super::file_schema::definitions());
    tools
}
