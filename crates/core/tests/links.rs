//! Copies that change together.

use glam::{Vec3, vec3};
use polyonga_core::geometry::{BooleanOp, MeshOp, Modifier, Shape};
use polyonga_core::object::{Object, ObjectModifier, Transform};
use polyonga_core::{Document, Evaluator, ObjectId, Session, project};
use std::sync::Arc;

fn cube(name: &str) -> Object {
    Object::new(name, Some(Shape::Box(Default::default())))
}

fn add(session: &mut Session, object: Object) -> ObjectId {
    session.edit(|doc| doc.add(object)).unwrap()
}

fn copy(session: &mut Session, id: ObjectId) -> ObjectId {
    session.edit(|doc| doc.duplicate_linked(&[id])).unwrap()[0]
}

fn change(session: &mut Session, id: ObjectId, f: impl FnOnce(&mut Object)) {
    session.edit(|doc| doc.get_mut(id).map(f)).unwrap();
}

fn children(doc: &Document, id: ObjectId) -> Vec<Arc<Object>> {
    doc.children(Some(id)).cloned().collect()
}

/// A group with a cube, and a linked copy of it.
fn two_groups() -> (Session, ObjectId, ObjectId, ObjectId) {
    let mut session = Session::default();
    let part = add(&mut session, cube("part"));
    let group = session.edit(|doc| doc.group(&[part], "window", Vec3::ZERO)).unwrap();
    let other = copy(&mut session, group);
    (session, group, part, other)
}

#[test]
fn shape_is_shared_but_place_and_color_are_not() {
    let mut session = Session::default();
    let first = add(&mut session, cube("a"));
    let second = copy(&mut session, first);
    assert_eq!(session.doc().linked_with(second), [first, second]);
    change(&mut session, second, |o| {
        o.transform = Transform::at(vec3(3.0, 0.0, 0.0));
        o.colors = vec![4];
        o.name = "b".into();
    });
    change(&mut session, first, |o| {
        o.modifiers.push(ObjectModifier::Geometry(Modifier::Bevel { width: 0.1, rounds: 1, classic: false }));
        o.smooth = 30.0;
    });
    let [a, b] = [first, second].map(|id| session.doc().get(id).unwrap().clone());
    assert_eq!((&a.modifiers, a.smooth), (&b.modifiers, b.smooth));
    assert_eq!((a.name.as_str(), b.name.as_str()), ("a", "b"));
    assert_eq!((&a.colors[..], &b.colors[..]), (&[0][..], &[4][..]));
    assert_eq!(a.transform.position, Vec3::ZERO);

    // One undo step takes both back.
    assert!(session.undo());
    assert!([first, second].iter().all(|&id| session.doc().get(id).unwrap().modifiers.is_empty()));
}

#[test]
fn groups_get_new_and_lose_old_parts() {
    let (mut session, group, part, other) = two_groups();
    let twin = children(session.doc(), other)[0].id;
    assert_ne!(twin, part);

    // The copy is changed this time.
    let mut frame = cube("frame");
    frame.parent = Some(other);
    frame.transform.position = vec3(0.0, 2.0, 0.0);
    let frame = add(&mut session, frame);
    let parts = children(session.doc(), group);
    assert_eq!(parts.len(), 2);
    assert_eq!((parts[1].name.as_str(), parts[1].transform.position), ("frame", vec3(0.0, 2.0, 0.0)));

    // Colors stay with the one that has them, also when the part changes.
    change(&mut session, parts[1].id, |o| o.colors = vec![7]);
    change(&mut session, frame, |o| o.transform.position.y = 5.0);
    let part_of_first = session.doc().get(parts[1].id).unwrap();
    assert_eq!((part_of_first.transform.position.y, &part_of_first.colors[..]), (5.0, &[7][..]));
    assert_eq!(session.doc().get(frame).unwrap().colors, [0]);

    // A hole is made with a child, whose number is another one in the copy.
    session.edit(|doc| doc.boolean(part, parts[1].id, BooleanOp::Subtract)).unwrap();
    let cut = children(session.doc(), twin);
    assert_eq!(cut.len(), 1);
    assert_eq!(cut[0].id, frame, "it only moved");
    let target = session.doc().get(twin).unwrap();
    assert_eq!(target.boolean_operands().collect::<Vec<_>>(), [frame]);

    session.edit(|doc| doc.delete(&[part])).unwrap();
    assert!(children(session.doc(), other).is_empty());
    assert_eq!(session.doc().objects().len(), 2);
}

