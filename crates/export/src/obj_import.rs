//! Reads Wavefront OBJ models with the colors of their material library.

use glam::Vec3;
use polyonga_core::geometry::{Mesh, Shape};
use polyonga_core::palette::Rgb;
use polyonga_core::{Document, Object, Palette, Swatch};
use std::collections::HashMap;
use std::path::Path;

/// Larger models would make editing too slow.
pub(crate) const MAX_FACES: usize = 200_000;

pub fn load(path: &Path) -> Result<Document, String> {
    // Names in old files are not always UTF-8, and only the numbers have to be right.
    let read = |path: &Path| std::fs::read(path).map(|b| String::from_utf8_lossy(&b).into_owned());
    let text = read(path).map_err(|e| format!("could not read {}: {e}", path.display()))?;
    let mut materials = HashMap::new();
    for name in text.lines().filter_map(|l| l.trim().strip_prefix("mtllib ")) {
        // Only a plain name next to the model, not a path to somewhere else.
        let Some(name) = Path::new(name.trim()).file_name() else { continue };
        match read(&path.with_file_name(name)) {
            Ok(text) => materials.extend(parse_materials(&text)),
            Err(e) => polyonga_core::log::write(format!("materials {}: {e}", name.display())),
        }
    }
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    parse(&text, &materials, &name)
}

/// Colors of a material library by name.
pub fn parse_materials(text: &str) -> HashMap<String, Swatch> {
    let mut out: HashMap<String, Swatch> = HashMap::new();
    let mut current = String::new();
    for line in text.lines() {
        let (key, rest) = split(line);
        if key == "newmtl" {
            current = rest.to_owned();
            out.insert(current.clone(), Swatch::new(rest, Rgb([200; 3])));
            continue;
        }
        let Some(swatch) = out.get_mut(&current) else { continue };
        let numbers: Vec<f32> = rest.split_whitespace().map_while(|n| n.parse().ok()).collect();
        match (key, &numbers[..]) {
            ("Kd", [r, g, b, ..]) => swatch.color = Rgb([r, g, b].map(|c| (c * 255.0).round() as u8)),
            ("Pm", [metallic, ..]) => swatch.metallic = *metallic,
            ("Pr", [roughness, ..]) => swatch.roughness = *roughness,
            ("d", [opacity, ..]) => swatch.opacity = *opacity,
            _ => {}
        }
        swatch.limit();
    }
    out
}

/// Keyword and value of a line.
fn split(line: &str) -> (&str, &str) {
    let line = line.split('#').next().unwrap_or_default().trim();
    line.split_once(char::is_whitespace).map_or((line, ""), |(key, rest)| (key, rest.trim()))
}

struct Builder<'a> {
    doc: Document,
    materials: &'a HashMap<String, Swatch>,
    points: Vec<Vec3>,
    name: String,
    mesh: Mesh,
    /// Vertex of the current mesh for each point of the file.
    used: HashMap<u32, u32>,
    colors: Vec<u16>,
    slot: u16,
    faces: usize,
}

pub fn parse(text: &str, materials: &HashMap<String, Swatch>, name: &str) -> Result<Document, String> {
    let mut doc = Document::default();
    doc.name = name.to_owned();
    let mut b = Builder {
        doc,
        materials,
        points: Vec::new(),
        name: name.to_owned(),
        mesh: Mesh::default(),
        used: HashMap::new(),
        colors: Vec::new(),
        slot: 0,
        faces: 0,
    };
    // Files without objects often use groups for the same purpose.
    let has_objects = text.lines().any(|l| split(l).0 == "o");
    for (i, line) in text.lines().enumerate() {
        let (key, rest) = split(line);
        let result = match key {
            "v" => b.point(rest),
            "f" => b.face(rest),
            "usemtl" => b.material(rest),
            "o" => b.next_object(rest),
            "g" if !has_objects => b.next_object(rest),
            _ => Ok(()),
        };
        result.map_err(|e| format!("line {}: {e}", i + 1))?;
    }
    b.finish_object()?;
    if b.doc.is_empty() {
        return Err("the file has no faces".into());
    }
    Ok(b.doc)
}

