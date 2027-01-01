//! Unity shows only the pictures that lie next to an FBX file.

mod common;

use common::fbx::{Fbx, Value};
use glam::Vec3;
use polyonga_core::geometry::Shape;
use polyonga_core::image::Image;
use polyonga_core::{Document, Object, Pattern, Texture, Transform, Unwrap};
use polyonga_export::{Engine, Options, Package, export, import, in_the_way};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn folder(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("fbx_beside").join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn plain(rgba: [u8; 4]) -> Image {
    Image { width: 4, height: 4, rgba: rgba.repeat(16) }
}

/// A row of shapes with pictures.
fn covered(shapes: &[(&str, &str, &str, [u8; 4])]) -> Document {
    let mut doc = Document::default();
    for (i, &(kind, color, name, rgba)) in shapes.iter().enumerate() {
        let shape = Shape::all().into_iter().find(|s| s.kind() == kind).unwrap();
        let mut object = Object::new(kind, Some(shape));
        object.colors = vec![doc.palette.resolve(color).unwrap()];
        object.transform = Transform::at(Vec3::X * i as f32 * 3.0);
        let id = doc.add(object).unwrap();
        doc.unwrap_object(id, Unwrap::default()).unwrap();
        let image = doc.add_image(name, plain(rgba));
        doc.set_texture(id, Some(Texture::new(Pattern::Image(image)))).unwrap();
    }
    doc
}

fn names(dir: &Path, ending: &str) -> BTreeSet<String> {
    let names = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap());
    names.filter(|n| n.ends_with(ending)).collect()
}

/// Names of the pictures of a file, which have to be next to it with the same content.
fn pictures(path: &Path) -> BTreeSet<String> {
    let file = Fbx::new(&std::fs::read(path).unwrap());
    let videos = file.all("Video");
    assert_eq!(videos.len(), file.all("Texture").len());
    let name = |(_, video): (i64, &common::fbx::Node)| {
        let name = video.child("RelativeFilename").text(0).to_owned();
        let Value::Bytes(inside) = &video.child("Content").values[0] else { panic!("no picture") };
        assert!(std::fs::read(path.with_file_name(&name)).unwrap() == *inside, "{name}");
        name
    };
    videos.into_iter().map(name).collect()
}

#[test]
fn unity_gets_pictures_next_to_all_files() {
    let (green, half, blue) = ([0, 255, 0, 255], [0, 255, 0, 128], [0, 0, 255, 255]);
    let mut doc = covered(&[
        // The name is there twice.
        ("box", "red", "wall", blue),
        ("sphere", "red", "wall", green),
        ("sphere", "red", "half", half),
        ("sphere", "blue", "half", half),
        ("sphere", "green", "Çatı 1/2.png", [255, 200, 0, 255]),
    ]);
    // A color with the name that a picture would have.
    let index = doc.palette.resolve("green").unwrap();
    doc.palette.swatches[usize::from(index)].name = "my_house_half".into();
    let dir = folder("levels");
    let path = dir.join("my house.fbx");
    let options = Options { levels: 3, ..Options::preset(Engine::Unity) };
    export(&doc, None, &path, options).unwrap();

    assert_eq!(names(&dir, ".fbx").len(), 4);
    let beside = names(&dir, ".png");
    assert_eq!(pictures(&path), beside);
    assert!(beside.contains("my_house_wall.png") && beside.contains("my_house_Çatı_1_2.png"), "{beside:?}");
    assert_eq!(beside.len(), 5, "one for each picture, and for each color below one: {beside:?}");
    for i in 1..=3 {
        assert_eq!(pictures(&dir.join(format!("my house_LOD{i}.fbx"))), beside, "all files share them");
    }
    assert!(names(&dir, ".tmp").is_empty());

    // They come back from the file, without the ones next to it.
    for name in &beside {
        std::fs::remove_file(dir.join(name)).unwrap();
    }
    let copy = import(&path).unwrap();
    assert_eq!(copy.notes, ["invisible shapes were left out"]);
    assert_eq!(copy.doc.images().len(), 5);
}

