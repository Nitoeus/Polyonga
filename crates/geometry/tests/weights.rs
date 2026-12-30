//! Painting how much bones move the surface.

use glam::{Vec3, vec3};
use polyonga_geometry::rig::{WeightBrush, WeightPainter, WeightTarget, WeightTool, Weights, carry, corners_at};
use polyonga_geometry::{Face, Mesh, Shape};

const LEFT: WeightTarget = WeightTarget { bone: 1, rest: Some(0) };
const RIGHT: WeightTarget = WeightTarget { bone: 2, rest: Some(0) };

fn shape(kind: &str) -> Mesh {
    Shape::all().into_iter().find(|s| s.kind() == kind).unwrap().build()
}

/// A ball of 1 m with a point at the top.
fn ball(center: Vec3) -> Mesh {
    sphere(32, center)
}

/// Rings of points around the vertical axis.
fn sphere(count: usize, center: Vec3) -> Mesh {
    let profile = (0..=count / 2).map(|i| {
        let angle = std::f32::consts::PI * i as f32 / (count / 2) as f32;
        (angle.sin() * 0.5, -angle.cos() * 0.5)
    });
    let profile: Vec<_> = profile.collect();
    let rings = profile.len();
    let mut positions = Vec::new();
    for (radius, y) in profile {
        positions.extend((0..count).map(|i| {
            let around = std::f32::consts::TAU * i as f32 / count as f32;
            // All points of the poles are in the same place.
            let radius = if radius < 1e-5 { 0.0 } else { radius };
            center + vec3(around.cos() * radius, y, around.sin() * radius)
        }));
    }
    let at = |ring: usize, i: usize| (ring * count + i % count) as u32;
    let quads = (0..rings - 1).flat_map(|r| (0..count).map(move |i| (r, i)));
    let faces = quads.map(|(r, i)| Face::new(vec![at(r, i), at(r + 1, i), at(r + 1, i + 1), at(r, i + 1)], 0));
    Mesh { faces: faces.collect(), positions, ..Mesh::default() }
}

fn brush(tool: WeightTool, strength: f32) -> WeightBrush {
    WeightBrush { tool, target: LEFT, radius: 0.3, strength, softness: 1.0, mirror: None }
}

fn touch(painter: &mut WeightPainter, brush: &WeightBrush, at: Vec3) {
    let spot = painter.closest(at).unwrap();
    painter.begin();
    painter.stroke(brush, &spot, &spot);
}

fn is_valid(weights: &Weights) -> bool {
    let sum = |shares: &[(u16, f32); 4]| shares.iter().map(|s| s.1).sum::<f32>();
    weights.0.iter().all(|w| (sum(w) - 1.0).abs() < 1e-5 && w.iter().all(|s| (0.0..=1.0 + 1e-6).contains(&s.1)))
}

/// Largest share of a bone within a distance, and outside of it.
fn largest(mesh: &Mesh, weights: &Weights, bone: u16, at: Vec3, radius: f32) -> [f32; 2] {
    let mut out = [0.0_f32; 2];
    for (v, p) in mesh.positions.iter().enumerate() {
        let side = usize::from(p.distance(at) >= radius);
        out[side] = out[side].max(weights.share(v, bone));
    }
    out
}

#[test]
fn adding_reaches_only_what_is_below_the_brush() {
    let mesh = ball(Vec3::ZERO);
    let start = Weights::rigid(mesh.positions.len(), 0);
    let mut painter = WeightPainter::new(vec![(mesh.clone(), &start)]);
    let top = vec3(0.0, 0.5, 0.0);
    touch(&mut painter, &brush(WeightTool::Add, 1.0), top);
    let painted = painter.weights(0);
    assert!(is_valid(&painted));
    let [near, far] = largest(&mesh, &painted, 1, top, 0.3);
    assert!(near > 0.99 && far == 0.0, "{near} {far}");
    let changes = painter.take_changes();
    assert!(changes.len() == 1 && !changes[0].1.is_empty() && changes[0].1.len() < mesh.faces.len() / 2);
    assert_eq!(painter.finish(), [0]);
    assert!(painter.take_changes().is_empty());
}

#[test]
fn a_stroke_counts_once_and_strokes_add_up() {
    let mesh = ball(Vec3::ZERO);
    let start = Weights::rigid(mesh.positions.len(), 0);
    let mut painter = WeightPainter::new(vec![(mesh.clone(), &start)]);
    let top = vec3(0.0, 0.5, 0.0);
    let brush = brush(WeightTool::Add, 0.5);
    let spot = painter.closest(top).unwrap();
    painter.begin();
    (0..20).for_each(|_| painter.stroke(&brush, &spot, &spot));
    painter.finish();
    let once = largest(&mesh, &painter.weights(0), 1, top, 0.3)[0];
    assert!((once - 0.5).abs() < 0.01, "{once}");
    touch(&mut painter, &brush, top);
    let twice = largest(&mesh, &painter.weights(0), 1, top, 0.3)[0];
    assert!((twice - 0.75).abs() < 0.01, "{twice}");
}

