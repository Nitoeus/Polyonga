//! Takes the pictures of the README. Only runs with `POLYONGA_SHOTS`, see docs/development.md.

mod common;

use common::*;
use eframe::egui::vec2;
use glam::Vec3;
use polyonga::actions::Action;
use polyonga::dialogs::Dialog;
use polyonga::editor::{LeftTab, Tool};
use polyonga::mesh_edit::{Element, Picked};
use polyonga::picture::PictureDialog;
use polyonga_core::geometry::shape::Cylinder;
use polyonga_core::geometry::{Axis, MeshOp, Modifier, Shape};
use polyonga_core::{Lang, ObjectId, ObjectModifier, ObjectSpec};

/// Kit, part, place, turn in degrees and size.
type Placed = (&'static str, &'static str, [f32; 2], f32, f32);

const GARDEN: [Placed; 17] = [
    ("building", "house", [0.0, 0.0], 0.0, 1.0),
    ("nature", "tree", [-3.2, 0.6], 0.0, 1.1),
    ("nature", "tree", [2.9, -1.8], 80.0, 0.9),
    ("nature", "pine", [-2.6, -1.9], 0.0, 1.2),
    ("nature", "pine", [-4.0, -1.0], 40.0, 0.9),
    ("nature", "bush", [-1.9, 1.9], 0.0, 1.0),
    ("nature", "bush", [1.9, 1.5], 120.0, 0.8),
    ("nature", "rock", [-3.6, 2.4], 0.0, 0.8),
    ("nature", "mushroom", [-2.6, 2.6], 0.0, 0.8),
    ("nature", "flower", [-1.3, 2.7], 0.0, 1.0),
    ("nature", "flower", [-0.9, 2.3], 60.0, 0.8),
    ("vehicles", "car", [3.6, 1.6], 25.0, 0.9),
    ("characters", "person", [0.9, 2.6], 15.0, 0.9),
    ("characters", "chicken", [2.0, 2.9], -40.0, 0.9),
    ("characters", "cat", [0.1, 3.0], 30.0, 0.8),
    ("building", "fence", [-3.4, 3.7], 0.0, 1.0),
    ("building", "fence", [-1.4, 3.7], 0.0, 1.0),
];

fn garden(ui: &mut Ui, lang: Lang) -> Vec<ObjectId> {
    let kits = ui.state().editor.library.kits.clone();
    let shared = ui.state().shared.clone();
    let mut session = shared.lock();
    let mut ids = Vec::new();
    for (kit, part, [x, z], turn, size) in GARDEN {
        let kit = kits.iter().find(|k| k.id == kit).unwrap();
        let part = kit.parts.iter().find(|p| p.id == part).unwrap();
        let id = session.edit(|doc| {
            let id = doc.add_part(part, Vec3::new(x, 0.0, z), lang)?;
            let mut transform = doc.require(id)?.transform;
            transform.rotation.y = turn;
            transform.scale = Vec3::splat(size);
            doc.set_transform(id, transform)?;
            Ok(id)
        });
        ids.push(id.unwrap());
    }
    session.mark_saved();
    session.path = Some(if lang == Lang::Tr { "bah\u{e7}e.polyonga" } else { "garden.polyonga" }.into());
    ids
}

/// Turns the camera and moves it closer than `Frame` does.
fn look(ui: &mut Ui, yaw: f32, pitch: f32, closer: f32) {
    let shared = ui.state().shared.clone();
    let camera = &mut ui.state_mut().editor.camera;
    camera.yaw = yaw.to_radians();
    camera.pitch = pitch.to_radians();
    let selection = std::mem::take(&mut shared.lock().selection);
    ui.state_mut().editor.frame(&shared.lock());
    shared.lock().selection = selection;
    ui.state_mut().editor.camera.zoom(closer);
    ui.run();
}

/// A shape with modifiers instead of the garden.
fn one_shape(ui: &mut Ui, name: &str, shape: Shape, color: &str, modifiers: Vec<Modifier>) -> ObjectId {
    let shared = ui.state().shared.clone();
    let mut session = shared.lock();
    session.open(Default::default(), None);
    let spec = ObjectSpec { name: name.into(), shape: Some(shape), color: Some(color.into()), ..Default::default() };
    let id = session.edit(|doc| {
        let id = doc.add_spec(&spec, None)?;
        doc.get_mut(id)?.modifiers = modifiers.into_iter().map(ObjectModifier::Geometry).collect();
        Ok(id)
    });
    let id = id.unwrap();
    session.selection = vec![id];
    session.mark_saved();
    drop(session);
    ui.state_mut().editor.reset_modes();
    id
}

