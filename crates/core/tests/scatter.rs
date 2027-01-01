//! Copies that are spread over a surface.

use glam::{Quat, Vec3, vec3};
use polyonga_core::geometry::shape::BoxShape;
use polyonga_core::geometry::{BooleanOp, Shape};
use polyonga_core::object::{Object, Transform};
use polyonga_core::{Evaluator, Ground, Instance, ObjectId, Scatter, Seed, Session};

struct Scene {
    session: Session,
    evaluator: Evaluator,
    ground: ObjectId,
    tree: ObjectId,
}

/// A large plate on the ground, and a tree next to it whose origin is not at its foot.
fn scene() -> Scene {
    let mut session = Session::default();
    let add = |session: &mut Session, name: &str, size: Vec3, at: Vec3| {
        let mut object = Object::new(name, Some(Shape::Box(BoxShape { size })));
        object.transform = Transform::at(at);
        session.edit(|doc| doc.add(object)).unwrap()
    };
    let ground = add(&mut session, "ground", vec3(20.0, 1.0, 10.0), Vec3::ZERO);
    let trunk = add(&mut session, "trunk", vec3(0.2, 1.0, 0.2), vec3(30.0, 0.0, 0.0));
    let top = add(&mut session, "top", vec3(1.0, 1.0, 1.0), vec3(30.0, 1.0, 0.0));
    let tree = session.edit(|doc| doc.group(&[trunk, top], "tree", vec3(29.0, 0.7, 0.0))).unwrap();
    Scene { session, evaluator: Evaluator::default(), ground, tree }
}

impl Scene {
    fn shape(&mut self, id: ObjectId) -> Instance {
        self.evaluator.scene(self.session.doc()).into_iter().find(|i| i.id == id).unwrap()
    }

    fn scatter(&mut self, toward: Vec3, how: Scatter) -> Result<ObjectId, String> {
        let ground = Ground::new(&self.shape(self.ground), toward);
        let seeds = self.evaluator.seeds(self.session.doc(), &[self.tree]);
        self.session.edit(|doc| doc.scatter(&seeds, &ground, &how, "forest"))
    }

    fn feet(&mut self, group: ObjectId) -> Vec<Seed> {
        let ids: Vec<_> = self.session.doc().children(Some(group)).map(|o| o.id).collect();
        self.evaluator.seeds(self.session.doc(), &ids)
    }
}

#[test]
fn trees_stand_on_the_ground_with_room_between_them() {
    let mut scene = scene();
    let group = scene.scatter(Vec3::Y, Scatter { count: 60, ..Scatter::default() }).unwrap();
    let feet = scene.feet(group);
    assert_eq!(feet.len(), 60);
    for (i, a) in feet.iter().enumerate() {
        assert!((a.foot.y - 1.0).abs() < 1e-3, "{:?}", a.foot);
        assert!(a.foot.x.abs() <= 10.01 && a.foot.z.abs() <= 5.01, "{:?}", a.foot);
        let room = feet.iter().skip(i + 1).map(|b| a.foot.distance(b.foot)).fold(f32::INFINITY, f32::min);
        assert!(room > 0.5, "{room}");
    }
    let sizes: Vec<f32> = feet.iter().map(|f| scene.evaluator.size(scene.session.doc(), f.id).y).collect();
    assert!(sizes.iter().all(|s| (1.59..=2.41).contains(s)), "{sizes:?}");
    assert!(sizes.iter().any(|s| *s < 1.8) && sizes.iter().any(|s| *s > 2.2), "{sizes:?}");

    // All of them are linked with the original, which stays where it was.
    let tree = scene.tree;
    assert_eq!(scene.session.doc().linked_with(tree).len(), 61);
    assert!(scene.session.undo());
    assert_eq!(scene.session.doc().objects().len(), 4);
    assert!(scene.session.doc().get(tree).unwrap().link.is_none());
}

#[test]
fn more_copies_leave_the_others_in_place() {
    let mut scene = scene();
    let ground = Ground::new(&scene.shape(scene.ground), Vec3::Y);
    let few = ground.places(&Scatter { count: 10, ..Scatter::default() });
    let many = ground.places(&Scatter { count: 5000, ..Scatter::default() });
    assert_eq!(many.len(), 500);
    assert_eq!(few[..], many[..10]);
    assert_ne!(few, ground.places(&Scatter { count: 10, seed: 2, ..Scatter::default() }));
}

#[test]
fn walls_can_be_covered_too() {
    let mut scene = scene();
    let how = Scatter { count: 5, variation: 0.0, turns: false, leans: true, seed: 1 };
    let group = scene.scatter(Vec3::X, how).unwrap();
    let doc = scene.session.doc();
    for copy in doc.children(Some(group)) {
        let up = doc.world_matrix(copy.id).transform_vector3(Vec3::Y).normalize();
        assert!(up.distance(Vec3::X) < 1e-3, "{up}");
    }
    let boxes = scene.evaluator.bounds(scene.session.doc(), &[group]);
    assert!((boxes.min.x - 10.0).abs() < 1e-3, "{boxes:?}");
}

#[test]
fn turned_and_cut_shapes_keep_their_parts() {
    let mut scene = scene();
    let children: Vec<_> = scene.session.doc().children(Some(scene.tree)).map(|o| o.id).collect();
    let tree = scene.tree;
    scene
        .session
        .edit(|doc| {
            doc.boolean(children[1], children[0], BooleanOp::Union)?;
            let mut transform = doc.require(tree)?.transform;
            transform.set_quat(Quat::from_rotation_y(0.7));
            doc.set_transform(tree, transform)
        })
        .unwrap();
    let group = scene.scatter(Vec3::Y, Scatter { count: 8, ..Scatter::default() }).unwrap();
    let doc = scene.session.doc();
    for copy in doc.children(Some(group)) {
        let parts: Vec<_> = doc.children(Some(copy.id)).collect();
        assert_eq!(parts.len(), 1);
        let operand = parts[0].boolean_operands().next().unwrap();
        assert_eq!(doc.get(operand).unwrap().parent, Some(parts[0].id));
    }
}

#[test]
fn impossible_wishes_are_refused() {
    let mut scene = scene();
    let shape = scene.shape(scene.ground);
    let seeds = scene.evaluator.seeds(scene.session.doc(), &[scene.ground]);
    let ground = Ground::new(&shape, Vec3::Y);
    let how = Scatter::default();
    let error = scene.session.edit(|doc| doc.scatter(&seeds, &ground, &how, "")).unwrap_err();
    assert!(error.contains("itself"), "{error}");
    let error = scene.session.edit(|doc| doc.scatter(&[], &ground, &how, "")).unwrap_err();
    assert!(error.contains("select"), "{error}");
}