#[test]
fn others_take_pictures_out_of_the_file() {
    let doc = covered(&[("box", "red", "wall", [0, 255, 0, 255])]);
    for engine in Engine::ALL {
        let dir = folder(engine.id());
        for name in ["house.fbx", "house.glb"] {
            export(&doc, None, &dir.join(name), Options::preset(engine)).unwrap();
            let wanted = usize::from(engine == Engine::Unity && name == "house.fbx");
            assert_eq!(names(&dir, ".png").len(), wanted, "{engine:?} {name}");
            names(&dir, ".png").iter().for_each(|n| std::fs::remove_file(dir.join(n)).unwrap());
        }
    }
}

#[test]
fn a_second_export_brings_the_new_picture() {
    let path = folder("again").join("house.fbx");
    for (color, name) in [([0, 255, 0, 255], "wall"), ([255, 0, 0, 255], "wall")] {
        let doc = covered(&[("box", "red", name, color)]);
        export(&doc, None, &path, Options::preset(Engine::Unity)).unwrap();
        let image = Image::load(&path.with_file_name("house_wall.png")).unwrap();
        assert_eq!(image.rgba[..4], color);
    }
}

/// Two models that differ only in letters that pictures do not take.
#[test]
fn pictures_of_another_model_are_in_the_way() {
    let dir = folder("twins");
    let house = |color| Package::new(&covered(&[("box", "red", "wall", color)]), None, Options::preset(Engine::Unity));
    let (green, red) = ([0, 255, 0, 255], [255, 0, 0, 255]);
    let (one, two) = (dir.join("my house.fbx"), dir.join("my_house.fbx"));
    let first = house(green).unwrap();
    first.write(&one).unwrap();
    let second = house(red).unwrap().files(&two).unwrap();
    assert!(in_the_way(&second).unwrap().ends_with("my_house_wall.png"));
    // Also when the model was exported for another program before.
    let other = Package::new(&covered(&[("box", "red", "wall", red)]), None, Options::preset(Engine::Unreal));
    other.unwrap().write(&two).unwrap();
    assert!(in_the_way(&second).unwrap().ends_with("my_house_wall.png"));
    // Its own pictures go with it, and so does one that is the same.
    assert_eq!(in_the_way(&house(red).unwrap().files(&one).unwrap()), None);
    assert_eq!(in_the_way(&house(green).unwrap().files(&two).unwrap()), None);
}

#[test]
fn nothing_changes_when_the_model_is_in_use() {
    let dir = folder("in use");
    let path = dir.join("house.fbx");
    let write = |color| {
        let doc = covered(&[("box", "red", "wall", color)]);
        Package::new(&doc, None, Options::preset(Engine::Unity)).unwrap().write(&path)
    };
    write([0, 255, 0, 255]).unwrap();
    let old = std::fs::read(dir.join("house_wall.png")).unwrap();
    // A folder cannot be replaced either.
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    assert!(write([255, 0, 0, 255]).unwrap_err().contains("house.fbx"));
    assert!(std::fs::read(dir.join("house_wall.png")).unwrap() == old);
    assert!(names(&dir, ".tmp").is_empty());
}

#[test]
fn long_names_of_pictures_are_cut() {
    let path = folder("long").join("house.fbx");
    // Systems count letters or bytes, and allow 255 of them.
    let (one, two) = ("ş".repeat(240), format!("{}2", "ş".repeat(240)));
    let doc = covered(&[("box", "red", &one, [0, 255, 0, 255]), ("box", "red", &two, [0, 0, 255, 255])]);
    export(&doc, None, &path, Options::preset(Engine::Unity)).unwrap();
    let found = pictures(&path);
    assert!(found.len() == 2 && found.iter().all(|n| n.len() < 140), "{found:?}");
    for letters in [190, 235] {
        let path = folder("long").join(format!("{}.fbx", "h".repeat(letters)));
        export(&doc, None, &path, Options::preset(Engine::Unity)).unwrap();
        assert_eq!(pictures(&path).len(), 2, "{letters}");
    }
}
