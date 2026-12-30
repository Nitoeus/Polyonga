//! Painting a picture directly on a mesh.

use glam::{Vec2, Vec3};
use polyonga_geometry::paint::{Canvas, Paint, PaintTool, Painter, Pixel, carry};
use polyonga_geometry::{Axis, Mesh, Modifier, Plane, Shape, Uvs};

const SIDE: usize = 256;
const RED: [u8; 3] = [220, 30, 40];

fn shape(kind: &str) -> Mesh {
    Shape::all().into_iter().find(|s| s.kind() == kind).unwrap().build()
}

fn flat(mesh: &Mesh) -> Uvs {
    Uvs::unwrap(mesh, Vec3::ONE, 66.0, Vec2::splat(SIDE as f32), 4.0)
}

fn painter(mesh: &Mesh) -> Painter {
    Painter::new(mesh, &flat(mesh), Vec3::ONE, [SIDE; 2], vec![[0; 4]; SIDE * SIDE])
}

fn brush(tool: PaintTool) -> Paint {
    Paint { tool, color: RED, radius: 0.2, strength: 1.0, softness: 0.3, plane: None }
}

fn count(pixels: &[Pixel]) -> usize {
    pixels.iter().filter(|p| p[3] > 0).count()
}

/// Color of the picture at a place of the surface.
fn color(painter: &Painter, place: Vec3) -> Pixel {
    painter.color_at(&painter.closest(place).unwrap())
}

#[test]
fn a_stroke_runs_over_edges() {
    let mesh = shape("box");
    let bounds = mesh.bounds();
    let mut painter = painter(&mesh);
    // From the front over the upper edge to the top.
    let front = painter.closest(Vec3::new(0.0, bounds.max.y - 0.15, bounds.max.z)).unwrap();
    let top = painter.closest(Vec3::new(0.0, bounds.max.y, bounds.max.z - 0.15)).unwrap();
    assert!(front.normal.z > 0.9 && top.normal.y > 0.9);
    painter.stroke(&brush(PaintTool::Brush), &front, &top);
    let red = [RED[0], RED[1], RED[2], 255];
    for step in 0..8 {
        let way = step as f32 * 0.018;
        assert_eq!(color(&painter, Vec3::new(0.0, bounds.max.y - way, bounds.max.z)), red, "front {way}");
        assert_eq!(color(&painter, Vec3::new(0.0, bounds.max.y, bounds.max.z - way)), red, "top {way}");
    }
    assert_eq!(color(&painter, Vec3::new(0.0, bounds.min.y, 0.0))[3], 0);
    assert!(painter.take_changes().is_some() && painter.take_changes().is_none());
    assert!(painter.finish() && !painter.finish());
}

#[test]
fn a_stroke_does_not_add_up() {
    let mesh = shape("sphere");
    let mut painter = painter(&mesh);
    let half = Paint { strength: 0.5, ..brush(PaintTool::Brush) };
    let spot = painter.closest(Vec3::new(0.0, 0.5, 9.0)).unwrap();
    for _ in 0..5 {
        painter.stroke(&half, &spot, &spot);
    }
    assert_eq!(painter.color_at(&spot)[3], 128);
    painter.finish();
    painter.stroke(&half, &spot, &spot);
    assert!(painter.color_at(&spot)[3].abs_diff(191) <= 1, "the next stroke does");
    painter.cancel();
    assert_eq!(painter.color_at(&spot)[3], 128);
}