impl Builder<'_> {
    fn point(&mut self, text: &str) -> Result<(), String> {
        let mut numbers = text.split_whitespace().map(|n| n.parse::<f32>().ok().filter(|n| n.abs() < 1e9));
        let mut next = || numbers.next().flatten().ok_or("a point needs three numbers");
        self.points.push(Vec3::new(next()?, next()?, next()?));
        Ok(())
    }

    fn face(&mut self, text: &str) -> Result<(), String> {
        self.faces += 1;
        if self.faces > MAX_FACES {
            return Err(format!("the model has more than {MAX_FACES} faces"));
        }
        if self.colors.is_empty() {
            self.material("")?;
        }
        let mut verts: Vec<u32> = Vec::new();
        for corner in text.split_whitespace() {
            // Only the point counts, not the texture and the normal behind the slashes.
            let index: i64 =
                corner.split('/').next().unwrap_or_default().parse().map_err(|_| "a face has a bad number")?;
            // Negative numbers count back from the last point.
            let index = if index < 0 { self.points.len() as i64 + index } else { index - 1 };
            let point = usize::try_from(index).ok().and_then(|i| self.points.get(i)).copied();
            let point = point.ok_or("a face uses a point that does not exist")?;
            let v = *self.used.entry(index as u32).or_insert_with(|| self.mesh.push_vertex(point));
            if !verts.contains(&v) {
                verts.push(v);
            }
        }
        if verts.len() >= 3 {
            self.mesh.push_face(verts, self.slot);
        }
        Ok(())
    }

    fn material(&mut self, name: &str) -> Result<(), String> {
        let palette = &mut self.doc.palette;
        let swatch = match self.materials.get(name) {
            Some(swatch) => adopt(palette, swatch),
            None => palette.find(name).unwrap_or(0),
        };
        let slot = self.colors.iter().position(|&c| c == swatch).unwrap_or_else(|| {
            self.colors.push(swatch);
            self.colors.len() - 1
        });
        self.slot = slot as u16;
        Ok(())
    }

    fn next_object(&mut self, name: &str) -> Result<(), String> {
        self.finish_object()?;
        if !name.is_empty() {
            self.name = name.to_owned();
        }
        Ok(())
    }

    /// Turns the faces so far into an object that rests on its origin.
    fn finish_object(&mut self) -> Result<(), String> {
        self.used.clear();
        let mut mesh = std::mem::take(&mut self.mesh);
        if mesh.faces.is_empty() {
            return Ok(());
        }
        mesh.drop_unused();
        let bounds = mesh.bounds();
        let origin = bounds.center().with_y(bounds.min.y);
        mesh.translate(-origin);
        let mut object = Object::new(self.name.clone(), Some(Shape::Mesh(mesh.into())));
        object.transform.position = origin;
        // The material goes on in the next object, so its slot stays.
        object.colors.clone_from(&self.colors);
        self.doc.add(object).map(|_| ())
    }
}

/// Uses the closest color when the palette is full.
fn adopt(palette: &mut Palette, swatch: &Swatch) -> u16 {
    if let Some(i) = palette.swatches.iter().position(|s| s.color == swatch.color) {
        return i as u16;
    }
    palette.push(swatch.clone()).unwrap_or_else(|_| closest(palette, swatch))
}

pub(crate) fn closest(palette: &Palette, swatch: &Swatch) -> u16 {
    let distance = |s: &Swatch| (0..3).map(|i| i32::from(s.color.0[i].abs_diff(swatch.color.0[i])).pow(2)).sum::<i32>();
    let closest = palette.swatches.iter().enumerate().min_by_key(|(_, s)| distance(s));
    closest.map_or(0, |(i, _)| i as u16)
}
