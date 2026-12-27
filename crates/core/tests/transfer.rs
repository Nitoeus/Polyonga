//! Objects from other projects, and data that no person would enter.

use glam::Vec3;
use polyonga_core::geometry::{BooleanOp, Modifier, Shape};
use polyonga_core::library::Library;
use polyonga_core::*;

fn shape(kind: &str) -> Shape {
    Shape::all().into_iter().find(|s| s.kind() == kind).unwrap()
}

fn add(session: &mut Session, kind: &str, position: Vec3) -> ObjectId {
    let mut object = Object::new(kind, Some(shape(kind)));
    object.transform.position = position;
    session.edit(|doc| doc.add(object)).unwrap()
}

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("core-{name}"));
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn objects_move_between_projects() {
    let mut session = Session::default();
    let target = add(&mut session, "box", Vec3::X);
    let cutter = add(&mut session, "box", Vec3::new(1.5, 0.5, 0.5));
    let other = add(&mut session, "sphere", Vec3::ZERO);
    let group = session
        .edit(|doc| {
            doc.palette.push(Swatch::new("color1", palette::Rgb([1, 2, 3])))?;
            let own = doc.palette.find("color1").unwrap();
            doc.boolean(target, cutter, BooleanOp::Subtract)?;
            doc.get_mut(target)?.colors = vec![own];
            doc.group(&[target], "group", Vec3::Y)
        })
        .unwrap();
    let copied = session.doc().extract(&[target, cutter]).unwrap();
    assert_eq!(copied.objects().len(), 2, "without the group and {other:?}");

    let mut project = Document::default();
    project.palette.push(Swatch::new("color1", palette::Rgb([9, 9, 9]))).unwrap();
    project.add(Object::new("first", Some(shape("gear")))).unwrap();
    let ids = project.merge(&copied).unwrap();
    assert_eq!(ids.len(), 1);
    let copy = project.get(ids[0]).unwrap().clone();
    assert_eq!(project.palette.get(copy.colors[0]).color.hex(), "#010203");
    assert_ne!(copy.boolean_operands().next(), Some(cutter), "uses its own operand");
    let volume = |doc: &Document, id| Evaluator::default().object(doc, id).mesh.volume();
    assert!((volume(&project, ids[0]) - volume(session.doc(), target)).abs() < 1e-4);
    assert!(session.doc().world_matrix(target).abs_diff_eq(project.world_matrix(ids[0]), 1e-4));
    assert!(session.doc().get(group).is_some(), "copying changes nothing");
}

#[test]
fn parts_keep_colors_of_the_user() {
    let dir = temp_dir("own-color");
    let mut session = Session::default();
    let id = add(&mut session, "box", Vec3::ZERO);
    session
        .edit(|doc| {
            let color = doc.palette.push(Swatch::new("color1", palette::Rgb([1, 2, 3])))?;
            doc.get_mut(id)?.colors = vec![color];
            Ok(())
        })
        .unwrap();
    Library::load_from(dir.clone()).save_part(session.doc(), &[id], "Kit", "Part").unwrap();
    let library = Library::load_from(dir);
    assert!(library.warnings.is_empty(), "{:?}", library.warnings);
}

#[test]
fn strange_project_files_are_repaired_or_rejected() {
    let file = |objects: &str, next: u32| {
        format!(
            r#"{{"format":"polyonga","version":1,"document":{{"name":"x","next_id":{next},"objects":[{objects}]}}}}"#
        )
    };
    let odd = r#"{"id":7,"name":"a","shape":{"type":"box"},"colors":[900]}"#;
    let mut doc = project::from_json(&file(odd, 0)).unwrap();
    assert_eq!(doc.objects()[0].colors, [0]);
    assert_eq!(doc.add(Object::new("b", None)).unwrap(), ObjectId(8));
    assert!(project::from_json(&file(r#"{"id":4294967295,"name":"a"}"#, 1)).is_err());
    let huge = r#"{"id":1,"name":"a","shape":{"type":"box","size":[1e39,1,1]}}"#;
    assert!(project::from_json(&file(huge, 1)).unwrap_err().contains("too large"));
}

/// Every number of a shape or modifier is replaced by an unusual one.
#[test]
fn unusual_numbers_never_stop_the_program() {
    use serde_json::{Value, json};
    fn change(value: &mut Value, next: &mut impl FnMut() -> usize) {
        let odd = [-1e9, -3.0, -1.0, 0.0, 1e-9, 0.01, 0.5, 1.0, 2.0, 7.0, 360.0, 1e4, 1e9];
        match value {
            Value::Number(n) if n.is_f64() => *value = json!(odd[next() % odd.len()]),
            Value::Number(_) => *value = json!([0, 1, 2, 3, 5, 40, 4_000_000_000u32][next() % 7]),
            Value::Array(list) => list.iter_mut().for_each(|v| change(v, next)),
            Value::Object(map) => map.values_mut().for_each(|v| change(v, next)),
            _ => {}
        }
    }
    let mut state = 12345u32;
    let mut next = move || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 16) as usize
    };
    let shapes: Vec<Value> = Shape::all().iter().map(|s| serde_json::to_value(s).unwrap()).collect();
    let modifiers: Vec<Value> = Modifier::all().iter().map(|m| serde_json::to_value(m).unwrap()).collect();
    for round in 0..600 {
        let mut value = shapes[round % shapes.len()].clone();
        let mut list = vec![modifiers[next() % modifiers.len()].clone(), modifiers[next() % modifiers.len()].clone()];
        change(&mut value, &mut next);
        list.iter_mut().for_each(|m| change(m, &mut next));
        let text = format!("{value} {}", json!(list));
        let mut doc = Document::default();
        let mut object = Object::new("odd", Some(serde_json::from_value(value).unwrap()));
        object.modifiers = list.into_iter().map(|m| serde_json::from_value(m).unwrap()).collect();
        let id = doc.add(object).unwrap();
        let result = std::panic::catch_unwind(|| {
            let evaluated = Evaluator::default().object(&doc, id);
            evaluated.mesh.validate().unwrap();
            evaluated.mesh.faces.iter().for_each(|f| {
                geometry::triangulate::triangulate(&evaluated.mesh, &f.verts);
            });
        });
        assert!(result.is_ok(), "{text}");
    }
}
