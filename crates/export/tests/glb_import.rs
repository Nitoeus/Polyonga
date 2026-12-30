//! Models that are written as GLB and read again have to stay the same.

mod common;

use common::File;
use common::models::{compare, file, person, shown};
use glam::{Vec3, vec3};
use polyonga_core::geometry::Shape;
use polyonga_core::image::Image;
use polyonga_core::{Document, Evaluator, Object, ObjectId, Pattern, Rig, Stance, Texture, Transform, Unwrap, project};
use polyonga_export::{Engine, Imported, Options, Selection, glb, glb_import};

fn again(doc: &Document, options: Options) -> Imported {
    let bytes = glb::encode(doc, &Selection::new(doc, None).unwrap(), options).unwrap();
    let copy = glb_import::read(&bytes, "copy").unwrap();
    assert!(copy.notes.is_empty(), "{:?}", copy.notes);
    copy
}

fn skeleton() -> Options {
    Options { skeleton: true, ..Options::default() }
}

/// Triangles with the normals of all corners, in a fixed order.
fn normals(file: &File) -> Vec<([i32; 3], Vec3)> {
    let mut out = Vec::new();
    for mesh in file.list("meshes") {
        for primitive in mesh["primitives"].as_array().unwrap() {
            let points = file.vectors(&primitive["attributes"]["POSITION"]);
            let normals = file.vectors(&primitive["attributes"]["NORMAL"]);
            for corners in file.numbers(&primitive["indices"]).chunks(3) {
                let middle = corners.iter().map(|&c| points[c as usize]).sum::<Vec3>();
                for &corner in corners {
                    let at = middle * 0.9 + points[corner as usize] * 0.3;
                    out.push(((at * 2000.0).round().as_ivec3().to_array(), normals[corner as usize]));
                }
            }
        }
    }
    out.sort_by_key(|n| n.0);
    out
}

#[test]
fn all_shapes_look_the_same() {
    for shape in Shape::all() {
        for smooth in [0.0, 20.0, 50.0, 180.0] {
            let mut doc = Document::default();
            let mut object = Object::new("shape", Some(shape.clone()));
            object.smooth = smooth;
            doc.add(object).unwrap();
            let copy = again(&doc, Options::default()).doc;
            if smooth > 50.0 {
                // Files have triangles, which weigh other than whole faces. Where sides blend that
                // stand far apart, light falls on them in another way.
                assert!(copy.objects()[0].smooth > 0.0, "{shape:?}");
                continue;
            }
            let (old, new) = (file(&doc, Options::default()), file(&copy, Options::default()));
            compare(&new, None, &shown(&doc, Stance::Own), 1e-4);
            let (old, new) = (normals(&old), normals(&new));
            assert_eq!(old.len(), new.len());
            let off = old.iter().filter(|a| {
                let near = |b: &&([i32; 3], Vec3)| (0..3).all(|i| (a.0[i] - b.0[i]).abs() <= 1);
                !new.iter().filter(near).any(|b| a.1.distance(b.1) < 0.06)
            });
            let off = off.count() as f32 / old.len() as f32;
            // The flat ground of a rock had triangles, which become faces with four corners.
            let allowed = if matches!(shape, Shape::Rock(_)) { 0.1 } else { 0.0 };
            assert!(off <= allowed, "{shape:?} at {smooth}: {off} of the corners look different");
        }
    }
}

#[test]
fn groups_and_colors_come_back() {
    let mut doc = Document::default();
    let group = doc.add(Object::new("group", None)).unwrap();
    let place = Transform { position: vec3(1.0, 2.0, 3.0), rotation: vec3(0.0, 40.0, 0.0), ..Transform::default() };
    doc.set_transform(group, place).unwrap();
    let red = doc.palette.find("red").unwrap();
    for (i, scale) in [Vec3::ONE, vec3(-1.0, 2.0, 0.5)].into_iter().enumerate() {
        let mut part = Object::new(format!("part {i}"), Some(Shape::Box(Default::default())));
        part.parent = Some(group);
        part.colors = vec![red];
        part.transform = Transform { position: Vec3::X * i as f32 * 3.0, rotation: vec3(20.0, 0.0, 10.0), scale };
        doc.add(part).unwrap();
    }
    let copy = again(&doc, Options::default()).doc;
    compare(&file(&copy, Options::default()), None, &shown(&doc, Stance::Own), 1e-4);
    let names: Vec<_> = copy.objects().iter().map(|o| o.name.as_str()).collect();
    assert_eq!(names, ["group", "part 0", "part 1"]);
    for part in &copy.objects()[1..] {
        let color = &copy.palette.swatches[usize::from(part.colors[0])];
        assert_eq!(*color, doc.palette.swatches[usize::from(red)]);
        assert_eq!(part.smooth, 0.0);
    }
    // Known colors are not added a second time.
    assert_eq!(copy.palette.swatches.len(), Document::default().palette.swatches.len());
}

