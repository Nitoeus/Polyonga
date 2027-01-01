//! Tools that read or write files.

use super::schema::{ToolDef, about, flag, ids, light, number, object, one_of, range, text, whole};
use serde_json::json;

pub(super) fn definitions() -> Vec<ToolDef> {
    let path = text;
    let discard = || about(flag(), "Ask the user first.");
    vec![
        ToolDef::files(
            "save_picture",
            "Saves a square PNG: a picture, sprites from several directions, or an animation of the turning model.",
            object(
                json!({
                    "path": path(),
                    "size": about(whole(16, 2048), "Pixels."),
                    "directions": whole(1, 16),
                    "turn_seconds": range(1, 20),
                    "yaw": number(),
                    "pitch": range(-90, 90),
                    "opaque": flag(),
                    "shadow": flag(),
                    "light": light(),
                    "ids": ids(),
                    "overwrite": flag(),
                }),
                &["path"],
            ),
        )
        .more(&["directions", "turn_seconds", "yaw", "pitch", "opaque", "shadow", "light", "size", "ids"]),
        ToolDef::files("new_project", "Starts an empty project.", object(json!({ "discard_changes": discard() }), &[])),
        ToolDef::files(
            "open_project",
            "Opens a .polyonga file.",
            object(
                json!({
                    "path": path(),
                    "example": one_of(&["village", "lantern", "walker"]),
                    "discard_changes": discard(),
                }),
                &[],
            ),
        )
        .more(&["example"]),
        ToolDef::files(
            "save_project",
            "Saves the .polyonga file.",
            object(json!({ "path": path(), "overwrite": flag() }), &[]),
        ),
        ToolDef::files(
            "save_part",
            "Saves objects as a ready-made part, for add_part.",
            object(
                json!({ "ids": ids(), "kit": text(), "name": text(), "overwrite": flag() }),
                &["ids", "kit", "name"],
            ),
        ),
        ToolDef::files(
            "export_model",
            "Exports .glb or .fbx for game engines, .obj, or .stl for 3D printing. engine sets good defaults for the rest.",
            object(
                json!({
                    "path": path(),
                    "ids": ids(),
                    "engine": one_of(&["any", "unity", "unreal", "godot"]),
                    "skeleton": about(flag(), "false: the current pose."),
                    "merge": flag(),
                    "pivot": one_of(&["keep", "bottom", "center"]),
                    "scale": range(0.001, 1000),
                    "levels": about(whole(0, 3), "Simpler files for far away."),
                    "collision": one_of(&["none", "box", "convex"]),
                    "collision_parts": flag(),
                    "overwrite": flag(),
                }),
                &["path"],
            ),
        )
        .more(&["skeleton", "merge", "pivot", "scale", "levels", "collision", "collision_parts", "ids"]),
        ToolDef::files(
            "import_model",
            "Adds a .glb, .fbx, .obj or .polyonga file to the project, or a kit of parts (.json).",
            object(json!({ "path": path() }), &["path"]),
        ),
    ]
}
