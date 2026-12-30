//! Painted pictures: how they follow the shape, undo, and the files that hold them.

use glam::Vec3;
use polyonga_core::geometry::paint::PaintTool;
use polyonga_core::geometry::{Modifier, Shape};
use polyonga_core::history::{History, Snapshot};
use polyonga_core::image::Image;
use polyonga_core::{
    Cover, Document, Evaluator, Object, ObjectId, ObjectModifier, PaintStroke, Pattern, Texture, Unwrap, project,
};
use std::sync::Arc;

const RED: [u8; 4] = [220, 30, 40, 255];

fn cube() -> (Document, ObjectId) {
    let mut doc = Document::default();
    let id = doc.add(Object::new("cube", Some(Shape::Box(Default::default())))).unwrap();
    (doc, id)
}

fn dab(x: f32) -> PaintStroke {
    PaintStroke {
        tool: PaintTool::Brush,
        color: [RED[0], RED[1], RED[2]],
        points: vec![Vec3::new(x, 0.5, 0.5)],
        radius: 0.1,
        strength: 1.0,
        softness: 0.2,
        everything: false,
    }
}

fn paint(doc: &mut Document, id: ObjectId, stroke: PaintStroke) {
    doc.paint(id, &[stroke], None, &mut Evaluator::default()).unwrap();
}

fn cover(doc: &Document, id: ObjectId) -> Cover {
    Evaluator::default().cover(doc, doc.get(id).unwrap()).unwrap()
}

/// Color that the model shows at a place.
fn color(doc: &Document, id: ObjectId, place: Vec3) -> [u8; 4] {
    let mesh = Evaluator::default().object(doc, id);
    let picture = cover(doc, id).picture;
    let uvs = mesh.uvs.as_ref().unwrap();
    let pixels = picture.image.pixels().to_vec();
    let painter =
        polyonga_core::geometry::paint::Painter::new(&mesh.mesh, uvs, Vec3::ONE, picture.image.size(), pixels);
    painter.color_at(&painter.closest(place).unwrap())
}

#[test]
fn paint_follows_the_shape() {
    let (mut doc, id) = cube();
    paint(&mut doc, id, dab(0.0));
    assert_eq!(color(&doc, id, Vec3::new(0.0, 0.5, 0.5)), RED);
    let before = cover(&doc, id);

    // Another size has the same faces: the same picture on the same places.
    let uvs = |doc: &Document| Evaluator::default().object(doc, id).uvs.as_ref().unwrap().corners().to_vec();
    let places = uvs(&doc);
    if let Some(Shape::Box(b)) = &mut doc.get_mut(id).unwrap().shape {
        b.size.x = 3.0;
    }
    assert_eq!(uvs(&doc), places);
    let wide = cover(&doc, id);
    assert!(Arc::ptr_eq(&wide.picture, &before.picture) && !wide.is_carried);

    // A bevel makes other faces: the paint moves, and is exact again without it.
    let bevel = Modifier::all().into_iter().find(|m| m.kind() == "bevel").unwrap();
    doc.get_mut(id).unwrap().modifiers.push(ObjectModifier::Geometry(bevel));
    assert!(cover(&doc, id).is_carried);
    assert_eq!(color(&doc, id, Vec3::new(0.0, 0.5, 0.5)), RED);
    assert_eq!(color(&doc, id, Vec3::new(0.0, 0.5, -0.5)), [0; 4]);
    let bevelled = doc.clone();
    doc.get_mut(id).unwrap().modifiers.clear();
    assert_eq!(cover(&doc, id), before);

    // Painting on moved paint keeps both.
    let mut doc = bevelled;
    paint(&mut doc, id, dab(0.3));
    assert!(!cover(&doc, id).is_carried);
    for x in [0.0, 0.3] {
        assert_eq!(color(&doc, id, Vec3::new(x, 0.5, 0.5)), RED, "{x}");
    }
}

#[test]
fn moved_paint_is_computed_once() {
    let (mut doc, id) = cube();
    paint(&mut doc, id, dab(0.0));
    doc.get_mut(id).unwrap().modifiers.push(ObjectModifier::Geometry(Modifier::all().remove(0)));
    let mut evaluator = Evaluator::default();
    let first = evaluator.cover(&doc, doc.get(id).unwrap()).unwrap();
    doc.get_mut(id).unwrap().transform.position.x = 4.0;
    assert_eq!(evaluator.scene(&doc)[0].cover.as_ref(), Some(&first));
}

