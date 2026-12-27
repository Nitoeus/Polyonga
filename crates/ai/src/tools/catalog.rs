use super::ToolOutput;
use polyonga_core::Palette;
use polyonga_core::geometry::{Modifier, Shape};
use polyonga_core::library::Library;
use serde_json::{Value, json};

fn encode(value: impl serde::Serialize) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|e| format!("could not encode the catalog: {e}"))
}

pub fn get_catalog(palette: &Palette) -> Result<ToolOutput, String> {
    let mut shapes = Vec::new();
    for shape in Shape::all() {
        shapes.push(json!({ "defaults": encode(&shape)?, "color_slots": shape.slots() }));
    }
    let library = Library::load();
    let parts: Vec<String> =
        library.kits.iter().flat_map(|k| k.parts.iter().map(move |p| format!("{}/{}", k.id, p.id))).collect();
    let palette: Vec<Value> = palette.swatches.iter().map(|s| json!([s.name, s.color.hex()])).collect();
    Ok(ToolOutput::json(&json!({
        "units": "1 unit is 1 meter, y is up, models face +z",
        "shapes": shapes,
        "shape_notes": {
            "cylinder": "top_radius 0 makes a cone; few sides make prisms and pyramids",
            "sphere": "coverage 0.5 makes a dome",
            "roof": "ridge 1 gable, 0 pyramid, between hip; the ridge runs along z",
            "extrude": "points is an outline [x, y], extruded along z",
            "lathe": "points is a profile [radius, height] turned around y",
            "pipe": "points is a path [x, y, z]",
            "rock": "seeded lumps, also good for foliage and clouds",
        },
        "modifiers": encode(Modifier::all())?,
        "palette": palette,
        "palette_presets": Palette::presets().iter().map(|p| &p.id).collect::<Vec<_>>(),
        "parts": parts,
    })))
}
