use glam::{Vec2, Vec3};
use polyonga_core::geometry::paint::{Area, PaintTool};
use polyonga_core::geometry::shape::Icosphere;
use polyonga_core::geometry::{Bounds, Normals, Shape};
use polyonga_core::image::Image;
use polyonga_core::library::Library;
use polyonga_core::{
    BakeJob, BakeOptions, Document, Evaluated, Evaluator, Lang, Object, PaintStroke, Pattern, Texture, Unwrap,
};
use polyonga_render::pick::pick;
use polyonga_render::{Backdrop, Camera, Frame, Light, Projection, Target, headless};
use std::sync::Arc;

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
fn fitting_leaves_only_a_narrow_edge() {
    let shapes = [Vec3::new(6.0, 2.0, 5.0), Vec3::new(0.02, 0.02, 9.0), Vec3::new(4.0, 0.0, 4.0), Vec3::splat(0.001)];
    for (size, projection) in
        shapes.into_iter().flat_map(|s| [(s, Projection::Perspective), (s, Projection::Orthographic)])
    {
        let points = Bounds { min: Vec3::ONE, max: Vec3::ONE + size }.corners();
        for (yaw, pitch) in [(0.65, 0.45), (0.0, 0.0), (0.0, std::f32::consts::FRAC_PI_2), (3.8, -0.4)] {
            let mut camera = Camera { yaw, pitch, projection, ..Default::default() };
            camera.fit(points, 1.5);
            let seen: Vec<Vec2> = points.iter().map(|&p| camera.project(p, 1.5).unwrap()).collect();
            let low = seen.iter().copied().fold(Vec2::INFINITY, Vec2::min);
            let high = seen.iter().copied().fold(Vec2::NEG_INFINITY, Vec2::max);
            assert!(low.cmpge(Vec2::splat(0.03)).all() && high.cmple(Vec2::splat(0.97)).all(), "{size} {low} {high}");
            let widest = (high - low).max_element();
            // Thin and tiny things stay a little further away, so that nothing is cut off.
            assert!(size.min_element() < 0.1 || widest > 0.9, "{size} {projection:?} fills only {widest}");
        }
    }
    let mut camera = Camera::default();
    camera.fit([], 1.0);
    assert_eq!(camera, Camera::default());
}

