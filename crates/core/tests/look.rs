//! Copying colors, edges and modifiers from one shape to others.

use polyonga_core::geometry::{BooleanOp, DIRECT_SWATCH, Mesh, Modifier, Shape};
use polyonga_core::object::Object;
use polyonga_core::palette::Rgb;
use polyonga_core::{ObjectId, ObjectModifier, Session, Swatch};
use std::sync::Arc;

fn add(session: &mut Session, shape: Shape, colors: &[u16]) -> ObjectId {
    let mut object = Object::new("thing", Some(shape));
    object.colors = colors.to_vec();
    session.edit(|doc| doc.add(object)).unwrap()
}

fn object(session: &Session, id: ObjectId) -> Arc<Object> {
    session.doc().get(id).unwrap().clone()
}

#[test]
fn a_look_brings_colors_edges_and_modifiers() {
    let mut session = Session::default();
    let source = add(&mut session, Shape::Cylinder(Default::default()), &[3, 4]);
    let target = add(&mut session, Shape::Box(Default::default()), &[1]);
    let cutter = add(&mut session, Shape::Sphere(Default::default()), &[1]);
    let taper = ObjectModifier::Geometry(Modifier::Taper { amount: 0.3 });
    session
        .edit(|doc| {
            doc.get_mut(source)?.smooth = 40.0;
            doc.get_mut(source)?.modifiers = vec![taper.clone()];
            doc.boolean(target, cutter, BooleanOp::Subtract)
        })
        .unwrap();
    let look = session.doc().look(source).unwrap();
    assert!(look.has_modifiers());

    session.edit(|doc| doc.set_look(&[target], &look, false)).unwrap();
    let after = object(&session, target);
    assert_eq!((after.smooth, after.modifiers.len()), (40.0, 1));
    assert_eq!(after.colors[0], 3);
    assert!(after.colors.len() <= Shape::Box(Default::default()).slots().len().max(1));

    // The cut of the target stays, whatever modifiers come.
    session.edit(|doc| doc.set_look(&[target], &look, true)).unwrap();
    let after = object(&session, target);
    assert_eq!(after.modifiers[0], taper);
    assert_eq!(after.boolean_operands().collect::<Vec<_>>(), [cutter]);
}

#[test]
fn a_look_fits_to_another_project() {
    let mut session = Session::default();
    let own = session.edit(|doc| doc.palette.push(Swatch::new("mine", Rgb([1, 2, 3])))).unwrap();
    let source = add(&mut session, Shape::Box(Default::default()), &[own]);
    let look = session.doc().look(source).unwrap();
    session.open(Default::default(), None);
    let target = add(&mut session, Shape::Box(Default::default()), &[0]);
    session.edit(|doc| doc.set_look(&[target], &look, false)).unwrap();
    let swatch = object(&session, target).swatch(0);
    assert_eq!(session.doc().palette.get(swatch).color, Rgb([1, 2, 3]));
}

#[test]
fn painted_faces_give_and_take_one_color() {
    let mut session = Session::default();
    let mut mesh: Mesh = Shape::Box(Default::default()).build();
    mesh.faces.iter_mut().skip(1).for_each(|f| f.slot = DIRECT_SWATCH | 7);
    let painted = add(&mut session, Shape::Mesh(mesh.into()), &[2]);
    let plain = add(&mut session, Shape::Box(Default::default()), &[5]);
    let (from_painted, from_plain) = (session.doc().look(painted).unwrap(), session.doc().look(plain).unwrap());
    session.edit(|doc| doc.set_look(&[plain], &from_painted, false)).unwrap();
    assert_eq!(object(&session, plain).swatch(0), 7);
    session.edit(|doc| doc.set_look(&[painted], &from_plain, false)).unwrap();
    let after = object(&session, painted);
    let Some(Shape::Mesh(mesh)) = &after.shape else { panic!("still a mesh") };
    assert!(mesh.faces.iter().all(|f| after.swatch(f.slot) == 5));
}

#[test]
fn groups_have_no_look() {
    let mut session = Session::default();
    let group = session.edit(|doc| doc.add(Object::new("group", None))).unwrap();
    assert!(session.doc().look(group).unwrap_err().contains("shape"));
}
