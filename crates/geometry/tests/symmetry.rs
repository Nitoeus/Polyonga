//! Editing both sides of a symmetric mesh, and lining points up.

use glam::{Vec3, vec3};
use polyonga_geometry::check::check;
use polyonga_geometry::topology::unique_edges;
use polyonga_geometry::{Axis, Mesh, MeshOp, Place, Plane, Shape};

fn shapes() -> Vec<Mesh> {
    let build = |s: Shape| s.build();
    vec![
        build(Shape::Box(Default::default())),
        build(Shape::Cylinder(Default::default())),
        build(Shape::Sphere(Default::default())),
        build(Shape::RoundedBox(Default::default())),
    ]
}

fn is_symmetric(mesh: &Mesh, plane: Plane) -> bool {
    plane.twins(mesh).iter().all(Option::is_some)
}

fn assert_good(mesh: &Mesh, plane: Plane, what: &str) {
    assert!(is_symmetric(mesh, plane), "{what} is lopsided");
    let report = check(mesh);
    assert!(report.is_clean(), "{what}: {report:?}");
}

#[test]
fn every_tool_works_on_both_sides() {
    for (n, mesh) in shapes().into_iter().enumerate() {
        for axis in [Axis::X, Axis::Z] {
            let plane = Plane::middle(&mesh, axis);
            assert_good(&mesh, plane, "the start");
            let right = |p: Vec3| plane.side(p) > 1e-3;
            let faces: Vec<usize> = (0..mesh.faces.len())
                .filter(|&f| mesh.faces[f].verts.iter().any(|&v| right(mesh.positions[v as usize])))
                .filter(|&f| right(mesh.face_center(f)))
                .take(1)
                .collect();
            let edges: Vec<_> = unique_edges(&mesh)
                .into_iter()
                .filter(|&(a, b)| right(mesh.positions[a as usize]) && right(mesh.positions[b as usize]))
                .take(1)
                .collect();
            let verts = vec![edges[0].0];
            let offset = vec3(0.03, 0.05, 0.04);
            let one = MeshOp::ExtrudeFaces { faces: faces.clone(), distance: 0.2 };
            let before = mesh.volume();
            let ops = [
                one.clone(),
                MeshOp::MoveVerts { verts: verts.clone(), offset, radius: 0.0 },
                MeshOp::MoveVerts { verts: verts.clone(), offset, radius: 0.8 },
                MeshOp::TransformVerts {
                    verts: vec![edges[0].0, edges[0].1],
                    scale: Vec3::splat(0.8),
                    rotation: vec3(0.0, 5.0, 0.0),
                    radius: 0.0,
                },
                MeshOp::InsetFaces { faces: faces.clone(), amount: 0.2, together: false },
                MeshOp::InsetFaces { faces: faces.clone(), amount: 0.02, together: true },
                MeshOp::BevelEdges { edges: edges.clone(), width: 0.04, rounds: 2 },
                MeshOp::BevelVerts { verts: verts.clone(), width: 0.04 },
                MeshOp::SubdivideFaces { faces: faces.clone() },
                MeshOp::LoopCut { edge: edges[0], position: 0.3 },
                MeshOp::MergeVerts { verts: vec![edges[0].0, edges[0].1] },
            ];
            for op in ops {
                let result = match op.apply_symmetric(&mesh, Some(plane)) {
                    Ok(result) => result,
                    // Loops need squares all around, which a ball does not have at its poles.
                    Err(e) if matches!(op, MeshOp::LoopCut { .. }) => {
                        eprintln!("{n} {op:?}: {e}");
                        continue;
                    }
                    Err(e) => panic!("{n} {op:?}: {e}"),
                };
                assert!(is_symmetric(&result.mesh, plane), "{n} {axis:?} {op:?}");
                let report = check(&result.mesh);
                assert!(report.open_edges.is_empty() && report.crowded_edges.is_empty(), "{n} {op:?}: {report:?}");
            }
            let result = one.apply_symmetric(&mesh, Some(plane)).unwrap();
            let single = one.apply(&mesh).unwrap().mesh.volume();
            assert!(((result.mesh.volume() - before) / (single - before) - 2.0).abs() < 0.02);
            assert_eq!(result.faces, faces, "only the side of the user stays selected");
        }
    }
}

