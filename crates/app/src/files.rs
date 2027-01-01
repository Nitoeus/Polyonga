//! Opening, saving and exporting. File dialogs block, so these tasks run while the
//! project is not locked and AI tools can keep working.

use crate::actions::put_picture;
use crate::dialogs::{Dialog, Next};
use crate::editor::{Editor, LeftTab, Tool};
use crate::panels::name;
use crate::recovery::Recovery;
use crate::reference::seen_side;
use crate::workspace::Workspace;
use polyonga_ai::SharedSession;
use polyonga_core::geometry::Shape;
use polyonga_core::image::Image;
use polyonga_core::paths::write_atomic;
use polyonga_core::{ObjectId, Session, Side, project};
use polyonga_export::{Format, Imported, Options, Package};
use rfd::FileDialog;
use std::path::{Path, PathBuf};

pub enum FileTask {
    /// Asks for a file.
    Open,
    OpenPath(PathBuf),
    /// Continues with something else after saving.
    Save(Option<Next>),
    SaveAs(Option<Next>),
    /// OBJ or STL. GLB and FBX files are prepared in their own window.
    Export(Format, Option<Vec<ObjectId>>),
    SaveModel(Format, Box<Package>),
    SavePicture(Vec<u8>),
    /// Without a path the user is asked for a file.
    ImportKit(Option<PathBuf>),
    ImportModel(Option<PathBuf>),
    /// Picture for the selected shapes.
    Texture(Option<PathBuf>),
    /// Font for a written text.
    Font(ObjectId),
    /// Picture to model after.
    Reference(Side, Option<PathBuf>),
}

/// Endings of pictures that can be opened.
const PICTURES: [&str; 3] = ["png", "jpg", "jpeg"];

pub fn run(ed: &mut Editor, shared: &SharedSession, task: FileTask) {
    let result = perform(ed, shared, task);
    ed.report(result);
}

fn open_dialog(name: &str) -> FileDialog {
    FileDialog::new().add_filter(name, &[project::EXTENSION, project::OLD_EXTENSION])
}

fn perform(ed: &mut Editor, shared: &SharedSession, task: FileTask) -> Result<(), String> {
    let i18n = ed.i18n();
    let project_files = |d: FileDialog| d.add_filter(i18n.t("file.project"), &[project::EXTENSION]);
    match task {
        FileTask::Open => match open_dialog(i18n.t("file.project")).pick_file() {
            Some(path) => open(ed, shared, &path),
            None => Ok(()),
        },
        FileTask::OpenPath(path) => open(ed, shared, &path),
        FileTask::Save(next) => {
            let known = shared.lock().path.clone();
            match known {
                Some(path) => save(ed, shared, &path, next),
                None => perform(ed, shared, FileTask::SaveAs(next)),
            }
        }
        FileTask::SaveAs(next) => {
            let name = format!("{}.{}", base_name(ed, shared), project::EXTENSION);
            match project_files(FileDialog::new()).set_file_name(name).save_file() {
                Some(path) => save(ed, shared, &with_extension(path, project::EXTENSION), next),
                None => Ok(()),
            }
        }
        FileTask::Export(format, ids) => {
            let Some(path) = ask_export(ed, shared, format) else { return Ok(()) };
            let doc = shared.lock().doc().clone();
            polyonga_export::export(&doc, ids.as_deref(), &path, Options::default())?;
            done(ed, "file.exported", &path);
            Ok(())
        }
        FileTask::SaveModel(format, package) => match ask_export(ed, shared, format) {
            Some(path) => save_model(ed, &package, &path),
            None => Ok(()),
        },
        FileTask::SavePicture(png) => {
            let name = format!("{}.png", base_name(ed, shared));
            let dialog = FileDialog::new().add_filter("PNG", &["png"]).set_file_name(name);
            let Some(path) = dialog.save_file() else { return Ok(()) };
            let path = with_extension(path, "png");
            write_atomic(&path, &png)?;
            done(ed, "file.exported", &path);
            Ok(())
        }
        FileTask::ImportKit(path) => {
            let ask = || FileDialog::new().add_filter(i18n.t("file.kit"), &["json"]).pick_file();
            let Some(path) = path.or_else(ask) else { return Ok(()) };
            ed.kit = ed.library.import(&path)?;
            ed.enter(Workspace::Model);
            ed.left_tab = LeftTab::Add;
            done(ed, "file.imported", &path);
            Ok(())
        }
        FileTask::ImportModel(path) => {
            let kinds = [&polyonga_export::MODELS[..], &[project::EXTENSION, project::OLD_EXTENSION]].concat();
            let ask = || FileDialog::new().add_filter(i18n.t("file.model"), &kinds).pick_file();
            let Some(path) = path.or_else(ask) else { return Ok(()) };
            import_model(ed, shared, &path)
        }
        FileTask::Texture(path) => {
            let Some((path, name, image)) = load_picture(path)? else { return Ok(()) };
            put_picture(ed, &mut shared.lock(), &name, image)?;
            done(ed, "file.imported", &path);
            Ok(())
        }
        FileTask::Font(id) => {
            let dialog = FileDialog::new().add_filter("TTF, OTF, TTC", &["ttf", "otf", "ttc"]);
            let Some(path) = dialog.pick_file() else { return Ok(()) };
            shared.lock().edit(|doc| {
                if let Some(Shape::Text(text)) = &mut doc.get_mut(id)?.shape {
                    text.font = path.to_string_lossy().into_owned();
                }
                Ok(())
            })
        }
        FileTask::Reference(side, path) => {
            let Some((_, name, image)) = load_picture(path)? else { return Ok(()) };
            crate::reference::put(ed, &mut shared.lock(), side, &name, image)
        }
    }
}

