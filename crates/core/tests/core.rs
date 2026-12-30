use glam::Vec3;
use polyonga_core::geometry::topology::open_edge_count;
use polyonga_core::geometry::{BooleanOp, Modifier, Shape};
use polyonga_core::library::{Library, slug};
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
fn every_builtin_part_builds_closed_meshes() {
    let library = Library::load_from(temp_dir("builtin"));
    assert!(library.warnings.is_empty(), "{:?}", library.warnings);
    for kit in &library.kits {
        for part in &kit.parts {
            assert!(!part.name.tr.is_empty(), "{}/{} has no Turkish name", kit.id, part.id);
            let mut doc = Document::default();
            let swatches = doc.palette.swatches.len();
            doc.add_part(part, Vec3::ZERO, Lang::Tr).unwrap_or_else(|e| panic!("{}/{}: {e}", kit.id, part.id));
            assert_eq!(doc.palette.swatches.len(), swatches, "{}/{} uses a custom color", kit.id, part.id);
            for instance in Evaluator::default().scene(&doc) {
                let name = format!("{}/{}/{}", kit.id, part.id, doc.get(instance.id).unwrap().name);
                assert_eq!(instance.mesh.error, None, "{name}");
                assert!(!instance.mesh.mesh.faces.is_empty(), "{name} is empty");
                assert_eq!(open_edge_count(&instance.mesh.mesh), 0, "{name} is open");
            }
        }
    }
}

#[test]
fn undo_and_redo_restore_the_document() {
    let mut session = Session::default();
    let a = add(&mut session, "box", Vec3::ZERO);
    assert!(session.is_dirty());
    let before = session.doc().clone();
    session.edit(|doc| doc.set_transform(a, Transform::at(Vec3::X))).unwrap();
    assert!(session.undo());
    assert_eq!(session.doc(), &before);
    assert!(session.redo());
    assert_eq!(session.doc().get(a).unwrap().transform.position, Vec3::X);
    session.undo();
    session.undo();
    assert!(session.doc().is_empty());
    assert!(!session.is_dirty(), "undoing everything returns to the saved state");
}

#[test]
fn several_edits_are_undone_at_once() {
    let mut session = Session::default();
    add(&mut session, "box", Vec3::ZERO);
    let (before, revision) = (session.doc().clone(), session.revision());
    add(&mut session, "box", Vec3::X);
    add(&mut session, "box", Vec3::Y);
    assert!(session.undo_to(revision));
    assert_eq!(session.doc(), &before);
    assert!(session.redo() && session.redo());
    assert_eq!(session.doc().objects().len(), 3);
    assert!(!session.undo_to(999), "unknown states change nothing");
    assert_eq!(session.doc().objects().len(), 3);
}

#[test]
fn a_gesture_is_one_undo_step() {
    let mut session = Session::default();
    let a = add(&mut session, "box", Vec3::ZERO);
    session.set_gesture(true);
    for i in 1..=10 {
        session.edit(|doc| doc.set_transform(a, Transform::at(Vec3::X * i as f32))).unwrap();
    }
    session.set_gesture(false);
    session.undo();
    assert_eq!(session.doc().get(a).unwrap().transform.position, Vec3::ZERO);
}

#[test]
fn failed_edits_change_nothing() {
    let mut session = Session::default();
    let a = add(&mut session, "box", Vec3::ZERO);
    let before = session.doc().clone();
    let result = session.edit(|doc| {
        doc.set_transform(a, Transform::at(Vec3::Y))?;
        doc.delete(&[ObjectId(999)])
    });
    assert!(result.is_err());
    assert_eq!(session.doc(), &before);
}

#[test]
fn grouping_keeps_world_positions() {
    let mut session = Session::default();
    let a = add(&mut session, "box", Vec3::new(1.0, 0.0, 0.0));
    let b = add(&mut session, "sphere", Vec3::new(3.0, 0.0, 2.0));
    let group = session.edit(|doc| doc.group(&[a, b], "pair", Vec3::new(2.0, 0.0, 1.0))).unwrap();
    let mut turned = session.doc().get(group).unwrap().transform;
    turned.rotation.y = 90.0;
    session.edit(|doc| doc.set_transform(group, turned)).unwrap();
    let world = session.doc().world_matrix(b);
    session.edit(|doc| doc.ungroup(group)).unwrap();
    let after = session.doc().world_matrix(b);
    assert!(world.abs_diff_eq(after, 1e-4), "{world} {after}");
    assert_eq!(session.doc().get(a).unwrap().parent, None);
}

#[test]
fn objects_cannot_become_their_own_parent() {
    let mut session = Session::default();
    let a = add(&mut session, "box", Vec3::ZERO);
    let group = session.edit(|doc| doc.group(&[a], "g", Vec3::ZERO)).unwrap();
    assert!(session.edit(|doc| doc.reparent(group, Some(a))).is_err());
}

#[test]
fn booleans_follow_their_operand_and_clean_up() {
    let mut session = Session::default();
    let mut evaluator = Evaluator::default();
    let target = add(&mut session, "box", Vec3::ZERO);
    let cutter = add(&mut session, "box", Vec3::new(0.5, 0.5, 0.5));
    session.edit(|doc| doc.boolean(target, cutter, BooleanOp::Subtract)).unwrap();
    let volume = |s: &Session, e: &mut Evaluator| e.object(s.doc(), target).mesh.volume();
    assert!((volume(&session, &mut evaluator) - 0.875).abs() < 1e-3);

    session.edit(|doc| doc.set_transform(cutter, Transform::at(Vec3::splat(5.0)))).unwrap();
    assert!((volume(&session, &mut evaluator) - 1.0).abs() < 1e-3);

    let copy = session.edit(|doc| doc.duplicate(&[target])).unwrap()[0];
    let copied_operand = session.doc().get(copy).unwrap().boolean_operands().next().unwrap();
    assert_ne!(copied_operand, cutter, "the copy has its own operand");

    session.edit(|doc| doc.delete(&[cutter])).unwrap();
    assert!(session.doc().get(target).unwrap().modifiers.is_empty());
}

