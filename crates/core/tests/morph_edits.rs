//! What happens to shape keys when their mesh, their model or their clips change.

use glam::{Vec3, vec3};
use polyonga_core::geometry::bake::Progress;
use polyonga_core::geometry::rig::fit::Template;
use polyonga_core::geometry::shape::BoxShape;
use polyonga_core::geometry::{Axis, Mesh, MeshOp, Modifier, Shape};
use polyonga_core::object::{Object, ObjectModifier, Transform};
use polyonga_core::{BakeJob, BakeOptions, Document, Evaluator, ObjectId, Session};

fn cube() -> Shape {
    Shape::Box(BoxShape { size: Vec3::splat(2.0) })
}

fn add(session: &mut Session, name: &str, shape: Shape, modifiers: Vec<Modifier>) -> ObjectId {
    let mut object = Object::new(name, Some(shape));
    object.modifiers = modifiers.into_iter().map(ObjectModifier::Geometry).collect();
    session.edit(|doc| doc.add(object)).unwrap()
}

fn mesh(doc: &Document, id: ObjectId) -> Mesh {
    match &doc.get(id).unwrap().shape {
        Some(Shape::Mesh(mesh)) => Mesh::clone(mesh),
        other => panic!("not a mesh: {other:?}"),
    }
}

/// Adds a key that moves some points.
fn key(session: &mut Session, id: ObjectId, name: &str, way: Vec3, is_moved: impl Fn(Vec3) -> bool) {
    let name = session.edit(|doc| doc.add_morph(id, name)).unwrap();
    let positions = mesh(session.doc(), id).positions;
    let moves = positions.iter().map(|&p| if is_moved(p) { way } else { Vec3::ZERO }).collect();
    session
        .edit(|doc| {
            doc.delete_morph(id, &name)?;
            doc.insert_morph(id, &name, moves)
        })
        .unwrap();
}

fn height(session: &Session, id: ObjectId) -> f32 {
    Evaluator::default().bounds(session.doc(), &[id]).max.y
}

fn group(session: &mut Session, ids: &[ObjectId]) -> ObjectId {
    session.edit(|doc| doc.group(ids, "model", Vec3::ZERO)).unwrap()
}

/// Adds a skeleton with one bone and clips that move one key each from 0 to 1.
fn animate(session: &mut Session, root: ObjectId, clips: &[(&str, &str)]) {
    session.edit(|doc| doc.add_rig(&[root], Template::Chain(1), "model", &mut Evaluator::default())).unwrap();
    for (clip, name) in clips {
        session
            .edit(|doc| {
                doc.edit_rig(root, |rig| {
                    rig.add_clip(clip)?;
                    rig.key_shape(clip, 0, name, 0.0)?;
                    rig.key_shape(clip, 10, name, 1.0).map(drop)
                })
            })
            .unwrap();
    }
}

/// Names of the keys that a clip moves.
fn moved(session: &Session, root: ObjectId, clip: &str) -> Vec<String> {
    let rig = session.doc().get(root).unwrap().rig.clone().unwrap();
    let tracks = rig.clip(clip).unwrap().tracks().iter();
    tracks.map(|t| rig.name_of(t.bone).unwrap().to_owned()).collect()
}