#[test]
fn both_sides_and_thin_walls() {
    let mesh = shape("box");
    let mut painter = painter(&mesh);
    let bounds = mesh.bounds();
    let plane = Some(Plane::best(&mesh, Axis::X));
    let spot = painter.closest(Vec3::new(0.3, 0.5, bounds.max.z)).unwrap();
    painter.stroke(&Paint { plane, ..brush(PaintTool::Brush) }, &spot, &spot);
    assert_eq!(color(&painter, Vec3::new(-0.3, 0.5, bounds.max.z))[3], 255);

    // A plate that is much thinner than the brush.
    let mut plate = mesh.clone();
    plate.positions.iter_mut().for_each(|p| p.z *= 0.01);
    let mut painter = self::painter(&plate);
    let front = painter.closest(Vec3::new(0.0, 0.5, 1.0)).unwrap();
    painter.stroke(&brush(PaintTool::Brush), &front, &front);
    assert_eq!(color(&painter, Vec3::new(0.0, 0.5, 1.0))[3], 255);
    assert_eq!(color(&painter, Vec3::new(0.0, 0.5, -1.0))[3], 0);
}

#[test]
fn filling_and_erasing() {
    let mesh = shape("box");
    let mut painter = painter(&mesh);
    let spot = painter.closest(Vec3::new(0.0, 0.5, 9.0)).unwrap();
    let paint = brush(PaintTool::Fill);
    painter.fill(&paint, &spot, false);
    let one = count(painter.pixels());
    assert_eq!(color(&painter, Vec3::new(0.0, 0.5, -9.0))[3], 0);
    painter.finish();
    painter.fill(&paint, &spot, true);
    painter.finish();
    let all = count(painter.pixels());
    assert!(all > one * 5, "{one} {all}");
    painter.stroke(&brush(PaintTool::Erase), &spot, &spot);
    assert_eq!(painter.color_at(&spot), [0; 4]);
    assert!(count(painter.pixels()) < all);
}

#[test]
fn smoothing_leaves_no_seam() {
    let mesh = shape("box");
    let bounds = mesh.bounds();
    let mut painter = painter(&mesh);
    // A red front and a blue top meet at an edge that is cut on the picture.
    for (place, color) in [(Vec3::new(0.0, 0.5, 9.0), RED), (Vec3::new(0.0, 9.0, 0.0), [20, 40, 230])] {
        let spot = painter.closest(place).unwrap();
        painter.fill(&Paint { color, ..brush(PaintTool::Fill) }, &spot, false);
        painter.finish();
    }
    let edge = painter.closest(Vec3::new(0.0, bounds.max.y, bounds.max.z)).unwrap();
    painter.stroke(&brush(PaintTool::Smooth), &edge, &edge);
    let front = color(&painter, Vec3::new(0.0, bounds.max.y - 0.005, bounds.max.z));
    let top = color(&painter, Vec3::new(0.0, bounds.max.y, bounds.max.z - 0.005));
    let difference = front.iter().zip(top).map(|(a, b)| a.abs_diff(b)).max().unwrap();
    assert!(difference < 40, "{front:?} {top:?}");
    assert!(front[2] > 60 && top[0] > 60, "both colors are mixed: {front:?} {top:?}");
}

#[test]
fn paint_moves_to_another_surface() {
    let mesh = shape("box");
    let mut painter = painter(&mesh);
    let spot = painter.closest(Vec3::new(0.0, 0.5, 9.0)).unwrap();
    painter.fill(&brush(PaintTool::Fill), &spot, false);
    let bevel = Modifier::all().into_iter().find(|m| m.kind() == "bevel").unwrap();
    let rounded = bevel.apply(mesh.clone());
    assert_ne!(rounded.faces.len(), mesh.faces.len());
    let old = Canvas::new(&mesh, &flat(&mesh), Vec3::ONE, [SIDE; 2]);
    let uvs = flat(&rounded);
    let new = Canvas::new(&rounded, &uvs, Vec3::ONE, [SIDE; 2]);
    let pixels = carry(&old, painter.pixels(), &new);
    let moved = Painter::new(&rounded, &uvs, Vec3::ONE, [SIDE; 2], pixels);
    let red = [RED[0], RED[1], RED[2], 255];
    for (place, wanted) in [
        (Vec3::new(0.0, 0.5, 9.0), red),
        (Vec3::new(0.2, 0.3, 9.0), red),
        (Vec3::new(0.0, 0.5, -9.0), [0; 4]),
        (Vec3::new(9.0, 0.5, 0.0), [0; 4]),
        (Vec3::new(0.0, 9.0, 0.0), [0; 4]),
    ] {
        assert_eq!(color(&moved, place), wanted, "{place}");
    }
}

