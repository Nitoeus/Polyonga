//! Photos, and pictures to model after.

use glam::Vec2;
use polyonga_core::geometry::Shape;
use polyonga_core::image::Image;
use polyonga_core::{Document, Object, Reference, Session, Side, project};
use std::path::{Path, PathBuf};

fn data(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name)
}

fn is_near(image: &Image, [x, y]: [u32; 2], color: [u8; 3]) -> bool {
    let pixel = image.pixels()[(y * image.width + x) as usize];
    (0..3).all(|c| pixel[c].abs_diff(color[c]) < 12) && pixel[3] == 255
}

#[test]
fn reads_photos() {
    let image = Image::load(&data("colors.jpg")).unwrap();
    assert_eq!(image.size(), [60, 40]);
    assert!(is_near(&image, [10, 10], [210, 40, 30]) && is_near(&image, [50, 30], [235, 220, 190]));
    // This one was taken with a camera held sideways.
    let image = Image::load(&data("turned.jpg")).unwrap();
    assert_eq!(image.size(), [40, 60]);
    assert!(is_near(&image, [30, 10], [210, 40, 30]) && is_near(&image, [10, 10], [40, 70, 190]));
    // Models do not care about that.
    let bytes = std::fs::read(data("turned.jpg")).unwrap();
    assert_eq!(Image::decode(&bytes).unwrap().size(), [60, 40]);
    assert!(Image::decode(&bytes[..40]).unwrap_err().contains("JPEG"));
}

#[test]
fn large_pictures_become_smaller() {
    let mut image = Image::new(8, 4);
    for (i, pixel) in image.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        *pixel = if i % 2 == 0 { [100, 0, 0, 255] } else { [0, 0, 0, 0] };
    }
    assert_eq!(image.clone().within(8), image);
    let small = image.within(4);
    assert_eq!(small.size(), [4, 2]);
    assert!(small.pixels().iter().all(|p| *p == [100, 0, 0, 127]), "{:?}", small.pixels());
}

#[test]
fn pictures_fit_to_each_other() {
    let mut doc = Document::default();
    doc.add_reference(Side::Front, "front", Image::new(50, 100)).unwrap();
    let front = *doc.reference(Side::Front).unwrap();
    assert_eq!((front.height, front.center), (2.0, Vec2::new(0.0, 1.0)));
    doc.set_reference(Reference { height: 4.0, ..front }).unwrap();
    doc.add_reference(Side::Side, "side", Image::new(100, 100)).unwrap();
    assert_eq!(doc.reference(Side::Side).unwrap().height, 4.0);
    // As wide as the front, which is 2 m wide now.
    doc.add_reference(Side::Top, "top", Image::new(10, 30)).unwrap();
    assert_eq!(doc.reference(Side::Top).unwrap().height, 6.0);
    // Another picture keeps its place.
    doc.add_reference(Side::Front, "better", Image::new(60, 100)).unwrap();
    assert_eq!(doc.reference(Side::Front).unwrap().height, 4.0);
    assert!(doc.add_reference(Side::Top, "nothing", Image::default()).is_err());
}

#[test]
fn projects_keep_them_and_models_do_not() {
    let mut session = Session::default();
    let id = session.edit(|doc| doc.add(Object::new("box", Some(Shape::Box(Default::default()))))).unwrap();
    let plain = project::to_json(session.doc()).unwrap();
    assert!(!plain.contains("references") && plain.contains("\"version\":2"));
    session.edit(|doc| doc.add_reference(Side::Top, "plan", Image::load(&data("colors.jpg"))?)).unwrap();
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("reference.polyonga");
    project::save(session.doc(), &path).unwrap();
    let loaded = project::load(&path).unwrap();
    assert_eq!(loaded.references(), session.doc().references());
    assert_eq!(loaded.images().len(), 1);
    // Older programs would lose the picture.
    assert!(project::to_json(session.doc()).unwrap().contains("\"version\":7"));

    let part = session.doc().extract(&[id]).unwrap();
    assert!(part.references().is_empty() && part.images().is_empty());
    session.undo();
    assert!(session.doc().references().is_empty());
    session.redo();
    assert_eq!(session.doc().references().len(), 1);
}
