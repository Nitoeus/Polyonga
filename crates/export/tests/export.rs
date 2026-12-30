use glam::Vec3;
use polyonga_core::geometry::rig::fit::Template;
use polyonga_core::geometry::{BooleanOp, Shape};
use polyonga_core::library::Library;
use polyonga_core::{Document, Evaluator, Lang, Object, ObjectId, Transform};
use polyonga_export::image::Image;
use polyonga_export::{Options, Selection, export, glb, import, obj, obj_import, stl};
use serde_json::Value;

fn sample() -> Document {
    let library = Library::load_from("does-not-exist".into());
    let mut doc = Document::default();
    doc.add_part(library.find("building/wall_window").unwrap(), Vec3::X, Lang::En).unwrap();
    doc.add_part(library.find("vehicles/car").unwrap(), Vec3::ZERO, Lang::En).unwrap();
    doc
}

fn parse(glb: &[u8]) -> (Value, &[u8]) {
    let u32_at = |i: usize| u32::from_le_bytes(glb[i..i + 4].try_into().unwrap()) as usize;
    assert_eq!(&glb[..4], b"glTF");
    assert_eq!(u32_at(4), 2);
    assert_eq!(u32_at(8), glb.len());
    let json_len = u32_at(12);
    assert_eq!(&glb[16..20], b"JSON");
    let bin = 20 + json_len;
    assert_eq!(&glb[bin + 4..bin + 8], b"BIN\0");
    assert_eq!(bin % 4, 0);
    (serde_json::from_slice(&glb[20..bin]).unwrap(), &glb[bin + 8..bin + 8 + u32_at(bin)])
}

#[test]
fn models_are_written_in_their_pose() {
    let library = Library::load_from("does-not-exist".into());
    let mut doc = Document::default();
    let root = doc.add_part(library.find("characters/person").unwrap(), Vec3::ZERO, Lang::En).unwrap();
    let mut evaluator = Evaluator::default();
    doc.add_rig(&[root], Template::Person, "model", &mut evaluator).unwrap();
    let write = |doc: &Document| {
        let selection = Selection::new(doc, None).unwrap();
        let glb = glb::encode(doc, &selection, Options { skeleton: false, ..Options::default() }).unwrap();
        let (json, _) = parse(&glb);
        let tops = json["accessors"].as_array().unwrap().iter().filter_map(|a| a["max"][1].as_f64());
        (tops.fold(0.0, f64::max), stl::encode(doc, &selection))
    };
    let rest = write(&doc);
    let arm = doc.rig_of(root).unwrap().1.find("left_upper_arm").unwrap().id;
    let turn = glam::Quat::from_rotation_z(2.6);
    doc.edit_rig(root, |rig| rig.set_turn(arm, turn, false)).unwrap();
    let posed = write(&doc);
    assert_ne!(rest.1, posed.1);
    assert_ne!(rest.0, posed.0);
}

#[test]
fn glb_references_are_consistent() {
    let doc = sample();
    let bytes = glb::encode(&doc, &Selection::new(&doc, None).unwrap(), Options::default()).unwrap();
    let (json, bin) = parse(&bytes);
    let list = |key: &str| json[key].as_array().unwrap();
    assert_eq!(json["scenes"][0]["nodes"].as_array().unwrap().len(), 2);
    let names: Vec<_> = list("materials").iter().map(|m| m["name"].as_str().unwrap()).collect();
    assert!(names.contains(&"red") && names.contains(&"glass"), "{names:?}");
    for view in list("bufferViews") {
        assert!(view["byteOffset"].as_u64().unwrap() + view["byteLength"].as_u64().unwrap() <= bin.len() as u64);
    }
    for mesh in list("meshes") {
        for primitive in mesh["primitives"].as_array().unwrap() {
            assert!((primitive["material"].as_u64().unwrap() as usize) < names.len());
            let accessor = |v: &Value| &list("accessors")[v.as_u64().unwrap() as usize];
            let vertices = accessor(&primitive["attributes"]["POSITION"])["count"].as_u64().unwrap();
            assert_eq!(accessor(&primitive["attributes"]["NORMAL"])["count"].as_u64().unwrap(), vertices);
            let indices = accessor(&primitive["indices"]);
            assert_eq!(indices["count"].as_u64().unwrap() % 3, 0);
            let start = list("bufferViews")[indices["bufferView"].as_u64().unwrap() as usize]["byteOffset"]
                .as_u64()
                .unwrap() as usize;
            let bytes = &bin[start..start + indices["count"].as_u64().unwrap() as usize * 4];
            assert!(bytes.chunks(4).all(|c| u64::from(u32::from_le_bytes(c.try_into().unwrap())) < vertices));
        }
    }
    // The cutters inside the wall must not show up as their own objects.
    assert!(!list("nodes").iter().any(|n| n["name"] == "opening" || n["name"] == "hole"));
}

