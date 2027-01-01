//! Copies along a line.

use glam::{Mat4, Vec3, vec3};
use polyonga_core::geometry::Shape;
use polyonga_core::geometry::shape::BoxShape;
use polyonga_core::object::{Object, Transform};
use polyonga_core::{Along, Evaluator, ObjectId, Path, Session, Unit};

const HOW: Along = Along { spacing: 1.0, turns: true, is_round: false, quarters: 0 };

/// A box of this size next to the ground's middle.
fn scene(size: Vec3) -> (Session, ObjectId, Unit) {
    let mut session = Session::default();
    let mut object = Object::new("piece", Some(Shape::Box(BoxShape { size })));
    object.transform = Transform::at(vec3(30.0, 2.0, 5.0));
    let id = session.edit(|doc| doc.add(object)).unwrap();
    let unit = Evaluator::default().unit(session.doc(), &[id]).unwrap();
    (session, id, unit)
}

/// World bounds of every copy, in the order of the line.
fn boxes(session: &Session, group: ObjectId) -> Vec<(Vec3, Vec3)> {
    let ids: Vec<_> = session.doc().children(Some(group)).map(|o| o.id).collect();
    let mut evaluator = Evaluator::default();
    let bounds = ids.iter().map(|&id| evaluator.bounds(session.doc(), &[id]));
    bounds.map(|b| (b.min, b.max)).collect()
}

#[test]
fn a_fence_goes_from_the_first_place_to_the_last() {
    let (mut session, piece, unit) = scene(vec3(1.0, 1.0, 0.1));
    assert_eq!(unit.usual().spacing, 1.0);
    let corner = [Vec3::ZERO, vec3(4.0, 0.0, 0.0), vec3(4.0, 0.0, 3.0)];
    let group = session.edit(|doc| doc.along(&unit, &corner, &HOW, "fence")).unwrap();
    let boxes = boxes(&session, group);
    assert_eq!(boxes.len(), 7);
    for (i, (min, max)) in boxes.iter().enumerate() {
        let (from, to) = if i < 4 {
            (vec3(i as f32, 0.0, -0.05), vec3(i as f32 + 1.0, 1.0, 0.05))
        } else {
            (vec3(3.95, 0.0, i as f32 - 4.0), vec3(4.05, 1.0, i as f32 - 3.0))
        };
        assert!(min.distance(from) < 1e-3 && max.distance(to) < 1e-3, "{i}: {min} {max}");
    }
    assert_eq!(session.doc().linked_with(piece).len(), 8);
    assert!(session.undo());
    assert_eq!(session.doc().objects().len(), 1);
}

#[test]
fn others_stand_on_the_start_and_keep_their_distance() {
    let (_, _, unit) = scene(vec3(0.2, 1.0, 0.2));
    let how = Along { spacing: 1.5, ..HOW };
    let places = how.places(&unit, &Path::new(&[Vec3::ZERO, vec3(0.0, 0.0, 6.0)], false));
    let along: Vec<f32> = places.iter().map(|p| p.0.z).collect();
    assert_eq!(along, [0.0, 1.5, 3.0, 4.5, 6.0]);
    // Without turning, they all look the same way.
    let how = Along { turns: false, ..how };
    let places = how.places(&unit, &Path::new(&[Vec3::ZERO, vec3(4.0, 0.0, 6.0)], false));
    assert!(places.iter().all(|p| p.1 == 0.0));
}

