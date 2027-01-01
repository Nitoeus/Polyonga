use super::{ToolOutput, topics};
use polyonga_core::geometry::{Modifier, Shape};
use polyonga_core::library::Library;
use polyonga_core::{Palette, Swatch};
use serde::Deserialize;
use serde_json::{Map, Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GetCatalog {
    topic: Option<String>,
}

/// Settings by the name of the shape or modifier. `type` only stays where it is another one.
fn settings(name: &str, value: impl serde::Serialize) -> Result<Value, String> {
    let mut value = serde_json::to_value(value).map_err(|e| format!("could not encode the catalog: {e}"))?;
    if let Some(fields) = value.as_object_mut().filter(|fields| fields["type"] == name) {
        fields.shift_remove("type");
    }
    Ok(value)
}

pub fn get_catalog(args: GetCatalog, palette: &Palette) -> Result<ToolOutput, String> {
    if let Some(topic) = args.topic {
        return topics::find(&topic).map(ToolOutput::text);
    }
    let (mut shapes, mut slots) = (Map::new(), Map::<String, Value>::new());
    for shape in Shape::all() {
        shapes.insert(shape.kind().into(), settings(shape.kind(), &shape)?);
        let names = slots.entry(shape.slots().join(", ")).or_insert_with(|| json!([]));
        names.as_array_mut().into_iter().for_each(|names| names.push(json!(shape.kind())));
    }
    let mut modifiers = Map::new();
    for modifier in Modifier::all() {
        modifiers.insert(modifier.kind().into(), settings(modifier.kind(), &modifier)?);
    }
    let kits = Library::load().kits;
    let parts: Map<_, _> =
        kits.iter().map(|k| (k.id.clone(), k.parts.iter().map(|p| p.id.as_str()).collect())).collect();
    let color = |s: &Swatch| match s.is_solid() {
        true => s.color.hex(),
        false => format!("{}, opacity {}", s.color.hex(), s.opacity),
    };
    let palette: Map<_, _> = palette.swatches.iter().map(|s| (s.name.clone(), json!(color(s)))).collect();
    Ok(ToolOutput::json(json!({
        "units": "1 unit is 1 meter, y is up, models face +z",
        "shapes": shapes,
        "shape_notes": {
            "use": "{\"type\":\"box\",\"size\":[1,2,1]}; these are the defaults",
            "rounded_box": "1 to 8 rounds; smooth by default",
            "cylinder": "top_radius 0 makes a cone; few sides make prisms and pyramids",
            "sphere": "coverage 0.5 makes a dome",
            "roof": "ridge 1 gable, 0 pyramid, between hip; the ridge runs along z",
            "extrude": "outline [x, y], extruded along z",
            "lathe": "profile [radius, height] turned around y",
            "pipe": "path [x, y, z]",
            "text": "solid letters in one or more lines; font is a name like Arial or an absolute path",
            "rock": "also good for foliage and clouds",
        },
        "color_slots": slots,
        "modifiers": modifiers,
        "modifier_notes": {
            "bevel": "rounds 1 cuts edges flat, up to 8 makes them round",
            "mirror": "moves the shape by offset and adds a copy on the other side of the origin, so the object is in the middle of both",
            "radial_array": "also around the origin",
            "subdivide": "smooth true rounds the whole shape; crease keeps edges sharper than that many degrees",
            "decimate": "ratio is the part of the triangles that stays",
        },
        "palette": palette,
        "palette_presets": Palette::presets().iter().map(|p| &p.id).collect::<Vec<_>>(),
        "parts": { "use": "kit/part, such as nature/tree", "kits": parts },
    })))
}
