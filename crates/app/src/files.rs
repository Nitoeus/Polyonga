//! Opening, saving and exporting. File dialogs block, so these tasks run while the
//! project is not locked and AI tools can keep working.

use crate::dialogs::Next;
use crate::editor::{Editor, LeftTab, Tool};
use crate::recovery::Recovery;
use polyonga_ai::SharedSession;
use polyonga_core::paths::write_atomic;
use polyonga_core::{ObjectId, Session, project};
use polyonga_export::Format;
use rfd::FileDialog;
use std::path::{Path, PathBuf};

pub enum FileTask {
    /// Asks for a file.
    Open,
    OpenPath(PathBuf),
    /// Continues with something else after saving.
    Save(Option<Next>),
    SaveAs(Option<Next>),
    Export(Format, Option<Vec<ObjectId>>),
    SavePicture(Vec<u8>),
    /// Without a path the user is asked for a file.
    ImportKit(Option<PathBuf>),
    ImportModel(Option<PathBuf>),
}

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
            let extension = format.extension();
            let name = format!("{}.{extension}", base_name(ed, shared));
            let dialog = FileDialog::new().add_filter(extension.to_uppercase(), &[extension]).set_file_name(name);
            let Some(path) = dialog.save_file() else { return Ok(()) };
            let path = with_extension(path, extension);
            let doc = shared.lock().doc().clone();
            polyonga_export::export(&doc, ids.as_deref(), &path)?;
            done(ed, "file.exported", &path);
            Ok(())
        }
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
            ed.left_tab = LeftTab::Parts;
            done(ed, "file.imported", &path);
            Ok(())
        }
        FileTask::ImportModel(path) => {
            let kinds = ["obj", project::EXTENSION, project::OLD_EXTENSION];
            let ask = || FileDialog::new().add_filter(i18n.t("file.model"), &kinds).pick_file();
            let Some(path) = path.or_else(ask) else { return Ok(()) };
            import_model(ed, shared, &path)
        }
    }
}

fn base_name(ed: &Editor, shared: &SharedSession) -> String {
    let path = shared.lock().path.clone();
    let stem = path.as_deref().and_then(Path::file_stem).map(|s| s.to_string_lossy().into_owned());
    stem.unwrap_or_else(|| ed.i18n().t("file.untitled").into())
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

/// Adds the objects of a model or of another project to the open one.
pub fn import_model(ed: &mut Editor, shared: &SharedSession, path: &Path) -> Result<(), String> {
    let model = polyonga_export::import(path)?;
    let mut session = shared.lock();
    session.selection = session.edit(|doc| doc.merge(&model))?;
    ed.reset_modes();
    ed.tool = Tool::Move;
    ed.frame(&session);
    done(ed, "file.imported", path);
    Ok(())
}

/// Chooses what to do with a file by its kind, for files that were dropped on the window
/// or given at the start.
pub fn receive(ed: &mut Editor, session: &mut Session, path: PathBuf) {
    let extension = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match extension.as_str() {
        project::EXTENSION | project::OLD_EXTENSION => ed.leave(session, Next::Open(Some(path))),
        "json" => ed.files.push(FileTask::ImportKit(Some(path))),
        "obj" => ed.files.push(FileTask::ImportModel(Some(path))),
        _ => {
            ed.report::<()>(Err("Polyonga opens projects, part kits and .obj models".into()));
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
    ed.report(Recovery::discard());
    ed.reset_modes();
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
