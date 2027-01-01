//! The tools for points, edges and faces.

use glam::Vec3;
use polyonga_geometry::bvh::Bvh;
use polyonga_geometry::check::check;
use polyonga_geometry::edit::{edge_loop, region_border, weights};
use polyonga_geometry::sharp::edge_key;
use polyonga_geometry::topology::unique_edges;
use polyonga_geometry::triangulate::triangulate;
use polyonga_geometry::{Axis, CutPoint, Mesh, MeshOp, Normals, Plane, Shape};

fn cube() -> Mesh {
    Shape::Box(Default::default()).build()
}

fn apply(mesh: &Mesh, op: MeshOp) -> Mesh {
    op.apply(mesh).unwrap_or_else(|e| panic!("{op:?}: {e}")).mesh
}

fn assert_solid(name: &str, mesh: &Mesh) {
    mesh.validate().unwrap_or_else(|e| panic!("{name}: {e}"));
    let report = check(mesh);
    assert!(report.open_edges.is_empty() && report.crowded_edges.is_empty(), "{name}: {report:?}");
    assert!(report.flipped_faces.is_empty() && report.degenerate_faces.is_empty(), "{name}: {report:?}");
    assert!(mesh.volume() > 0.0, "{name}");
}

/// Edge of the cube between two corners given by position.
fn vertex(mesh: &Mesh, p: [f32; 3]) -> u32 {
    let p = Vec3::from(p);
    let found = mesh.positions.iter().position(|q| q.distance(p) < 1e-4);
    found.unwrap_or_else(|| panic!("no vertex at {p}: {:?}", mesh.positions)) as u32
}

fn top(mesh: &Mesh) -> usize {
    (0..mesh.faces.len()).max_by(|&a, &b| mesh.face_center(a).y.total_cmp(&mesh.face_center(b).y)).unwrap()
}

#[test]
fn every_tool_keeps_every_shape_closed() {
    for shape in Shape::all() {
        let mesh = shape.build();
        if !check(&mesh).is_clean() {
            panic!("{} is not clean to begin with", shape.kind());
        }
        let edges = unique_edges(&mesh);
        let spread = |count: usize| (0..5).map(move |i| i * count / 5);
        let mut ops = Vec::new();
        for f in spread(mesh.faces.len()) {
            ops.push(MeshOp::ExtrudeFaces { faces: vec![f], distance: 0.05 });
            ops.push(MeshOp::InsetFaces { faces: vec![f], amount: 0.3, together: false });
            ops.push(MeshOp::InsetFaces { faces: vec![f], amount: 0.01, together: true });
            ops.push(MeshOp::SubdivideFaces { faces: vec![f] });
            let verts = &mesh.faces[f].verts;
            if verts.len() > 3 {
                ops.push(MeshOp::ConnectVerts { verts: vec![verts[0], verts[2]] });
            }
            let edge = |i: usize| (verts[i], verts[(i + 1) % verts.len()]);
            let points = [edge(0), edge(1)].map(|edge| CutPoint::Edge { edge, at: 0.4 }).to_vec();
            ops.push(MeshOp::Cut { points });
        }
        for e in spread(edges.len()) {
            for rounds in [1, 3] {
                ops.push(MeshOp::BevelEdges { edges: vec![edges[e]], width: 0.01, rounds });
                ops.push(MeshOp::BevelEdges { edges: edge_loop(&mesh, edges[e]), width: 0.01, rounds });
            }
            ops.push(MeshOp::LoopCut { edge: edges[e], position: 0.3 });
        }
        for v in spread(mesh.positions.len()) {
            ops.push(MeshOp::BevelVerts { verts: vec![v as u32], width: 0.01 });
        }
        for op in ops {
            match op.apply(&mesh) {
                Ok(result) => assert_solid(&format!("{} {op:?}", shape.kind()), &result.mesh),
                Err(e) => println!("{} {op:?}: {e}", shape.kind()),
            }
        }
    }
}

#[test]
fn rounds_a_single_edge() {
    let cube = cube();
    let (a, b) = (vertex(&cube, [0.5, 1.0, 0.5]), vertex(&cube, [0.5, 0.0, 0.5]));
    for rounds in 1..=8 {
        let out = apply(&cube, MeshOp::BevelEdges { edges: vec![(a, b)], width: 0.2, rounds });
        assert_solid("one edge", &out);
        assert_eq!(out.faces.len(), 6 + rounds as usize);
        let lost = 0.04 * if rounds == 1 { 0.5 } else { 1.0 - std::f32::consts::FRAC_PI_4 };
        assert!((1.0 - out.volume() - lost).abs() < 0.004, "{rounds}: {}", out.volume());
    }
    // All edges of the top, which meet at its corners.
    let edges: Vec<_> = region_border(&cube, &[top(&cube)]);
    let out = apply(&cube, MeshOp::BevelEdges { edges, width: 0.1, rounds: 4 });
    assert_solid("top", &out);
    assert!(out.faces.len() >= 6 + 16);
    // Too wide edges use the room there is.
    assert_solid("wide", &apply(&cube, MeshOp::BevelEdges { edges: vec![(a, b)], width: 9.0, rounds: 3 }));
}