#[test]
fn the_long_side_follows_the_line() {
    for size in [vec3(2.0, 0.5, 0.4), vec3(0.4, 0.5, 2.0)] {
        let (mut session, _, unit) = scene(size);
        let line = [Vec3::ZERO, vec3(3.0, 0.0, -3.0)];
        let how = Along { spacing: 2.0, ..HOW };
        let group = session.edit(|doc| doc.along(&unit, &line, &how, "")).unwrap();
        let (min, max) = boxes(&session, group)[0];
        // A diagonal box is as wide as deep and stands on the diagonal.
        let center = (min + max) * 0.5;
        assert!((center.x + center.z).abs() < 1e-3 && (max.x - min.x - 1.697).abs() < 1e-2, "{min} {max}");
        assert!(
            (unit.length(&HOW) - 2.0).abs() < 1e-5 && (unit.length(&Along { quarters: 1, ..HOW }) - 0.4).abs() < 1e-5
        );
        let how = Along { spacing: 0.4, quarters: 1, ..HOW };
        let group = session.edit(|doc| doc.along(&unit, &[Vec3::ZERO, Vec3::X * 2.0], &how, "")).unwrap();
        let (min, max) = boxes(&session, group)[0];
        assert!((max.z - min.z - 2.0).abs() < 1e-3 && (max.x - min.x - 0.4).abs() < 1e-3, "{min} {max}");
    }
}

#[test]
fn curves_go_through_every_place() {
    let clicked = [Vec3::ZERO, vec3(4.0, 0.0, 0.0), vec3(4.0, 1.0, 5.0), vec3(4.2, 1.0, 5.1), vec3(-3.0, 0.0, 6.0)];
    let path = Path::new(&clicked, true);
    for place in clicked {
        assert!(path.points.iter().any(|p| p.distance(place) < 1e-4), "{place}");
    }
    let straight = Path::new(&clicked, false);
    assert!(path.length() > straight.length() && path.length() < straight.length() * 1.3);
    // The same place twice, or a single one, is no line.
    assert_eq!(Path::new(&[Vec3::X, Vec3::X], true).length(), 0.0);
    assert!(path.points.iter().all(|p| p.is_finite()));
}

#[test]
fn several_objects_stay_together() {
    let (mut session, a, _) = scene(vec3(1.0, 0.2, 0.2));
    let mut post = Object::new("post", Some(Shape::Box(BoxShape { size: vec3(0.2, 1.0, 0.2) })));
    post.transform = Transform::at(vec3(29.6, 2.0, 5.0));
    let b = session.edit(|doc| doc.add(post)).unwrap();
    let unit = Evaluator::default().unit(session.doc(), &[a, b]).unwrap();
    let group = session.edit(|doc| doc.along(&unit, &[Vec3::ZERO, Vec3::X * 3.0], &HOW, "")).unwrap();
    let boxes = boxes(&session, group);
    assert_eq!(boxes.len(), 6);
    assert!((boxes[1].0.x - boxes[0].0.x).abs() < 1e-3, "the post stays at the end of its bar: {boxes:?}");
}

#[test]
fn impossible_lines_are_refused() {
    let (mut session, _, unit) = scene(Vec3::ONE);
    let mut along =
        |line: &[Vec3], spacing| session.edit(|doc| doc.along(&unit, line, &Along { spacing, ..HOW }, "")).unwrap_err();
    assert!(along(&[Vec3::ZERO], 1.0).contains("two places"));
    assert!(along(&[Vec3::ZERO, Vec3::ZERO], 1.0).contains("two places"));
    assert!(along(&[Vec3::ZERO, Vec3::X * 1e5], 0.01).contains("larger distance"));
    assert!(Evaluator::default().unit(session.doc(), &[]).is_none());
}