#[test]
fn pictures_of_others_stay_clean() {
    let (mut doc, id) = cube();
    let blue = Image { width: 8, height: 8, rgba: [0, 0, 200, 255].repeat(64) };
    let picture = doc.add_image("blue", blue.clone());
    doc.set_texture(id, Some(Texture { pattern: Pattern::Image(picture), repeat: 2.0 })).unwrap();
    let copy = doc.duplicate(&[id]).unwrap()[0];
    paint(&mut doc, id, dab(0.0));
    assert_eq!(doc.image(picture).unwrap().image, blue);
    assert_eq!(cover(&doc, copy).picture.id, picture);
    assert_eq!(color(&doc, id, Vec3::new(0.0, 0.5, 0.5)), RED);
    assert_eq!(color(&doc, id, Vec3::new(0.3, 0.5, 0.5)), [0, 0, 200, 255]);
    assert_eq!(doc.get(id).unwrap().texture.unwrap().repeat, 1.0);

    // Two copies share their paint until one of them is painted.
    let twin = doc.duplicate(&[id]).unwrap()[0];
    assert_eq!(cover(&doc, twin), cover(&doc, id));
    paint(&mut doc, twin, dab(0.3));
    assert_eq!(color(&doc, id, Vec3::new(0.3, 0.5, 0.5)), [0, 0, 200, 255]);
    assert_eq!(color(&doc, twin, Vec3::new(0.3, 0.5, 0.5)), RED);
}

#[test]
fn squares_cover_the_paint_only_for_a_while() {
    let (mut doc, id) = cube();
    paint(&mut doc, id, dab(0.0));
    let painted = cover(&doc, id);
    doc.set_texture(id, Some(Texture::new(Pattern::Checker))).unwrap();
    assert_eq!(cover(&doc, id).picture.name, "checker");
    let doc2 = project::from_json(&project::to_json(&doc).unwrap()).unwrap();
    assert_eq!(doc2.images().len(), 1, "the paint is still there");
    doc.begin_paint(id, Unwrap::default(), &mut Evaluator::default()).unwrap();
    assert_eq!(cover(&doc, id), painted);
    doc.set_texture(id, None).unwrap();
    assert!(doc.get(id).unwrap().painted.is_none());
}

#[test]
fn files_remember_the_surface() {
    let (mut doc, id) = cube();
    assert!(project::to_json(&doc).unwrap().contains("\"version\":2"), "nothing painted, nothing new");
    paint(&mut doc, id, dab(0.0));
    let text = project::to_json(&doc).unwrap();
    assert!(text.contains("\"version\":3"));
    assert!(project::from_json(&text.replace("\"version\":3", "\"version\":99")).is_err());

    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("painting");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("paint.polyonga");
    project::save(&doc, &path).unwrap();
    let mut loaded = project::load(&path).unwrap();
    assert_eq!(loaded.objects(), doc.objects());
    assert_eq!(cover(&loaded, id).picture.image, cover(&doc, id).picture.image);

    // The paint finds its place in another project too, under another number.
    let (mut other, own) = cube();
    paint(&mut other, own, dab(0.3));
    let new = other.merge(&loaded).unwrap()[0];
    assert_eq!(color(&other, new, Vec3::new(0.0, 0.5, 0.5)), RED);
    assert_eq!(color(&other, new, Vec3::new(0.3, 0.5, 0.5)), [0; 4]);
    paint(&mut loaded, id, dab(0.3));

    let start = text.find("\"surface\":\"").unwrap() + 11;
    let length = text[start..].find('"').unwrap();
    for damaged in ["", "AAAA", "////////", &text[start..start + length / 8 * 4], &"/".repeat(length / 4 * 4)] {
        let text = format!("{}{damaged}{}", &text[..start], &text[start + length..]);
        assert!(project::from_json(&text).is_err(), "{damaged:.20}");
    }
}

#[test]
fn undo_keeps_only_what_a_stroke_changed() {
    let (mut doc, id) = cube();
    let mut states = vec![doc.clone()];
    for i in 0..30 {
        paint(&mut doc, id, dab(i as f32 * 0.02 - 0.3));
        states.push(doc.clone());
    }
    let mut late = doc.clone();
    late.set_texture(id, None).unwrap();
    states.push(late);
    // Whole pictures would need 4 MB for each step.
    for (budget, on_disk) in [(20_000_000, 0), (400_000, 5)] {
        let mut history = History::with_budget(budget);
        for (i, doc) in states.iter().enumerate() {
            history.push(Snapshot { doc: doc.clone(), revision: i as u64 });
        }
        assert!(if on_disk == 0 { history.on_disk() == 0 } else { history.on_disk() > on_disk }, "{budget}");
        for (i, doc) in states.iter().enumerate().rev() {
            assert_eq!(&history.pop().unwrap().doc, doc, "step {i} with {budget}");
        }
        assert!(history.is_empty());
    }
}

#[test]
fn odd_strokes_are_refused() {
    let (mut doc, id) = cube();
    let mut evaluator = Evaluator::default();
    for odd in [
        PaintStroke { points: vec![], ..dab(0.0) },
        PaintStroke { points: vec![Vec3::NAN], ..dab(0.0) },
        PaintStroke { radius: 0.0, ..dab(0.0) },
        PaintStroke { radius: f32::INFINITY, ..dab(0.0) },
        PaintStroke { strength: 1.5, ..dab(0.0) },
    ] {
        assert!(doc.clone().paint(id, &[odd], None, &mut evaluator).unwrap_err().starts_with("stroke 1: "));
    }
    let group = doc.add(Object::new("group", None)).unwrap();
    assert!(doc.paint(group, &[dab(0.0)], None, &mut evaluator).is_err());
}