#[test]
fn the_light_of_the_camera_only_reaches_the_shade() {
    let doc = cube("red");
    let scene = Evaluator::default().scene(&doc);
    let mut renderer = block_on(headless::renderer()).unwrap();
    let mut middle = |yaw: f32, fill: f32| {
        let mut camera = Camera { yaw, pitch: 0.0, ..Default::default() };
        camera.fit(Bounds { min: Vec3::new(-0.5, 0.0, -0.5), max: Vec3::new(0.5, 1.0, 0.5) }.corners(), 1.0);
        let frame = Frame {
            camera,
            instances: &scene,
            palette: &doc.palette,
            backdrop: Backdrop::TRANSPARENT,
            light: Light::Day,
            fill,
            lines: &[],
            lines_on_top: &[],
            ghosts: &[],
            sheets: &[],
            pixels_per_point: 1.0,
        };
        let rgba = renderer.render_image([64; 2], &frame).unwrap();
        i32::from(rgba[(32 * 64 + 32) * 4])
    };
    let (front, back) = (middle(0.0, 0.0), middle(std::f32::consts::PI, 0.0));
    let (front_filled, back_filled) = (middle(0.0, 0.7), middle(std::f32::consts::PI, 0.7));
    assert!(back + 25 < front, "the back is in the shade: {back} {front}");
    assert!(back_filled > back + 25, "{back} {back_filled}");
    assert!(back_filled - back > front_filled - front, "{front} {front_filled}");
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
        light: Light::Day,
        fill: 0.0,
        lines: &[],
        lines_on_top: &[],
        ghosts: &[],
        sheets: &[],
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
                light: Light::Day,
                fill: 0.0,
                lines: &[],
                lines_on_top: &[],
                ghosts: &[],
                sheets: &[],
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

#[test]
fn smooth_shapes_have_no_visible_faces() {
    let mut renderer = block_on(headless::renderer()).unwrap();
    // Largest step in brightness between neighbors in the middle of a cylinder.
    let mut step = |smooth: f32| {
        let mut doc = Document::default();
        let mut object = Object::new("cylinder", Some(Shape::Cylinder(Default::default())));
        object.smooth = smooth;
        doc.add(object).unwrap();
        let scene = Evaluator::default().scene(&doc);
        let mut camera = Camera { pitch: 0.0, ..Default::default() };
        camera.frame(scene[0].bounds(), 1.0);
        let frame = Frame {
            camera,
            instances: &scene,
            palette: &doc.palette,
            backdrop: Backdrop::TRANSPARENT,
            light: Light::Day,
            fill: 0.0,
            lines: &[],
            lines_on_top: &[],
            ghosts: &[],
            sheets: &[],
            pixels_per_point: 1.0,
        };
        let pixels = renderer.render_image([129, 129], &frame).unwrap();
        let row: Vec<i32> = (45..84).map(|x| i32::from(pixels[(64 * 129 + x) * 4])).collect();
        row.windows(2).map(|p| (p[0] - p[1]).abs()).max().unwrap()
    };
    let (flat, smooth) = (step(0.0), step(50.0));
    assert!(flat > 3 * smooth.max(1), "flat {flat}, smooth {smooth}");
}

#[test]
fn a_patched_mesh_looks_like_a_new_one() {
    let mut doc = cube("red");
    let ball = Shape::all().into_iter().find(|s| s.kind() == "sphere").unwrap();
    let id = doc.objects()[0].id;
    let object = doc.get_mut(id).unwrap();
    (object.shape, object.smooth) = (Some(ball), 50.0);
    let mut scene = Evaluator::default().scene(&doc);
    let old = scene[0].mesh.clone();
    let mut mesh = old.mesh.clone();
    mesh.positions.iter_mut().filter(|p| p.x > 0.2).for_each(|p| p.y += 0.3);
    let normals = Normals::smooth(&mesh, 50.0);
    let new = Arc::new(Evaluated::finished(mesh.clone(), old.swatches.clone(), Some(normals.clone())));
    let camera = Camera { target: Vec3::Y * 0.5, ..Default::default() };
    let mut renderer = block_on(headless::renderer()).unwrap();
    let mut picture = |mesh: &Arc<Evaluated>, change: &mut dyn FnMut(&mut polyonga_render::Renderer)| {
        change(&mut renderer);
        scene[0].mesh = mesh.clone();
        let frame = Frame {
            camera,
            instances: &scene,
            palette: &doc.palette,
            backdrop: Backdrop::TRANSPARENT,
            light: Light::Day,
            fill: 0.0,
            lines: &[],
            lines_on_top: &[],
            ghosts: &[],
            sheets: &[],
            pixels_per_point: 1.0,
        };
        renderer.render_image([160, 160], &frame).unwrap()
    };
    let before = picture(&old, &mut |_| {});
    let faces: Vec<u32> = (0..mesh.faces.len() as u32).collect();
    let patched = picture(&old, &mut |r| r.patch(&old, &mesh, Some(&normals), &faces));
    assert_ne!(patched, before);
    let forgotten = picture(&old, &mut |r| r.forget(&old));
    assert_eq!(forgotten, before);
    let handed = picture(&new, &mut |r| {
        r.patch(&old, &mesh, Some(&normals), &faces);
        r.hand_over(&old, &new);
    });
    let fresh = picture(&new, &mut |r| r.forget(&new));
    assert_eq!(handed, fresh);
}

/// Color in the middle of a picture of `doc`, seen from the front.
fn middle(doc: &Document, light: Light) -> [u8; 4] {
    let scene = Evaluator::default().scene(doc);
    let mut camera = Camera { yaw: 0.0, pitch: 0.0, ..Default::default() };
    camera.frame(scene.iter().fold(Bounds::EMPTY, |b, i| b.union(i.bounds())), 1.0);
    let frame = Frame {
        camera,
        instances: &scene,
        palette: &doc.palette,
        backdrop: Backdrop::TRANSPARENT,
        light,
        fill: 0.0,
        lines: &[],
        lines_on_top: &[],
        ghosts: &[],
        sheets: &[],
        pixels_per_point: 1.0,
    };
    let pixels = block_on(headless::renderer()).unwrap().render_image([65, 65], &frame).unwrap();
    pixels[(32 * 65 + 32) * 4..][..4].try_into().unwrap()
}

#[test]
fn glass_shows_what_is_behind_it() {
    let mut doc = cube("red");
    let mut pane = Object::new("pane", Some(Shape::Box(Default::default())));
    let blue = doc.palette.resolve("#2040ff").unwrap();
    pane.colors = vec![blue];
    pane.transform.position = Vec3::new(0.0, 0.0, 2.0);
    let pane = doc.add(pane).unwrap();
    let solid = middle(&doc, Light::Day);
    assert!(solid[2] > 2 * solid[0], "{solid:?}");

    doc.palette.swatches[usize::from(blue)].opacity = 0.3;
    let clear = middle(&doc, Light::Day);
    assert!(clear[0] > solid[0] + 40 && clear[2] > 30 && clear[3] == 255, "{clear:?}");
    // The same when one of the objects is mirrored, which turns its faces around.
    doc.get_mut(pane).unwrap().transform.scale.x = -1.0;
    let mirrored = middle(&doc, Light::Day);
    assert!(clear.iter().zip(mirrored).all(|(a, b)| a.abs_diff(b) < 3), "{clear:?} {mirrored:?}");

    // Alone it lets the background through.
    let red = doc.objects()[0].id;
    doc.delete(&[red]).unwrap();
    let alone = middle(&doc, Light::Day);
    assert!((60..220).contains(&alone[3]), "{alone:?}");
}

#[test]
fn every_light_looks_different() {
    let doc = cube("white");
    let brightness = |light| middle(&doc, light)[..3].iter().map(|&c| u32::from(c)).sum::<u32>();
    let all = Light::ALL.map(brightness);
    assert!(all[3] < all[0] / 2 + 100 && all[3] > 60, "night is dark, not black: {all:?}");
    let sunset = middle(&doc, Light::Sunset);
    assert!(sunset[0] > sunset[2] + 15, "warm: {sunset:?}");
}

#[test]
fn pictures_lie_the_right_way_up_on_the_surface() {
    let mut doc = cube("red");
    let id = doc.objects()[0].id;
    let plain = middle(&doc, Light::Day);
    doc.unwrap_object(id, Unwrap::default()).unwrap();
    assert_eq!(middle(&doc, Light::Day), plain, "being laid flat changes nothing visible");
    let clear = doc.add_image("clear", Image::new(4, 4));
    doc.set_texture(id, Some(Texture::new(Pattern::Image(clear)))).unwrap();
    assert_eq!(middle(&doc, Light::Day), plain, "the color shows through");

    // Every place of the picture has its own color: red grows to the right, green downwards.
    let side = 256u32;
    let rgba = (0..side * side).flat_map(|i| [(i % side) as u8, (i / side) as u8, 0, 255]).collect();
    let map = doc.add_image("map", Image { width: side, height: side, rgba });
    doc.set_texture(id, Some(Texture::new(Pattern::Image(map)))).unwrap();
    let scene = Evaluator::default().scene(&doc);
    let camera = Camera { yaw: 0.0, pitch: 0.0, target: Vec3::Y * 0.5, ..Default::default() };
    let frame = Frame {
        camera,
        instances: &scene,
        palette: &doc.palette,
        backdrop: Backdrop::TRANSPARENT,
        light: Light::Day,
        fill: 0.0,
        lines: &[],
        lines_on_top: &[],
        ghosts: &[],
        sheets: &[],
        pixels_per_point: 1.0,
    };
    let pixels = block_on(headless::renderer()).unwrap().render_image([200, 200], &frame).unwrap();
    let at = |x: f32, y: f32| {
        let uv = camera.project(Vec3::new(x, y, 0.5), 1.0).unwrap() * 200.0;
        let i = (uv.y as usize * 200 + uv.x as usize) * 4;
        [i32::from(pixels[i]), i32::from(pixels[i + 1])]
    };
    let (left, right, top, bottom) = (at(-0.3, 0.5), at(0.3, 0.5), at(0.0, 0.8), at(0.0, 0.2));
    assert!(right[0] > left[0] + 10, "{left:?} {right:?}");
    assert!(bottom[1] > top[1] + 10, "{top:?} {bottom:?}");
}

#[test]
fn a_patched_picture_looks_like_a_new_one() {
    let mut doc = cube("red");
    let id = doc.objects()[0].id;
    let stroke = |x: f32| PaintStroke {
        tool: PaintTool::Brush,
        color: [20, 60, 220],
        points: vec![Vec3::new(x, 0.2, 0.5), Vec3::new(x, 0.8, 0.5)],
        radius: 0.1,
        strength: 0.8,
        softness: 0.5,
        everything: false,
    };
    let mut evaluator = Evaluator::default();
    doc.paint(id, &[stroke(-0.2)], None, &mut evaluator).unwrap();
    let old = doc.images()[0].clone();
    let mut later = doc.clone();
    later.paint(id, &[stroke(0.2)], None, &mut evaluator).unwrap();
    let new = later.images()[0].clone();
    // From far away, so that the smaller copies are used too.
    let camera = Camera { target: Vec3::Y * 0.5, distance: 12.0, ..Default::default() };
    let mut renderer = block_on(headless::renderer()).unwrap();
    let mut picture = |doc: &Document, change: &mut dyn FnMut(&mut polyonga_render::Renderer)| {
        change(&mut renderer);
        let scene = Evaluator::default().scene(doc);
        let frame = Frame {
            camera,
            instances: &scene,
            palette: &doc.palette,
            backdrop: Backdrop::TRANSPARENT,
            light: Light::Day,
            fill: 0.0,
            lines: &[],
            lines_on_top: &[],
            ghosts: &[],
            sheets: &[],
            pixels_per_point: 1.0,
        };
        renderer.render_image([200, 200], &frame).unwrap()
    };
    let before = picture(&doc, &mut |_| {});
    let differs = |i: &usize| old.image.pixels()[*i] != new.image.pixels()[*i];
    let changed: Vec<_> = (0..old.image.pixels().len()).filter(differs).collect();
    let width = old.image.size()[0];
    let (columns, rows) = (|i: &usize| i % width, |i: &usize| i / width);
    let area = Area {
        min: [changed.iter().map(columns).min().unwrap(), changed.iter().map(rows).min().unwrap()],
        max: [changed.iter().map(columns).max().unwrap() + 1, changed.iter().map(rows).max().unwrap() + 1],
    };
    assert!(area.max[0] - area.min[0] < width / 2, "{area:?}");
    let patched = picture(&doc, &mut |r| r.patch_picture(&old, new.image.pixels(), area));
    assert_ne!(patched, before);
    assert_eq!(picture(&doc, &mut |r| r.forget_picture(&old)), before);
    let handed = picture(&later, &mut |r| {
        r.patch_picture(&old, new.image.pixels(), area);
        r.hand_over_picture(&old, &new);
    });
    assert_eq!(handed, patched);
    assert_eq!(picture(&later, &mut |r| r.forget_picture(&new)), handed);
}

#[test]
#[ignore = "measures time; run it alone in a release build"]
fn patching_a_picture_is_quick() {
    let mut doc = cube("red");
    let id = doc.objects()[0].id;
    doc.begin_paint(id, Default::default(), &mut Evaluator::default()).unwrap();
    let all = PaintStroke {
        tool: PaintTool::Fill,
        color: [20, 60, 220],
        points: Vec::new(),
        radius: 0.0,
        strength: 1.0,
        softness: 0.0,
        everything: true,
    };
    doc.paint(id, &[all], None, &mut Evaluator::default()).unwrap();
    let scene = Evaluator::default().scene(&doc);
    let picture = scene[0].cover.clone().unwrap().picture;
    let frame = Frame {
        camera: Camera::default(),
        instances: &scene,
        palette: &doc.palette,
        backdrop: Backdrop::TRANSPARENT,
        light: Light::Day,
        fill: 0.0,
        lines: &[],
        lines_on_top: &[],
        ghosts: &[],
        sheets: &[],
        pixels_per_point: 1.0,
    };
    let mut renderer = block_on(headless::renderer()).unwrap();
    for size in [0, 128, 512, 1024] {
        let mut times: Vec<_> = (0..60)
            .map(|_| {
                let start = std::time::Instant::now();
                if size > 0 {
                    renderer.patch_picture(&picture, picture.image.pixels(), Area { min: [0, 0], max: [size, size] });
                }
                renderer.render_image([512, 512], &frame).unwrap();
                start.elapsed().as_secs_f32() * 1000.0
            })
            .collect();
        times.sort_by(f32::total_cmp);
        eprintln!("{size} pixels changed: {:.1} ms, longest {:.1} ms", times[30], times[59]);
    }
}

#[test]
fn a_baked_model_looks_like_the_original() {
    let mut doc = Document::default();
    let mut ids = Vec::new();
    for (i, (kind, color, smooth)) in
        [("box", "red", 0.0), ("sphere", "blue", 50.0), ("cylinder", "gold", 50.0), ("cone", "green", 0.0)]
            .into_iter()
            .enumerate()
    {
        let mut object = Object::new(kind, Shape::all().into_iter().find(|s| s.kind() == kind));
        object.colors = vec![doc.palette.resolve(color).unwrap()];
        object.transform.position = Vec3::new(i as f32 * 1.3 - 2.0, 0.0, (i % 2) as f32 * 0.7);
        object.transform.rotation = Vec3::new(0.0, 25.0 * i as f32, 10.0);
        object.smooth = smooth;
        ids.push(doc.add(object).unwrap());
    }
    // Paint, a picture that repeats, and a mirrored shape are part of it.
    let dab = PaintStroke {
        tool: PaintTool::Brush,
        color: [250, 230, 40],
        points: vec![Vec3::new(-2.0, 0.6, 0.5)],
        radius: 0.25,
        strength: 1.0,
        softness: 0.3,
        everything: false,
    };
    doc.paint(ids[0], &[dab], None, &mut Evaluator::default()).unwrap();
    doc.set_texture(ids[3], Some(Texture { pattern: Pattern::Checker, repeat: 1.0 })).unwrap();
    doc.get_mut(ids[1]).unwrap().transform.scale = Vec3::new(-1.0, 1.2, 0.8);

    let mut renderer = block_on(headless::renderer()).unwrap();
    let mut picture = |doc: &Document, yaw: f32| {
        let mut evaluator = Evaluator::default();
        let scene = evaluator.scene(doc);
        let mut camera = Camera { yaw, ..Default::default() };
        camera.frame(Bounds { min: Vec3::new(-2.6, 0.0, -0.8), max: Vec3::new(2.6, 1.3, 1.5) }, 1.0);
        let frame = Frame {
            camera,
            instances: &scene,
            palette: &doc.palette,
            backdrop: Backdrop::TRANSPARENT,
            light: Light::Day,
            fill: 0.0,
            lines: &[],
            lines_on_top: &[],
            ghosts: &[],
            sheets: &[],
            pixels_per_point: 1.0,
        };
        Image { width: 400, height: 400, rgba: renderer.render_image([400, 400], &frame).unwrap() }
    };
    let before = [0.5, 2.6].map(|yaw| picture(&doc, yaw));
    let options = BakeOptions { shadow: false, size: 2048, ..Default::default() };
    let job = BakeJob::new(&doc, &ids, options, &mut Evaluator::default()).unwrap();
    doc.add_baked("baked", job.run(&Default::default()).unwrap()).unwrap();
    for (before, yaw) in before.iter().zip([0.5, 2.6]) {
        let after = picture(&doc, yaw);
        if let Some(folder) = std::env::var_os("POLYONGA_SHOTS") {
            let folder = std::path::PathBuf::from(folder);
            std::fs::write(folder.join(format!("bake_before_{yaw}.png")), before.to_png().unwrap()).unwrap();
            std::fs::write(folder.join(format!("bake_after_{yaw}.png")), after.to_png().unwrap()).unwrap();
        }
        let pairs = before.pixels().iter().zip(after.pixels());
        let shown = pairs.clone().filter(|(a, _)| a[3] > 0).count();
        let far = pairs.filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 24)).count();
        // Lines between two colors are drawn a little softer, but nothing else changes.
        let sum: u64 = before.rgba.iter().zip(&after.rgba).map(|(a, b)| u64::from(a.abs_diff(*b))).sum();
        let average = sum as f32 / (shown * 4) as f32;
        assert!(shown > 10_000 && far * 50 < shown && average < 2.0, "{far} of {shown} pixels, {average} at {yaw}");
    }
}

