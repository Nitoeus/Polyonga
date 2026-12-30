//! Shortcuts and threads for large meshes give the same results as the slow way.

use glam::{Vec2, Vec3};
use polyonga_geometry::bvh::Bvh;
use polyonga_geometry::triangulate::{split_quad, triangulate_2d};
use polyonga_geometry::{Face, Mesh, parallel};

/// Numbers from 0 to 1 that are the same in every run.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// Wavy ground around the origin, made of triangles.
fn hills(side: u32) -> Mesh {
    let place = |i: u32| i as f32 / side as f32 * 4.0 - 2.0;
    let point = |x: f32, z: f32| Vec3::new(x, 0.3 * (x * 5.0).sin() * (z * 4.0).cos(), z);
    let row = side + 1;
    let positions = (0..row * row).map(|i| point(place(i % row), place(i / row))).collect();
    let triangles = (0..side * side).flat_map(|i| {
        let a = i / side * row + i % side;
        [vec![a, a + row, a + 1], vec![a + 1, a + row, a + row + 1]]
    });
    Mesh { positions, faces: triangles.map(|verts| Face { verts, slot: 0 }).collect(), ..Mesh::default() }
}

#[test]
fn quads_are_split_as_before() {
    let mut dice = Dice(7);
    let (mut quick, count) = (0, 50_000);
    for i in 0..count {
        // Every shape there is: convex, concave, crossing, with points in one place or on a line.
        let steps = [4.0, 9.0, 1e6][i % 3];
        let points: [Vec2; 4] = std::array::from_fn(|_| Vec2::new(dice.next(), dice.next()) * steps);
        let points = if i % 3 == 2 { points } else { points.map(Vec2::floor) };
        if let Some(triangles) = split_quad(points) {
            assert_eq!(triangulate_2d(&points), triangles, "{points:?}");
            quick += 1;
        }
    }
    let square = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y];
    assert_eq!(triangulate_2d(&square), split_quad(square).expect("a square is easy"));
    // Half of them run the wrong way round, and many others cross themselves.
    assert!(quick > count / 6, "only {quick} of {count}");
}

#[test]
fn a_large_tree_finds_what_a_search_through_everything_finds() {
    let mesh = hills(100);
    assert!(mesh.faces.len() > 10_000, "more than one thread is needed");
    let tree = Bvh::new(&mesh);
    let corners = |face: usize| [0, 1, 2].map(|i| mesh.positions[mesh.faces[face].verts[i] as usize]);
    let slow = |origin: Vec3, dir: Vec3| {
        let hit = |face: usize| {
            let [a, b, c] = corners(face);
            let normal = (b - a).cross(c - a);
            let t = (a - origin).dot(normal) / dir.dot(normal);
            let p = origin + dir * t;
            let is_inside = [(a, b), (b, c), (c, a)].iter().all(|(a, b)| (b - a).cross(p - a).dot(normal) >= 0.0);
            (t > 0.0 && is_inside).then_some(t)
        };
        (0..mesh.faces.len()).filter_map(hit).min_by(f32::total_cmp)
    };
    let (mut dice, mut hits) = (Dice(3), 0);
    for _ in 0..60 {
        let origin = Vec3::new(dice.next(), dice.next(), dice.next()) * 6.0 - 3.0;
        let dir = (Vec3::new(dice.next(), dice.next(), dice.next()) * 1.6 - 0.8 - origin).normalize();
        match (tree.hit(origin, dir), slow(origin, dir)) {
            (Some((t, _)), Some(expected)) => {
                assert!((t - expected).abs() < 1e-3, "{t} instead of {expected}");
                hits += 1;
            }
            (None, None) => {}
            (found, expected) => panic!("{found:?} instead of {expected:?} from {origin} to {dir}"),
        }
    }
    assert!(hits > 20, "only {hits} hits");
}

#[test]
fn results_keep_the_order_of_their_jobs() {
    let jobs: Vec<usize> = (0..1000).collect();
    let twice = parallel::each(&jobs, |&job| job * 2);
    assert!(twice.iter().enumerate().all(|(i, &n)| n == i * 2) && twice.len() == 1000);
    assert!(parallel::each(&[] as &[usize], |&job| job).is_empty());
    let ranges: Vec<_> = parallel::ranges(10, 4).collect();
    assert_eq!(ranges, [0..4, 4..8, 8..10]);
    assert_eq!(parallel::ranges(0, 4).count(), 0);
}
