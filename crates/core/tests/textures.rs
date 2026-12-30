//! Objects that are laid flat, their pictures, and the files that hold them.

use glam::Vec3;
use polyonga_core::geometry::{Modifier, Shape};
use polyonga_core::image::Image;
use polyonga_core::library::Library;
use polyonga_core::{
    Document, Evaluator, ImageId, Lang, Object, ObjectId, ObjectModifier, Pattern, Session, Texture, Unwrap, project,
};
use std::path::PathBuf;
use std::sync::Arc;

fn picture(side: u32, shade: u8) -> Image {
    let rgba = (0..side * side).flat_map(|i| [shade, i as u8, (i / side) as u8, 255]).collect();
    Image { width: side, height: side, rgba }
}

fn cube() -> (Document, ObjectId) {
    let mut doc = Document::default();
    let id = doc.add(Object::new("cube", Some(Shape::Box(Default::default())))).unwrap();
    (doc, id)
}

fn with_picture(doc: &mut Document, id: ObjectId, image: Image) -> ImageId {
    let image = doc.add_image("wood", image);
    doc.set_texture(id, Some(Texture::new(Pattern::Image(image)))).unwrap();
    image
}

fn file(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("textures");
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

#[test]
fn png_files_come_back_the_same() {
    let image = picture(33, 200);
    assert_eq!(Image::from_png(&image.to_png().unwrap()).unwrap(), image);
    assert!(Image::from_png(b"GIF89a").unwrap_err().starts_with("the picture is not a readable PNG file"));
    assert!(Image::from_png(&image.to_png().unwrap()[..80]).is_err());
    let wide = Image::new(5000, 1).to_png().unwrap();
    assert!(Image::from_png(&wide).unwrap_err().contains("too large"));
}

#[test]
fn projects_without_pictures_stay_text() {
    let (mut doc, id) = cube();
    let plain = project::to_json(&doc).unwrap();
    for word in ["images", "unwrap", "texture"] {
        assert!(!plain.contains(word), "{plain}");
    }
    // The checker pattern belongs to the program, not to the project.
    doc.set_texture(id, Some(Texture::new(Pattern::Checker))).unwrap();
    let path = file("checker.polyonga");
    project::save(&doc, &path).unwrap();
    assert!(std::fs::read(&path).unwrap().starts_with(b"{"));
    assert_eq!(project::load(&path).unwrap().objects(), doc.objects());
}

#[test]
fn pictures_are_saved_with_the_project() {
    let (mut doc, id) = cube();
    let image = with_picture(&mut doc, id, picture(20, 9));
    doc.add_image("never used", picture(5, 1));
    let path = file("wood.polyonga");
    project::save(&doc, &path).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert!(bytes.starts_with(b"PLYG"));
    let loaded = project::load(&path).unwrap();
    assert_eq!(loaded.objects(), doc.objects());
    assert_eq!(loaded.images().len(), 1, "what nothing uses is left out");
    assert_eq!(loaded.image(image), doc.image(image));

    let copy = project::from_json(&project::to_json(&doc).unwrap()).unwrap();
    assert_eq!(copy.images(), loaded.images());

    // Damaged files are refused without harm, wherever they end.
    for end in [3, 5, 14, 100, bytes.len() / 2, bytes.len() - 1] {
        std::fs::write(&path, &bytes[..end]).unwrap();
        assert!(project::load(&path).is_err(), "{end}");
    }
    let mut long = bytes;
    long[12..20].copy_from_slice(&u64::MAX.to_le_bytes());
    std::fs::write(&path, &long).unwrap();
    assert!(project::load(&path).unwrap_err().contains("its end is missing"));
}

#[test]
fn undo_brings_pictures_back() {
    let (doc, id) = cube();
    let mut session = Session::default();
    session
        .edit(|d| {
            *d = doc;
            Ok(())
        })
        .unwrap();
    session
        .edit(|d| {
            with_picture(d, id, picture(64, 1));
            Ok(())
        })
        .unwrap();
    let first = session.doc().clone();
    session
        .edit(|d| {
            with_picture(d, id, picture(64, 2));
            Ok(())
        })
        .unwrap();
    let second = session.doc().clone();
    // Enough steps to move the first ones out of memory.
    for i in 0..400 {
        session
            .edit(|d| {
                d.get_mut(id)?.transform.position.x = i as f32 + 1.0;
                Ok(())
            })
            .unwrap();
    }
    for _ in 0..400 {
        session.undo();
    }
    assert_eq!(session.doc(), &second);
    session.undo();
    assert_eq!(session.doc(), &first);
    session.redo();
    assert_eq!(session.doc(), &second);
}

#[test]
fn merging_keeps_the_right_picture() {
    let (mut other, id) = cube();
    with_picture(&mut other, id, picture(8, 77));
    let (mut doc, own) = cube();
    let old = with_picture(&mut doc, own, picture(8, 11));
    for _ in 0..2 {
        let roots = doc.merge(&other).unwrap();
        let Some(Texture { pattern: Pattern::Image(new), .. }) = doc.get(roots[0]).unwrap().texture else { panic!() };
        assert_ne!(new, old);
        assert_eq!(doc.image(new).unwrap().image, picture(8, 77));
    }
    assert_eq!(doc.images().len(), 2, "the same picture is kept once");
}

#[test]
fn layouts_follow_the_shape() {
    let (mut doc, id) = cube();
    let mut evaluator = Evaluator::default();
    assert!(evaluator.object(&doc, id).uvs.is_none());
    doc.unwrap_object(id, Unwrap::default()).unwrap();
    let first = evaluator.object(&doc, id);
    assert_eq!(first.uvs.as_ref().unwrap().pieces, 6);

    // Growing evenly changes nothing, growing along one axis does.
    doc.get_mut(id).unwrap().transform.scale = Vec3::splat(3.0);
    assert!(Arc::ptr_eq(&first, &evaluator.object(&doc, id)));
    doc.get_mut(id).unwrap().transform.scale = Vec3::new(3.0, 1.0, 1.0);
    let wide = evaluator.object(&doc, id);
    assert_ne!(wide.uvs, first.uvs);

    doc.get_mut(id).unwrap().modifiers.push(ObjectModifier::Geometry(Modifier::all().remove(0)));
    let bevel = evaluator.object(&doc, id);
    assert!(bevel.uvs.as_ref().unwrap().stretch.len() > 6);

    // A texture alone does not compute the mesh again.
    doc.set_texture(id, Some(Texture::new(Pattern::Checker))).unwrap();
    assert!(Arc::ptr_eq(&bevel, &evaluator.object(&doc, id)));
    let scene = evaluator.scene(&doc);
    assert_eq!(scene[0].cover.as_ref().unwrap().picture.name, "checker");
}

#[test]
fn odd_values_are_repaired() {
    let (mut doc, id) = cube();
    with_picture(&mut doc, id, picture(4, 4));
    let text = project::to_json(&doc).unwrap();
    let odd = text.replace("\"repeat\":1.0", "\"repeat\":-5").replace("\"angle\":66.0", "\"angle\":900");
    let odd = project::from_json(&odd).unwrap();
    let object = odd.get(id).unwrap();
    assert_eq!((object.texture.unwrap().repeat, object.unwrap.unwrap().angle), (0.01, 85.0));
    let missing = text.replace("\"pattern\":{\"image\":1}", "\"pattern\":{\"image\":7}");
    assert_ne!(missing, text);
    assert_eq!(project::from_json(&missing).unwrap().get(id).unwrap().texture, None);
    let group = doc.add(Object::new("group", None)).unwrap();
    assert!(doc.unwrap_object(group, Unwrap::default()).is_err());
}

#[test]
fn every_ready_made_part_can_be_laid_flat() {
    let library = Library::load_from("does-not-exist".into());
    let mut shapes = 0;
    for part in library.kits.iter().flat_map(|k| &k.parts) {
        let mut doc = Document::default();
        doc.add_part(part, Vec3::ZERO, Lang::En).unwrap();
        let ids: Vec<_> = doc.objects().iter().filter(|o| !o.is_group()).map(|o| o.id).collect();
        ids.iter().for_each(|&id| doc.unwrap_object(id, Unwrap::default()).unwrap());
        let mut evaluator = Evaluator::default();
        for id in ids {
            let mesh = evaluator.object(&doc, id);
            let uvs = mesh.uvs.as_ref().unwrap();
            assert_eq!(uvs.overlaps, 0, "{} in {}", doc.get(id).unwrap().name, part.id);
            assert!(uvs.most_stretch() < 3.0, "{} in {}", doc.get(id).unwrap().name, part.id);
            shapes += 1;
        }
    }
    assert!(shapes > 50, "{shapes}");
}