#[test]
fn what_a_bone_loses_goes_to_the_others_or_its_parent() {
    let mesh = ball(Vec3::ZERO);
    let top = vec3(0.0, 0.5, 0.0);
    let own = Weights::rigid(mesh.positions.len(), 1);
    let mut painter = WeightPainter::new(vec![(mesh.clone(), &own)]);
    touch(&mut painter, &brush(WeightTool::Subtract, 1.0), top);
    let painted = painter.weights(0);
    assert!(is_valid(&painted) && largest(&mesh, &painted, 0, top, 0.3)[0] > 0.99);
    // Two others keep their relation.
    let shared = Weights(vec![[(1, 0.5), (4, 0.375), (5, 0.125), (0, 0.0)]; mesh.positions.len()]);
    let mut painter = WeightPainter::new(vec![(mesh.clone(), &shared)]);
    touch(&mut painter, &brush(WeightTool::Subtract, 1.0), top);
    let painted = painter.weights(0);
    assert!((largest(&mesh, &painted, 4, top, 0.3)[0] - 0.75).abs() < 0.01);
    // The first bone has nobody to give to.
    let mut painter = WeightPainter::new(vec![(mesh, &own)]);
    let alone = WeightBrush { target: WeightTarget { bone: 1, rest: None }, ..brush(WeightTool::Subtract, 1.0) };
    touch(&mut painter, &alone, top);
    assert!(painter.finish().is_empty());
}

#[test]
fn a_fifth_bone_pushes_the_smallest_one_out() {
    let mesh = ball(Vec3::ZERO);
    let full = Weights(vec![[(3, 0.4), (4, 0.3), (5, 0.2), (6, 0.1)]; mesh.positions.len()]);
    let mut painter = WeightPainter::new(vec![(mesh.clone(), &full)]);
    let top = vec3(0.0, 0.5, 0.0);
    touch(&mut painter, &brush(WeightTool::Add, 0.5), top);
    let painted = painter.weights(0);
    assert!(is_valid(&painted));
    let point = (0..mesh.positions.len()).max_by(|&a, &b| painted.share(a, 1).total_cmp(&painted.share(b, 1))).unwrap();
    assert_eq!(painted.share(point, 6), 0.0);
    assert!((painted.share(point, 1) - 0.5).abs() < 0.01);
}

#[test]
fn symmetry_paints_the_other_side_with_its_own_bone() {
    let (left, right) = (ball(vec3(1.0, 0.0, 0.0)), ball(vec3(-1.0, 0.0, 0.0)));
    let start = Weights::rigid(left.positions.len(), 0);
    let mut painter = WeightPainter::new(vec![(left.clone(), &start), (right.clone(), &start)]);
    let both = WeightBrush { mirror: Some((0.0, RIGHT)), ..brush(WeightTool::Add, 0.8) };
    touch(&mut painter, &both, vec3(1.0, 0.5, 0.0));
    let (a, b) = (painter.weights(0), painter.weights(1));
    let near = largest(&left, &a, 1, vec3(1.0, 0.5, 0.0), 0.3)[0];
    let other = largest(&right, &b, 2, vec3(-1.0, 0.5, 0.0), 0.3)[0];
    assert!((near - 0.8).abs() < 0.01 && (near - other).abs() < 0.01, "{near} {other}");
    assert_eq!(largest(&right, &b, 1, Vec3::ZERO, 9.0)[0], 0.0);
    assert_eq!(painter.finish(), [0, 1]);
    // Without another side nothing happens there.
    let mut painter = WeightPainter::new(vec![(left, &start)]);
    touch(&mut painter, &both, vec3(1.0, 0.5, 0.0));
    assert_eq!(painter.finish(), [0]);
}

#[test]
fn neither_side_wins_in_the_middle() {
    let mesh = ball(Vec3::ZERO);
    let start = Weights::rigid(mesh.positions.len(), 0);
    let mut painter = WeightPainter::new(vec![(mesh.clone(), &start)]);
    let both = WeightBrush { mirror: Some((0.0, RIGHT)), ..brush(WeightTool::Add, 1.0) };
    touch(&mut painter, &both, vec3(0.05, 0.5, 0.0));
    let painted = painter.weights(0);
    assert!(is_valid(&painted));
    let top = mesh.positions.iter().position(|p| p.y > 0.499).unwrap();
    assert!((painted.share(top, 1) - painted.share(top, 2)).abs() < 0.02);
    // A bone in the middle does not get a stroke twice.
    let mut painter = WeightPainter::new(vec![(mesh, &start)]);
    let same = WeightBrush { mirror: Some((0.0, LEFT)), ..brush(WeightTool::Add, 0.5) };
    touch(&mut painter, &same, vec3(0.0, 0.5, 0.0));
    assert!((painter.weights(0).share(top, 1) - 0.5).abs() < 0.01);
}

