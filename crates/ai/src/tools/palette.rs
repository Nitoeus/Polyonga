//! The colors of the project.

use super::schema::{ToolDef, about, list, object, one_of, range, text};
use super::{ToolOutput, Toolbox};
use polyonga_core::Finish;
use polyonga_core::palette::{MIN_OPACITY, Rgb};
use serde::Deserialize;
use serde_json::json;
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
    opacity: Option<f32>,
    finish: Option<Finish>,
}

pub(super) fn definition() -> ToolDef {
    let swatch = json!({
        "name": text(),
        "color": about(text(), "#rrggbb"),
        "metallic": range(0, 1),
        "roughness": range(0, 1),
        "emissive": range(0, 4),
        "opacity": range((f64::from(MIN_OPACITY) * 100.0).round() / 100.0, 1),
        "finish": one_of(&["matte", "metal", "glass", "glow"]),
    });
    ToolDef::edits(
        "set_palette",
        "Applies a preset or changes palette colors; objects that use them follow.",
        object(
            json!({
                "preset": text(),
                "swatches": about(
                    list(object(swatch, &["name"])),
                    "{\"name\":\"red\",\"color\":\"#c83232\",\"finish\":\"matte, metal, glass or glow\"}. Also metallic, roughness, emissive, opacity.",
                ),
            }),
            &[],
        ),
    )
}

impl Toolbox {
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
                if let Some(finish) = update.finish {
                    swatch.set_finish(finish);
                }
                swatch.metallic = update.metallic.unwrap_or(swatch.metallic);
                swatch.roughness = update.roughness.unwrap_or(swatch.roughness);
                swatch.emissive = update.emissive.unwrap_or(swatch.emissive);
                swatch.opacity = update.opacity.unwrap_or(swatch.opacity);
                swatch.limit();
            }
            Ok(())
        })?;
        Ok(ToolOutput::text("palette changed"))
    }
}
