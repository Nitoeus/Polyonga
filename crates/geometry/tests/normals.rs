use glam::Vec3;
use polyonga_geometry::check::check;
use polyonga_geometry::normals::{DEFAULT_SMOOTH, Normals};
use polyonga_geometry::shape::{Cylinder, RoundedBox, Sphere};
use polyonga_geometry::{Mesh, Shape};

fn corners(mesh: &Mesh) -> impl Iterator<Item = (usize, u32)> + '_ {
    mesh.faces.iter().enumerate().flat_map(|(f, face)| face.verts.iter().map(move |&v| (f, v)))
}

#[test]
fn sharp_edges_stay_sharp() {
    let mesh = Shape::Box(Default::default()).build();
    let normals = Normals::smooth(&mesh, DEFAULT_SMOOTH);
    assert!(corners(&mesh).all(|(f, v)| normals.at(&mesh, f, v).abs_diff_eq(mesh.face_normal(f), 1e-6)));
    // Above the angle of its edges, the box is smooth all around.
    let normals = Normals::smooth(&mesh, 90.0);
    assert!(corners(&mesh).all(|(f, v)| (normals.at(&mesh, f, v).dot(mesh.face_normal(f)) - 0.577).abs() < 0.01));
}

#[test]
fn a_cylinder_is_round_with_flat_ends() {
    for sides in [8, 12, 32] {
        let mesh = Shape::Cylinder(Cylinder { sides, ..Default::default() }).build();
        let normals = Normals::smooth(&mesh, DEFAULT_SMOOTH);
        for (f, v) in corners(&mesh) {
            let flat = mesh.face_normal(f);
            let outwards = (mesh.positions[v as usize] * Vec3::new(1.0, 0.0, 1.0)).normalize();
            let wanted = if flat.y.abs() > 0.5 { flat } else { outwards };
            assert!(normals.at(&mesh, f, v).abs_diff_eq(wanted, 1e-4), "{sides} sides");
        }
    }
}

#[test]
fn a_sphere_points_away_from_its_center() {
    let mesh = Shape::Sphere(Sphere { segments: 24, rings: 16, ..Default::default() }).build();
    let center = mesh.bounds().center();
    let normals = Normals::smooth(&mesh, DEFAULT_SMOOTH);
    for (f, v) in corners(&mesh) {
        let outwards = (mesh.positions[v as usize] - center).normalize();
        assert!(normals.at(&mesh, f, v).dot(outwards) > 0.995);
    }
}

#[test]
fn every_shape_has_usable_normals() {
    for shape in Shape::all() {
        let mesh = shape.build();
        for angle in [1.0, DEFAULT_SMOOTH, 180.0] {
            let normals = Normals::smooth(&mesh, angle);
            assert!(corners(&mesh).all(|(f, v)| normals.at(&mesh, f, v).is_normalized()), "{}", shape.kind());
        }
    }
}

#[test]
fn a_rounded_box_keeps_its_size_and_is_closed() {
    let size = Vec3::new(1.6, 0.8, 1.2);
    for rounds in 1..=8 {
        for radius in [0.02, 0.15, 0.39] {
            let mesh = Shape::RoundedBox(RoundedBox { size, radius, rounds }).build();
            let bounds = mesh.bounds();
            assert!(check(&mesh).is_clean(), "{rounds} rounds, radius {radius}");
            assert!(bounds.size().abs_diff_eq(size, 1e-4) && bounds.min.y.abs() < 1e-5);
        }
    }
    // Half of the shortest side is the largest possible radius.
    let mesh = Shape::RoundedBox(RoundedBox { size, radius: 5.0, rounds: 4 }).build();
    assert!(check(&mesh).is_clean());
    assert!(mesh.bounds().size().abs_diff_eq(size, 0.01), "{}", mesh.bounds().size());
}