#[test]
fn edited_faces_are_shared_and_drawn_only_once() {
    let mut session = Session::default();
    let first = add(&mut session, cube("a"));
    let second = copy(&mut session, first);
    let mut evaluator = Evaluator::default();
    let meshes =
        |session: &Session, evaluator: &mut Evaluator| [first, second].map(|id| evaluator.object(session.doc(), id));
    let [a, b] = meshes(&session, &mut evaluator);
    assert!(Arc::ptr_eq(&a, &b));

    session
        .edit(|doc| {
            doc.begin_mesh_edit(first)?;
            doc.edit_mesh(first, &MeshOp::ExtrudeFaces { faces: vec![0], distance: 1.0 }).map(|_| ())
        })
        .unwrap();
    let [a, b] = meshes(&session, &mut evaluator);
    assert!(Arc::ptr_eq(&a, &b));
    assert_eq!(a.mesh.faces.len(), 10);
}

#[test]
fn links_inside_of_links_follow_everywhere() {
    let mut session = Session::default();
    let window = add(&mut session, cube("window"));
    let second = copy(&mut session, window);
    let house = session.edit(|doc| doc.group(&[window, second], "house", Vec3::ZERO)).unwrap();
    let other = copy(&mut session, house);
    let single = copy(&mut session, window);
    session.edit(|doc| doc.reparent(single, None)).unwrap();
    // One moved out again, so the houses have two each and there is a single one.
    assert_eq!(children(session.doc(), other).len(), 2);
    assert_eq!(session.doc().linked_with(single).len(), 5);

    change(&mut session, single, |o| o.smooth = 12.0);
    let windows = session.doc().linked_with(single);
    assert!(windows.iter().all(|&id| session.doc().get(id).unwrap().smooth == 12.0));

    // Something new inside of a window appears in all windows of all houses.
    let mut knob = cube("knob");
    knob.parent = Some(second);
    add(&mut session, knob);
    assert!(windows.iter().all(|&id| children(session.doc(), id).len() == 1), "{windows:?}");
    assert_eq!(session.doc().linked_with(single).len(), 5);
    assert_eq!(session.doc().objects().len(), 2 + 5 * 2);

    // Neither house nor window can hold itself.
    let error = session.edit(|doc| doc.reparent(house, Some(single))).unwrap_err();
    assert!(error.contains("inside itself"), "{error}");
    session.edit(|doc| doc.reparent(single, Some(window))).unwrap();
    assert!(session.doc().get(single).unwrap().link.is_none());
}

#[test]
fn copies_can_go_their_own_way() {
    let (mut session, group, part, other) = two_groups();
    let third = copy(&mut session, group);
    let plain = session.edit(|doc| doc.duplicate(&[group])).unwrap()[0];
    assert!(session.doc().linked_with(plain).is_empty());
    assert!(session.doc().get(plain).unwrap().link.is_none());

    session.edit(|doc| doc.unlink(&[part])).unwrap();
    assert!(session.doc().linked_with(group).is_empty());
    assert_eq!(session.doc().linked_with(other), [other, third]);
    change(&mut session, part, |o| o.smooth = 45.0);
    assert_eq!(children(session.doc(), other)[0].smooth, 0.0);

    // The last one has nothing to follow any more.
    session.edit(|doc| doc.delete(&[third])).unwrap();
    assert!(session.doc().get(other).unwrap().link.is_none());
    assert!(session.edit(|doc| doc.unlink(&[other])).is_err());
}

#[test]
fn links_are_saved_and_copied_to_other_projects() {
    let (mut session, group, part, other) = two_groups();
    let text = project::to_json(session.doc()).unwrap();
    assert!(text.contains("\"version\":7"));
    let mut opened = Session::default();
    opened.open(project::from_json(&text).unwrap(), None);
    assert_eq!(opened.doc(), session.doc());
    change(&mut opened, part, |o| o.smooth = 20.0);
    assert_eq!(children(opened.doc(), other)[0].smooth, 20.0);

    // Pasted copies follow each other, but not the ones they came from.
    let copied = session.doc().extract(&[group, other]).unwrap();
    let pasted = session.edit(|doc| doc.merge(&copied)).unwrap();
    assert_eq!(session.doc().linked_with(pasted[0]), pasted);
    // A single one is nothing special, so that older programs can open it.
    let single = session.doc().extract(&[group]).unwrap();
    assert!(project::to_json(&single).unwrap().contains("\"version\":2"));
}