#[test]
fn cuts_corners() {
    let cube = cube();
    let out = apply(&cube, MeshOp::BevelVerts { verts: vec![0], width: 0.3 });
    assert_solid("corner", &out);
    assert!((1.0 - out.volume() - 0.027 / 6.0).abs() < 1e-5);
    let all = apply(&cube, MeshOp::BevelVerts { verts: (0..8).collect(), width: 9.0 });
    assert_solid("all corners", &all);
    assert_eq!(all.faces.len(), 14);
}

#[test]
fn bridges_faces_and_edges() {
    let cube = cube();
    let mut two = apply(&cube, MeshOp::InsetFaces { faces: (0..6).collect(), amount: 0.5, together: false });
    // The first faces are the small ones in the middle.
    let faces: Vec<usize> = (0..6).filter(|&f| two.face_normal(f).y.abs() > 0.9).collect();
    let tunnel = apply(&two, MeshOp::BridgeFaces { faces });
    assert_solid("tunnel", &tunnel);
    assert!((tunnel.volume() - 0.75).abs() < 1e-4, "{}", tunnel.volume());
    assert!(MeshOp::BridgeFaces { faces: vec![0] }.apply(&cube).is_err());

    // Two boxes of which one has more sides, open towards each other.
    two = cube.clone();
    let mut other = Shape::Cylinder(Default::default()).build();
    other.translate(Vec3::Y * 2.0);
    let floor = (0..other.faces.len()).find(|&f| other.face_normal(f).y < -0.9).unwrap();
    let faces = vec![top(&two), two.faces.len() + floor];
    two.append(&other);
    let edges = region_border(&two, &faces);
    let open = apply(&two, MeshOp::DeleteFaces { faces });
    assert_eq!(check(&open).open_edges.len(), edges.len());
    let edges = check(&open).open_edges;
    let joined = apply(&open, MeshOp::BridgeEdges { edges: edges.clone() });
    assert_solid("joined", &joined);
    let filled = apply(&open, MeshOp::FillHoles { edges: vec![edges[0]] });
    assert_eq!(check(&filled).holes, 1);
    assert_solid("filled", &apply(&open, MeshOp::FillHoles { edges: vec![] }));
    assert!(MeshOp::FillHoles { edges: vec![] }.apply(&cube).is_err());
}

#[test]
fn open_edges_move_out() {
    let cube = cube();
    let faces = vec![top(&cube)];
    assert!(MeshOp::ExtrudeEdges { edges: vec![(0, 1)], distance: 0.2 }.apply(&cube).is_err());
    let open = apply(&cube, MeshOp::DeleteFaces { faces });
    let edges = check(&open).open_edges;
    let result = MeshOp::ExtrudeEdges { edges, distance: 0.2 }.apply(&open).unwrap();
    assert!((result.mesh.bounds().max.y - 1.2).abs() < 1e-5);
    assert_eq!(result.edges.len(), 4);
    assert_solid("closed again", &apply(&result.mesh, MeshOp::FillHoles { edges: result.edges }));
}

#[test]
fn cuts_with_the_knife() {
    let cube = cube();
    let up = top(&cube);
    let v = cube.faces[up].verts.clone();
    let center = cube.face_center(up);
    // Enters at one edge, bends in the middle of the face and leaves at another edge.
    let points = vec![
        CutPoint::Edge { edge: (v[0], v[1]), at: 0.5 },
        CutPoint::Face { face: up, position: center },
        CutPoint::Edge { edge: (v[2], v[1]), at: 0.5 },
    ];
    let result = MeshOp::Cut { points }.apply(&cube).unwrap();
    assert_solid("bent", &result.mesh);
    assert_eq!((result.mesh.faces.len(), result.edges.len()), (7, 2));
    assert!((result.mesh.volume() - 1.0).abs() < 1e-5);
    let area = |f: usize| result.mesh.area_vector(&result.mesh.faces[f].verts).length();
    assert!((area(up).min(area(6)) - 0.25).abs() < 1e-5);
    // Around the whole cube.
    let sides: Vec<_> = unique_edges(&cube)
        .into_iter()
        .filter(|&(a, b)| (cube.positions[a as usize].y - cube.positions[b as usize].y).abs() > 0.5)
        .collect();
    let mut points: Vec<_> = sides.iter().map(|&edge| CutPoint::Edge { edge, at: 0.5 }).collect();
    let angle = |p: &CutPoint| {
        let p = p.position(&cube);
        p.x.atan2(p.z)
    };
    points.sort_by(|a, b| angle(a).total_cmp(&angle(b)));
    points.push(points[0]);
    let ring = apply(&cube, MeshOp::Cut { points });
    assert_solid("ring", &ring);
    assert_eq!(ring.faces.len(), 10);
    let inside = vec![CutPoint::Face { face: up, position: center }];
    assert!(MeshOp::Cut { points: inside }.apply(&cube).is_err());
}

