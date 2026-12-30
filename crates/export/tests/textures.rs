//! Pictures in exported models.

use polyonga_core::geometry::paint::PaintTool;
use polyonga_core::geometry::{Modifier, Shape};
use polyonga_core::image::Image;
use polyonga_core::{
    BakeJob, BakeOptions, Document, Evaluator, Object, ObjectId, ObjectModifier, PaintStroke, Pattern, Texture, Unwrap,
};
use polyonga_export::{Options, Selection, glb};
use serde_json::Value;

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

/// The numbers behind an accessor.
fn floats(json: &Value, bin: &[u8], accessor: &Value) -> Vec<f32> {
    let view = &json["bufferViews"]
        [json["accessors"][accessor.as_u64().unwrap() as usize]["bufferView"].as_u64().unwrap() as usize];
    let start = view["byteOffset"].as_u64().unwrap() as usize;
    assert_eq!(start % 4, 0);
    let bytes = &bin[start..start + view["byteLength"].as_u64().unwrap() as usize];
    bytes.chunks(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect()
}

#[test]
fn glb_contains_textures() {
    let mut doc = Document::default();
    let mut add = |name: &str, color: &str| {
        let mut object = Object::new(name, Some(Shape::Box(Default::default())));
        object.colors = vec![doc.palette.resolve(color).unwrap()];
        doc.add(object).unwrap()
    };
    let [solid, clear, other, plain, bare] =
        [("solid", "red"), ("clear", "red"), ("other", "blue"), ("plain", "red"), ("bare", "red")]
            .map(|(n, c)| add(n, c));
    // 3 × 5 pixels, so that the length of the file is not a multiple of 4.
    let green = Image { width: 3, height: 5, rgba: [0, 255, 0, 255].repeat(15) };
    let half = Image { width: 2, height: 2, rgba: [0, 255, 0, 0].repeat(4) };
    let (green, half) = (doc.add_image("green", green), doc.add_image("half", half));
    let texture = |id| Some(Texture { pattern: Pattern::Image(id), repeat: 3.0 });
    doc.set_texture(solid, texture(green)).unwrap();
    doc.set_texture(clear, texture(half)).unwrap();
    doc.set_texture(other, texture(half)).unwrap();
    doc.unwrap_object(plain, Unwrap::default()).unwrap();
    let bytes = glb::encode(&doc, &Selection::new(&doc, None).unwrap(), Options::default()).unwrap();
    let (json, bin) = parse(&bytes);

    let mesh = |id: ObjectId| {
        let index = doc.objects().iter().position(|o| o.id == id).unwrap();
        &json["meshes"][index]["primitives"][0]
    };
    let largest = |id| floats(&json, bin, &mesh(id)["attributes"]["TEXCOORD_0"]).into_iter().fold(0.0, f32::max);
    assert!((2.5..=3.0).contains(&largest(solid)), "{}", largest(solid));
    assert!((0.8..=1.0).contains(&largest(plain)));
    assert!(mesh(bare)["attributes"]["TEXCOORD_0"].is_null());

    let material = |id| &json["materials"][mesh(id)["material"].as_u64().unwrap() as usize]["pbrMetallicRoughness"];
    assert!(material(plain)["baseColorTexture"].is_null());
    assert_eq!(material(solid)["baseColorFactor"], serde_json::json!([1.0, 1.0, 1.0, 1.0]));
    let picture = |id| {
        let texture = &json["textures"][material(id)["baseColorTexture"]["index"].as_u64().unwrap() as usize];
        let view = &json["images"][texture["source"].as_u64().unwrap() as usize]["bufferView"];
        let view = &json["bufferViews"][view.as_u64().unwrap() as usize];
        let start = view["byteOffset"].as_u64().unwrap() as usize;
        Image::from_png(&bin[start..start + view["byteLength"].as_u64().unwrap() as usize]).unwrap()
    };
    assert_eq!(picture(solid).rgba[..4], [0, 255, 0, 255]);
    // A clear picture lets the color of each object through.
    for id in [clear, other] {
        let color = doc.palette.get(doc.get(id).unwrap().colors[0]).color.0;
        assert_eq!(picture(id).rgba[..4], [color[0], color[1], color[2], 255]);
    }
    assert_eq!(json["images"].as_array().unwrap().len(), 3);
    for id in [solid, clear, other] {
        doc.set_texture(id, None).unwrap();
    }
    let old = glb::encode(&doc, &Selection::new(&doc, None).unwrap(), Options::default()).unwrap();
    assert!(parse(&old).0["textures"].is_null(), "models without pictures stay as they were");
}

#[test]
fn a_baked_model_has_one_picture_and_one_material() {
    let mut doc = Document::default();
    let ids = ["red", "blue", "white"].map(|color| {
        let mut object = Object::new(color, Some(Shape::Box(Default::default())));
        object.colors = vec![doc.palette.resolve(color).unwrap()];
        doc.add(object).unwrap()
    });
    let options = BakeOptions { size: 512, ..Default::default() };
    let job = BakeJob::new(&doc, &ids, options, &mut Evaluator::default()).unwrap();
    doc.add_baked("baked", job.run(&Default::default()).unwrap()).unwrap();
    let bytes = glb::encode(&doc, &Selection::new(&doc, None).unwrap(), Options::default()).unwrap();
    let (json, _) = parse(&bytes);
    for key in ["images", "materials", "meshes"] {
        assert_eq!(json[key].as_array().unwrap().len(), 1, "{key}");
    }
}

#[test]
fn glb_contains_paint() {
    let mut doc = Document::default();
    let id = doc.add(Object::new("box", Some(Shape::Box(Default::default())))).unwrap();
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
    // The second time the paint sits on other faces.
    for _ in 0..2 {
        let bytes = glb::encode(&doc, &Selection::new(&doc, None).unwrap(), Options::default()).unwrap();
        let (json, bin) = parse(&bytes);
        let view = &json["bufferViews"][json["images"][0]["bufferView"].as_u64().unwrap() as usize];
        let (start, length) = (view["byteOffset"].as_u64().unwrap(), view["byteLength"].as_u64().unwrap());
        let image = Image::from_png(&bin[start as usize..(start + length) as usize]).unwrap();
        let blue = image.pixels().iter().filter(|p| **p == [20, 60, 220, 255]).count();
        assert!(blue * 3 > image.pixels().len(), "{blue}");
        let bevel = Modifier::all().into_iter().find(|m| m.kind() == "bevel").unwrap();
        doc.get_mut(id).unwrap().modifiers = vec![ObjectModifier::Geometry(bevel)];
    }
}