#[test]
fn hundreds_of_copies_change_quickly() {
    let (mut session, group, part, _) = two_groups();
    session
        .edit(|doc| {
            for i in 0..498 {
                let id = doc.duplicate_linked(&[group])?[0];
                doc.set_transform(id, Transform::at(vec3(i as f32, 0.0, 0.0)))?;
            }
            Ok(())
        })
        .unwrap();
    assert_eq!(session.doc().linked_with(group).len(), 500);
    let start = std::time::Instant::now();
    change(&mut session, part, |o| o.smooth = 33.0);
    let time = start.elapsed();
    assert!(session.doc().objects().iter().filter(|o| o.name == "part").all(|o| o.smooth == 33.0));
    println!("changing 500 linked groups took {time:?}");
    assert!(time.as_millis() < 500, "{time:?}");
}

fn parts(session: &Session, id: ObjectId) -> Vec<String> {
    let mut names: Vec<_> = children(session.doc(), id).iter().map(|o| o.name.clone()).collect();
    names.sort();
    names
}

#[test]
fn moving_a_part_from_one_copy_to_another_loses_nothing() {
    let (mut session, group, part, other) = two_groups();
    change(&mut session, part, |o| o.colors = vec![6]);
    let mut frame = cube("frame");
    frame.parent = Some(group);
    add(&mut session, frame);
    let third = copy(&mut session, group);
    for (from, target) in [(group, other), (third, group)] {
        let id = children(session.doc(), from).iter().find(|o| o.name == "part").unwrap().id;
        session.edit(|doc| doc.reparent(id, Some(target))).unwrap();
        for id in [group, other, third] {
            assert_eq!(parts(&session, id), ["frame", "part"], "{id:?}");
        }
        assert_eq!(session.doc().get(id).unwrap().parent, Some(target), "it is still the same");
        assert_eq!(session.doc().linked_with(group).len(), 3);
    }
}

#[test]
fn one_edit_can_change_several_copies() {
    let (mut session, group, part, other) = two_groups();
    let twin = children(session.doc(), other)[0].id;
    // Something else for each of them.
    session
        .edit(|doc| {
            doc.get_mut(part)?.smooth = 40.0;
            doc.get_mut(twin)?.transform.position.y = 3.0;
            for (parent, name) in [(group, "a"), (other, "b"), (group, "both"), (other, "both")] {
                let mut new = cube(name);
                new.parent = Some(parent);
                doc.add(new)?;
            }
            Ok(())
        })
        .unwrap();
    for id in [group, other] {
        assert_eq!(parts(&session, id), ["a", "b", "both", "part"]);
        let part = &children(session.doc(), id)[0];
        assert_eq!((part.smooth, part.transform.position.y), (40.0, 3.0));
    }

    // Holes work as well, and what is deleted in one is gone in all.
    let b = |session: &Session, id| children(session.doc(), id).iter().find(|o| o.name == "b").unwrap().id;
    let (hole, old) = (b(&session, other), children(session.doc(), group)[1].id);
    session
        .edit(|doc| {
            doc.delete(&[old])?;
            doc.boolean(twin, hole, BooleanOp::Subtract)
        })
        .unwrap();
    for id in [part, twin] {
        assert_eq!(parts(&session, id), ["b"]);
        let object = session.doc().get(id).unwrap();
        assert_eq!(object.boolean_operands().collect::<Vec<_>>(), [children(session.doc(), id)[0].id]);
    }
    let left = parts(&session, group);
    assert_eq!((left.len(), &left), (2, &parts(&session, other)));
}