#[test]
fn one_half_becomes_the_other_in_every_key() {
    let mut session = Session::default();
    let id = add(&mut session, "head", cube(), vec![]);
    let way = vec3(0.5, 1.0, 0.0);
    key(&mut session, id, "right", way, |p| p.x > 0.0 && p.y > 1.0);
    let rest = mesh(session.doc(), id);
    for name in [None, Some("right")] {
        session.edit(|doc| doc.edit_morph(id, name)).unwrap();
        let op = MeshOp::MirrorHalf { axis: Axis::X, at: Some(0.0), positive: true };
        session.edit(|doc| doc.edit_mesh(id, &op)).unwrap();
        assert_eq!(session.doc().get(id).unwrap().active_morph(), name);
        session.leave_morphs();
        let now = mesh(session.doc(), id);
        assert_eq!(now.bounds(), rest.bounds(), "the mesh at rest has no part of the key");
        let moves = &session.doc().get(id).unwrap().morphs()[0].moves;
        for (p, m) in now.positions.iter().zip(moves.iter()) {
            let wanted = match p.x {
                _ if p.y < 1.0 => Vec3::ZERO,
                // Points in the middle are half way between, and stay on the mirror.
                0.0 => way * vec3(0.0, 0.5, 0.0),
                x => way * vec3(x.signum(), 1.0, 1.0),
            };
            assert!(m.distance(wanted) < 1e-5, "{p}: {m}");
        }
    }
}

#[test]
fn a_centered_origin_keeps_the_keys() {
    for name in [None, Some("tall")] {
        let mut session = Session::default();
        let id = add(&mut session, "head", cube(), vec![]);
        key(&mut session, id, "tall", Vec3::Y, |p| p.y > 1.0);
        session.edit(|doc| doc.edit_morph(id, name)).unwrap();
        session
            .edit(|doc| {
                doc.get_mut(id)?.centered = true;
                doc.validate()
            })
            .unwrap();
        session.leave_morphs();
        assert_eq!(height(&session, id), 1.0);
        session.edit(|doc| doc.set_morph(id, "tall", 1.0)).unwrap();
        assert_eq!(height(&session, id), 2.0);
    }
}

#[test]
fn keys_go_through_modifiers_that_cut_in_other_ways() {
    let mirror = Modifier::Mirror { axis: Axis::X, offset: 3.0 };
    let subdivide = Modifier::Subdivide { levels: 2, smooth: true, crease: 0.0 };
    let mut session = Session::default();
    let list = vec![mirror, subdivide, Modifier::Decimate { ratio: 0.4, keep_colors: false }];
    let id = add(&mut session, "eye", cube(), list);
    key(&mut session, id, "side", vec3(1.0, 3.0, 0.0), |p| p.y > 1.0);
    let mut evaluator = Evaluator::default();
    let finished = evaluator.finished(session.doc(), id);
    session.edit(|doc| doc.make_editable(id, &finished)).unwrap();
    let object = session.doc().get(id).unwrap();
    let (mesh, moves) = (mesh(session.doc(), id), &object.morphs()[0].moves);
    for side in [-1.0, 1.0] {
        let top = (0..mesh.positions.len()).filter(|&v| mesh.positions[v].x * side > 0.0);
        let top = top.max_by(|&a, &b| mesh.positions[a].y.total_cmp(&mesh.positions[b].y)).unwrap();
        assert!(moves[top].x * side > 0.3 && moves[top].y > 1.0, "{side}: {}", moves[top]);
    }
}

#[test]
fn repaired_meshes_keep_keys_on_both_sides() {
    let mut session = Session::default();
    let id = add(&mut session, "eye", cube(), vec![Modifier::Mirror { axis: Axis::X, offset: 0.5 }]);
    key(&mut session, id, "side", vec3(1.0, 0.0, 0.0), |p| p.x > 0.0);
    let finished = Evaluator::default().finished(session.doc(), id);
    session
        .edit(|doc| {
            doc.make_editable(id, &finished)?;
            // A hole that the repair closes.
            let Some(Shape::Mesh(mesh)) = &mut doc.get_mut(id)?.shape else { panic!("no mesh") };
            mesh.faces.pop();
            doc.repair(id, &finished).map(drop)
        })
        .unwrap();
    let object = session.doc().get(id).unwrap();
    for (p, m) in mesh(session.doc(), id).positions.iter().zip(object.morphs()[0].moves.iter()) {
        let wanted = if p.x.abs() > 1.0 { Vec3::X * p.x.signum() } else { Vec3::ZERO };
        assert!(m.distance(wanted) < 1e-5, "{p}: {m}");
    }
}

