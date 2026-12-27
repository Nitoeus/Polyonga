use serde_json::{Value, json};

pub struct ToolDef {
    pub name: &'static str,
    pub description: &'static str,
    /// JSON schema of the arguments.
    pub input: Value,
    pub read_only: bool,
    /// Reads or writes files. The chat inside the app does not offer these.
    pub uses_files: bool,
}

const VEC3: &str = "[x, y, z]";

fn vec3(description: &str) -> Value {
    json!({ "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3, "description": format!("{description} {VEC3}") })
}

fn ids(description: &str) -> Value {
    json!({ "type": "array", "items": { "type": "integer" }, "minItems": 1, "description": description })
}

fn object(properties: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": properties, "required": required, "additionalProperties": false })
}

/// Fields shared by new objects and updates.
fn object_fields() -> Value {
    json!({
        "name": { "type": "string" },
        "shape": {
            "type": "object",
            "description": "Parametric shape, for example {\"type\":\"cylinder\",\"radius\":0.5,\"top_radius\":0.3,\"height\":1,\"sides\":8}. get_catalog lists all types and parameters. Omitted parameters use defaults.",
        },
        "position": vec3("Meters. y is up; shapes rest on their origin, so y is the height of the bottom."),
        "rotation": vec3("Degrees."),
        "scale": vec3("Factor per axis."),
        "centered": { "type": "boolean", "description": "Put the origin in the middle of the shape. Useful for wheels and anything that rotates." },
        "color": { "type": "string", "description": "Palette name or #rrggbb." },
        "colors": { "type": "array", "items": { "type": "string" }, "description": "One color per slot of the shape (see get_catalog)." },
        "modifiers": { "type": "array", "items": { "type": "object" }, "description": "Applied in order. A mirror moves the shape by its offset along the axis and adds a copy on the other side of the origin, so the position of the object is the middle between both; radial_array also works around the origin. Example: [{\"type\":\"bevel\",\"width\":0.03},{\"type\":\"mirror\",\"axis\":\"x\",\"offset\":0.5}]." },
    })
}

fn object_spec() -> Value {
    let mut fields = object_fields();
    for (key, description) in [
        (
            "cut",
            "Objects cut out of this shape, such as window openings. Positions are relative to this object. Cut surfaces get the color of the cut object, by default the color of this shape.",
        ),
        ("join", "Objects merged into this shape."),
        ("intersect", "Objects this shape is intersected with."),
        ("children", "Objects placed relative to this one. An object without shape is a group."),
    ] {
        fields[key] = json!({ "type": "array", "items": { "type": "object" }, "description": description });
    }
    json!({ "type": "object", "properties": fields })
}

fn update_spec() -> Value {
    let mut fields = object_fields();
    fields["id"] = json!({ "type": "integer" });
    fields["visible"] = json!({ "type": "boolean" });
    fields["parent"] = json!({ "type": ["integer", "null"], "description": "New parent id, or null for the top level. The object stays where it is." });
    json!({ "type": "object", "properties": fields, "required": ["id"] })
}

pub fn definitions() -> Vec<ToolDef> {
    let edit = |name, description, input| ToolDef { name, description, input, read_only: false, uses_files: false };
    let read = |name, description, input| ToolDef { name, description, input, read_only: true, uses_files: false };
    let file = |name, description, input| ToolDef { name, description, input, read_only: false, uses_files: true };
    let path = json!({ "type": "string", "description": "Absolute file path." });
    let discard = json!({ "type": "boolean", "description": "Throw away unsaved changes. Ask the user first." });
    vec![
        read(
            "get_catalog",
            "Lists every shape with its parameters and color slots, every modifier, the palette, the palette presets and the ready-made parts. Call this once before modeling.",
            object(json!({}), &[]),
        ),
        read(
            "get_scene",
            "Lists all objects with id, name, parent, shape, transform and size, plus the current selection of the user.",
            object(json!({}), &[]),
        ),
        read(
            "get_object",
            "Full details of one object. With include_mesh also vertices and faces, which edit_mesh needs.",
            object(json!({ "id": { "type": "integer" }, "include_mesh": { "type": "boolean" } }), &["id"]),
        ),
        edit(
            "add_objects",
            "Adds objects. Build a model from many small, named shapes and put the parts of one thing below one group. Everything stays editable for the user. Returns the new ids and world-space bounds.",
            object(
                json!({
                    "objects": { "type": "array", "items": object_spec(), "minItems": 1 },
                    "parent": { "type": "integer", "description": "Optional group or object to add to." },
                }),
                &["objects"],
            ),
        ),
        edit(
            "add_part",
            "Adds a ready-made part from get_catalog, such as \"nature/tree\".",
            object(
                json!({ "part": { "type": "string" }, "position": vec3("World position."), "rotation": vec3("Degrees."), "scale": vec3("Factor per axis.") }),
                &["part"],
            ),
        ),
        edit(
            "update_objects",
            "Changes existing objects. Only the given fields change. A new list of modifiers replaces the old one; booleans are kept.",
            object(json!({ "updates": { "type": "array", "items": update_spec(), "minItems": 1 } }), &["updates"]),
        ),
        edit(
            "delete_objects",
            "Deletes objects and everything below them.",
            object(json!({ "ids": ids("Objects to delete.") }), &["ids"]),
        ),
        edit(
            "duplicate_objects",
            "Copies objects with everything below them.",
            object(json!({ "ids": ids("Objects to copy."), "offset": vec3("Shift of the copies.") }), &["ids"]),
        ),
        edit(
            "boolean",
            "Cuts, joins or intersects one existing shape with another. The operand becomes a hidden child of the target.",
            object(
                json!({
                    "target": { "type": "integer" },
                    "operand": { "type": "integer" },
                    "op": { "type": "string", "enum": ["subtract", "union", "intersect"] },
                }),
                &["target", "operand", "op"],
            ),
        ),
        edit(
            "group_objects",
            "Puts objects into a new group.",
            object(json!({ "ids": ids("Objects to group."), "name": { "type": "string" } }), &["ids", "name"]),
        ),
        edit(
            "ungroup",
            "Removes a group and keeps its objects.",
            object(json!({ "id": { "type": "integer" } }), &["id"]),
        ),
        edit(
            "edit_mesh",
            "Direct mesh editing for shapes that parameters cannot describe. Turns the object into a plain mesh first. Read the indices with get_object and include_mesh. Operations run in order and later ones see the changed mesh. Operations: {\"op\":\"extrude_faces\",\"faces\":[1],\"distance\":0.3}, {\"op\":\"inset_faces\",\"faces\":[1],\"amount\":0.2}, {\"op\":\"move_verts\",\"verts\":[0,1],\"offset\":[0,0.1,0]}, {\"op\":\"transform_verts\",\"verts\":[0,1],\"scale\":[0.5,1,0.5],\"rotation\":[0,0,0]}, {\"op\":\"merge_verts\",\"verts\":[0,1]}, {\"op\":\"subdivide_faces\",\"faces\":[0]}, {\"op\":\"delete_faces\",\"faces\":[0]}, {\"op\":\"flip_faces\",\"faces\":[0]}, {\"op\":\"paint_faces\",\"faces\":[0],\"swatch\":3}, {\"op\":\"loop_cut\",\"edge\":[0,4],\"position\":0.5}. After extrude_faces and inset_faces the same face indices refer to the moved faces.",
            object(
                json!({ "id": { "type": "integer" }, "ops": { "type": "array", "items": { "type": "object" }, "minItems": 1 } }),
                &["id", "ops"],
            ),
        ),
        edit(
            "set_palette",
            "Applies a palette preset or changes single palette colors. Every object that uses a color changes with it.",
            object(
                json!({
                    "preset": { "type": "string" },
                    "swatches": {
                        "type": "array",
                        "items": object(
                            json!({
                                "name": { "type": "string" },
                                "color": { "type": "string", "description": "#rrggbb" },
                                "metallic": { "type": "number" },
                                "roughness": { "type": "number" },
                                "emissive": { "type": "number" },
                            }),
                            &["name"],
                        ),
                    },
                }),
                &[],
            ),
        ),
        edit("undo", "Undoes the last change.", object(json!({}), &[])),
        read(
            "render_preview",
            "Renders the model to an image. Look at it after building something and fix what looks wrong. Check more than one side.",
            object(
                json!({
                    "yaw": { "type": "number", "description": "Degrees around the model; 0 looks at the front (+z), 90 at the right side (+x)." },
                    "pitch": { "type": "number", "description": "Degrees above the horizon." },
                    "ids": ids("Only show these objects."),
                }),
                &[],
            ),
        ),
        file("new_project", "Starts an empty project.", object(json!({ "discard_changes": discard }), &[])),
        file(
            "open_project",
            "Opens a .polyonga file.",
            object(json!({ "path": path, "discard_changes": discard }), &["path"]),
        ),
        file(
            "save_project",
            "Saves the project. Without a path it saves to the file it was opened from.",
            object(json!({ "path": path, "overwrite": { "type": "boolean" } }), &[]),
        ),
        file(
            "export_model",
            "Exports the model as .glb (recommended for game engines), .obj, or .stl (for 3D printing, without colors).",
            object(
                json!({ "path": path, "ids": ids("Only export these objects."), "overwrite": { "type": "boolean" } }),
                &["path"],
            ),
        ),
        file(
            "import_model",
            "Adds the objects of an .obj model or another .polyonga project to the open project.",
            object(json!({ "path": path }), &["path"]),
        ),
    ]
}