#[test]
fn objects_that_stand_at_an_angle_are_straightened() {
    for degrees in [10.0, 45.0, -30.0, 90.0, 120.0] {
        let (mut session, id, _) = scene(vec3(2.0, 1.0, 0.1));
        session
            .edit(|doc| {
                doc.get_mut(id)?.transform.rotation.y = degrees;
                Ok(())
            })
            .unwrap();
        let unit = Evaluator::default().unit(session.doc(), &[id]).unwrap();
        let how = unit.usual();
        assert!((how.spacing - 2.0).abs() < 1e-3, "{degrees}: {}", how.spacing);
        let group = session.edit(|doc| doc.along(&unit, &[Vec3::ZERO, Vec3::X * 6.0], &how, "")).unwrap();
        let boxes = boxes(&session, group);
        assert_eq!(boxes.len(), 3);
        for (i, (min, max)) in boxes.iter().enumerate() {
            let from = vec3(i as f32 * 2.0, 0.0, -0.05);
            assert!(
                min.distance(from) < 1e-3 && max.distance(from + vec3(2.0, 1.0, 0.1)) < 1e-3,
                "{degrees}: {min} {max}"
            );
        }
        // Without turning, they stay at their angle.
        let still = Along { turns: false, ..how };
        let group = session.edit(|doc| doc.along(&unit, &[Vec3::ZERO, Vec3::X * 6.0], &still, "")).unwrap();
        let (min, max) = self::boxes(&session, group)[0];
        let mut evaluator = Evaluator::default();
        assert!((max - min).distance(evaluator.bounds(session.doc(), &[id]).size()) < 1e-3);
    }
}

fn copies(session: &Session, group: ObjectId) -> Vec<ObjectId> {
    session.doc().children(Some(group)).map(|o| o.id).collect()
}

#[test]
fn a_row_can_be_changed_later() {
    let (mut session, piece, unit) = scene(vec3(1.0, 1.0, 0.1));
    let line = [Vec3::ZERO, vec3(4.0, 0.0, 0.0)];
    let group = session.edit(|doc| doc.along(&unit, &line, &HOW, "fence")).unwrap();
    let before = copies(&session, group);
    session.edit(|doc| doc.set_transform(group, Transform::at(vec3(0.0, 0.0, 10.0)))).unwrap();
    session
        .edit(|doc| {
            doc.get_mut(before[1])?.colors = vec![5];
            Ok(())
        })
        .unwrap();

    // Saved and opened again, longer and around a corner.
    let text = polyonga_core::project::to_json(session.doc()).unwrap();
    assert_eq!(&polyonga_core::project::from_json(&text).unwrap(), session.doc());
    let row = session.doc().get(group).unwrap().row.clone().unwrap();
    assert_eq!(row.points.len(), 2);
    let corner = row.points[1] + vec3(2.0, 0.0, 0.0);
    let points = [row.points[0], corner, corner + vec3(0.0, 0.0, 3.0)];
    session.edit(|doc| doc.change_row(group, &points, &row.how)).unwrap();
    let after = copies(&session, group);
    assert_eq!((after.len(), &after[..4]), (9, &before[..]), "the old copies stay");
    assert_eq!(session.doc().get(before[1]).unwrap().colors, [5]);
    assert_eq!(session.doc().linked_with(piece).len(), 10);
    let (min, max) = boxes(&session, group)[5];
    // The group was at the middle of the line before it was moved.
    assert!(min.distance(vec3(3.0, 0.0, 9.95)) < 1e-3 && max.distance(vec3(4.0, 1.0, 10.05)) < 1e-3, "{min} {max}");

    // Shorter again. Then the original goes away, and only one copy is left.
    let short = [row.points[0], row.points[0] + Vec3::X];
    session.edit(|doc| doc.change_row(group, &short, &row.how)).unwrap();
    assert_eq!(copies(&session, group), before[..1]);
    session.edit(|doc| doc.delete(&[piece])).unwrap();
    assert!(session.doc().get(before[0]).unwrap().link.is_none());
    session.edit(|doc| doc.change_row(group, &points, &row.how)).unwrap();
    assert_eq!(copies(&session, group).len(), 9);
    session.edit(|doc| doc.change_row(group, &short, &row.how)).unwrap();
    session.edit(|doc| doc.change_row(group, &points, &row.how)).unwrap();
    assert_eq!(session.doc().linked_with(before[0]).len(), 9, "the new link is remembered");
    assert!(session.edit(|doc| doc.change_row(before[0], &points, &row.how)).is_err());
    assert!(session.edit(|doc| doc.change_row(group, &points[..1], &row.how)).is_err());
}