fn pictures(lang: Lang, dark: bool) {
    if std::env::var_os("POLYONGA_SHOTS").is_none() {
        return;
    }
    let is_turkish = lang == Lang::Tr;
    let end = format!("{}-{}", if is_turkish { "tr" } else { "en" }, if dark { "dark" } else { "light" });
    let mut ui = start(vec2(1360.0, 800.0), lang, dark);

    let ids = garden(&mut ui, lang);
    ui.state().shared.lock().selection = vec![ids[11]];
    ui.state_mut().editor.kit = "nature".into();
    look(&mut ui, 28.0, 24.0, 0.72);
    shot(&mut ui, &format!("hero-{end}"));

    let crystal = Shape::Cylinder(Cylinder { radius: 0.3, top_radius: 0.3, height: 1.4, sides: 6 });
    let modifiers = vec![
        Modifier::Bevel { width: 0.07, rounds: 1, classic: false },
        Modifier::Taper { amount: 0.55 },
        Modifier::Twist { angle: 40.0 },
        Modifier::RadialArray { count: 5, axis: Axis::Y, radius: 0.75 },
    ];
    one_shape(&mut ui, if is_turkish { "Kristal" } else { "Crystal" }, crystal, "purple", modifiers);
    show_shapes(&mut ui);
    look(&mut ui, 35.0, 28.0, 0.9);
    shot(&mut ui, &format!("shapes-{end}"));

    let block = Shape::all().remove(0);
    let id = one_shape(&mut ui, if is_turkish { "Kule" } else { "Tower" }, block, "blue", Vec::new());
    ui.state_mut().editor.left_tab = LeftTab::Scene;
    ui.state_mut().editor.act(Action::ToggleMeshEdit);
    ui.run();
    for (amount, distance) in [(0.2, 0.6), (0.3, 0.35)] {
        let faces = vec![top(&ui, id)];
        ui.state_mut().editor.act(Action::Mesh(MeshOp::InsetFaces { faces, amount, together: false }));
        ui.run();
        let faces = vec![top(&ui, id)];
        ui.state_mut().editor.act(Action::Mesh(MeshOp::ExtrudeFaces { faces, distance }));
        ui.run();
    }
    ui.state_mut().editor.act(Action::SetElement(Element::Face));
    ui.run();
    let face = top(&ui, id);
    ui.state_mut().editor.mesh_edit.as_mut().unwrap().pick(Some(Picked::Face(face)), false);
    ui.state_mut().editor.tool = Tool::Move;
    ui.state_mut().editor.toasts = Default::default();
    look(&mut ui, 35.0, 24.0, 1.0);
    shot(&mut ui, &format!("mesh-{end}"));

    ui.state().shared.lock().open(Default::default(), None);
    ui.state_mut().editor.reset_modes();
    let ids = garden(&mut ui, lang);
    let car = ids[11];
    {
        let shared = ui.state().shared.clone();
        let mut session = shared.lock();
        session.selection = vec![car];
        let copy = session.doc().extract(&[car]).unwrap();
        session.open(copy, None);
        session.mark_saved();
    }
    ui.state_mut().editor.left_tab = LeftTab::Add;
    look(&mut ui, 35.0, 24.0, 1.0);
    let mut picture = PictureDialog::new(ui.state().editor.camera, Default::default());
    picture.set_directions(8, 256);
    ui.state_mut().editor.dialog = Some(Dialog::Picture(Box::new(picture)));
    ui.run();
    shot(&mut ui, &format!("sprites-{end}"));
}

/// Highest face of the edited mesh that points up.
fn top(ui: &Ui, id: ObjectId) -> usize {
    let session = ui.state().shared.lock();
    let Some(Shape::Mesh(mesh)) = &session.doc().get(id).unwrap().shape else { panic!("a mesh") };
    let up = (0..mesh.faces.len()).filter(|&f| mesh.face_normal(f).dot(Axis::Y.vec()) > 0.9);
    // The ring around an inset face is just as high, but smaller.
    let rank = |f: usize| mesh.face_center(f).y * 100.0 + mesh.area_vector(&mesh.faces[f].verts).length();
    up.max_by(|&a, &b| rank(a).total_cmp(&rank(b))).unwrap()
}

#[test]
fn english_dark() {
    pictures(Lang::En, true);
}

#[test]
fn english_light() {
    pictures(Lang::En, false);
}

#[test]
fn turkish_dark() {
    pictures(Lang::Tr, true);
}

#[test]
fn turkish_light() {
    pictures(Lang::Tr, false);
}
