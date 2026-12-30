//! Several objects become one with a single picture.

use glam::Vec3;
use polyonga_core::geometry::Shape;
use polyonga_core::geometry::bake::Progress;
use polyonga_core::geometry::paint::Painter;
use polyonga_core::image::Image;
use polyonga_core::{BakeJob, BakeOptions, Document, Evaluator, Object, ObjectId, Pattern, Session, Texture, project};

const FLAT: BakeOptions = BakeOptions { size: 512, colors: true, shadow: false, strength: 0.6, distance: 0.5 };

fn add(doc: &mut Document, kind: &str, color: &str, place: Vec3) -> ObjectId {
    let mut object = Object::new(kind, Shape::all().into_iter().find(|s| s.kind() == kind));
    object.colors = vec![doc.palette.resolve(color).unwrap()];
    object.transform.position = place;
    doc.add(object).unwrap()
}

fn bake(doc: &mut Document, ids: &[ObjectId], options: BakeOptions) -> ObjectId {
    let job = BakeJob::new(doc, ids, options, &mut Evaluator::default()).unwrap();
    let baked = job.run(&Progress::default()).unwrap();
    assert!(baked.density > 1.0);
    doc.add_baked("baked", baked).unwrap()
}

/// Color of the picture at a place in the world.
fn color(doc: &Document, id: ObjectId, place: Vec3) -> [u8; 3] {
    let mut evaluator = Evaluator::default();
    let mesh = evaluator.object(doc, id);
    let picture = evaluator.cover(doc, doc.get(id).unwrap()).unwrap().picture;
    assert!(mesh.keeps_paint && picture.image.is_opaque());
    let pixels = picture.image.pixels().to_vec();
    let painter = Painter::new(&mesh.mesh, mesh.uvs.as_ref().unwrap(), Vec3::ONE, picture.image.size(), pixels);
    let spot = painter.closest(doc.world_matrix(id).inverse().transform_point3(place)).unwrap();
    let [r, g, b, _] = painter.color_at(&spot);
    [r, g, b]
}

fn own(doc: &Document, name: &str) -> [u8; 3] {
    doc.palette.get(doc.palette.find(name).unwrap()).color.0
}

#[test]
fn every_color_lands_in_its_place() {
    let mut doc = Document::default();
    let red = add(&mut doc, "box", "red", Vec3::ZERO);
    let blue = add(&mut doc, "box", "blue", Vec3::X * 3.0);
    // Mirrored, with a picture whose left half is green.
    let half = add(&mut doc, "box", "red", Vec3::X * 6.0);
    doc.get_mut(half).unwrap().transform.scale.x = -1.0;
    let mut image = Image::new(64, 64);
    for (i, pixel) in image.rgba.chunks_mut(4).enumerate() {
        pixel.copy_from_slice(if i % 64 < 32 { &[0, 200, 0, 255] } else { &[0, 0, 0, 0] });
    }
    let green = doc.add_image("half", image);
    doc.set_texture(half, Some(Texture { pattern: Pattern::Image(green), repeat: 3.0 })).unwrap();
    let before = {
        let mut evaluator = Evaluator::default();
        let mesh = evaluator.object(&doc, half);
        let uvs = mesh.uvs.clone().unwrap();
        let world = doc.world_matrix(half);
        // Middle of a triangle of every face, and what the picture shows there.
        let faces = mesh.mesh.faces.iter().enumerate();
        faces
            .map(|(f, face)| {
                let [a, b, c] = [0, 1, 2].map(|i| mesh.mesh.positions[face.verts[i] as usize]);
                let [p, q, r] = [0, 1, 2].map(|i| uvs.of(f)[i]);
                let place = a * 0.4 + b * 0.35 + c * 0.25;
                let u = ((p * 0.4 + q * 0.35 + r * 0.25).x * 3.0).fract();
                (world.transform_point3(place), u)
            })
            .collect::<Vec<_>>()
    };
    let id = bake(&mut doc, &[red, blue, half], FLAT);
    assert_eq!(color(&doc, id, Vec3::new(0.1, 1.0, 0.1)), own(&doc, "red"));
    assert_eq!(color(&doc, id, Vec3::new(3.1, 0.4, 0.5)), own(&doc, "blue"));
    let mut seen = 0;
    for (place, u) in before.into_iter().filter(|(_, u)| (u * 4.0 - 1.0).fract().abs() > 0.2) {
        let expected = if u < 0.5 { [0, 200, 0] } else { own(&doc, "red") };
        let found = color(&doc, id, place);
        // Close to the border both colors mix.
        if (u - 0.5).abs() > 0.1 && (0.1..0.9).contains(&u) {
            assert!(found.iter().zip(expected).all(|(a, b)| a.abs_diff(b) < 12), "{place} {u}: {found:?} {expected:?}");
            seen += 1;
        }
    }
    assert!(seen > 0);
    assert!([red, blue, half].iter().all(|&i| !doc.is_shown(i)) && doc.is_shown(id));
}