#[test]
fn copied_rows_have_a_line_of_their_own() {
    let (mut session, piece, unit) = scene(vec3(1.0, 1.0, 0.1));
    let line = [Vec3::ZERO, vec3(4.0, 0.0, 0.0)];
    let first = session.edit(|doc| doc.along(&unit, &line, &HOW, "fence")).unwrap();
    let row = session.doc().get(first).unwrap().row.clone().unwrap();
    let longer = [row.points[0], row.points[1] + vec3(3.0, 0.0, 0.0)];

    // A plain copy, one in another project, and one that is linked.
    let second = session.edit(|doc| doc.duplicate(&[first])).unwrap()[0];
    session.edit(|doc| doc.change_row(second, &longer, &row.how)).unwrap();
    assert_eq!((copies(&session, first).len(), copies(&session, second).len()), (4, 7));
    assert!(!session.doc().linked_with(piece).contains(&copies(&session, second)[6]));
    let mut other = Session::default();
    other.edit(|doc| doc.add(Object::new("before", Some(Shape::Box(Default::default()))))).unwrap();
    let only = session.doc().extract(&[first]).unwrap();
    let third = other.edit(|doc| doc.merge(&only)).unwrap()[0];
    other.edit(|doc| doc.change_row(third, &longer, &row.how)).unwrap();
    assert_eq!(copies(&other, third).len(), 7);

    let fourth = session.edit(|doc| doc.duplicate_linked(&[first])).unwrap()[0];
    session.edit(|doc| doc.change_row(first, &longer, &row.how)).unwrap();
    assert_eq!((copies(&session, first).len(), copies(&session, fourth).len()), (7, 7));
    assert_eq!(session.doc().get(fourth).unwrap().row.as_ref().unwrap().points, longer);
}

/// Middles of the copies of a row along x, rounded to centimeters.
fn middles(session: &Session, group: ObjectId) -> Vec<i32> {
    let mut all: Vec<i32> =
        boxes(session, group).iter().map(|(min, max)| ((min.x + max.x) * 50.0).round() as i32).collect();
    all.sort_unstable();
    all
}

fn to_line(session: &mut Session, group: ObjectId, line: &[Vec3]) {
    session
        .edit(|doc| {
            let to_row = doc.world_matrix(group).inverse();
            let points: Vec<Vec3> = line.iter().map(|&p| to_row.transform_point3(p)).collect();
            doc.change_row(group, &points, &HOW)
        })
        .unwrap();
}

/// The project as a file from before rows knew their copies.
fn without_copies(session: &Session) -> Session {
    let mut file: serde_json::Value =
        serde_json::from_str(&polyonga_core::project::to_json(session.doc()).unwrap()).unwrap();
    for object in file["document"]["objects"].as_array_mut().unwrap() {
        if let Some(row) = object.get_mut("row").and_then(|r| r.as_object_mut()) {
            assert!(row.remove("copies").is_some());
        }
    }
    let mut out = Session::default();
    out.open(polyonga_core::project::from_json(&file.to_string()).unwrap(), None);
    out
}

#[test]
fn rows_of_objects_that_are_linked_with_each_other_can_be_changed() {
    let (mut session, a, _) = scene(vec3(1.0, 1.0, 0.1));
    let b = session
        .edit(|doc| {
            let b = doc.duplicate_linked(&[a])?[0];
            doc.set_transform(b, Transform::at(vec3(30.0, 4.0, 5.0)))?;
            Ok(b)
        })
        .unwrap();
    let unit = Evaluator::default().unit(session.doc(), &[a, b]).unwrap();
    let line = |length: f32| [Vec3::ZERO, Vec3::X * length];
    let group = session.edit(|doc| doc.along(&unit, &line(5.0), &HOW, "")).unwrap();
    for mut session in [without_copies(&session), session] {
        let before = copies(&session, group);
        assert_eq!(before.len(), 10);
        for length in [2.0, 7.0, 3.0, 12.0, 5.0] {
            to_line(&mut session, group, &line(length));
            let twice: Vec<i32> = (0..length as i32).flat_map(|i| [i * 100 + 50; 2]).collect();
            assert_eq!(middles(&session, group), twice);
            let after = copies(&session, group);
            assert_eq!(after[..4], before[..4]);
            let boxes = boxes(&session, group);
            assert!(boxes.chunks(2).all(|pair| pair[0].0.y == 0.0 && pair[1].0.y == 2.0), "{boxes:?}");
        }
    }
}