#[test]
fn a_loop_across_the_middle_is_cut_twice() {
    let mesh = Shape::Box(Default::default()).build();
    let plane = Plane::middle(&mesh, Axis::X);
    let at = |v: u32| mesh.positions[v as usize];
    let edge = unique_edges(&mesh).into_iter().find(|&(a, b)| plane.side(at(a)) * plane.side(at(b)) < 0.0).unwrap();
    for (position, faces) in [(0.2, 14), (0.7, 14), (0.5, 10)] {
        let result = MeshOp::LoopCut { edge, position }.apply_symmetric(&mesh, Some(plane)).unwrap();
        assert_eq!(result.mesh.faces.len(), faces, "{position}");
        assert_good(&result.mesh, plane, "the cut box");
    }
}

#[test]
fn points_on_the_mirror_stay_there() {
    let mesh = Shape::Sphere(Default::default()).build();
    let plane = Plane::middle(&mesh, Axis::X);
    let top = (0..mesh.positions.len() as u32)
        .max_by(|&a, &b| mesh.positions[a as usize].y.total_cmp(&mesh.positions[b as usize].y));
    let op = MeshOp::MoveVerts { verts: vec![top.unwrap()], offset: vec3(0.3, 0.2, 0.0), radius: 0.4 };
    let moved = op.apply_symmetric(&mesh, Some(plane)).unwrap().mesh;
    assert_good(&moved, plane, "the ball");
    let p = moved.positions[top.unwrap() as usize];
    assert!(p.x.abs() < 1e-6 && p.y > 1.19, "{p}");
}

#[test]
fn one_half_replaces_the_other() {
    for mesh in shapes() {
        for axis in Axis::ALL {
            let plane = Plane::middle(&mesh, axis);
            // Something that only exists on the higher side, and a mark.
            let top = |f: &usize| mesh.face_normal(*f).dot(axis.vec());
            let face = (0..mesh.faces.len()).max_by(|a, b| top(a).total_cmp(&top(b))).unwrap();
            let mut lopsided = MeshOp::ExtrudeFaces { faces: vec![face], distance: 0.5 }.apply(&mesh).unwrap().mesh;
            lopsided.sharp.extend(lopsided.faces[face].edges().next().map(|(a, b)| (a.min(b), a.max(b))));
            for (positive, bumps) in [(true, 2.0), (false, 0.0)] {
                let op = MeshOp::MirrorHalf { axis, at: Some(plane.at), positive };
                let result = op.apply(&lopsided).unwrap().mesh;
                assert_good(&result, plane, "the result");
                let expected = mesh.volume() + (lopsided.volume() - mesh.volume()) * bumps;
                assert!((result.volume() / expected - 1.0).abs() < 1e-3, "{} {expected}", result.volume());
                assert_eq!(result.sharp.len(), bumps as usize);
            }
        }
    }
    let mesh = Shape::Box(Default::default()).build();
    let nothing = MeshOp::MirrorHalf { axis: Axis::X, at: Some(9.0), positive: true };
    assert!(nothing.apply(&mesh).is_err());
}

#[test]
fn points_line_up() {
    let mut mesh = Shape::Box(Default::default()).build();
    mesh = MeshOp::LoopCut { edge: upright(&mesh), position: 0.2 }.apply(&mesh).unwrap().mesh;
    let verts: Vec<u32> = (0..mesh.positions.len() as u32).collect();
    let spread = MeshOp::SpreadVerts { verts, axis: Axis::Y }.apply(&mesh).unwrap().mesh;
    assert!(spread.positions.iter().all(|p| [0.0, 0.5, 1.0].iter().any(|y| (p.y - y).abs() < 1e-5)));
    let flat = |place| {
        let op = MeshOp::AlignVerts { verts: vec![0, 1, 2, 3, 4, 5], axis: Axis::Y, place };
        op.apply(&mesh).unwrap().mesh.positions[..6].iter().map(|p| p.y).collect::<Vec<_>>()
    };
    let known = mesh.positions[..6].iter().map(|p| p.y);
    let (low, high) = (known.clone().fold(9.0, f32::min), known.fold(-9.0, f32::max));
    assert_eq!(flat(Place::Start), [low; 6]);
    assert_eq!(flat(Place::End), [high; 6]);
    let two = MeshOp::SpreadVerts { verts: vec![0, 1], axis: Axis::Y };
    assert!(two.apply(&mesh).is_err());
}

fn upright(mesh: &Mesh) -> (u32, u32) {
    let at = |v: u32| mesh.positions[v as usize];
    unique_edges(mesh).into_iter().find(|&(a, b)| (at(a).y - at(b).y).abs() > 0.5).unwrap()
}