#[test]
fn copies_inside_of_copies_have_a_limit() {
    // Every group holds the two smaller ones, and an empty copy of it waits to be filled.
    let mut doc = Document::default();
    let mut parent = None;
    for link in 1000..1030 {
        let group = |name: &str| Object { parent, link: Some(link), ..Object::new(name, None) };
        let full = doc.add(group("full")).unwrap();
        doc.add(group("empty")).unwrap();
        parent = Some(full);
    }
    let error = project::from_json(&project::to_json(&doc).unwrap()).unwrap_err();
    assert!(error.contains("too many objects"), "{error}");
}
#[test]
fn copies_keep_their_colors_when_they_become_meshes() {
    let mut session = Session::default();
    let first = add(&mut session, Object::new("a", Some(Shape::Roof(Default::default()))));
    change(&mut session, first, |o| o.colors = vec![1, 2]);
    let second = copy(&mut session, first);
    change(&mut session, second, |o| o.colors = vec![5]);
    // A change of the form alone adds no colors.
    change(&mut session, first, |o| o.smooth = 10.0);
    assert_eq!(session.doc().get(second).unwrap().colors, [5]);

    change(&mut session, first, |o| {
        o.modifiers.push(ObjectModifier::Geometry(Modifier::Bevel { width: 0.1, rounds: 1, classic: false }));
    });
    let mut evaluator = Evaluator::default();
    let mut seen = |session: &Session| [first, second].map(|id| evaluator.object(session.doc(), id).swatches.clone());
    let wanted = seen(&session);
    let evaluated = Evaluator::default().object(session.doc(), first);
    session.edit(|doc| doc.make_editable(first, &evaluated)).unwrap();
    assert_eq!(seen(&session), wanted);
}

#[test]
fn parts_keep_their_numbers_when_others_come() {
    let (mut session, group, part, other) = two_groups();
    // The first number that a new object could take belongs to another part already.
    let twin = children(session.doc(), other)[0].id;
    change(&mut session, twin, |o| o.colors = vec![9]);
    let text = project::to_json(session.doc()).unwrap();
    let mut doc = project::from_json(&text).unwrap();
    let new = doc.add(Object { parent: Some(group), ..cube("new") }).unwrap();
    doc.get_mut(part).unwrap().part = Some(new.0);
    doc.get_mut(twin).unwrap().part = Some(new.0);
    let mut opened = Session::default();
    opened.open(project::from_json(&project::to_json(&doc).unwrap()).unwrap(), None);
    let twin = opened.doc().get(twin).unwrap();
    assert_eq!((twin.name.as_str(), &twin.colors[..]), ("part", &[9][..]));
    assert_eq!(parts(&opened, other), ["new", "part"]);
}

#[test]
fn a_part_can_be_put_onto_its_own_twin() {
    for (turned, is_hole) in [(false, true), (true, true), (false, false), (true, false)] {
        let (mut session, group, part, other) = two_groups();
        let twin = children(session.doc(), other)[0].id;
        let (target, moved) = if turned { (part, twin) } else { (twin, part) };
        session
            .edit(|doc| match is_hole {
                true => doc.boolean(target, moved, BooleanOp::Subtract),
                false => doc.group(&[target, moved], "both", Vec3::ZERO).map(|_| ()),
            })
            .unwrap();
        for id in [group, other] {
            let first = &children(session.doc(), id)[0];
            let inside = children(session.doc(), first.id);
            assert_eq!(children(session.doc(), id).len(), 1, "{turned} {is_hole}");
            assert_eq!(inside.len(), if is_hole { 1 } else { 2 }, "{turned} {is_hole}");
            assert_eq!(first.boolean_operands().count(), usize::from(is_hole));
            assert!(first.boolean_operands().all(|hole| hole == inside[0].id));
        }
        assert!([part, twin].iter().all(|&id| session.doc().get(id).is_some()));
    }
}

#[test]
fn duplicates_of_twins_are_one_for_each() {
    for is_linked in [false, true] {
        let (mut session, group, part, other) = two_groups();
        let twin = children(session.doc(), other)[0].id;
        change(&mut session, twin, |o| o.colors = vec![8]);
        let new = session
            .edit(|doc| if is_linked { doc.duplicate_linked(&[part, twin]) } else { doc.duplicate(&[part, twin]) })
            .unwrap();
        assert_eq!([group, other].map(|id| children(session.doc(), id).len()), [2, 2], "{is_linked}");
        assert_eq!(new.iter().map(|&id| session.doc().get(id).unwrap().colors[0]).collect::<Vec<_>>(), [0, 8]);
        change(&mut session, new[1], |o| o.smooth = 25.0);
        assert_eq!(session.doc().get(new[0]).unwrap().smooth, 25.0);
        assert_eq!(session.doc().get(part).unwrap().smooth, if is_linked { 25.0 } else { 0.0 });
    }
}