#[test]
fn a_selected_child_keeps_its_world_position() {
    let mut doc = Document::default();
    let mut object = Object::new("box", Some(Shape::Box(Default::default())));
    object.transform = Transform::at(Vec3::new(1.0, 2.0, 3.0));
    let child = doc.add(object).unwrap();
    let group = doc.group(&[child], "group", Vec3::ZERO).unwrap();
    doc.set_transform(group, Transform::at(Vec3::X * 10.0)).unwrap();
    let bytes = glb::encode(&doc, &Selection::new(&doc, Some(&[child])).unwrap(), Options::default()).unwrap();
    let (json, _) = parse(&bytes);
    assert_eq!(json["nodes"][0]["translation"][0].as_f64().unwrap(), 11.0);
}

#[test]
fn obj_indices_are_valid() {
    let doc = sample();
    let (obj, mtl) = obj::encode(&doc, &Selection::new(&doc, None).unwrap(), "a_b.mtl");
    assert!(obj.contains("mtllib a_b.mtl"));
    let count = |p: &str| obj.lines().filter(|l| l.starts_with(p)).count();
    let (vertices, normals) = (count("v "), count("vn "));
    for line in obj.lines().filter(|l| l.starts_with("f ")) {
        for corner in line.split_whitespace().skip(1) {
            let (v, n) = corner.split_once("//").unwrap();
            assert!((1..=vertices).contains(&v.parse().unwrap()));
            assert!((1..=normals).contains(&n.parse().unwrap()));
        }
    }
    for line in obj.lines().filter_map(|l| l.strip_prefix("usemtl ")) {
        assert!(mtl.contains(&format!("newmtl {line}\n")));
    }
}

#[test]
fn nothing_to_export_is_an_error() {
    let mut doc = Document::default();
    let path = std::env::temp_dir().join("polyonga-empty.glb");
    assert!(export(&doc, None, &path, Options::default()).unwrap_err().contains("nothing"));
    let a = doc.add(Object::new("a", Some(Shape::Box(Default::default())))).unwrap();
    let b = doc.add(Object::new("b", Some(Shape::Box(Default::default())))).unwrap();
    doc.boolean(a, b, BooleanOp::Subtract).unwrap();
    assert!(Selection::new(&doc, Some(&[b])).is_err());
    assert!(Selection::new(&doc, Some(&[ObjectId(77)])).is_err());
    assert!(export(&doc, None, &path.with_extension("fbx"), Options::default()).is_err());
}

#[test]
fn sprite_strips_keep_pixels_in_place() {
    let mut a = Image::new(2, 2);
    let mut b = Image::new(2, 2);
    a.rgba.fill(10);
    b.rgba.fill(20);
    let strip = Image::strip(&[a, b]).unwrap();
    assert_eq!((strip.width, strip.height), (4, 2));
    assert_eq!(&strip.rgba[..16], [[10; 8], [20; 8]].concat());
    assert_eq!(&strip.to_png().unwrap()[1..4], b"PNG");
}