#[test]
fn several_steps_in_one_edit_keep_exact_movements() {
    let mut session = Session::default();
    let id = add(&mut session, "head", cube(), vec![]);
    key(&mut session, id, "tall", Vec3::Y, |p| p.y > 1.0);
    let before = session.revision();
    let top: Vec<u32> = (0..8).filter(|&v| mesh(session.doc(), id).positions[v as usize].y > 1.0).collect();
    session
        .edit_in_steps(|session| {
            let flip = MeshOp::FlipFaces { faces: vec![0] };
            session.edit(|doc| doc.edit_mesh(id, &flip).map(drop))?;
            let lower = MeshOp::MoveVerts { verts: top.clone(), offset: Vec3::NEG_Y, radius: 0.0 };
            session.edit(|doc| doc.edit_mesh(id, &lower).map(drop))
        })
        .unwrap();
    session.edit(|doc| doc.set_morph(id, "tall", 1.0)).unwrap();
    assert_eq!(height(&session, id), 2.0);
    assert!(session.undo() && session.undo());
    assert_eq!(session.revision(), before);
    assert!(session.edit_in_steps(|_| Err::<(), _>("no".into())).is_err());
    assert_eq!(session.revision(), before);
}

#[test]
fn baked_objects_look_like_before_with_other_values_of_one_key() {
    let mut session = Session::default();
    let ids = ["left", "right"].map(|name| add(&mut session, name, cube(), vec![]));
    for id in ids {
        key(&mut session, id, "tall", Vec3::Y, |p| p.y > 1.0);
    }
    session.edit(|doc| doc.set_transform(ids[1], Transform::at(vec3(5.0, 0.0, 0.0)))).unwrap();
    session.edit(|doc| doc.set_morph(ids[1], "tall", 1.0)).unwrap();
    let options = BakeOptions { size: 512, ..BakeOptions::default() };
    let job = BakeJob::new(session.doc(), &ids, options, &mut Evaluator::default()).unwrap();
    let baked = job.run(&Progress::default()).unwrap();
    let id = session.edit(|doc| doc.add_baked("both", baked)).unwrap();
    let shown = Evaluator::default().posed(session.doc(), id);
    let top = |is_left: bool| {
        let points = shown.mesh.positions.iter().filter(|p| (p.x < 0.0) == is_left);
        points.map(|p| p.y).fold(0.0, f32::max)
    };
    assert_eq!((top(true), top(false)), (2.0, 3.0));
}

#[test]
fn clips_follow_the_names_of_keys() {
    let mut session = Session::default();
    let ids = ["head", "teeth"].map(|name| add(&mut session, name, cube(), vec![]));
    key(&mut session, ids[0], "smile", Vec3::Y, |p| p.y > 1.0);
    key(&mut session, ids[1], "grin", Vec3::Y, |p| p.y > 1.0);
    let root = group(&mut session, &ids);
    animate(&mut session, root, &[("a", "smile"), ("b", "grin")]);

    // The head now goes along with the teeth, and keeps what it does in its own clip.
    session.edit(|doc| doc.rename_morph(ids[0], "smile", "grin")).unwrap();
    assert_eq!((moved(&session, root, "a"), moved(&session, root, "b")), (vec!["grin".into()], vec!["grin".into()]));

    // One of two parts gets a name of its own, and both go on.
    session.edit(|doc| doc.rename_morph(ids[0], "grin", "laugh")).unwrap();
    for clip in ["a", "b"] {
        let mut names = moved(&session, root, clip);
        names.sort();
        assert_eq!(names, ["grin", "laugh"]);
    }

    // Clips forget what is gone, however it went, but nothing that is still there.
    session.edit(|doc| doc.delete(&[ids[0]])).unwrap();
    assert_eq!(moved(&session, root, "a"), ["grin"]);
    session.edit(|doc| doc.reparent(ids[1], None)).unwrap();
    assert!(moved(&session, root, "a").is_empty());
}

