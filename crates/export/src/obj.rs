//! Wavefront OBJ with a material library. Transforms are baked into the vertices.

use crate::Selection;
use glam::Mat3;
use polyonga_core::{Document, Evaluator};
use std::collections::BTreeSet;
use std::fmt::Write;

/// Returns the OBJ and MTL texts.
pub fn encode(doc: &Document, selection: &Selection, material_file: &str) -> (String, String) {
    let mut obj = format!("# polyonga\nmtllib {material_file}\n");
    let mut used = BTreeSet::new();
    let (mut vertex_base, mut normal_base) = (1, 1);
    // Writing to a String cannot fail, so the results are ignored below.
    for instance in Evaluator::default().scene(doc) {
        let Some(object) = doc.get(instance.id).filter(|o| selection.contains(o.id)) else { continue };
        let mut mesh = instance.mesh.baked();
        mesh.transform(instance.world);
        let _ = writeln!(obj, "o {}_{}", token(&object.name), object.id.0);
        for p in &mesh.positions {
            let _ = writeln!(obj, "v {:.6} {:.6} {:.6}", p.x, p.y, p.z);
        }
        // Flat faces need one normal, smooth ones a normal for every corner.
        let is_smooth = instance.mesh.normals.is_some();
        let to_world = Mat3::from_mat4(instance.world).inverse().transpose();
        let mut first_normals = Vec::with_capacity(mesh.faces.len());
        for f in 0..mesh.faces.len() {
            first_normals.push(normal_base);
            let corners = if is_smooth { &mesh.faces[f].verts[..] } else { &[0] };
            for &v in corners {
                let n = if is_smooth {
                    (to_world * instance.mesh.normal(f, v)).normalize_or_zero()
                } else {
                    mesh.face_normal(f)
                };
                let _ = writeln!(obj, "vn {:.5} {:.5} {:.5}", n.x, n.y, n.z);
                normal_base += 1;
            }
        }
        let mut order: Vec<usize> = (0..mesh.faces.len()).collect();
        order.sort_by_key(|&f| instance.mesh.swatches[f]);
        let mut current = None;
        for f in order {
            let swatch = instance.mesh.swatches[f];
            if current != Some(swatch) {
                current = Some(swatch);
                used.insert(swatch);
                let _ = writeln!(obj, "usemtl {}", token(&doc.palette.get(swatch).name));
            }
            obj.push('f');
            for (i, v) in mesh.faces[f].verts.iter().enumerate() {
                let normal = first_normals[f] + if is_smooth { i } else { 0 };
                let _ = write!(obj, " {}//{normal}", v + vertex_base);
            }
            obj.push('\n');
        }
        vertex_base += mesh.positions.len() as u32;
    }
    let mut mtl = String::from("# polyonga\n");
    for swatch in used.into_iter().map(|s| doc.palette.get(s)) {
        let [r, g, b] = swatch.color.0.map(|c| c as f32 / 255.0);
        let shine = (1.0 - swatch.roughness).powi(2) * 900.0;
        let e = swatch.emissive;
        let opacity = if swatch.is_solid() { String::new() } else { format!("d {}\n", swatch.opacity) };
        let _ = writeln!(
            mtl,
            "newmtl {}\nKd {r:.4} {g:.4} {b:.4}\nKe {:.4} {:.4} {:.4}\nNs {shine:.1}\nPm {}\nPr {}\n{opacity}",
            token(&swatch.name),
            r * e,
            g * e,
            b * e,
            swatch.metallic,
            swatch.roughness
        );
    }
    (obj, mtl)
}

/// OBJ names end at whitespace.
fn token(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join("_")
}