#[test]
fn unchanged_objects_are_not_evaluated_again() {
    let mut session = Session::default();
    let mut evaluator = Evaluator::default();
    let a = add(&mut session, "gear", Vec3::ZERO);
    let first = evaluator.object(session.doc(), a);
    session.edit(|doc| doc.set_transform(a, Transform::at(Vec3::X))).unwrap();
    assert!(std::sync::Arc::ptr_eq(&first, &evaluator.object(session.doc(), a)));
}

#[test]
fn projects_survive_saving_and_loading() {
    let library = Library::load_from(temp_dir("roundtrip"));
    let mut doc = Document::default();
    doc.add_part(library.find("building/wall_window").unwrap(), Vec3::X, Lang::En).unwrap();
    let path = temp_dir("project").join("house.polyonga");
    project::save(&doc, &path).unwrap();
    let loaded = project::load(&path).unwrap();
    assert_eq!(loaded.name, "house");
    assert_eq!(loaded.objects(), doc.objects());
    let old = project::to_json(&doc).unwrap().replacen("polyonga", project::OLD_EXTENSION, 1);
    assert_eq!(project::from_json(&old).unwrap().objects(), doc.objects());
}

#[test]
fn damaged_projects_are_rejected() {
    assert!(project::from_json("{}").is_err());
    assert!(project::from_json(r#"{"format":"polyonga","version":99,"document":{}}"#).unwrap_err().contains("newer"));
    let looped = r#"{"format":"polyonga","version":1,"document":{"name":"x","next_id":3,"objects":[
        {"id":1,"name":"a","parent":2},{"id":2,"name":"b","parent":1}]}}"#;
    assert!(project::from_json(looped).unwrap_err().contains("own parent"));
}

#[test]
fn user_parts_can_be_saved_and_used_again() {
    let dir = temp_dir("user-kit");
    let mut session = Session::default();
    let target = add(&mut session, "box", Vec3::new(4.0, 0.0, 4.0));
    let cutter = add(&mut session, "cylinder", Vec3::new(4.5, 0.2, 4.0));
    session
        .edit(|doc| {
            doc.get_mut(cutter)?.colors = vec![doc.palette.resolve("#123456")?];
            doc.boolean(target, cutter, BooleanOp::Subtract)?;
            // A bevel after the boolean cannot be expressed in the part format directly.
            doc.get_mut(target)?.modifiers.push(ObjectModifier::Geometry(Modifier::Bevel {
                width: 0.02,
                rounds: 1,
                classic: false,
            }));
            Ok(())
        })
        .unwrap();
    let volume = Evaluator::default().object(session.doc(), target).mesh.volume();
    let mut library = Library::load_from(dir.clone());
    library.save_part(session.doc(), &[target], "Benim Setim", "Oyuk Küp").unwrap();
    assert!(library.save_part(session.doc(), &[target], "building", "x").is_err());

    let library = Library::load_from(dir);
    assert!(library.warnings.is_empty(), "{:?}", library.warnings);
    let part = library.find("benim_setim/oyuk_kup").expect("saved part is found");
    let mut doc = Document::default();
    let id = doc.add_part(part, Vec3::ZERO, Lang::En).unwrap();
    let copy = Evaluator::default().object(&doc, id);
    assert!((copy.mesh.volume() - volume).abs() < 1e-3);
    assert!(copy.swatches.iter().any(|&s| doc.palette.get(s).color.hex() == "#123456"));
    assert!(doc.get(id).unwrap().transform.position.length() < 0.6, "parts are stored around the origin");
}

#[test]
fn presets_recolor_and_colors_resolve() {
    let mut palette = Palette::default();
    let leaf = palette.find("leaf").unwrap();
    let before = palette.get(leaf).color;
    let custom = palette.resolve("#010203").unwrap();
    for preset in Palette::presets() {
        palette.apply_preset(&preset.id).unwrap();
    }
    assert_ne!(palette.get(leaf).color, before);
    palette.apply_preset("classic").unwrap();
    assert_eq!(palette.get(leaf).color, before);
    assert_eq!(palette.get(custom).color.hex(), "#010203");
    assert!(palette.resolve("not a color").is_err());
    assert_eq!(slug("  Çığ İŞ  "), "cig_is");
}

#[test]
fn opacity_only_shows_in_files_that_use_it() {
    use polyonga_core::{Finish, project};
    let mut doc = Document::default();
    let text = project::to_json(&doc).unwrap();
    assert!(!text.contains("opacity"), "files without glass stay as they were");
    assert_eq!(project::from_json(&text).unwrap(), doc);

    let glass = &mut doc.palette.swatches[0];
    assert_eq!(glass.finish(), Some(Finish::Matte));
    glass.set_finish(Finish::Glass);
    assert_eq!((glass.finish(), glass.is_solid()), (Some(Finish::Glass), false));
    let color = glass.color;
    let back = project::from_json(&project::to_json(&doc).unwrap()).unwrap();
    assert_eq!(back.palette.swatches[0], doc.palette.swatches[0]);
    let solid = doc.palette.find_or_add(color).unwrap();
    assert!(doc.palette.get(solid).is_solid(), "a color code never means glass");

    let hidden = project::to_json(&doc).unwrap().replace("\"opacity\":0.35", "\"opacity\":-3");
    assert!(project::from_json(&hidden).unwrap().palette.swatches[0].opacity > 0.0);
}