#[test]
fn linked_copies_share_the_names_in_clips() {
    let mut session = Session::default();
    let eye = add(&mut session, "eye", cube(), vec![]);
    key(&mut session, eye, "blink", Vec3::Y, |p| p.y > 1.0);
    let other = session.edit(|doc| doc.duplicate_linked(&[eye])).unwrap()[0];
    let root = group(&mut session, &[eye, other]);
    animate(&mut session, root, &[("a", "blink")]);
    session.edit(|doc| doc.rename_morph(eye, "blink", "close")).unwrap();
    assert_eq!(session.doc().get(other).unwrap().morphs()[0].name, "close");
    assert_eq!(moved(&session, root, "a"), ["close"]);
    session.edit(|doc| doc.delete_morph(other, "close")).unwrap();
    assert!(session.doc().get(eye).unwrap().morphs().is_empty());
    assert!(moved(&session, root, "a").is_empty());
}

#[test]
fn mirrored_clips_use_keys_that_no_clip_had() {
    let mut session = Session::default();
    let id = add(&mut session, "head", cube(), vec![]);
    for name in ["winkLeft", "winkRight"] {
        key(&mut session, id, name, Vec3::Y, |p| p.y > 1.0);
    }
    animate(&mut session, id, &[("a", "winkLeft")]);
    let names: Vec<String> = session.doc().morph_names(id).into_keys().map(str::to_owned).collect();
    for wanted in ["winkRight", "winkLeft"] {
        session.edit(|doc| doc.edit_rig(id, |rig| rig.mirror_clip("a", &names))).unwrap();
        assert_eq!(moved(&session, id, "a"), [wanted]);
    }
}

#[test]
fn a_playing_clip_shows_the_right_values() {
    let mut session = Session::default();
    let id = add(&mut session, "head", cube(), vec![]);
    key(&mut session, id, "tall", Vec3::Y, |p| p.y > 1.0);
    session.edit(|doc| doc.set_morph(id, "tall", 0.5)).unwrap();
    session
        .edit(|doc| {
            doc.get_mut(id)?.smooth = 30.0;
            Ok(())
        })
        .unwrap();
    animate(&mut session, id, &[("a", "tall")]);
    let (root, rig) = session.doc().rig_of(id).map(|(root, rig)| (root, rig.clone())).unwrap();
    let mut evaluator = Evaluator::default();
    let mut kept = None;
    for frame in [0.0, 2.0, 4.0, 10.0, 5.0, 0.0, 7.0] {
        let pose = rig.at_frame(rig.clip("a").unwrap(), frame).into();
        let shown = evaluator.posed_as(session.doc(), id, root, &pose);
        let fresh = Evaluator::default().posed_as(session.doc(), id, root, &pose);
        assert_eq!(shown.mesh, fresh.mesh, "{frame}");
        assert_eq!(shown.normal(0, shown.mesh.faces[0].verts[0]), fresh.normal(0, fresh.mesh.faces[0].verts[0]));
        // A picture that somebody still holds does not change.
        if frame == 2.0 {
            kept = Some((shown.clone(), fresh));
        }
    }
    let (kept, wanted) = kept.unwrap();
    assert_eq!(kept.mesh, wanted.mesh);

    // Keys after the end do not play, so the object has its own value.
    session
        .edit(|doc| {
            doc.edit_rig(id, |rig| {
                rig.add_clip("late")?;
                rig.key_shape("late", 20, "tall", 1.0)?;
                rig.edit_clip("late", |clip| {
                    clip.length = 15;
                    Ok(())
                })
            })
        })
        .unwrap();
    let rig = session.doc().rig_of(id).unwrap().1.clone();
    let pose = rig.at_frame(rig.clip("late").unwrap(), 3.0).into();
    assert_eq!(evaluator.posed_as(session.doc(), id, root, &pose).mesh.bounds().max.y, 2.5);
}