/// Reads a picture with its name. Without a path the user is asked for a file.
fn load_picture(path: Option<PathBuf>) -> Result<Option<(PathBuf, String, Image)>, String> {
    let ask = || FileDialog::new().add_filter("PNG, JPEG", &PICTURES).pick_file();
    let Some(path) = path.or_else(ask) else { return Ok(None) };
    let image = Image::load(&path)?;
    let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    Ok(Some((path, name, image)))
}

fn base_name(ed: &Editor, shared: &SharedSession) -> String {
    name(ed, &shared.lock())
}

/// Asks where a model should be written.
fn ask_export(ed: &Editor, shared: &SharedSession, format: Format) -> Option<PathBuf> {
    let extension = format.extension();
    let name = format!("{}.{extension}", base_name(ed, shared));
    let dialog = FileDialog::new().add_filter(extension.to_uppercase(), &[extension]).set_file_name(name);
    Some(with_extension(dialog.save_file()?, extension))
}

fn with_extension(path: PathBuf, extension: &str) -> PathBuf {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case(extension)) {
        return path;
    }
    let mut name = path.into_os_string();
    name.push(".");
    name.push(extension);
    name.into()
}

fn done(ed: &mut Editor, key: &str, path: &Path) {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let text = format!("{} {name}", ed.i18n().t(key));
    ed.toasts.info(text);
}

/// Writes the files of a model.
pub fn save_model(ed: &mut Editor, package: &Package, path: &Path) -> Result<(), String> {
    // The system only asked about the first file.
    let paths = Package::paths(path, package.options());
    if let Some(taken) = paths[1..].iter().find(|p| p.exists() && !path.exists()) {
        let name = taken.file_name().unwrap_or_default().to_string_lossy();
        return Err(format!("another file is in the way: {name}"));
    }
    package.write(path)?;
    done(ed, "file.exported", path);
    Ok(())
}

/// Adds the objects of a model or of another project to the open one.
pub fn import_model(ed: &mut Editor, shared: &SharedSession, path: &Path) -> Result<(), String> {
    let Imported { doc: model, notes } = polyonga_export::import(path)?;
    let mut session = shared.lock();
    session.selection = session.edit(|doc| doc.merge(&model))?;
    ed.reset_modes();
    ed.set_tool(Tool::Move);
    ed.frame(&session);
    done(ed, "file.imported", path);
    if !notes.is_empty() {
        let i18n = ed.i18n();
        let notes: Vec<_> = notes.into_iter().map(|note| i18n.error(note)).collect();
        ed.toasts.info(notes.join("\n"));
    }
    Ok(())
}

/// Chooses what to do with a file by its kind, for files that were dropped on the window
/// or given at the start.
pub fn receive(ed: &mut Editor, session: &mut Session, path: PathBuf) {
    let extension = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match extension.as_str() {
        project::EXTENSION | project::OLD_EXTENSION => ed.leave(session, Next::Open(Some(path))),
        "json" => ed.files.push(FileTask::ImportKit(Some(path))),
        kind if polyonga_export::MODELS.contains(&kind) => ed.files.push(FileTask::ImportModel(Some(path))),
        // Without a shape to put it on, it is a picture to model after.
        kind if PICTURES.contains(&kind) => {
            let is_reference = session.selection.is_empty() && ed.workspace == Workspace::Model;
            let side = seen_side(&ed.camera).unwrap_or_default();
            let task = if is_reference { FileTask::Reference(side, Some(path)) } else { FileTask::Texture(Some(path)) };
            ed.files.push(task);
        }
        _ => {
            ed.report::<()>(Err(
                "Polyonga opens projects, part kits, .glb, .fbx and .obj models and .png and .jpg pictures".into(),
            ));
        }
    }
}

pub fn open(ed: &mut Editor, shared: &SharedSession, path: &Path) -> Result<(), String> {
    let doc = project::load(path).inspect_err(|_| {
        if !path.exists() {
            ed.settings.recent.retain(|p| p != path);
        }
    })?;
    ed.settings.remember(path);
    let mut session = shared.lock();
    session.open(doc, Some(path.to_owned()));
    // A file given at the start does not decide about work that is still offered.
    if !matches!(ed.dialog, Some(Dialog::Recover(_))) {
        ed.report(Recovery::discard());
    }
    ed.enter_project(&session);
    ed.frame(&session);
    Ok(())
}

pub fn save(ed: &mut Editor, shared: &SharedSession, path: &Path, next: Option<Next>) -> Result<(), String> {
    let mut session = shared.lock();
    project::save(session.doc(), path)?;
    session.path = Some(path.to_owned());
    session.mark_saved();
    ed.settings.remember(path);
    ed.report(Recovery::discard());
    done(ed, "file.saved", path);
    if let Some(next) = next {
        ed.go(&mut session, next);
    }
    Ok(())
}