/// Waits for the graphics card, which the editor does not have to do.
#[test]
#[ignore = "measures time; run it alone in a release build"]
fn a_million_triangles_are_drawn_quickly() {
    let mut renderer = block_on(headless::renderer()).unwrap();
    let target = Target::new(renderer.device(), [1920, 1080]);
    for (objects, detail) in [(195, 4), (780, 3), (3125, 2)] {
        let mut doc = Document::default();
        let side = (objects as f32).sqrt().ceil() as u32;
        for i in 0..objects {
            let mut object = Object::new("ball", Some(Shape::Icosphere(Icosphere { radius: 1.0, detail })));
            object.transform.position = Vec3::new((i % side) as f32 * 2.5, 1.0, (i / side) as f32 * 2.5);
            doc.add(object).unwrap();
        }
        let scene = Evaluator::default().scene(&doc);
        let triangles: usize = scene.iter().map(|i| i.mesh.mesh.triangle_count()).sum();
        let bounds = scene.iter().fold(Bounds::EMPTY, |b, i| b.union(i.bounds()));
        let mut camera = Camera::default();
        camera.frame(bounds, target.aspect());
        let mut times: Vec<_> = (0..40)
            .map(|_| {
                camera.yaw += 0.02;
                let frame = Frame {
                    camera,
                    instances: &scene,
                    palette: &doc.palette,
                    backdrop: Backdrop { color: Some([0.1; 3]), grid: [0.5; 4], ground_shadow: 0.3 },
                    light: Light::Day,
                    fill: 0.0,
                    lines: &[],
                    lines_on_top: &[],
                    ghosts: &[],
                    sheets: &[],
                    pixels_per_point: 1.0,
                };
                let start = std::time::Instant::now();
                renderer.render(&target, &frame);
                let sent = start.elapsed();
                renderer.device().poll(polyonga_render::wgpu::PollType::wait_indefinitely()).unwrap();
                (start.elapsed(), sent)
            })
            .collect();
        times.sort();
        let ((middle, sent), (slowest, _)) = (times[20], times[39]);
        eprintln!(
            "{objects} objects, {triangles} triangles: {middle:.1?} ({sent:.1?} until sent), slowest {slowest:.1?}"
        );
    }
}
