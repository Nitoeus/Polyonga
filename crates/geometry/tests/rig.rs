//! Weights, bending and reaching.

use glam::{Affine3A, Quat, Vec3, vec3};
use polyonga_geometry::rig::{Joint, Limb, MAX_BONES, Segment, Solid, Weights, bend, movements};
use polyonga_geometry::{Mesh, Normals, Shape};

fn shape(kind: &str, scale: Vec3, place: Vec3) -> Mesh {
    let shape = Shape::all().into_iter().find(|s| s.kind() == kind).unwrap();
    let mut mesh = shape.build();
    mesh.transform(glam::Mat4::from_scale_rotation_translation(scale, Quat::IDENTITY, place));
    mesh
}

fn bone(head: Vec3, tail: Vec3) -> Segment {
    Segment { head, tail }
}

fn share(weights: &Weights, point: usize, bone: u16) -> f32 {
    weights.0[point].iter().filter(|b| b.0 == bone).map(|b| b.1).sum()
}

#[test]
fn shares_sum_up_to_one_with_few_bones() {
    let ball = shape("sphere", Vec3::splat(2.0), Vec3::ZERO);
    let bones: Vec<_> = (0..9)
        .map(|i| {
            let way = Quat::from_rotation_y(i as f32 * 0.7) * vec3(0.7, 0.1 * i as f32 - 0.4, 0.0);
            bone(vec3(0.0, 0.9, 0.0), vec3(0.0, 0.9, 0.0) + way)
        })
        .collect();
    let weights = Weights::auto(&ball, &bones);
    assert_eq!(weights.0.len(), ball.positions.len());
    let mut most = 0;
    for bones in &weights.0 {
        let used: Vec<_> = bones.iter().filter(|b| b.1 > 0.0).collect();
        assert!((used.iter().map(|b| b.1).sum::<f32>() - 1.0).abs() < 1e-5);
        assert!(used.iter().all(|b| usize::from(b.0) < 9));
        most = most.max(used.len());
    }
    assert!(most > 1 && most <= MAX_BONES, "{most}");
}

#[test]
fn a_leg_does_not_move_the_other_one() {
    // A block with a narrow gap: both sides are close to each other but far apart inside.
    let mut mesh = shape("box", vec3(0.4, 1.0, 0.4), vec3(-0.22, 0.0, 0.0));
    mesh.append(&shape("box", vec3(0.4, 1.0, 0.4), vec3(0.22, 0.0, 0.0)));
    mesh.append(&shape("box", vec3(0.84, 0.3, 0.4), vec3(0.0, 1.0, 0.0)));
    let solid = Solid::new(&mesh.positions, &triangles(&mesh), 64);
    let left = vec3(-0.05, 0.1, 0.0);
    let ways = solid.ways([left].into_iter());
    let across = solid.value(&ways, vec3(0.05, 0.1, 0.0));
    assert!(solid.contains(left) && !solid.contains(vec3(0.0, 0.5, 0.0)));
    assert!(across > 1.4, "the way has to go around the gap, not {across}");
}

fn triangles(mesh: &Mesh) -> Vec<[u32; 3]> {
    mesh.faces.iter().flat_map(|f| (1..f.verts.len() - 1).map(|i| [f.verts[0], f.verts[i], f.verts[i + 1]])).collect()
}

#[test]
fn hollow_and_solid_places_are_told_apart() {
    let ball = shape("sphere", Vec3::ONE, Vec3::ZERO);
    let solid = Solid::new(&ball.positions, &triangles(&ball), 40);
    let bounds = ball.bounds();
    let volume = solid.cells().count() as f32 * solid.cell.powi(3);
    let real = 4.0 / 3.0 * std::f32::consts::PI * (bounds.size().x * 0.5).powi(3);
    assert!((0.9..1.25).contains(&(volume / real)), "{}", volume / real);
    assert!(solid.contains(bounds.center()) && !solid.contains(bounds.min));
    assert!(!solid.contains(Vec3::splat(100.0)));
}

#[test]
fn separate_parts_follow_one_bone() {
    let mut mesh = shape("box", Vec3::splat(0.4), vec3(0.0, 0.0, 0.0));
    let first = mesh.positions.len();
    mesh.append(&shape("box", Vec3::splat(0.05), vec3(0.4, 1.0, 0.0)));
    let weights = Weights::auto(&mesh, &[bone(Vec3::ZERO, Vec3::Y * 0.4), bone(Vec3::Y * 0.6, Vec3::Y * 1.4)]);
    assert!((0..first).all(|v| share(&weights, v, 0) == 1.0));
    assert!((first..mesh.positions.len()).all(|v| share(&weights, v, 1) == 1.0));
}