#[test]
fn an_edit_that_is_made_again_keeps_its_links() {
    let (mut session, _, part, other) = two_groups();
    let twin = children(session.doc(), other)[0].id;
    let before = session.doc().clone();
    let scatter = |x: f32| {
        move |doc: &mut Document| {
            let id = doc.duplicate_linked(&[part])?[0];
            doc.reparent(id, None)?;
            doc.set_transform(id, Transform::at(vec3(x, 0.0, 0.0)))?;
            Ok(id)
        }
    };
    let mut copy = session.edit(scatter(4.0)).unwrap();
    for x in [5.0, 6.0, 7.0] {
        copy = session.remake(&before, scatter(x)).unwrap();
        assert_eq!(session.doc().linked_with(part), [part, twin, copy]);
    }
    assert_eq!(session.doc().get(copy).unwrap().transform.position.x, 7.0);
    assert!(session.undo());
    assert_eq!(session.doc(), &before);
}

#[test]
fn twins_keep_what_is_inside_of_them() {
    for (turned, is_hole) in [(false, true), (true, true), (false, false), (true, false)] {
        // Two houses with a wall that has a hole and a lamp.
        let mut session = Session::default();
        let wall = add(&mut session, cube("wall"));
        let hole = add(&mut session, cube("hole"));
        session.edit(|doc| doc.boolean(wall, hole, BooleanOp::Subtract)).unwrap();
        add(&mut session, Object { parent: Some(wall), ..cube("lamp") });
        let house = session.edit(|doc| doc.group(&[wall], "house", Vec3::ZERO)).unwrap();
        let other = copy(&mut session, house);
        let twin = children(session.doc(), other)[0].id;
        let (target, moved) = if turned { (twin, wall) } else { (wall, twin) };
        session
            .edit(|doc| match is_hole {
                true => doc.boolean(target, moved, BooleanOp::Union),
                false => doc.group(&[target, moved], "both", Vec3::ZERO).map(|_| ()),
            })
            .unwrap();
        for id in [house, other] {
            let doc = session.doc();
            let count = |name: &str| doc.subtree(id).iter().filter(|&&id| doc.get(id).unwrap().name == name).count();
            assert_eq!(["wall", "hole", "lamp"].map(count), [2, 2, 2], "{turned} {is_hole}");
            let walls = doc.subtree(id).into_iter().filter(|&id| doc.get(id).unwrap().name == "wall");
            let holes: usize = walls.map(|id| doc.get(id).unwrap().boolean_operands().count()).sum();
            assert_eq!(holes, if is_hole { 3 } else { 2 });
        }
    }
}

#[test]
fn harmful_projects_open_quickly_or_not_at_all() {
    let open = |doc: &Document| {
        let text = project::to_json(doc).unwrap();
        let start = std::time::Instant::now();
        let result = project::from_json(&text);
        assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
        result
    };
    // One group in the other.
    let mut doc = Document::default();
    let mut parent = None;
    for i in 0..30_000 {
        parent = Some(doc.add(Object { parent, link: Some(i), ..Object::new("g", None) }).unwrap());
    }
    assert!(open(&doc).unwrap_err().contains("inside of each other"));

    // The same parts, but one level deeper in the second one.
    let mut doc = Document::default();
    let mut group = |parent, link| doc.add(Object { parent, link, ..Object::new("g", None) }).unwrap();
    let (first, second) = (group(None, Some(500_000)), group(None, Some(500_000)));
    let inner = group(Some(second), None);
    for part in 0..30_000 {
        for parent in [first, inner] {
            doc.add(Object { parent: Some(parent), part: Some(part), ..Object::new("p", None) }).unwrap();
        }
    }
    let doc = open(&doc).unwrap();
    assert_eq!([first, second].map(|id| children(&doc, id).len()), [30_000; 2]);
}