#[test]
fn copies_that_were_changed_on_their_own_stay_part_of_the_row() {
    let (mut session, _, unit) = scene(vec3(1.0, 1.0, 0.1));
    let line = |length: f32| [Vec3::ZERO, Vec3::X * length];
    let group = session.edit(|doc| doc.along(&unit, &line(8.0), &HOW, "")).unwrap();
    let before = copies(&session, group);
    session
        .edit(|doc| {
            doc.unlink(&[before[2]])?;
            doc.get_mut(before[5])?.colors = vec![5];
            doc.delete(&[before[4]])
        })
        .unwrap();
    let wanted = |count: i32| (0..count).map(|i| i * 100 + 50).collect::<Vec<_>>();
    let place = |session: &Session, id| {
        let bounds = Evaluator::default().bounds(session.doc(), &[id]);
        (bounds.center().x - 0.5).round() as usize
    };
    for length in [8, 10, 7] {
        to_line(&mut session, group, &line(length as f32));
        assert_eq!(middles(&session, group), wanted(length));
        for i in [0, 1, 2, 3, 5, 6] {
            assert_eq!(place(&session, before[i]), i, "every copy keeps its place");
        }
    }
    assert!(session.doc().get(before[2]).unwrap().link.is_none());
    assert_eq!(session.doc().get(before[5]).unwrap().colors, [5]);

    // Now none of them is linked, and a copy that was added by hand is left alone.
    session.edit(|doc| doc.unlink(&copies_of(doc, group, before[2]))).unwrap();
    let extra = session
        .edit(|doc| {
            let id = doc.duplicate(&[before[0]])?[0];
            doc.set_transform(id, Transform::at(vec3(0.0, 0.0, 50.0)))?;
            Ok(id)
        })
        .unwrap();
    let place = session.doc().get(extra).unwrap().transform;
    to_line(&mut session, group, &line(9.0));
    assert_eq!(copies(&session, group).len(), 10);
    assert_eq!(session.doc().get(extra).unwrap().transform, place);
    session.edit(|doc| doc.delete(&[extra])).unwrap();
    assert_eq!(middles(&session, group), wanted(9));
    // Saved and opened again with a gap.
    session.edit(|doc| doc.delete(&[before[1]])).unwrap();
    let text = polyonga_core::project::to_json(session.doc()).unwrap();
    session.open(polyonga_core::project::from_json(&text).unwrap(), None);
    to_line(&mut session, group, &line(9.0));
    assert_eq!(middles(&session, group), wanted(9));
    // A row without any copy left says so.
    session
        .edit(|doc| doc.delete(&doc.objects().iter().filter(|o| !o.is_group()).map(|o| o.id).collect::<Vec<_>>()))
        .unwrap();
    assert!(session.edit(|doc| doc.change_row(group, &line(9.0), &HOW)).unwrap_err().contains("no copy left"));
}

/// The copies of a row without one of them.
fn copies_of(doc: &polyonga_core::Document, group: ObjectId, without: ObjectId) -> Vec<ObjectId> {
    doc.children(Some(group)).map(|o| o.id).filter(|&id| id != without).collect()
}

