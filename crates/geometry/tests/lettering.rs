//! Letters with more corners than any font should have.

use glam::Vec2;
use polyonga_geometry::Letters;
use polyonga_geometry::lettering::letters;
use std::f32::consts::TAU;
use std::time::Instant;

/// A circle with dents, counterclockwise or as a hole.
fn ring(center: Vec2, radius: f32, count: usize, is_hole: bool) -> Vec<Vec2> {
    let place = |i: usize| {
        let angle = if is_hole { -(i as f32) } else { i as f32 } / count as f32 * TAU;
        center + Vec2::from_angle(angle) * radius * if i % 2 == 0 { 1.0 } else { 0.8 }
    };
    (0..count).map(place).collect()
}

/// A plate with this many holes in rows of 15, with six corners each.
fn sieve(holes: usize, around: usize) -> Letters {
    let hole = |i: usize| ring(Vec2::new((i % 15) as f32 - 7.0, (i / 15) as f32 - 7.0) * 0.1, 0.03, 6, true);
    let outlines = [ring(Vec2::ZERO, 2.0, around, false)].into_iter().chain((0..holes).map(hole)).collect();
    Letters { outlines, ..Letters::default() }
}

#[test]
fn letters_with_many_holes_are_filled_or_refused() {
    for (holes, around) in [(0, 1400), (200, 200)] {
        let plate = sieve(holes, around);
        assert_eq!(plate.check(), Ok(()));
        let start = Instant::now();
        let mesh = letters(&plate.outlines, 1.0, 0.2);
        println!("{holes} holes, {around} around: {:?}", start.elapsed());
        mesh.validate().unwrap();
        let start = Instant::now();
        let count: usize =
            mesh.faces.iter().map(|f| polyonga_geometry::triangulate::triangulate(&mesh, &f.verts).len()).sum();
        println!("  {count} triangles: {:?}", start.elapsed());
        assert!(mesh.faces.len() >= 2 + holes * 6);
    }
    assert!(sieve(0, 4000).check().is_err());
    assert!(sieve(225, 600).check().is_err());
    let many = Letters { outlines: vec![ring(Vec2::ZERO, 1.0, 100, false); 600], ..Letters::default() };
    assert!(many.check().unwrap_err().contains("too detailed"));
}