#[test]
fn cuts_at_measured_places() {
    let cube = cube();
    let cut = |at: &[f32], faces: &[usize]| MeshOp::PlaneCut { axis: Axis::Y, at: at.into(), faces: faces.into() };
    let result = cut(&[0.3, 0.6], &[]).apply(&cube).unwrap();
    assert_solid("two rings", &result.mesh);
    assert_eq!((result.mesh.faces.len(), result.edges.len()), (6 + 8, 8));
    assert!((result.mesh.volume() - 1.0).abs() < 1e-5, "the shape stays the same");
    let heights: Vec<f32> = result.edges.iter().map(|e| result.mesh.positions[e.0 as usize].y).collect();
    assert!(heights.iter().all(|y| *y == 0.3 || *y == 0.6), "{heights:?}");
    // The same place again, places outside and those at the border change nothing.
    assert!(cut(&[0.3], &[]).apply(&result.mesh).is_err());
    assert!(cut(&[0.0, 1.0, 7.0], &[]).apply(&cube).is_err());
    assert!(cut(&[f32::NAN], &[]).apply(&cube).is_err() && cut(&[0.5; 101], &[]).apply(&cube).is_err());

    // Only one side; its neighbors get the new corners.
    let side = (0..6).find(|&f| cube.face_normal(f).x > 0.9).unwrap();
    let one = cut(&[0.5], &[side]).apply(&cube).unwrap();
    assert_solid("one side", &one.mesh);
    assert_eq!((one.mesh.faces.len(), one.edges.len()), (7, 1));

    for shape in Shape::all() {
        let mesh = shape.build();
        let (min, size) = (mesh.bounds().min, mesh.bounds().size());
        for axis in Axis::ALL {
            let at = [0.21, 0.5, 0.83].map(|part| min[axis as usize] + size[axis as usize] * part).to_vec();
            let out = apply(&mesh, MeshOp::PlaneCut { axis, at, faces: vec![] });
            assert_solid(&format!("{} {axis:?}", shape.kind()), &out);
            assert!((out.volume() - mesh.volume()).abs() < mesh.volume() * 1e-3, "{} {axis:?}", shape.kind());
        }
    }
}

#[test]
fn measured_cuts_follow_the_symmetry() {
    let cube = cube();
    let plane = Plane { axis: Axis::X, at: 0.0 };
    let op = MeshOp::PlaneCut { axis: Axis::X, at: vec![0.3], faces: vec![] };
    let both = op.apply_symmetric(&cube, Some(plane)).unwrap().mesh;
    assert_solid("both", &both);
    assert_eq!(both.faces.len(), 6 + 8);
    assert!(plane.twins(&both).iter().all(Option::is_some));
}

#[test]
fn faces_go_in_together() {
    let cube = cube();
    let faces: Vec<_> = (0..6).filter(|&f| cube.face_normal(f).y > 0.9 || cube.face_normal(f).x > 0.9).collect();
    let out = apply(&cube, MeshOp::InsetFaces { faces: faces.clone(), amount: 0.1, together: true });
    assert_solid("together", &out);
    assert_eq!(out.faces.len(), 6 + 6);
    for &f in &faces {
        // Open to the other face on one side.
        assert!((out.area_vector(&out.faces[f].verts).length() - 0.8 * 0.9).abs() < 1e-4);
    }
    assert_solid("too far", &apply(&cube, MeshOp::InsetFaces { faces, amount: 5.0, together: true }));
}

#[test]
fn finds_loops() {
    let cylinder = Shape::Cylinder(Default::default()).build();
    let rim = region_border(&cylinder, &[top(&cylinder)]);
    assert_eq!(edge_loop(&cylinder, rim[0]).len(), rim.len());
    let cube = apply(&cube(), MeshOp::SubdivideFaces { faces: (0..6).collect() });
    let v = vertex(&cube, [0.0, 1.0, 0.0]);
    let (a, b) = unique_edges(&cube).into_iter().find(|&(a, b)| a == v || b == v).unwrap();
    assert_eq!(edge_loop(&cube, (a, b)).len(), 8);
}