#[test]
fn every_copy_of_a_row_knows_its_own_copies() {
    let (mut session, _, unit) = scene(vec3(1.0, 1.0, 0.1));
    let line = |length: f32| [Vec3::ZERO, Vec3::X * length];
    let first = session.edit(|doc| doc.along(&unit, &line(4.0), &HOW, "")).unwrap();
    // Without links, only the numbers of the copies lead to them.
    let pieces = copies(&session, first);
    session.edit(|doc| doc.unlink(&pieces)).unwrap();
    session.edit(|doc| doc.delete(&pieces[1..2])).unwrap();
    let wanted: Vec<i32> = (0..6).map(|i| i * 100 + 50).collect();

    let second = session.edit(|doc| doc.duplicate(&[first])).unwrap()[0];
    to_line(&mut session, second, &line(6.0));
    assert_eq!((middles(&session, second), copies(&session, first).len()), (wanted.clone(), 3));

    // In another project, where the numbers belong to other objects.
    let mut other = Session::default();
    for _ in 0..9 {
        other.edit(|doc| doc.add(Object::new("before", Some(Shape::Box(Default::default()))))).unwrap();
    }
    let only = session.doc().extract(&[first]).unwrap();
    let third = other.edit(|doc| doc.merge(&only)).unwrap()[0];
    to_line(&mut other, third, &line(6.0));
    assert_eq!((middles(&other, third), other.doc().objects().len()), (wanted.clone(), 16));

    // Linked copies of the whole row, where each one can be changed.
    let fourth = session.edit(|doc| doc.duplicate_linked(&[first])).unwrap()[0];
    for (row, length) in [(fourth, 5.0), (first, 2.0), (fourth, 6.0)] {
        to_line(&mut session, row, &line(length));
        for row in [first, fourth] {
            assert_eq!(middles(&session, row), wanted[..length as usize]);
        }
    }

    // A row of rows.
    let unit = Evaluator::default().unit(session.doc(), &[first]).unwrap();
    let far = Along { spacing: 10.0, turns: false, ..HOW };
    let rows = session.edit(|doc| doc.along(&unit, &[Vec3::ZERO, Vec3::Z * 20.0], &far, "")).unwrap();
    let inner = copies(&session, rows)[1];
    let row = session.doc().get(inner).unwrap().row.clone().unwrap();
    session.edit(|doc| doc.change_row(inner, &[row.points[0], row.points[0] + Vec3::X * 3.0], &row.how)).unwrap();
    for row in copies(&session, rows) {
        assert_eq!(copies(&session, row).len(), 3);
    }
}

#[test]
fn a_line_that_goes_all_around_has_no_copy_twice() {
    let (_, _, unit) = scene(vec3(0.2, 1.0, 0.2));
    let corners = [Vec3::ZERO, vec3(4.0, 0.0, 0.0), vec3(4.0, 0.0, 4.0), vec3(0.0, 0.0, 4.0), Vec3::ZERO];
    let count = |spacing: f32, line: &[Vec3]| {
        let places = Along { spacing, ..HOW }.places(&unit, &Path::new(line, false));
        for (i, a) in places.iter().enumerate() {
            assert!(places[..i].iter().all(|b| a.0.distance(b.0) > 0.3), "{spacing}: {places:?}");
        }
        places.len()
    };
    assert_eq!((count(1.0, &corners), count(1.0, &corners[..4])), (16, 13));
    // The last one would stand 0.4 m, 1 m or 1.5 m before the first one.
    assert_eq!((count(1.3, &corners), count(5.0, &corners), count(2.9, &corners)), (12, 3, 6));
    assert_eq!(count(20.0, &corners), 1);
}

