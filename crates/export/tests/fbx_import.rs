//! Models that are written as FBX and read again have to stay the same.

mod common;

use common::models::{compare, file, person, shown};
use glam::{Vec3, vec3};
use polyonga_core::geometry::Shape;
use polyonga_core::image::Image;
use polyonga_core::{Document, Object, Pattern, Stance, Swatch, Texture, Transform, Unwrap, palette::Rgb};
use polyonga_export::{Engine, Imported, Options, Selection, fbx, fbx_import};

fn again(doc: &Document, options: Options) -> Imported {
    let bytes = fbx::encode(doc, &Selection::new(doc, None).unwrap(), options).unwrap();
    let copy = fbx_import::read(&bytes, "copy", None).unwrap();
    assert!(copy.notes.is_empty(), "{:?}", copy.notes);
    copy
}

fn skeleton() -> Options {
    Options { skeleton: true, ..Options::default() }
}

#[test]
fn all_shapes_look_the_same() {
    for shape in Shape::all() {
        for smooth in [0.0, 50.0] {
            let mut doc = Document::default();
            let mut object = Object::new("shape", Some(shape.clone()));
            object.smooth = smooth;
            doc.add(object).unwrap();
            let copy = again(&doc, Options::default()).doc;
            compare(&file(&copy, Options::default()), None, &shown(&doc, Stance::Own), 1e-4);
        }
    }
}

#[test]
fn groups_and_colors_come_back() {
    let mut doc = Document::default();
    let mut gold = Swatch::new("my gold", Rgb([200, 150, 40]));
    (gold.metallic, gold.roughness) = (0.9, 0.3);
    let mut lamp = Swatch::new("my lamp", Rgb([250, 220, 90]));
    lamp.emissive = 2.0;
    let mut pane = Swatch::new("my pane", Rgb([90, 160, 220]));
    pane.opacity = 0.4;
    let colors: Vec<u16> = [&gold, &lamp, &pane].map(|s| doc.palette.push(s.clone()).unwrap()).to_vec();
    let group = doc.add(Object::new("group", None)).unwrap();
    let place = Transform { position: vec3(1.0, 2.0, 3.0), rotation: vec3(0.0, 40.0, 0.0), ..Transform::default() };
    doc.set_transform(group, place).unwrap();
    for (i, scale) in [Vec3::ONE, vec3(-1.0, 2.0, 0.5), Vec3::splat(2.0)].into_iter().enumerate() {
        let mut part = Object::new(format!("part {i}"), Some(Shape::Box(Default::default())));
        (part.parent, part.colors) = (Some(group), vec![colors[i]]);
        part.transform = Transform { position: Vec3::X * i as f32 * 3.0, rotation: vec3(20.0, 0.0, 10.0), scale };
        doc.add(part).unwrap();
    }
    let copy = again(&doc, Options::default()).doc;
    compare(&file(&copy, Options::default()), None, &shown(&doc, Stance::Own), 1e-4);
    let names: Vec<_> = copy.objects().iter().map(|o| o.name.as_str()).collect();
    assert_eq!(names, ["group", "part 0", "part 1", "part 2"]);
    assert!(copy.objects()[3].transform.scale.distance(Vec3::splat(2.0)) < 1e-4);
    for (part, wanted) in copy.objects()[1..].iter().zip([gold, lamp, pane]) {
        let color = &copy.palette.swatches[usize::from(part.colors[0])];
        let off = |a: f32, b: f32| (a - b).abs() < 0.01;
        assert_eq!((&color.name, color.color), (&wanted.name, wanted.color));
        assert!(off(color.metallic, wanted.metallic) && off(color.roughness, wanted.roughness), "{color:?}");
        assert!(off(color.emissive, wanted.emissive) && off(color.opacity, wanted.opacity), "{color:?}");
    }
}