#[test]
fn sharp_edges_survive_edits() {
    let cylinder = Shape::Cylinder(Default::default()).build();
    let (a, b) = unique_edges(&cylinder)
        .into_iter()
        .find(|&(a, b)| (cylinder.positions[a as usize].y - cylinder.positions[b as usize].y).abs() > 0.5)
        .unwrap();
    let marked = apply(&cylinder, MeshOp::MarkEdges { edges: vec![(a, b)], sharp: true });
    let bend = |mesh: &Mesh| {
        let normals = Normals::smooth(mesh, 50.0);
        let sides: Vec<usize> = (0..mesh.faces.len())
            .filter(|&f| mesh.sharp.iter().any(|&(a, b)| mesh.faces[f].edges().any(|(c, d)| edge_key(c, d) == (a, b))))
            .collect();
        let &(a, _) = mesh.sharp.first().unwrap();
        let at: Vec<Vec3> =
            sides.iter().filter(|&&f| mesh.faces[f].verts.contains(&a)).map(|&f| normals.at(mesh, f, a)).collect();
        at[0].angle_between(at[1]).to_degrees()
    };
    // The two sides of the edge get different normals: each still blends with its other neighbor.
    assert!(bend(&marked) > 5.0, "{}", bend(&marked));
    let cut = apply(&marked, MeshOp::LoopCut { edge: (a, b), position: 0.5 });
    assert_eq!(cut.sharp.len(), 2);
    assert!(bend(&cut) > 5.0);
    let up = top(&cut);
    let moved = apply(&cut, MeshOp::ExtrudeFaces { faces: vec![up], distance: 0.3 });
    assert_eq!(moved.sharp.len(), 2);
    let mut twice = moved.clone();
    twice.append(&moved);
    assert_eq!(twice.sharp.len(), 4);
    twice.weld(1e-5);
    assert_eq!(twice.sharp.len(), 2);
    let plain = apply(&marked, MeshOp::MarkEdges { edges: vec![(b, a)], sharp: false });
    assert_eq!(plain, cylinder);
}

#[test]
fn soft_selection_fades() {
    let ball = Shape::Sphere(Default::default()).build();
    let up = (0..ball.positions.len()).max_by(|&a, &b| ball.positions[a].y.total_cmp(&ball.positions[b].y)).unwrap();
    let found = weights(&ball, &[up as u32], 0.4);
    assert!(found.len() > 4 && found.len() < ball.positions.len());
    for &(v, w) in &found {
        let distance = ball.positions[v as usize].distance(ball.positions[up]);
        assert!(distance < 0.4 && (0.0..=1.0).contains(&w));
        assert_eq!(w == 1.0, v as usize == up);
    }
    assert_eq!(weights(&ball, &[3, 1, 3], 0.0), [(1, 1.0), (3, 1.0)]);
    let out = apply(&ball, MeshOp::MoveVerts { verts: vec![up as u32], offset: Vec3::Y * 0.2, radius: 0.4 });
    assert!((out.bounds().max.y - ball.bounds().max.y - 0.2).abs() < 1e-5);
    assert_solid("pulled", &out);
}

#[test]
fn the_tree_finds_the_same_faces() {
    for shape in Shape::all() {
        let mesh = shape.build();
        let tree = Bvh::new(&mesh);
        for i in 0..60 {
            let a = i as f32 * 0.7;
            let origin = Vec3::new(a.sin() * 3.0, (a * 0.37).sin() * 3.0, a.cos() * 3.0);
            let target = Vec3::new((a * 1.3).sin() * 0.3 + 0.0171, 0.4 + (a * 1.7).cos() * 0.3, 0.013);
            let dir = (target - origin).normalize();
            let slow = (0..mesh.faces.len())
                .flat_map(|f| triangulate(&mesh, &mesh.faces[f].verts))
                .filter_map(|t| {
                    let [a, b, c] = t.map(|v| mesh.positions[v as usize]);
                    let n = (b - a).cross(c - a);
                    let t = (a - origin).dot(n) / dir.dot(n);
                    let p = origin + dir * t;
                    let inside = |a: Vec3, b: Vec3| (b - a).cross(p - a).dot(n) >= 0.0;
                    (t > 0.0 && inside(a, b) && inside(b, c) && inside(c, a)).then_some(t)
                })
                .fold(f32::INFINITY, f32::min);
            let fast = tree.hit(origin, dir).map_or(f32::INFINITY, |h| h.0);
            assert!(slow == fast || (slow - fast).abs() < 1e-3, "{} {i}: {slow} {fast}", shape.kind());
        }
    }
}