#[test]
fn smoothing_makes_a_hard_border_soft() {
    let mesh = ball(Vec3::ZERO);
    let half = |p: &Vec3| if p.y > 0.0 { [(1, 1.0), (0, 0.0), (0, 0.0), (0, 0.0)] } else { [(0, 1.0); 4] };
    let mut hard = Weights(mesh.positions.iter().map(half).collect());
    hard.0.iter_mut().filter(|w| w[0].0 == 0).for_each(|w| w[1..].fill((0, 0.0)));
    let steepest = |weights: &Weights| {
        let edges = mesh.faces.iter().flat_map(|f| f.edges());
        let near = edges.filter(|(a, _)| mesh.positions[*a as usize].distance(vec3(0.0, 0.0, 0.5)) < 0.15);
        near.map(|(a, b)| (weights.share(a as usize, 1) - weights.share(b as usize, 1)).abs()).fold(0.0, f32::max)
    };
    let mut painter = WeightPainter::new(vec![(mesh.clone(), &hard)]);
    for _ in 0..8 {
        touch(&mut painter, &brush(WeightTool::Smooth, 1.0), vec3(0.0, 0.0, 0.5));
    }
    let soft = painter.weights(0);
    assert!(is_valid(&soft));
    assert!(steepest(&hard) == 1.0 && steepest(&soft) < 0.45, "{}", steepest(&soft));
}

#[test]
fn the_brush_does_not_jump_to_a_part_nearby() {
    // Two sheets with a small gap, like an arm next to the body.
    let (a, b) = (ball(Vec3::ZERO), ball(vec3(1.02, 0.0, 0.0)));
    let start = Weights::rigid(a.positions.len(), 0);
    let mut joined = a.clone();
    joined.append(&b);
    let both = Weights::rigid(joined.positions.len(), 0);
    for parts in [vec![(a.clone(), &start), (b, &start)], vec![(joined, &both)]] {
        let mut painter = WeightPainter::new(parts);
        touch(&mut painter, &brush(WeightTool::Add, 1.0), vec3(0.5, 0.0, 0.0));
        let painted = painter.weights(0);
        assert!(largest(&a, &painted, 1, vec3(0.5, 0.0, 0.0), 0.3)[0] > 0.9);
        let other = painted.0.iter().skip(a.positions.len()).all(|w| w[0] == (0, 1.0));
        assert!(other && painter.finish() == [0]);
    }
}

#[test]
fn large_faces_can_be_painted_everywhere() {
    let mesh = shape("box");
    let start = Weights::rigid(8, 0);
    let mut painter = WeightPainter::new(vec![(mesh, &start)]);
    let small = WeightBrush { radius: 0.01, ..brush(WeightTool::Add, 1.0) };
    touch(&mut painter, &small, vec3(0.2, 0.5, 0.3));
    let painted = painter.weights(0);
    assert_eq!((0..8).filter(|&v| painted.share(v, 1) == 1.0).count(), 1);
}

#[test]
fn weights_move_to_other_faces() {
    let old = ball(Vec3::ZERO);
    let height = |p: &Vec3| p.y + 0.5;
    let slope = |p: &Vec3| [(0, 1.0 - height(p)), (1, height(p)), (0, 0.0), (0, 0.0)];
    let weights = Weights(old.positions.iter().map(slope).collect());
    let new = sphere(20, Vec3::ZERO);
    let moved = carry(&old, &weights, &new);
    assert!(is_valid(&moved));
    for (v, p) in new.positions.iter().enumerate() {
        assert!((moved.share(v, 1) - height(p)).abs() < 0.03, "{p} {}", moved.share(v, 1));
    }
}

#[test]
fn a_place_on_a_face_is_found_again() {
    let mesh = shape("box");
    let face = mesh.faces.iter().position(|f| f.verts.iter().all(|&v| mesh.positions[v as usize].y > 0.4)).unwrap();
    let point = vec3(0.3, 1.0, -0.1);
    let corners = corners_at(&mesh, face, point).unwrap();
    let back: Vec3 = corners.iter().map(|&(v, share)| mesh.positions[v as usize] * share).sum();
    assert!(back.distance(point) < 1e-5, "{back}");
    assert!(corners_at(&mesh, 99, point).is_none());
}