#[test]
fn new_copies_are_neither_hidden_nor_locked() {
    let (mut session, _, unit) = scene(vec3(1.0, 1.0, 0.1));
    let line = |length: f32| [Vec3::ZERO, Vec3::X * length];
    let group = session.edit(|doc| doc.along(&unit, &line(3.0), &HOW, "")).unwrap();
    let before = copies(&session, group);
    session
        .edit(|doc| {
            doc.get_mut(before[0])?.colors = vec![5];
            for &id in &before {
                let piece = doc.get_mut(id)?;
                (piece.visible, piece.locked) = (false, true);
            }
            Ok(())
        })
        .unwrap();
    to_line(&mut session, group, &line(5.0));
    let after = copies(&session, group);
    assert_eq!((after.len(), &after[..3]), (5, &before[..]));
    for (i, &id) in after.iter().enumerate() {
        let piece = session.doc().get(id).unwrap();
        assert_eq!((piece.visible, piece.locked, piece.colors[0] == 5), (i > 2, i < 3, i == 0));
    }
}

#[test]
fn stretched_lines_are_measured_in_the_world() {
    let stretched = Mat4::from_scale(vec3(2.0, 1.0, 1.0));
    let scale = |points: &[Vec3]| Path::new(points, false).scale(&stretched);
    assert_eq!((scale(&[Vec3::ZERO, Vec3::X * 8.0]), scale(&[Vec3::ZERO, Vec3::Z * 8.0])), (2.0, 1.0));
    assert!((scale(&[Vec3::ZERO]) - 2f32.cbrt()).abs() < 1e-5);
}

#[test]
fn copies_in_groups_of_their_own_are_still_part_of_the_row() {
    let (mut session, _, unit) = scene(vec3(1.0, 1.0, 0.1));
    let line = |length: f32| [Vec3::ZERO, Vec3::X * length];
    let group = session.edit(|doc| doc.along(&unit, &line(8.0), &HOW, "")).unwrap();
    let pieces = copies(&session, group);
    let inner = session.edit(|doc| doc.group(&pieces[2..4], "pair", Vec3::ZERO)).unwrap();
    assert_eq!(session.doc().get(inner).unwrap().parent, Some(group));
    let place = Transform { rotation: vec3(0.0, 30.0, 0.0), ..Transform::at(vec3(3.0, 0.0, 1.0)) };
    session.edit(|doc| doc.set_transform(inner, place)).unwrap();
    for length in [9, 3, 8] {
        to_line(&mut session, group, &line(length as f32));
        let doc = session.doc();
        let all: Vec<ObjectId> =
            doc.subtree(group).into_iter().filter(|&id| !doc.get(id).unwrap().is_group()).collect();
        let mut evaluator = Evaluator::default();
        let centers = all.iter().map(|&id| evaluator.bounds(doc, &[id]).center());
        let mut found: Vec<i32> = centers
            .map(|c| {
                assert!(c.z.abs() < 1e-3, "{c}");
                (c.x * 100.0).round() as i32
            })
            .collect();
        found.sort_unstable();
        assert_eq!(found, (0..length).map(|i| i * 100 + 50).collect::<Vec<_>>());
        assert!(length == 3 || doc.get(pieces[2]).unwrap().parent == Some(inner));
    }
}

#[test]
fn a_row_inside_of_its_own_model_does_not_copy_itself() {
    let (mut session, piece, unit) = scene(vec3(1.0, 1.0, 0.1));
    session.edit(|doc| doc.duplicate_linked(&[piece])).unwrap();
    let line = |length: f32| [Vec3::ZERO, Vec3::X * length];
    let group = session.edit(|doc| doc.along(&unit, &line(3.0), &HOW, "")).unwrap();
    session.edit(|doc| doc.reparent(group, Some(piece))).unwrap();
    let points = session.doc().get(group).unwrap().row.as_ref().unwrap().points.clone();
    let longer = [points[0], points[0] + (points[1] - points[0]) * 2.0];
    session.edit(|doc| doc.change_row(group, &longer, &HOW)).unwrap();
    let doc = session.doc();
    assert_eq!(doc.subtree(group).len(), 7);
    assert_eq!(doc.objects().iter().filter(|o| o.row.is_some()).count(), 2, "one in each linked piece");
}