#[test]
fn every_shape_can_be_painted() {
    for shape in Shape::all() {
        let mesh = shape.build();
        let mut painter = painter(&mesh);
        for f in 0..mesh.faces.len() {
            let spot = painter.closest(mesh.positions[mesh.faces[f].verts[0] as usize]).unwrap();
            painter.stroke(&brush(PaintTool::Brush), &spot, &spot);
            assert!(painter.color_at(&spot)[3] > 200, "{} face {f}: {:?}", shape.kind(), painter.color_at(&spot));
            painter.finish();
        }
    }
}

#[test]
fn restored_layouts_fit_the_same_faces() {
    let mesh = shape("cylinder");
    let uvs = flat(&mesh);
    let page = Vec2::splat(SIDE as f32);
    let restore = |mesh: &Mesh| Uvs::restore(mesh, Vec3::ONE, page, uvs.corners().to_vec(), uvs.piece_of.clone());
    let same = restore(&mesh).unwrap();
    assert_eq!((same.corners(), same.pieces), (uvs.corners(), uvs.pieces));
    assert!((same.most_stretch() - uvs.most_stretch()).abs() < 0.02, "{}", same.most_stretch());
    let mut tall = mesh.clone();
    tall.positions.iter_mut().for_each(|p| p.y *= 2.0);
    assert!(restore(&tall).unwrap().most_stretch() > 1.3);
    assert!(restore(&shape("box")).is_none());
}

#[test]
#[ignore = "measures time; run it alone in a release build"]
fn painting_is_quick() {
    use std::time::Instant;
    let ms = |start: Instant| start.elapsed().as_secs_f32() * 1000.0;
    let ball = shape("sphere");
    let fine = Modifier::Subdivide { levels: 4, smooth: false, crease: 0.0 }.apply(ball.clone());
    for (name, mesh) in [("box", shape("box")), ("ball", ball), ("fine ball", fine)] {
        for side in [1024, 2048] {
            let uvs = Uvs::unwrap(&mesh, Vec3::ONE, 66.0, Vec2::splat(side as f32), 4.0);
            let start = Instant::now();
            let mut painter = Painter::new(&mesh, &uvs, Vec3::ONE, [side; 2], vec![[9, 9, 9, 255]; side * side]);
            eprintln!("{name} {side}, {} triangles: ready in {:.1} ms", mesh.triangle_count(), ms(start));
            let start = Instant::now();
            let canvas = Canvas::new(&mesh, &uvs, Vec3::ONE, [side; 2]);
            carry(&canvas, painter.pixels(), &canvas);
            eprintln!("  carried in {:.1} ms", ms(start));
            for tool in [PaintTool::Brush, PaintTool::Smooth] {
                for radius in [0.05, 0.2, 1.0] {
                    let paint = Paint { radius, ..brush(tool) };
                    let mut times = Vec::new();
                    for i in 0..30 {
                        let at = |i: i32| Vec3::new(i as f32 * 0.02 - 0.3, 0.5, 9.0);
                        let (from, to) = (painter.closest(at(i)).unwrap(), painter.closest(at(i + 1)).unwrap());
                        let start = Instant::now();
                        painter.stroke(&paint, &from, &to);
                        times.push(ms(start));
                    }
                    painter.finish();
                    times.sort_by(f32::total_cmp);
                    eprintln!("  {tool:?} {radius} m: median {:.2} ms, longest {:.2} ms", times[15], times[29]);
                }
            }
        }
    }
}