#[test]
fn unusual_meshes_do_not_break_the_weights() {
    let bones = [bone(Vec3::ZERO, Vec3::Y), bone(Vec3::Y, Vec3::Y * 2.0)];
    assert!(Weights::auto(&Mesh::default(), &bones).0.is_empty());
    let flat = shape("box", vec3(1.0, 0.0, 1.0), Vec3::ZERO);
    assert_eq!(Weights::auto(&flat, &bones).0.len(), flat.positions.len());
    let mut open = shape("cylinder", vec3(0.5, 2.0, 0.5), Vec3::ZERO);
    open.faces.truncate(open.faces.len() / 2);
    for bones in Weights::auto(&open, &bones).0 {
        assert!((bones.iter().map(|b| b.1).sum::<f32>() - 1.0).abs() < 1e-5);
    }
}

#[test]
fn bending_turns_points_and_normals() {
    let mesh = shape("box", vec3(0.4, 1.0, 0.4), Vec3::ZERO);
    let normals = Normals::smooth(&mesh, 30.0);
    let joints = [
        Joint { parent: None, head: Vec3::ZERO, turn: Quat::from_rotation_z(1.0), shift: Vec3::X },
        Joint { parent: Some(0), head: Vec3::Y, turn: Quat::from_rotation_x(0.5), shift: Vec3::ZERO },
    ];
    let moves = movements(&joints);
    assert!(moves[1].transform_point3(Vec3::Y).distance(moves[0].transform_point3(Vec3::Y)) < 1e-6);
    let (bent, turned) = bend(&mesh, Some(&normals), &Weights::rigid(mesh.positions.len(), 1), &moves);
    for (a, b) in mesh.positions.iter().zip(&bent.positions) {
        assert!(moves[1].transform_point3(*a).distance(*b) < 1e-5);
    }
    let turned = turned.unwrap();
    for (f, face) in bent.faces.iter().enumerate() {
        let normal = bent.face_normal(f);
        face.verts.iter().for_each(|&v| assert!(turned.at(&bent, f, v).dot(normal) > 0.999));
    }
    let (same, _) = bend(&mesh, None, &Weights::rigid(mesh.positions.len(), 1), &[Affine3A::IDENTITY; 2]);
    assert_eq!(same.positions, mesh.positions);
}

fn arm() -> Limb {
    Limb::new([vec3(0.0, 1.4, 0.0), vec3(0.3, 1.4, 0.0), vec3(0.55, 1.4, 0.0)], Vec3::NEG_Z)
}

#[test]
fn a_limb_arrives_or_points_there() {
    let arm = arm();
    for target in [vec3(0.3, 1.2, 0.2), vec3(0.1, 1.6, 0.1), vec3(-0.2, 1.3, -0.2)] {
        let reached = arm.reach(target);
        assert!(reached.end.distance(target) < 1e-4, "{target}");
        assert!((reached.root.distance(reached.middle) - 0.3).abs() < 1e-4);
        assert!((reached.middle.distance(reached.end) - 0.25).abs() < 1e-4);
    }
    let far = vec3(3.0, 4.0, 1.0);
    let reached = arm.reach(far);
    let way = (far - arm.root).normalize();
    assert!((reached.middle - arm.root).normalize().dot(way) > 0.9999);
    assert!((reached.end - arm.root - way * 0.55).length() < 1e-4);
    // Too close: as near as both bones allow.
    assert!((arm.reach(arm.root + Vec3::Y * 0.01).end.distance(arm.root) - 0.05).abs() < 1e-3);
    assert!(arm.reach(arm.root).middle.is_finite());
}

#[test]
fn the_elbow_never_flips_over() {
    let mut limb = arm();
    let mut before = limb.middle;
    // Around the shoulder, through it, and out of reach, always in small steps.
    for i in 0..4000 {
        let t = i as f32 * 0.005;
        let way = vec3((t * 1.3).cos(), (t * 0.9).sin(), (t * 0.7).sin() * 0.8);
        limb = limb.reach(limb.root + way * (0.35 + 0.33 * (t * 1.7).sin()));
        assert!(limb.middle.distance(before) < 0.1 || i == 0, "a jump at step {i}: {}", limb.middle.distance(before));
        assert!(limb.bend.is_normalized());
        before = limb.middle;
    }
}

#[test]
fn turns_bring_the_bones_to_their_places() {
    let arm = arm();
    let to = arm.reach(vec3(0.2, 1.1, 0.25));
    let [upper, lower] = arm.turns(&to);
    assert!((upper * (arm.middle - arm.root)).distance(to.middle - to.root) < 1e-4);
    assert!((lower * (arm.end - arm.middle)).distance(to.end - to.middle) < 1e-4);
}
