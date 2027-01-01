//! Where pictures of FBX files are found, and materials that are completely clear.

mod common;

use common::models::shown;
use common::reading::{has_corner, read};
use common::records::*;
use glam::{Vec3, vec3};
use polyonga_core::Stance;
use polyonga_core::image::Image;
use polyonga_export::{Imported, fbx_import};
use std::path::{Path, PathBuf};

const CORNERS: [[f64; 3]; 3] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];

/// A triangle with a picture that lies in a folder of another computer.
fn with_picture(name: &str) -> Vec<u8> {
    let names = vec![note("FileName", &format!("D:\\work\\{name}")), note("RelativeFilename", &format!("..\\{name}"))];
    let objects = vec![
        object("Model", 1, "Mesh", vec![]),
        triangle(2, CORNERS, vec![]),
        object("Material", 3, "", vec![]),
        object("Texture", 4, "", names),
    ];
    file(objects, vec![tie(1, 0, ""), tie(2, 1, ""), tie(3, 1, ""), tie(4, 3, "DiffuseColor")])
}

fn put(path: PathBuf, bytes: &[u8]) -> PathBuf {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, bytes).unwrap();
    path
}

/// The shade of the picture that was found.
fn shade(model: &Path) -> Option<u8> {
    let copy = fbx_import::load(model).unwrap();
    let is_lost = copy.notes.contains(&"some pictures could not be read and were left out");
    let found = copy.doc.images().first().map(|picture| picture.image.rgba[0]);
    assert_eq!(is_lost, found.is_none(), "{:?}", copy.notes);
    found
}

#[test]
fn pictures_lie_in_the_folders_above() {
    let top = Path::new(env!("CARGO_TARGET_TMPDIR")).join("fbx_pictures");
    if top.exists() {
        std::fs::remove_dir_all(&top).unwrap();
    }
    let game = top.join("game/assets");
    let model = put(game.join("models/hero/hero.fbx"), &with_picture("skin.png"));
    assert_eq!(shade(&model), None);
    // The best place comes last, and the first one is too far away.
    let places = [
        (top.join("Textures/skin.png"), None),
        (top.join("game/Textures/skin.png"), Some(20)),
        (game.join("Textures/skin.png"), Some(40)),
        (game.join("Textures/hero/skin.png"), Some(60)),
        (game.join("models/Textures/skin.png"), Some(80)),
        (game.join("models/Textures/hero/skin.png"), Some(100)),
        (game.join("models/hero/skin.png"), Some(120)),
    ];
    for (place, wanted) in places {
        let shade_of = wanted.unwrap_or(1);
        let image = Image { width: 1, height: 1, rgba: vec![shade_of, shade_of, shade_of, 255] };
        put(place.clone(), &image.to_png().unwrap());
        assert_eq!(shade(&model), wanted, "{}", place.display());
    }
    // A name that leads to a folder finds nothing.
    assert_eq!(shade(&put(game.join("models/hero/other.fbx"), &with_picture(".."))), None);
}

/// A triangle for each opacity, side by side.
fn clear(opacities: &[f64]) -> Imported {
    let (mut objects, mut ties) = (Vec::new(), Vec::new());
    for (i, &opacity) in opacities.iter().enumerate() {
        let id = 10 * (i as i64 + 1);
        objects.extend([
            object("Model", id, "Mesh", vec![settings(&[("Lcl Translation", &[i as f64 * 3.0, 0.0, 0.0])])]),
            triangle(id + 1, CORNERS, vec![]),
            object("Material", id + 2, "", vec![settings(&[("Opacity", &[opacity])])]),
        ]);
        ties.extend([tie(id, 0, ""), tie(id + 1, id, ""), tie(id + 2, id, "")]);
    }
    read(&file(objects, ties)).unwrap()
}

#[test]
fn files_with_only_clear_materials_are_shown() {
    let copy = clear(&[0.0, 0.0]);
    assert!(copy.notes.is_empty(), "{:?}", copy.notes);
    let triangles = shown(&copy.doc, Stance::Own);
    assert!(triangles.len() == 2 && has_corner(&triangles, Vec3::X) && has_corner(&triangles, vec3(4.0, 0.0, 0.0)));
    let object = copy.doc.objects().iter().find(|o| !o.is_group()).unwrap();
    assert_eq!(copy.doc.palette.get(object.colors[0]).opacity, 1.0);

    // Next to something else they are meant to be clear.
    for other in [1.0, 0.4] {
        let copy = clear(&[0.0, other]);
        assert_eq!(copy.notes, ["invisible shapes were left out"]);
        let triangles = shown(&copy.doc, Stance::Own);
        assert!(triangles.len() == 1 && has_corner(&triangles, vec3(4.0, 0.0, 0.0)), "{triangles:?}");
    }
}
