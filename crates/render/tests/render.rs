use glam::{Vec2, Vec3};
use polyonga_core::geometry::{Bounds, Shape};
use polyonga_core::library::Library;
use polyonga_core::{Document, Evaluator, Lang, Object};
use polyonga_render::pick::pick;
use polyonga_render::{Backdrop, Camera, Frame, Projection, headless};

fn block_on<T>(future: impl Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(future)
}

fn cube(color: &str) -> Document {
    let mut doc = Document::default();
    let mut object = Object::new("box", Some(Shape::Box(Default::default())));
    object.colors = vec![doc.palette.resolve(color).unwrap()];
    doc.add(object).unwrap();
    doc
}

#[test]
fn projection_and_rays_agree() {
    for projection in [Projection::Perspective, Projection::Orthographic] {
        let mut camera = Camera { projection, ..Default::default() };
        camera.orbit(Vec2::new(0.4, 0.2));
        for point in [Vec3::ZERO, Vec3::new(1.0, 0.5, -1.0), Vec3::new(-2.0, 1.0, 0.3)] {
            let uv = camera.project(point, 1.6).unwrap();
            let ray = camera.ray(uv, 1.6);
            let miss = (point - ray.origin).cross(ray.dir).length();
            assert!(miss < 1e-3, "{projection:?} misses by {miss}");
        }
    }
}

#[test]
fn framing_fits_the_bounds_into_view() {
    let bounds = Bounds { min: Vec3::new(3.0, 0.0, -1.0), max: Vec3::new(9.0, 2.0, 4.0) };
    for projection in [Projection::Perspective, Projection::Orthographic] {
        let mut camera = Camera { projection, ..Default::default() };
        camera.frame(bounds, 0.7);
        for corner in [bounds.min, bounds.max, Vec3::new(9.0, 0.0, -1.0), Vec3::new(3.0, 2.0, 4.0)] {
            let uv = camera.project(corner, 0.7).unwrap();
            assert!(uv.cmpge(Vec2::ZERO).all() && uv.cmple(Vec2::ONE).all(), "{projection:?} {uv}");
        }
    }
}

#[test]
fn picking_finds_the_front_face() {
    let doc = cube("red");
    let scene = Evaluator::default().scene(&doc);
    let camera = Camera { yaw: 0.0, pitch: 0.0, target: Vec3::Y * 0.5, ..Default::default() };
    let hit = pick(&camera.ray(Vec2::splat(0.5), 1.0), &scene).unwrap();
    assert!((hit.normal - Vec3::Z).length() < 1e-4);
    assert!((hit.point.z - 0.5).abs() < 1e-4);
    assert!(pick(&camera.ray(Vec2::ZERO, 1.0), &scene).is_none());
}

#[test]
fn renders_the_model_on_a_transparent_background() {
    let doc = cube("red");
    let scene = Evaluator::default().scene(&doc);
    let mut renderer = block_on(headless::renderer()).unwrap();
    let mut camera = Camera::default();
    camera.frame(scene[0].bounds(), 1.0);
    let frame = Frame {
        camera,
        instances: &scene,
        palette: &doc.palette,
        backdrop: Backdrop::TRANSPARENT,
        lines: &[],
        lines_on_top: &[],
        pixels_per_point: 1.0,
    };
    let pixels = renderer.render_image([65, 65], &frame).unwrap();
    assert_eq!(pixels.len(), 65 * 65 * 4);
    let center = &pixels[(32 * 65 + 32) * 4..][..4];
    assert_eq!(center[3], 255);
    assert!(center[0] > 120 && center[0] > center[1] * 2, "expected red, got {center:?}");
    assert_eq!(&pixels[..4], &[0, 0, 0, 0]);
}

/// Writes an overview of all parts when `POLYONGA_SHEET` names a folder.
#[test]
fn part_sheet() {
    let Some(dir) = std::env::var_os("POLYONGA_SHEET") else { return };
    let dir = std::path::PathBuf::from(dir);
    let library = Library::load_from("does-not-exist".into());
    let mut renderer = block_on(headless::renderer()).unwrap();
    for kit in &library.kits {
        let cell = 300usize;
        let columns = 5usize;
        let rows = kit.parts.len().div_ceil(columns);
        let mut sheet = vec![255u8; cell * columns * cell * rows * 4];
        for (i, part) in kit.parts.iter().enumerate() {
            let mut doc = Document::default();
            doc.add_part(part, Vec3::ZERO, Lang::En).unwrap();
            let scene = Evaluator::default().scene(&doc);
            let bounds = scene.iter().filter(|i| !i.is_operand).fold(Bounds::EMPTY, |b, i| b.union(i.bounds()));
            let mut camera = Camera::default();
            camera.frame(bounds, 1.0);
            let instances: Vec<_> = scene.into_iter().filter(|i| !i.is_operand).collect();
            let backdrop = Backdrop { color: Some([0.93, 0.94, 0.96]), grid: [0.6, 0.6, 0.7, 0.4], ground_shadow: 0.3 };
            let frame = Frame {
                camera,
                instances: &instances,
                palette: &doc.palette,
                backdrop,
                lines: &[],
                lines_on_top: &[],
                pixels_per_point: 1.0,
            };
            let pixels = renderer.render_image([cell as u32; 2], &frame).unwrap();
            let (cx, cy) = (i % columns * cell, i / columns * cell);
            for y in 0..cell {
                let to = ((cy + y) * cell * columns + cx) * 4;
                sheet[to..to + cell * 4].copy_from_slice(&pixels[y * cell * 4..(y + 1) * cell * 4]);
            }
        }
        let image =
            polyonga_export::image::Image { width: (cell * columns) as u32, height: (cell * rows) as u32, rgba: sheet };
        std::fs::write(dir.join(format!("{}.png", kit.id)), image.to_png().unwrap()).unwrap();
    }
}