#[test]
fn pictures_come_back() {
    let mut image = Image::new(8, 8);
    for (i, pixel) in image.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        *pixel = [(i * 4) as u8, 255 - (i * 3) as u8, (i % 8 * 30) as u8, 255];
    }
    let mut doc = Document::default();
    let id = doc.add(Object::new("crate", Some(Shape::Box(Default::default())))).unwrap();
    let wood = doc.add_image("wood", image.clone());
    doc.get_mut(id).unwrap().unwrap = Some(Unwrap::default());
    doc.set_texture(id, Some(Texture::new(Pattern::Image(wood)))).unwrap();
    let copy = again(&doc, Options::default()).doc;
    assert_eq!(copy.images()[0].image, image);
    // The same picture at the same places gives the same file.
    let places = |doc: &Document| {
        let file = file(doc, Options::default());
        let mut out = Vec::new();
        for primitive in file.list("meshes")[0]["primitives"].as_array().unwrap() {
            let points = file.vectors(&primitive["attributes"]["POSITION"]);
            let places = file.numbers(&primitive["attributes"]["TEXCOORD_0"]);
            let round = |n: f32| (n * 1000.0).round() as i32;
            let one = |(p, c): (&Vec3, &[f32])| (p.to_array().map(round), [round(c[0]), round(c[1])]);
            out.extend(points.iter().zip(places.chunks(2)).map(one));
        }
        out.sort_unstable();
        out.dedup();
        out
    };
    assert_eq!(places(&copy), places(&doc));
}

#[test]
fn people_move_the_same() {
    for scale in [Vec3::ONE, Vec3::splat(2.0), vec3(-1.0, 1.0, 1.0)] {
        let (doc, root) = person(scale);
        let copy = again(&doc, skeleton()).doc;
        let (from, to) = (file(&doc, skeleton()), file(&copy, skeleton()));
        let model = copy.objects().iter().find(|o| o.rig.is_some()).unwrap();
        let (old, new) = (doc.get(root).unwrap().rig.clone().unwrap(), model.rig.clone().unwrap());
        assert_eq!(old.bones().len(), new.bones().len());
        for bone in old.bones() {
            let name = |rig: &polyonga_core::Rig, id: Option<u16>| Some(rig.get(id?)?.name.clone());
            let other = new.bones().iter().find(|b| b.name == bone.name).unwrap();
            assert_eq!(name(&old, bone.parent), name(&new, other.parent));
        }
        for clip in old.clips() {
            let other = new.clips().iter().find(|c| c.name.contains(&clip.name)).unwrap();
            assert_eq!((clip.rate, clip.length), (other.rate, other.length), "{}", clip.name);
            // Files do not say it, so clips loop that end as they begin.
            assert!(other.loops || !clip.loops, "{}", clip.name);
            let seconds = clip.length as f32 / clip.rate as f32;
            for part in [0.0, 0.13, 0.4, 0.77, 1.0] {
                let wanted: Vec<_> =
                    from.triangles(Some((clip.name.as_str(), seconds * part))).into_iter().map(|t| t.0).collect();
                compare(&to, Some((other.name.as_str(), seconds * part)), &wanted, 3e-3);
            }
        }
    }
}

#[test]
fn files_for_engines_come_back() {
    let (doc, _) = person(Vec3::ONE);
    for engine in [Engine::Unity, Engine::Unreal, Engine::Godot] {
        let bytes = fbx::encode(&doc, &Selection::new(&doc, None).unwrap(), Options::preset(engine)).unwrap();
        // Collision shapes are left out, and the user hears about them.
        let copy = fbx_import::read(&bytes, "copy", None).unwrap().doc;
        let model = copy.objects().iter().find(|o| o.rig.is_some()).unwrap();
        assert!(model.rig.as_ref().unwrap().clips().iter().any(|c| c.name.contains("walk") && c.loops), "{engine:?}");
        assert_eq!(shown(&copy, Stance::Rest).len(), shown(&doc, Stance::Rest).len(), "{engine:?}");
    }
}

#[test]
fn wrong_files_are_refused_with_a_reason() {
    let error = |bytes: &[u8]| fbx_import::read(bytes, "x", None).unwrap_err();
    assert!(error(b"; FBX 7.4.0 project file\nFBXHeaderExtension: {").contains("written as text"));
    assert_eq!(error(b"nothing"), "this is not an FBX file");
    let mut doc = Document::default();
    doc.add(Object::new("box", Some(Shape::Box(Default::default())))).unwrap();
    let bytes = fbx::encode(&doc, &Selection::new(&doc, None).unwrap(), Options::default()).unwrap();
    let mut old = bytes.clone();
    old[23..27].copy_from_slice(&6100_u32.to_le_bytes());
    assert!(error(&old).contains("too old"));
    // Files that end early or have wrong bytes must not stop the program.
    for end in (0..bytes.len()).step_by(37) {
        _ = fbx_import::read(&bytes[..end], "x", None);
    }
    for at in (27..bytes.len()).step_by(11) {
        for value in [0, 0x7f, 0xff] {
            let mut bytes = bytes.clone();
            bytes[at] = value;
            _ = fbx_import::read(&bytes, "x", None);
        }
    }
}
