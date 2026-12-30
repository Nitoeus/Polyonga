use crate::text::LocalText;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// Upper limit that keeps palette indices inside the renderer's color table.
pub const MAX_SWATCHES: usize = 256;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rgb(pub [u8; 3]);

impl Rgb {
    pub fn parse(text: &str) -> Option<Self> {
        let hex = text.strip_prefix('#')?;
        if hex.len() != 6 || !hex.is_ascii() {
            return None;
        }
        let part = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
        Some(Self([part(0)?, part(2)?, part(4)?]))
    }

    pub fn hex(self) -> String {
        let [r, g, b] = self.0;
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    /// The closest color to one that is measured like light.
    pub fn from_linear(color: [f32; 3]) -> Self {
        let srgb = |c: f32| if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
        Self(color.map(|c| (srgb(c.clamp(0.0, 1.0)) * 255.0).round() as u8))
    }

    pub fn linear(self) -> [f32; 3] {
        self.0.map(|c| {
            let c = c as f32 / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        })
    }
}

impl Serialize for Rgb {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.hex())
    }
}

impl<'de> Deserialize<'de> for Rgb {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        Self::parse(&text).ok_or_else(|| D::Error::custom(format!("'{text}' is not a #rrggbb color")))
    }
}

/// One material: a color plus how it reflects light.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Swatch {
    pub name: String,
    pub color: Rgb,
    #[serde(default)]
    pub metallic: f32,
    #[serde(default = "default_roughness")]
    pub roughness: f32,
    #[serde(default)]
    pub emissive: f32,
    /// 1 is solid; below that things behind the surface show through.
    #[serde(default = "solid", skip_serializing_if = "is_solid")]
    pub opacity: f32,
}

fn solid() -> f32 {
    1.0
}

fn is_solid(opacity: &f32) -> bool {
    *opacity >= 1.0
}

/// Least opacity, so that nothing disappears by accident.
pub const MIN_OPACITY: f32 = 0.05;

/// Ready-made surfaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Finish {
    Matte,
    Metal,
    Glass,
    Glow,
}

impl Finish {
    pub const ALL: [Self; 4] = [Self::Matte, Self::Metal, Self::Glass, Self::Glow];

    pub fn id(self) -> &'static str {
        match self {
            Self::Matte => "matte",
            Self::Metal => "metal",
            Self::Glass => "glass",
            Self::Glow => "glow",
        }
    }

    /// Metal, roughness, glow and opacity.
    fn values(self) -> [f32; 4] {
        match self {
            Self::Matte => [0.0, default_roughness(), 0.0, 1.0],
            Self::Metal => [0.9, 0.3, 0.0, 1.0],
            Self::Glass => [0.0, 0.1, 0.0, 0.35],
            Self::Glow => [0.0, default_roughness(), 1.0, 1.0],
        }
    }
}

fn default_roughness() -> f32 {
    0.85
}

impl Swatch {
    pub fn new(name: impl Into<String>, color: Rgb) -> Self {
        let roughness = default_roughness();
        Self { name: name.into(), color, metallic: 0.0, roughness, emissive: 0.0, opacity: 1.0 }
    }

    pub fn is_solid(&self) -> bool {
        is_solid(&self.opacity)
    }

    /// The ready-made surface with exactly these values.
    pub fn finish(&self) -> Option<Finish> {
        let values = [self.metallic, self.roughness, self.emissive, self.opacity];
        Finish::ALL.into_iter().find(|f| f.values() == values)
    }

    pub fn set_finish(&mut self, finish: Finish) {
        [self.metallic, self.roughness, self.emissive, self.opacity] = finish.values();
    }

    /// Keeps the values in the range that the renderer and other programs expect.
    pub fn limit(&mut self) {
        self.metallic = self.metallic.clamp(0.0, 1.0);
        self.roughness = self.roughness.clamp(0.0, 1.0);
        self.emissive = self.emissive.clamp(0.0, 4.0);
        self.opacity = self.opacity.clamp(MIN_OPACITY, 1.0);
    }
}

