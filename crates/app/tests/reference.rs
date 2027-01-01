//! Pictures to model after: adding, moving, seeing and removing them.

mod common;

use common::*;
use eframe::egui::{Pos2, vec2};
use egui_kittest::kittest::Queryable;
use glam::{Vec3, vec3};
use polyonga::actions::Action;
use polyonga::files;
use polyonga_core::image::Image;
use polyonga_core::{Lang, Reference, Side};
use std::path::PathBuf;

/// Orange, so that it cannot be mistaken for anything else in the view.
const PAPER: [u8; 3] = [240, 120, 20];

/// A drawing of a small house.
fn drawing() -> PathBuf {
    let mut image = Image::new(300, 400);
    for (i, pixel) in image.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (i as i32 % 300, i as i32 / 300);
        let roof = (y - 60) * 130 / 120;
        let is_roof = (60..180).contains(&y) && (x - 150).abs() < roof;
        let is_wall = (180..400).contains(&y) && (50..250).contains(&x);
        let [r, g, b] = if is_roof { [170, 40, 20] } else { PAPER };
        *pixel = if is_wall { [250, 230, 190, 255] } else { [r, g, b, 255] };
    }
    let path = data_dir().join("drawing.png");
    std::fs::write(&path, image.to_png().unwrap()).unwrap();
    path
}

fn receive(ui: &mut Ui, path: PathBuf) {
    let shared = ui.state().shared.clone();
    files::receive(&mut ui.state_mut().editor, &mut shared.lock(), path);
    ui.run();
}

fn front(ui: &Ui) -> Reference {
    *ui.state().shared.lock().doc().reference(Side::Front).unwrap()
}

/// Whether the paper of the drawing is seen at a place.
fn is_paper(ui: &mut Ui, pos: Pos2) -> bool {
    let image = ui.render().unwrap();
    let pixel = image.get_pixel(pos.x as u32, pos.y as u32).0.map(i32::from);
    pixel[0] > 110 && pixel[0] > pixel[2] + 60
}

#[test]
fn a_dropped_drawing_is_modeled_after() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    let path = drawing();
    receive(&mut ui, path.clone());
    let placed = front(&ui);
    assert_eq!((placed.height, placed.center.y), (2.0, 1.0));
    let corner = vec3(-0.65, 1.9, 0.0);
    let pos = at(&ui, corner);
    assert!(is_paper(&mut ui, pos));
    shot(&mut ui, "reference");

    // It follows the pointer until it is locked.
    let (from, to) = (at(&ui, Vec3::Y), at(&ui, vec3(0.5, 1.25, 0.0)));
    drag(&mut ui, from, to);
    let moved = front(&ui);
    assert!((moved.center - glam::vec2(0.5, 1.25)).length() < 0.03, "{moved:?}");
    act(&mut ui, Action::Undo);
    assert_eq!(front(&ui).center, placed.center);
    reach(&mut ui, "Buradan bak");
    ui.get_by_label("Kilitli").click();
    ui.run();
    drag(&mut ui, from, to);
    assert_eq!(front(&ui).center, placed.center);

    // Only seen from its side.
    act(&mut ui, Action::Look(90.0, 0.0));
    let pos = at(&ui, corner);
    assert!(!is_paper(&mut ui, pos));

    // The next picture is for the side that is in view, and as high as the first one.
    receive(&mut ui, path.clone());
    let side = *ui.state().shared.lock().doc().reference(Side::Side).unwrap();
    assert_eq!(side.height, 2.0);
    assert_eq!(ui.state().editor.reference, Side::Side);
    reach(&mut ui, "Kald\u{131}r");
    assert_eq!(ui.state().shared.lock().doc().references().len(), 1);
}

#[test]
fn a_model_covers_it_or_is_covered() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::En, true);
    receive(&mut ui, drawing());
    let shared = ui.state().shared.clone();
    let mut wall = polyonga_core::Object::new("wall", Some(polyonga_core::geometry::Shape::Box(Default::default())));
    wall.transform.scale = vec3(0.4, 2.0, 0.4);
    wall.transform.position = vec3(-0.6, 0.0, 0.0);
    shared.lock().edit(|doc| doc.add(wall)).unwrap();
    ui.run();
    let pos = at(&ui, vec3(-0.6, 1.8, 0.2));
    assert!(!is_paper(&mut ui, pos));
    ui.get_by_label("In front of the model").click();
    ui.run();
    assert!(is_paper(&mut ui, pos));
    shot(&mut ui, "reference_in_front");
}