#[test]
fn the_last_linked_parts_can_be_deleted() {
    for other_way in [false, true] {
        // A window that also has a copy outside of the houses.
        let mut session = Session::default();
        let window = add(&mut session, cube("window"));
        let outside = session.edit(|doc| doc.duplicate_linked(&[window])).unwrap()[0];
        let first = session.edit(|doc| doc.group(&[window], "house", Vec3::ZERO)).unwrap();
        let second = copy(&mut session, first);
        session.edit(|doc| doc.delete(&[outside])).unwrap();
        let inside = |session: &Session, house| children(session.doc(), house).len();
        assert_eq!([first, second].map(|h| inside(&session, h)), [1, 1]);
        let last = children(session.doc(), if other_way { second } else { first })[0].id;
        session.edit(|doc| doc.delete(&[last])).unwrap();
        assert_eq!([first, second].map(|h| inside(&session, h)), [0, 0], "{other_way}");

        // Two linked windows in each house, deleted one after the other.
        let mut session = Session::default();
        let window = add(&mut session, cube("window"));
        let twin = session.edit(|doc| doc.duplicate_linked(&[window])).unwrap()[0];
        let first = session.edit(|doc| doc.group(&[window, twin], "house", Vec3::ZERO)).unwrap();
        let second = copy(&mut session, first);
        for left in [1, 0] {
            let next = children(session.doc(), if other_way { second } else { first })[0].id;
            session.edit(|doc| doc.delete(&[next])).unwrap();
            assert_eq!([first, second].map(|h| inside(&session, h)), [left; 2], "{other_way}");
        }
    }
}

#[test]
fn projects_can_always_be_opened_again() {
    let mut session = Session::default();
    let add = |doc: &mut Document, parent| doc.add(Object { parent, ..Object::new("g", None) });
    let many = session.edit(|doc| (0..=100_000).try_for_each(|_| add(doc, None).map(|_| ())));
    assert!(many.unwrap_err().contains("too many objects"));
    let deep = |doc: &mut Document, levels: usize| {
        let mut parent = None;
        for _ in 0..levels {
            parent = Some(add(doc, parent)?);
        }
        Ok(parent)
    };
    assert!(session.edit(|doc| deep(doc, 1001)).unwrap_err().contains("inside of each other"));
    assert!(session.doc().is_empty());
    session.edit(|doc| deep(doc, 1000)).unwrap();
    project::from_json(&project::to_json(session.doc()).unwrap()).unwrap();

    // Thousands of links whose objects are not equal.
    let mut doc = Document::default();
    for link in 500_000..520_000 {
        for has_part in [true, false] {
            let id = doc.add(Object { link: Some(link), ..Object::new("g", None) }).unwrap();
            if has_part {
                add(&mut doc, Some(id)).unwrap();
            }
        }
    }
    let text = project::to_json(&doc).unwrap();
    let start = std::time::Instant::now();
    assert_eq!(project::from_json(&text).unwrap().objects().len(), 80_000);
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}

#[test]
fn nothing_stays_linked_alone() {
    let mut session = Session::default();
    let window = add(&mut session, cube("window"));
    let inside = copy(&mut session, window);
    let house = session.edit(|doc| doc.group(&[inside], "house", Vec3::ZERO)).unwrap();
    copy(&mut session, house);
    assert_eq!(session.doc().linked_with(window).len(), 3);
    session.edit(|doc| doc.unlink(&[inside])).unwrap();
    assert_eq!(session.doc().get(window).unwrap().link, None);
}

#[test]
fn copies_of_groups_keep_their_colors_when_both_are_ungrouped() {
    let mut session = Session::default();
    let leg = add(&mut session, cube("leg"));
    let table = session.edit(|doc| doc.group(&[leg], "table", Vec3::ZERO)).unwrap();
    let house = session.edit(|doc| doc.group(&[table], "house", Vec3::ZERO)).unwrap();
    let other = copy(&mut session, house);
    let second = session.edit(|doc| doc.duplicate(&[table])).unwrap()[0];
    let twin = children(session.doc(), other)[1].id;
    let painted = children(session.doc(), twin)[0].id;
    change(&mut session, painted, |o| o.colors = vec![7]);
    for group in [table, second] {
        session.edit(|doc| doc.ungroup(group)).unwrap();
    }
    assert_eq!([house, other].map(|id| children(session.doc(), id).len()), [2, 2]);
    assert_eq!(session.doc().get(painted).unwrap().colors, [7]);
}