/// Colors of the built-in palette exist in every project.
fn is_standard(name: &str) -> bool {
    BUILTIN.swatches.iter().any(|s| s.name == name)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Palette {
    pub swatches: Vec<Swatch>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PalettePreset {
    pub id: String,
    pub name: LocalText,
    /// Colors that differ from the classic palette, by swatch name.
    colors: BTreeMap<String, Rgb>,
}

#[derive(Deserialize)]
struct PaletteFile {
    swatches: Vec<Swatch>,
    presets: Vec<PalettePreset>,
}

static BUILTIN: LazyLock<PaletteFile> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../assets/palettes.json")).expect("built-in palettes.json is valid")
});

impl Default for Palette {
    fn default() -> Self {
        Self { swatches: BUILTIN.swatches.clone() }
    }
}

impl Palette {
    pub fn presets() -> &'static [PalettePreset] {
        &BUILTIN.presets
    }

    pub fn find(&self, name: &str) -> Option<u16> {
        self.swatches.iter().position(|s| s.name == name).map(|i| i as u16)
    }

    pub fn get(&self, index: u16) -> &Swatch {
        self.swatches.get(index as usize).unwrap_or(&self.swatches[0])
    }

    /// Index of a solid swatch with this exact color, added when missing.
    pub fn find_or_add(&mut self, color: Rgb) -> Result<u16, String> {
        if let Some(i) = self.swatches.iter().position(|s| s.color == color && s.is_solid()) {
            return Ok(i as u16);
        }
        self.push(Swatch::new(color.hex(), color))
    }

    /// Repairs or rejects values from a file.
    pub fn validate(&mut self) -> Result<(), String> {
        if self.swatches.is_empty() {
            return Err("the palette is empty".into());
        }
        if self.swatches.len() > MAX_SWATCHES {
            return Err(format!("the palette has more than {MAX_SWATCHES} colors"));
        }
        self.swatches.iter_mut().for_each(Swatch::limit);
        Ok(())
    }

    /// Name that finds the same color again in any project. Colors of the user can have the
    /// same name with another color there, so only standard colors go by their name.
    pub fn portable_name(&self, index: u16) -> String {
        let swatch = self.get(index);
        if is_standard(&swatch.name) { swatch.name.clone() } else { swatch.color.hex() }
    }

    /// Index of a color from another project, added when missing. Standard colors follow
    /// the palette of this project.
    pub fn adopt(&mut self, swatch: &Swatch) -> Result<u16, String> {
        if let Some(i) = self.swatches.iter().position(|s| s == swatch) {
            return Ok(i as u16);
        }
        if let Some(i) = self.find(&swatch.name).filter(|_| is_standard(&swatch.name)) {
            return Ok(i);
        }
        self.push(swatch.clone())
    }

    /// Adds a color. Its name gets a number when it is taken.
    pub fn push(&mut self, mut swatch: Swatch) -> Result<u16, String> {
        if self.swatches.len() >= MAX_SWATCHES {
            return Err(format!("the palette is full ({MAX_SWATCHES} colors)"));
        }
        if self.find(&swatch.name).is_some() {
            let base = swatch.name.trim_end_matches(|c: char| c.is_ascii_digit());
            // A hex code as a name would be wrong with another number at its end.
            let base = if base.is_empty() || base.starts_with('#') { "color" } else { base };
            let free = (1..).map(|i| format!("{base}{i}")).find(|n| self.find(n).is_none());
            swatch.name = free.unwrap_or_default();
        }
        self.swatches.push(swatch);
        Ok((self.swatches.len() - 1) as u16)
    }

    /// Resolves a swatch name or a `#rrggbb` color.
    pub fn resolve(&mut self, name: &str) -> Result<u16, String> {
        if let Some(i) = self.find(name) {
            return Ok(i);
        }
        match Rgb::parse(name) {
            Some(color) => self.find_or_add(color),
            None => Err(format!("unknown color '{name}'; use a palette name or #rrggbb")),
        }
    }

    /// Recolors the standard swatches; colors added by the user stay as they are.
    pub fn apply_preset(&mut self, id: &str) -> Result<(), String> {
        let preset =
            BUILTIN.presets.iter().find(|p| p.id == id).ok_or_else(|| format!("unknown palette preset '{id}'"))?;
        for base in &BUILTIN.swatches {
            if let Some(swatch) = self.swatches.iter_mut().find(|s| s.name == base.name) {
                swatch.color = preset.colors.get(&base.name).copied().unwrap_or(base.color);
            }
        }
        Ok(())
    }
}
