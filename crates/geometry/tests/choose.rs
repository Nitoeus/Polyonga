//! Faces that are like others.

use polyonga_geometry::edit::Likeness;
use polyonga_geometry::shape::Sphere;
use polyonga_geometry::{Mesh, Shape};
use std::collections::BTreeSet;

/// A ball with enough faces to look in every direction.
fn ball() -> Mesh {
    Shape::Sphere(Sphere { segments: 96, rings: 64, ..Sphere::default() }).build()
}

#[test]
fn directions_are_found_on_all_sides() {
    let mesh = ball();
    let normals: Vec<_> = (0..mesh.faces.len()).map(|f| mesh.face_normal(f)).collect();
    let limit = 2.0_f32.to_radians().cos();
    for step in [1, 97, 1500] {
        let selected: BTreeSet<usize> = (0..normals.len()).step_by(step).collect();
        let found = Likeness::Direction.faces(&mesh, &selected);
        let is_like = |f: &usize| selected.iter().any(|&s| normals[s].dot(normals[*f]) >= limit);
        let wanted: BTreeSet<usize> = (0..normals.len()).filter(is_like).collect();
        // Those right at the limit may go either way.
        let differs = found.symmetric_difference(&wanted).count();
        assert!(differs * 200 <= wanted.len(), "{differs} of {}", wanted.len());
        assert!(found.is_superset(&selected));
    }
}
