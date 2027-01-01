//! Recovery copies, the mesh check, bevels of old projects and files of old updates.

mod common;

use common::*;
use eframe::egui::Role;
use egui_kittest::kittest::Queryable;
use polyonga::dialogs::Dialog;
use polyonga::files;
use polyonga::recovery::Recovery;
use polyonga::updater::remove_later;
use polyonga_ai::SharedSession;
use polyonga_core::geometry::check::check;
use polyonga_core::geometry::{Modifier, Shape};
use polyonga_core::{Lang, Object, ObjectModifier, project};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn add(ui: &mut Ui, name: &str, shape: Shape) {
    let object = Object::new(name, Some(shape));
    let shared = ui.state().shared.clone();
    let mut session = shared.lock();
    session.selection = vec![session.edit(|doc| doc.add(object)).unwrap()];
    ui.state_mut().editor.frame(&session);
    drop(session);
    ui.run();
}

/// Folds the upper cards, so that the lower ones are inside of the panel.
fn fold_cards(ui: &mut Ui) {
    for card in ["prop.transform", "prop.shape", "prop.colors"] {
        ui.state_mut().editor.settings.closed.insert(card.into());
    }
}

fn copies() -> Vec<PathBuf> {
    let files = std::fs::read_dir(data_dir()).unwrap().map(|f| f.unwrap().path());
    let is_copy = |p: &PathBuf| p.file_name().unwrap().to_string_lossy().starts_with("recovery");
    files.filter(is_copy).filter(|p| p.extension().unwrap() == "polyonga").collect()
}