#[test]
fn what_is_painted_on_a_form_stays() {
    for is_mirrored in [true, false] {
        let mut session = Session::default();
        let id = add(&mut session, "head", cube(), vec![]);
        key(&mut session, id, "tall", Vec3::Y, |p| p.y > 1.0);
        session.edit(|doc| doc.edit_morph(id, Some("tall"))).unwrap();
        let shown = mesh(session.doc(), id);
        let right = (0..shown.faces.len()).find(|&f| shown.face_normal(f).x > 0.9).unwrap();
        let [a, b] = [shown.faces[right].verts[0], shown.faces[right].verts[1]];
        let paint = MeshOp::PaintFaces { faces: vec![right], swatch: 5 };
        let mark = MeshOp::MarkEdges { edges: vec![(a.min(b), a.max(b))], sharp: true };
        session.edit(|doc| doc.edit_mesh(id, &paint).map(drop)).unwrap();
        session.edit(|doc| doc.edit_mesh(id, &mark).map(drop)).unwrap();
        session
            .edit(|doc| {
                if is_mirrored {
                    let op = MeshOp::MirrorHalf { axis: Axis::X, at: Some(0.0), positive: true };
                    return doc.edit_mesh(id, &op).map(drop);
                }
                doc.get_mut(id)?.centered = true;
                doc.validate()
            })
            .unwrap();
        session.leave_morphs();
        let now = mesh(session.doc(), id);
        let painted: Vec<f32> =
            (0..now.faces.len()).filter(|&f| now.faces[f].slot > 2).map(|f| now.face_normal(f).x.signum()).collect();
        let sides = if is_mirrored { 2 } else { 1 };
        assert_eq!((painted.len(), now.sharp.len()), (sides, sides));
        assert!(painted.contains(&1.0) && painted.contains(&-1.0) == is_mirrored);
    }
}

#[test]
fn lips_that_touch_get_their_own_side() {
    for lower_first in [false, true] {
        let mut lips = Mesh::default();
        // An upper and a lower lip on both sides, closed at y = 0.
        for (side, y) in [(-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (1.0, 1.0)] {
            let y = if lower_first { -y } else { y };
            let corners = [(1.0, 0.0), (2.0, 0.0), (2.0, y), (1.0, y)];
            let verts = corners.map(|(x, y)| lips.push_vertex(vec3(x * side, y, 0.0)));
            lips.push_face(verts, 0);
        }
        let middle = |mesh: &Mesh, v: usize| {
            let face = mesh.faces.iter().find(|f| f.verts.contains(&(v as u32))).unwrap();
            face.verts.iter().map(|&v| mesh.positions[v as usize]).sum::<Vec3>() / 4.0
        };
        let way = vec3(0.1, -0.5, 0.0);
        let moves = |side: f32, way: Vec3| -> Vec<Vec3> {
            let is_moved = |v: usize| {
                let middle = middle(&lips, v);
                middle.x * side > 0.0 && middle.y < 0.0 && lips.positions[v].y == 0.0
            };
            (0..lips.positions.len()).map(|v| if is_moved(v) { way } else { Vec3::ZERO }).collect()
        };
        let mut session = Session::default();
        let id = add(&mut session, "mouth", Shape::Mesh(lips.clone().into()), vec![]);
        session.edit(|doc| doc.insert_morph(id, "mouthLeft", moves(-1.0, way))).unwrap();
        session.edit(|doc| doc.mirror_morph(id, "mouthLeft", "mouthRight", Axis::X)).unwrap();
        let found = &session.doc().get(id).unwrap().morphs()[1].moves;
        assert_eq!(**found, moves(1.0, way * vec3(-1.0, 1.0, 1.0)), "{lower_first}");
    }
}