#[test]
fn corners_get_shadows() {
    let mut doc = Document::default();
    let ground = add(&mut doc, "box", "white", Vec3::ZERO);
    doc.get_mut(ground).unwrap().transform.scale = Vec3::new(6.0, 0.2, 6.0);
    let cube = add(&mut doc, "box", "red", Vec3::Y * 0.2);
    let id = bake(&mut doc, &[ground, cube], BakeOptions { shadow: true, ..FLAT });
    let light = |x: f32| u32::from(color(&doc, id, Vec3::new(x, 0.2, 0.0))[1]);
    let (near, middle, far) = (light(0.55), light(0.75), light(2.0));
    assert!(near + 15 < middle && middle + 3 < far, "{near} {middle} {far}");
    assert!(far + 2 >= u32::from(own(&doc, "white")[1]), "{far}");
    let top = color(&doc, id, Vec3::new(0.0, 1.2, 0.0));
    assert_eq!(top, own(&doc, "red"), "nothing is above the cube");

    let id = bake(&mut doc, &[id], BakeOptions { colors: false, shadow: true, ..FLAT });
    let [r, g, b] = color(&doc, id, Vec3::new(0.2, 1.2, 0.0));
    assert_eq!([r, g, b], [255; 3], "only shadows on white");
}

#[test]
fn baking_is_one_step_and_survives_a_file() {
    let mut session = Session::default();
    let ids = session
        .edit(|doc| Ok([add(doc, "box", "red", Vec3::ZERO), add(doc, "sphere", "blue", Vec3::X * 2.0)]))
        .unwrap();
    let before = session.doc().clone();
    session.edit(|doc| Ok(bake(doc, &ids, FLAT))).unwrap();
    let after = session.doc().clone();
    let path = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("baked.polyonga");
    project::save(&after, &path).unwrap();
    let back = project::load(&path).unwrap();
    assert_eq!(back.images(), after.images());
    let id = after.objects().last().unwrap().id;
    assert_eq!(color(&back, id, Vec3::new(0.0, 1.0, 0.0)), own(&back, "red"));
    session.undo();
    assert_eq!(session.doc(), &before);
}

#[test]
fn colors_of_one_kind_share_a_material() {
    let mut doc = Document::default();
    let ids = ["red", "blue", "white"].map(|c| add(&mut doc, "box", c, Vec3::ZERO));
    let id = bake(&mut doc, &ids, FLAT);
    let swatches = &Evaluator::default().object(&doc, id).swatches;
    assert!(swatches.iter().all(|s| s == &swatches[0]));
}

#[test]
fn odd_requests_are_refused() {
    let mut doc = Document::default();
    let id = add(&mut doc, "box", "red", Vec3::ZERO);
    let error = |doc: &Document, options| BakeJob::new(doc, &[id], options, &mut Evaluator::default()).err().unwrap();
    assert!(error(&doc, BakeOptions { size: 700, ..FLAT }).contains("512"));
    assert!(error(&doc, BakeOptions { colors: false, ..FLAT }).contains("both"));
    assert!(error(&doc, BakeOptions { distance: 0.0, ..FLAT }).contains("distance"));
    let job = BakeJob::new(&doc, &[id], FLAT, &mut Evaluator::default()).unwrap();
    let progress = Progress::default();
    progress.stop();
    assert!(job.run(&progress).is_none());
    doc.get_mut(id).unwrap().visible = false;
    assert!(error(&doc, FLAT).contains("no visible"));
}

#[test]
#[ignore = "measures time; run it alone in a release build"]
fn baking_takes_seconds() {
    let mut doc = Document::default();
    let kinds: Vec<_> = Shape::all().iter().map(|s| s.kind()).collect();
    let ids: Vec<_> = (0..60)
        .map(|i| {
            let place = Vec3::new((i % 8) as f32 * 0.9, 0.0, (i / 8) as f32 * 0.9);
            add(&mut doc, kinds[i % kinds.len()], ["red", "blue", "white"][i % 3], place)
        })
        .collect();
    for size in [512, 1024, 2048] {
        let options = BakeOptions { size, shadow: true, ..FLAT };
        let start = std::time::Instant::now();
        let job = BakeJob::new(&doc, &ids, options, &mut Evaluator::default()).unwrap();
        let prepared = start.elapsed();
        let baked = job.run(&Progress::default()).unwrap();
        eprintln!("{size}: {prepared:?} + {:?}, {:.0} pixels/m", start.elapsed() - prepared, baked.density);
    }
}
