//! Edges that show the form of a mesh.

use polyonga_geometry::topology::{EdgeMap, feature_edges, unique_edges};
use polyonga_geometry::{Mesh, Shape};

/// The same edges, found one by one.
fn slowly(mesh: &Mesh, angle: f32) -> Vec<(u32, u32)> {
    let map = EdgeMap::new(mesh);
    let is_shown = |&(a, b): &(u32, u32)| match (map.face(a, b), map.face(b, a)) {
        (Some(f), Some(g)) => {
            mesh.face_normal(f).dot(mesh.face_normal(g)) < angle.cos() || mesh.sharp.contains(&(a, b))
        }
        _ => true,
    };
    unique_edges(mesh).into_iter().filter(is_shown).collect()
}

#[test]
fn feature_edges_are_the_same_on_whole_and_broken_meshes() {
    for shape in Shape::all() {
        let whole = shape.build();
        let mut open = whole.clone();
        open.faces.remove(0);
        let mut crowded = whole.clone();
        crowded.faces.extend(whole.faces.iter().take(5).cloned());
        let mut turned = whole.clone();
        turned.faces.iter_mut().step_by(3).for_each(|f| f.verts.reverse());
        let mut pinched = whole.clone();
        pinched.faces[0].verts.insert(1, whole.faces[0].verts[0]);
        let mut marked = whole.clone();
        marked.sharp.extend(unique_edges(&whole).into_iter().step_by(4));
        for (mesh, name) in [whole, open, crowded, turned, pinched, marked]
            .iter()
            .zip(["whole", "open", "crowded", "turned", "pinched", "marked"])
        {
            for angle in [0.0f32, 0.49, 1.2] {
                assert_eq!(feature_edges(mesh, angle), slowly(mesh, angle), "{} {name} {angle}", shape.kind());
            }
        }
    }
}