/// Places of the picture at all corners.
fn layout(doc: &Document, id: ObjectId) -> Vec<([i32; 3], [i32; 2])> {
    let scene = Evaluator::default().scene(doc);
    let part = scene.iter().find(|i| i.id == id).unwrap();
    let corners = part.mesh.uvs.as_ref().unwrap().corners();
    let points = part.mesh.mesh.faces.iter().flat_map(|f| &f.verts).map(|&v| part.mesh.mesh.positions[v as usize]);
    let round = |(p, c): (Vec3, &glam::Vec2)| {
        ((p * 1000.0).round().as_ivec3().to_array(), (c * 5000.0).round().as_ivec2().to_array())
    };
    let mut out: Vec<_> = points.zip(corners).map(round).collect();
    out.sort_unstable();
    out.dedup();
    out
}

#[test]
fn pictures_keep_their_places() {
    let mut image = Image::new(8, 8);
    for (i, pixel) in image.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        *pixel = [(i * 4) as u8, 255 - (i * 3) as u8, (i % 8 * 30) as u8, 255];
    }
    let mut doc = Document::default();
    let id = doc.add(Object::new("crate", Some(Shape::Box(Default::default())))).unwrap();
    let wood = doc.add_image("wood", image.clone());
    doc.get_mut(id).unwrap().unwrap = Some(Unwrap::default());
    doc.set_texture(id, Some(Texture::new(Pattern::Image(wood)))).unwrap();
    let wanted = layout(&doc, id);

    let mut copy = again(&doc, Options::default()).doc;
    let id = copy.objects()[0].id;
    assert_eq!((copy.images()[0].name.as_str(), &copy.images()[0].image), ("wood", &image));
    assert_eq!(layout(&copy, id), wanted);

    // Without a picture for a while, or with another one, the layout stays.
    copy.set_texture(id, None).unwrap();
    assert!(copy.own_picture(id).is_some());
    image.rgba[0] = 77;
    let other = copy.add_image("other", image);
    copy.set_texture(id, Some(Texture::new(Pattern::Image(other)))).unwrap();
    assert_eq!(layout(&copy, id), wanted);

    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("glb-import.polyonga");
    project::save(&copy, &path).unwrap();
    let opened = project::load(&path).unwrap();
    assert_eq!(layout(&opened, id), wanted);
    let mut project = Document::default();
    let added = project.merge(&opened).unwrap();
    assert_eq!(layout(&project, added[0]), wanted);
}

fn same_skeleton(doc: &Document, root: ObjectId, old: &Rig, new: &Rig) {
    assert_eq!(old.bones().len(), new.bones().len());
    let unit = doc.rig_space(root).unit;
    let above =
        |rig: &Rig, id: Option<u16>| id.and_then(|id| rig.bones().iter().find(|b| b.id == id)).map(|b| b.name.clone());
    for bone in old.bones() {
        let other = new.bones().iter().find(|b| b.name == bone.name).unwrap();
        assert_eq!(above(old, bone.parent), above(new, other.parent));
        assert_eq!(bone.bend.is_some(), other.bend.is_some(), "{}", bone.name);
        let lengths = [((bone.tail - bone.head) * unit).length(), other.tail.distance(other.head)];
        assert!((lengths[0] - lengths[1]).abs() < 1e-3, "{}: {lengths:?}", bone.name);
    }
}

#[test]
fn people_move_the_same() {
    for scale in [Vec3::ONE, Vec3::splat(2.0), vec3(-1.0, 1.0, 1.0)] {
        let (doc, root) = person(scale);
        let copy = again(&doc, skeleton()).doc;
        let (from, to) = (file(&doc, skeleton()), file(&copy, skeleton()));
        let model = copy.objects().iter().find(|o| o.rig.is_some()).unwrap();
        let (old, new) = (doc.get(root).unwrap().rig.clone().unwrap(), model.rig.clone().unwrap());
        same_skeleton(&doc, root, &old, &new);
        for clip in old.clips() {
            let other = new.clip(&clip.name).unwrap();
            let of = |c: &polyonga_core::Clip| (c.rate, c.length, c.loops);
            assert_eq!(of(clip), of(other), "{}", clip.name);
            let seconds = clip.length as f32 / clip.rate as f32;
            for part in [0.0, 0.13, 0.4, 0.77, 1.0] {
                let moment = Some((clip.name.as_str(), seconds * part));
                let wanted: Vec<_> = from.triangles(moment).into_iter().map(|t| t.0).collect();
                compare(&to, moment, &wanted, 2e-3);
            }
        }
    }
}

#[test]
fn files_for_engines_come_back() {
    let (doc, _) = person(Vec3::ONE);
    for engine in [Engine::Unity, Engine::Unreal, Engine::Godot] {
        let options = Options::preset(engine);
        let bytes = glb::encode(&doc, &Selection::new(&doc, None).unwrap(), options).unwrap();
        // Collision shapes are left out, and the user hears about them.
        let copy = glb_import::read(&bytes, "copy").unwrap().doc;
        let model = copy.objects().iter().find(|o| o.rig.is_some()).unwrap();
        assert!(model.rig.as_ref().unwrap().clip("walk").is_some_and(|c| c.loops), "{engine:?}");
        assert!(copy.objects().iter().all(|o| !o.name.contains("col")), "{engine:?}");
        let triangles = shown(&doc, Stance::Rest).len();
        assert_eq!(shown(&copy, Stance::Rest).len(), triangles, "{engine:?}");
    }
}