#[test]
fn stl_is_complete_and_upright() {
    let mut doc = Document::default();
    let mut object = Object::new("box", Some(Shape::Box(Default::default())));
    object.transform = Transform::at(Vec3::new(0.0, 2.0, 0.0));
    doc.add(object).unwrap();
    let bytes = stl::encode(&doc, &Selection::new(&doc, None).unwrap());
    let count = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
    assert_eq!((count, bytes.len()), (12, 84 + 12 * 50));
    let number = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    // Third number of each corner is the height.
    let heights = (0..count).flat_map(|t| (1..4).map(move |corner| 84 + t * 50 + corner * 12 + 8)).map(number);
    let (low, high) = heights.fold((f32::MAX, f32::MIN), |(l, h), z| (l.min(z), h.max(z)));
    assert_eq!((low, high), (2000.0, 3000.0));
}

#[test]
fn obj_files_come_back_the_same() {
    let doc = sample();
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("obj-import");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("my model.obj");
    export(&doc, None, &path, Options::default()).unwrap();
    let copy = import(&path).unwrap().doc;
    assert_eq!(copy.name, "my model");
    let sum = |doc: &Document| {
        let instances = polyonga_core::Evaluator::default().scene(doc);
        let shown = instances.iter().filter(|i| !i.is_operand);
        shown.fold((0, 0.0), |(n, v), i| {
            let mut mesh = i.mesh.mesh.clone();
            mesh.transform(i.world);
            (n + mesh.faces.len(), v + mesh.volume())
        })
    };
    let ((faces, volume), (new_faces, new_volume)) = (sum(&doc), sum(&copy));
    assert_eq!(faces, new_faces);
    assert!((volume - new_volume).abs() < 1e-2, "{volume} {new_volume}");
    let red = copy.palette.find("red").unwrap();
    assert!(copy.objects().iter().any(|o| o.colors.contains(&red)));

    let mut project = Document::default();
    assert_eq!(project.merge(&copy).unwrap().len(), copy.objects().len());
}

#[test]
fn foreign_obj_files_are_read() {
    let materials = obj_import::parse_materials("newmtl a\nKd 1 0.5 0 # orange\nPm 7\nnewmtl b\nKd 9 -1 nan\n");
    assert_eq!(materials["a"].color.hex(), "#ff8000");
    assert_eq!(materials["a"].metallic, 1.0);
    let text =
        "v 0 0 0\nv 1 0 0 0.5\nv 1 1 0\nv 0 1 0\ng one\nusemtl a\nf 1/1/1 2/2 3//1 4\ng two\nf -4 -3 -2\nf 1 1 2\n";
    let doc = obj_import::parse(text, &materials, "file").unwrap();
    let names: Vec<_> = doc.objects().iter().map(|o| o.name.as_str()).collect();
    assert_eq!(names, ["one", "two"]);
    for (text, problem) in [
        ("v 1 2\n", "line 1"),
        ("v 0 0 0\nf 1 2 3\n", "does not exist"),
        ("v 0 0 0\nf 0 1 1\n", "does not exist"),
        ("v 0 0 0\nf x\n", "bad number"),
        ("v 1e30 0 0\n", "three numbers"),
        ("hello", "no faces"),
    ] {
        assert!(obj_import::parse(text, &materials, "x").unwrap_err().contains(problem), "{text}");
    }
    assert!(import(std::path::Path::new("model.fbx")).is_err());
}

fn cylinder(smooth: f32) -> Document {
    let mut doc = Document::default();
    let mut object = Object::new("cylinder", Some(Shape::Cylinder(Default::default())));
    object.smooth = smooth;
    // Mirrored and stretched, which normals follow in their own way.
    object.transform.scale = Vec3::new(-2.0, 1.0, 1.0);
    doc.add(object).unwrap();
    doc
}