fn tick_until_written(ui: &mut Ui, recovery: &mut Recovery, shared: &SharedSession) {
    let start = Instant::now();
    let before = copies();
    while copies() == before {
        assert!(start.elapsed() < Duration::from_secs(20), "no copy was written");
        recovery.tick(&mut ui.state_mut().editor, shared);
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Works on a project in a second process until that one is killed.
fn work_until_killed(path: &Path) {
    let mut ui = open();
    let shared = ui.state().shared.clone();
    files::open(&mut ui.state_mut().editor, &shared, path).unwrap();
    add(&mut ui, "lost", Shape::all().remove(1));
    tick_until_written(&mut ui, &mut Recovery::every(Duration::ZERO), &shared);
    std::thread::sleep(Duration::from_secs(60));
}

#[test]
fn unsaved_work_survives_a_crash() {
    let path = data_dir().join("castle.polyonga");
    if std::env::var_os(CHILD).is_some() {
        return work_until_killed(&path);
    }
    let mut ui = open();
    let shared = ui.state().shared.clone();
    add(&mut ui, "saved", Shape::all().remove(0));
    files::save(&mut ui.state_mut().editor, &shared, &path, None).unwrap();
    assert!(copies().is_empty());

    let mut command = std::process::Command::new(std::env::current_exe().unwrap());
    command.args(["--exact", "unsaved_work_survives_a_crash"]).env(CHILD, "1");
    let mut child = command.stdout(std::process::Stdio::null()).spawn().unwrap();
    let start = Instant::now();
    while copies().is_empty() && start.elapsed() < Duration::from_secs(40) {
        std::thread::sleep(Duration::from_millis(20));
    }
    child.kill().unwrap();
    child.wait().unwrap();
    assert_eq!(copies().len(), 1, "the killed process left a copy");

    // The program starts again.
    shared.lock().open(Default::default(), None);
    let mut recovery = Recovery::offer(&mut ui.state_mut().editor);
    ui.run();
    click(&mut ui, "Recover");
    let session = shared.lock();
    assert_eq!(session.doc().objects().len(), 2);
    assert_eq!(session.path.as_deref(), Some(path.as_path()), "it still knows its file");
    assert!(session.is_dirty());
    drop(session);
    assert!(shared.lock().undo());
    assert_eq!(shared.lock().doc().objects().len(), 1, "undo leads back to the saved project");
    shared.lock().redo();
    assert_eq!(project::load(&path).unwrap().objects().len(), 1, "the file itself is untouched");

    files::save(&mut ui.state_mut().editor, &shared, &path, None).unwrap();
    assert!(copies().is_empty(), "saved work needs no copies");
    recovery.tick(&mut ui.state_mut().editor, &shared);
    assert!(copies().is_empty());
}

#[test]
fn offers_several_copies() {
    let mut ui = start(eframe::egui::vec2(1360.0, 840.0), Lang::Tr, true);
    let shared = ui.state().shared.clone();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let mut doc = polyonga_core::Document::default();
    for (count, minutes) in [(1, 15), (2, 5), (3, 0)] {
        doc.add(Object::new(format!("{count}"), Some(Shape::all().remove(count)))).unwrap();
        let file = data_dir().join(format!("recovery-0-{}.polyonga", now - minutes * 60));
        project::save_copy(&doc, Some(Path::new("C:/modeller/kale.polyonga")), &file).unwrap();
    }
    std::fs::write(data_dir().join("recovery-0-5.polyonga"), "{ broken").unwrap();
    Recovery::offer(&mut ui.state_mut().editor);
    ui.run();
    shot(&mut ui, "phase1_recovery");
    let Some(Dialog::Recover(offer)) = &ui.state().editor.dialog else { panic!("copies are offered") };
    assert_eq!(offer.copies.iter().map(|c| c.doc.objects().len()).collect::<Vec<_>>(), [3, 2, 1]);
    assert!(data_dir().join("recovery-0-5.broken").exists(), "broken copies are kept for people");
    ui.get_by(|n| n.role() == Role::RadioButton && n.label().is_some_and(|l| l.contains("2 nesne"))).click();
    ui.run();
    click(&mut ui, "Geri getir");
    assert_eq!(shared.lock().doc().objects().len(), 2);
    Recovery::discard().unwrap();
    assert!(copies().is_empty());
}

#[test]
fn checks_and_repairs_the_selected_model() {
    let mut ui = start(eframe::egui::vec2(1360.0, 840.0), Lang::Tr, true);
    fold_cards(&mut ui);
    let mut mesh = Shape::all().remove(1).build();
    let clean = check(&mesh);
    assert!(clean.is_clean());
    mesh.faces[4].verts.reverse();
    mesh.faces[5].verts.reverse();
    mesh.faces.remove(1);
    add(&mut ui, "Fıçı", Shape::Mesh(mesh.into()));
    ui.get_by_label_contains("3 sorun");
    ui.get_by_label("1 delik, 2 ters yüzey");
    reach(&mut ui, "Göster");
    shot(&mut ui, "phase1_check_problems");
    reach(&mut ui, "Düzelt");
    ui.get_by_label(&format!("Sorun yok, {} üçgen, kapalı model", clean.triangles));
    shot(&mut ui, "phase1_check_clean");
    let shared = ui.state().shared.clone();
    assert!(shared.lock().undo(), "a repair is one undo step");
    ui.run();
    ui.get_by_label_contains("3 sorun");
}

#[test]
fn old_bevels_can_be_upgraded() {
    let mut ui = start(eframe::egui::vec2(1360.0, 840.0), Lang::Tr, true);
    let shared = ui.state().shared.clone();
    fold_cards(&mut ui);
    let old = Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/tests/data/v1/bevels.polyonga");
    for (index, name) in [(0, "box"), (2, "curve")] {
        files::open(&mut ui.state_mut().editor, &shared, &old).unwrap();
        let id = shared.lock().doc().objects()[index].id;
        {
            let mut session = shared.lock();
            let others: Vec<_> = session.doc().objects().iter().map(|o| o.id).filter(|o| *o != id).collect();
            session.edit(|doc| doc.delete(&others)).unwrap();
            session.selection = vec![id];
            ui.state_mut().editor.frame(&session);
        }
        ui.run();
        shot(&mut ui, &format!("phase1_bevel_{name}_before"));
        reach(&mut ui, "Yeni yöntemi kullan");
        assert!(ui.query_by_label("Yeni yöntemi kullan").is_none());
        shared
            .lock()
            .edit(|doc| {
                let modifier = &mut doc.get_mut(id)?.modifiers[0];
                let ObjectModifier::Geometry(Modifier::Bevel { rounds, classic, .. }) = modifier else { panic!() };
                assert!(!*classic);
                *rounds = 5;
                Ok(())
            })
            .unwrap();
        ui.run();
        ui.get_by_label_contains("Sorun yok");
        shot(&mut ui, &format!("phase1_bevel_{name}_after"));
    }
}

#[test]
fn locked_files_of_an_update_go_away_later() {
    let dir = data_dir().join("old-update");
    std::fs::create_dir_all(&dir).unwrap();
    let setup = dir.join("setup.exe");
    std::fs::write(&setup, "installer").unwrap();
    // Opened without sharing, like a program that runs.
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut options, 0);
    let lock = options.open(&setup).unwrap();
    if cfg!(windows) {
        assert_eq!(remove_later(vec![dir.clone()], &[]).len(), 1, "it is locked now");
    }
    let release = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        drop(lock);
    });
    let left = remove_later(vec![dir.clone(), data_dir().join("missing")], &[Duration::from_millis(100); 50]);
    release.join().unwrap();
    assert!(left.is_empty(), "{left:?}");
    assert!(!dir.exists());
}
