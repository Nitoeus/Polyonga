//! Sliding rows of edges along the faces beside them.

use glam::{Vec3, vec3};
use polyonga_geometry::check::check;
use polyonga_geometry::edit::{edge_loop, slide_way};
use polyonga_geometry::topology::unique_edges;
use polyonga_geometry::{Axis, Mesh, MeshOp, Plane, Shape};

fn cube() -> Mesh {
    Shape::Box(Default::default()).build()
}

/// A cube with a row of edges around it at this height.
fn banded(height: f32) -> (Mesh, Vec<(u32, u32)>) {
    let mesh = cube();
    let at = |v: u32| mesh.positions[v as usize];
    let edge = unique_edges(&mesh).into_iter().find(|&(a, b)| (at(a).y - at(b).y).abs() > 0.5).unwrap();
    let position = if at(edge.0).y < at(edge.1).y { height } else { 1.0 - height };
    let mesh = MeshOp::LoopCut { edge, position }.apply(&mesh).unwrap().mesh;
    let edges = level(&mesh, height);
    (mesh, edges)
}

/// Edges that lie flat at this height.
fn level(mesh: &Mesh, height: f32) -> Vec<(u32, u32)> {
    let is_at = |v: u32| (mesh.positions[v as usize].y - height).abs() < 1e-4;
    unique_edges(mesh).into_iter().filter(|&(a, b)| is_at(a) && is_at(b)).collect()
}

fn slide(mesh: &Mesh, edges: &[(u32, u32)], position: f32) -> Result<Mesh, String> {
    Ok(MeshOp::SlideEdges { edges: edges.to_vec(), position }.apply(mesh)?.mesh)
}

fn heights(mesh: &Mesh, edges: &[(u32, u32)]) -> Vec<f32> {
    edges.iter().flat_map(|&(a, b)| [a, b]).map(|v| mesh.positions[v as usize].y).collect()
}

#[test]
fn a_row_moves_between_its_neighbors() {
    let (mesh, edges) = banded(0.4);
    assert_eq!(edges.len(), 4);
    for (position, height) in [(0.5, 0.7), (-0.5, 0.2), (0.0, 0.4), (0.95, 0.97), (3.0, 0.97)] {
        let result = MeshOp::SlideEdges { edges: edges.clone(), position }.apply(&mesh).unwrap();
        assert!(heights(&result.mesh, &edges).iter().all(|y| (y - height).abs() < 1e-5), "{position}");
        assert_eq!(result.edges.len(), 4, "they stay selected");
        assert!(check(&result.mesh).is_clean());
        // The sides are flat, so nothing but the lines changes.
        assert!((result.mesh.volume() - 1.0).abs() < 1e-5);
    }
    let way = slide_way(&mesh, &edges).unwrap();
    assert!((way.high.unwrap() - vec3(0.0, 0.6, 0.0)).length() < 1e-5);
    assert!((way.low.unwrap() - vec3(0.0, -0.4, 0.0)).length() < 1e-5);
}

#[test]
fn the_direction_does_not_depend_on_the_order() {
    let (mesh, mut edges) = banded(0.5);
    let expected = slide(&mesh, &edges, 0.4).unwrap();
    edges.reverse();
    edges.iter_mut().for_each(|e| *e = (e.1, e.0));
    assert_eq!(slide(&mesh, &edges, 0.4).unwrap().positions, expected.positions);
}

#[test]
fn edges_with_one_open_side_can_go_back_to_their_place() {
    let mesh = Shape::Cylinder(Default::default()).build();
    let height = mesh.bounds().max.y;
    let rim = |v: u32| mesh.positions[v as usize].y > height - 1e-4;
    let ends = |f: &polyonga_geometry::Face| f.verts.iter().copied().filter(|&v| rim(v)).collect::<Vec<_>>();
    let edge = mesh.faces.iter().map(ends).find(|e| e.len() == 2).map(|e| (e[0], e[1])).unwrap();
    assert!(slide(&mesh, &[edge], 0.5).is_err(), "the cap has no way");
    for position in [0.0, -0.0] {
        assert_eq!(slide(&mesh, &[edge], position).unwrap().positions, mesh.positions);
    }
}

#[test]
fn a_single_edge_takes_its_faces_along() {
    let (mesh, edges) = banded(0.5);
    let moved = slide(&mesh, &edges[..1], 0.5).unwrap();
    let raised = moved.positions.iter().filter(|p| (p.y - 0.75).abs() < 1e-5).count();
    assert_eq!(raised, 2);
    assert!(check(&moved).open_edges.is_empty());
}

#[test]
fn rings_of_round_shapes_slide_as_one() {
    let mesh = Shape::Cylinder(Default::default()).build();
    let at = |v: u32| mesh.positions[v as usize];
    let edge = unique_edges(&mesh).into_iter().find(|&(a, b)| (at(a).y - at(b).y).abs() > 0.5).unwrap();
    let cut = MeshOp::LoopCut { edge, position: 0.5 }.apply(&mesh).unwrap();
    let height = mesh.bounds().size().y;
    let ring = edge_loop(&cut.mesh, level(&cut.mesh, height * 0.5)[0]);
    let moved = slide(&cut.mesh, &ring, 0.5).unwrap();
    assert!(heights(&moved, &ring).iter().all(|y| (y - height * 0.75).abs() < 1e-4));
    assert!(check(&moved).is_clean());
}

#[test]
fn tells_why_edges_cannot_slide() {
    let mesh = cube();
    let all = unique_edges(&mesh);
    let error = slide(&mesh, &all, 0.3).unwrap_err();
    assert!(error.contains("rows"), "{error}");

    let cone = Shape::all().into_iter().find(|s| s.kind() == "cone").unwrap().build();
    let triangle = cone.faces.iter().find(|f| f.verts.len() == 3).expect("a cone has a tip");
    let tip = triangle
        .verts
        .iter()
        .copied()
        .max_by(|&a, &b| cone.positions[a as usize].y.total_cmp(&cone.positions[b as usize].y));
    let edge = triangle.edges().find(|e| Some(e.0) == tip).unwrap();
    let error = slide(&cone, &[edge], 0.3).unwrap_err();
    assert!(error.contains("four corners"), "{error}");
    assert!(slide(&mesh, &[], 0.3).is_err());
}

#[test]
fn both_sides_slide_with_symmetry() {
    let mesh = Shape::Box(Default::default()).build();
    let plane = Plane::middle(&mesh, Axis::X);
    let at = |v: u32| mesh.positions[v as usize];
    let is_right_top = |&(a, b): &(u32, u32)| [a, b].iter().all(|&v| at(v).x > 0.1 && at(v).y > 0.5);
    let edge = unique_edges(&mesh).into_iter().find(is_right_top).unwrap();
    let moved = MeshOp::SlideEdges { edges: vec![edge], position: -0.25 }.apply_symmetric(&mesh, Some(plane)).unwrap();
    assert!(plane.twins(&moved.mesh).iter().all(Option::is_some), "{:?}", moved.mesh.positions);
    let changed = moved.mesh.positions.iter().zip(&mesh.positions).filter(|(a, b)| a.distance(**b) > 1e-4).count();
    assert_eq!(changed, 4);
    assert!(moved.mesh.positions.iter().all(|p| Vec3::is_finite(*p)));
}