#[test]
fn smooth_objects_share_their_points() {
    let points = |smooth: f32| {
        let doc = cylinder(smooth);
        let bytes = glb::encode(&doc, &Selection::new(&doc, None).unwrap(), Options::default()).unwrap();
        let (json, _) = parse(&bytes);
        let primitive = &json["meshes"][0]["primitives"][0];
        json["accessors"][primitive["attributes"]["POSITION"].as_u64().unwrap() as usize]["count"].as_u64().unwrap()
    };
    // 12 sides with 4 corners and two ends with 12; smooth sides share each corner.
    assert_eq!(points(0.0), 12 * 4 + 24);
    assert_eq!(points(50.0), 24 + 24);
}

#[test]
fn obj_normals_point_outwards() {
    for (smooth, wanted) in [(0.0, 14), (50.0, 12 * 4 + 24)] {
        let doc = cylinder(smooth);
        let (text, _) = obj::encode(&doc, &Selection::new(&doc, None).unwrap(), "a.mtl");
        let read = |start: &str| -> Vec<Vec3> {
            let lines = text.lines().filter_map(|l| l.strip_prefix(start));
            let numbers = |l: &str| l.split(' ').map(|n| n.parse().unwrap()).collect::<Vec<f32>>();
            lines.map(|l| Vec3::from_slice(&numbers(l))).collect()
        };
        let (points, normals) = (read("v "), read("vn "));
        assert_eq!(normals.len(), wanted);
        for corner in text.lines().filter_map(|l| l.strip_prefix("f ")).flat_map(|l| l.split(' ')) {
            let (point, normal) = corner.split_once("//").unwrap();
            let point = points[point.parse::<usize>().unwrap() - 1] - Vec3::Y * 0.5;
            let normal = normals[normal.parse::<usize>().unwrap() - 1];
            assert!(normal.is_normalized() && normal.dot(point) > 0.0);
        }
    }
}

#[test]
fn glass_stays_see_through() {
    let mut doc = Document::default();
    let mut object = Object::new("pane", Some(Shape::Box(Default::default())));
    object.colors = vec![doc.palette.resolve("blue").unwrap()];
    doc.add(object).unwrap();
    let selection = Selection::new(&doc, None).unwrap();
    let solid = glb::encode(&doc, &selection, Options::default()).unwrap();
    assert!(parse(&solid).0["materials"][0].get("alphaMode").is_none());

    let blue = doc.palette.find("blue").unwrap();
    doc.palette.swatches[usize::from(blue)].set_finish(polyonga_core::Finish::Glass);
    let file = glb::encode(&doc, &selection, Options::default()).unwrap();
    let material = &parse(&file).0["materials"][0];
    assert_eq!(material["alphaMode"], "BLEND");
    let alpha = material["pbrMetallicRoughness"]["baseColorFactor"][3].as_f64().unwrap();
    assert!((alpha - 0.35).abs() < 1e-6);
    let (_, mtl) = obj::encode(&doc, &selection, "pane.mtl");
    let materials = polyonga_export::obj_import::parse_materials(&mtl);
    assert_eq!(materials["blue"].opacity, 0.35);
}

#[test]
fn animations_have_all_their_pictures() {
    use polyonga_export::image::Animation;
    let pictures = [[255u8, 0, 0, 255].repeat(6), [0, 255, 0, 128].repeat(6), [0, 0, 255, 0].repeat(6)];
    let mut file = Animation::new([3, 2], 3, 24).unwrap();
    pictures.iter().for_each(|p| file.add(p).unwrap());
    let bytes = file.finish().unwrap();
    let mut reader = png::Decoder::new(std::io::Cursor::new(&bytes)).read_info().unwrap();
    let control = *reader.info().animation_control().unwrap();
    assert_eq!((control.num_frames, control.num_plays), (3, 0));
    for picture in &pictures {
        let mut pixels = vec![0; 24];
        reader.next_frame(&mut pixels).unwrap();
        assert_eq!(&pixels, picture);
        assert_eq!(reader.info().frame_control().unwrap().delay_den, 24);
    }
    let mut short = Animation::new([3, 2], 3, 24).unwrap();
    short.add(&pictures[0]).unwrap();
    assert!(short.finish().is_err());
}
