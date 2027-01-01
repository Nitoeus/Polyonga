//! Texts as solid letters.

use polyonga_core::geometry::shape::Text;
use polyonga_core::geometry::{Mesh, Modifier, Shape, check};
use polyonga_core::writing::installed;
use polyonga_core::{Object, ObjectId, Session, project};

/// What Turkish and other European texts need, and letters with several holes.
const LETTERS: &str =
    "ABCÇDEFGĞHIİJKLMNOÖPQRSŞTUÜVWXYZ\nabcçdefgğhıijklmnoöpqrsştuüvwxyz\n0123456789 &%@#$€ß?!.,;:'\"()+-=/";

fn write(session: &mut Session, text: Text) -> Result<ObjectId, String> {
    session.edit(|doc| doc.add(Object::new("text", Some(Shape::Text(text)))))
}

fn mesh(session: &Session, id: ObjectId) -> Mesh {
    session.doc().get(id).unwrap().shape.as_ref().unwrap().build()
}

fn text(session: &Session, id: ObjectId) -> Text {
    match &session.doc().get(id).unwrap().shape {
        Some(Shape::Text(text)) => text.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn every_letter_of_every_font_is_solid() {
    let mut faults = Vec::new();
    for font in installed() {
        for detail in [1, 2, 5] {
            let mut session = Session::default();
            let wanted = Text { text: LETTERS.into(), font: (*font).into(), detail, ..Default::default() };
            let id = write(&mut session, wanted).unwrap();
            // One by one, so that a fault has a name.
            let whole = mesh(&session, id);
            assert!(whole.volume() > 0.0);
            let mut faces = 0;
            for letter in LETTERS.chars().filter(|c| !c.is_whitespace()) {
                let one = Text { text: letter.into(), font: (*font).into(), detail, ..Default::default() };
                let id = write(&mut session, one).unwrap();
                let mesh = mesh(&session, id);
                let report = check::check(&mesh);
                if !report.is_clean() {
                    faults.push(format!("{font} {detail} {letter}: {report:?}"));
                }
                let (low, middle) = (mesh.bounds().min.y, mesh.bounds().center().x);
                assert!(low.abs() < 1e-4 && middle.abs() < 1e-3, "{font} {letter}: {low} {middle}");
                faces += mesh.faces.len();
            }
            // Rounding differs a little with the place of a letter.
            assert!(whole.faces.len().abs_diff(faces) * 200 < faces, "{font} {detail}");
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_capital_letter_has_the_wanted_height() {
    let mut session = Session::default();
    let id = write(&mut session, Text { text: "H".into(), height: 2.0, depth: 0.5, ..Default::default() }).unwrap();
    let size = mesh(&session, id).bounds().size();
    assert!((size.y - 2.0).abs() < 0.02 && (size.z - 0.5).abs() < 1e-4, "{size}");
}

#[test]
fn changing_the_text_makes_new_letters() {
    let mut session = Session::default();
    let id = write(&mut session, Text { text: "I".into(), ..Default::default() }).unwrap();
    let before = mesh(&session, id).bounds().size().x;
    let change = |session: &mut Session, new: &str, font: &str| {
        session.edit(|doc| {
            if let Some(Shape::Text(text)) = &mut doc.get_mut(id)?.shape {
                (text.text, text.font) = (new.into(), font.into());
            }
            Ok(())
        })
    };
    change(&mut session, "Işık", "").unwrap();
    assert!(mesh(&session, id).bounds().size().x > before * 3.0);
    // An empty field is on the way to another text.
    change(&mut session, "", "").unwrap();
    assert!(mesh(&session, id).faces.is_empty());
    change(&mut session, "Işık", "Impact").unwrap();

    let known = text(&session, id);
    assert!(change(&mut session, "x", "no such font").is_err());
    assert_eq!(change(&mut session, "\u{1F600}", "").unwrap_err(), "this font has no letter: \u{1F600}");
    assert!(change(&mut session, &"x".repeat(201), "").is_err());
    assert_eq!(text(&session, id), known, "nothing changes when something is wrong");
}

#[test]
fn projects_keep_the_letters_of_missing_fonts() {
    let mut session = Session::default();
    let id = write(&mut session, Text { text: "Ağaç".into(), ..Default::default() }).unwrap();
    let json = project::to_json(session.doc()).unwrap();
    assert!(json.contains("\"version\":7"));
    // On another computer the font does not exist.
    let json = json.replace("\"font\":\"\"", "\"font\":\"Lost\"").replace("[\"Ağaç\",\"\",2]", "[\"Ağaç\",\"Lost\",2]");
    assert_eq!(json.matches("Lost").count(), 2);
    let mut other = Session::default();
    other.open(project::from_json(&json).unwrap(), None);
    assert_eq!(mesh(&other, id), mesh(&session, id));
    // It can still be moved and changed in all other ways.
    other
        .edit(|doc| {
            let object = doc.get_mut(id)?;
            object.transform.position.x = 3.0;
            if let Some(Shape::Text(text)) = &mut object.shape {
                text.height = 1.0;
            }
            Ok(())
        })
        .unwrap();
    assert!(mesh(&other, id).bounds().size().y > mesh(&session, id).bounds().size().y * 2.0);
}

#[test]
fn letters_can_be_beveled() {
    let mut session = Session::default();
    let id = write(&mut session, Text { text: "Şeker 8".into(), detail: 1, ..Default::default() }).unwrap();
    let bevel = Modifier::Bevel { width: 0.008, rounds: 1, classic: false };
    let mesh = bevel.apply(mesh(&session, id));
    let report = check::check(&mesh);
    assert!(report.holes == 0 && report.flipped_faces.is_empty(), "{report:?}");
}

#[test]
fn texts_of_files_do_not_hold_up_other_edits() {
    let mut session = Session::default();
    let id = write(&mut session, Text { text: "Hi".into(), ..Default::default() }).unwrap();
    let json = project::to_json(session.doc()).unwrap();
    // The font of the text is on a computer far away, and the letters are those of another one.
    let font = "\\\\\\\\somewhere.invalid\\\\share\\\\a.ttf";
    let json = json.replace("\"font\":\"\"", &format!("\"font\":\"{font}\""));
    assert!(json.contains("somewhere"), "{json}");
    let doc = project::from_json(&json).unwrap();
    session.open(doc, None);
    let letters = text(&session, id).letters;
    session.edit(|doc| doc.add(Object::new("box", Some(Shape::Box(Default::default()))))).unwrap();
    session.edit(|doc| doc.get_mut(id).map(|o| o.name = "other".into())).unwrap();
    assert_eq!(text(&session, id).letters, letters);
    // Changing the text itself needs the font.
    let changed = Text { text: "Ho".into(), ..text(&session, id) };
    let change = |doc: &mut polyonga_core::Document| doc.get_mut(id).map(|o| o.shape = Some(Shape::Text(changed)));
    assert!(session.edit(change).unwrap_err().contains("on this computer"));
}
