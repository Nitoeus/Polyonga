use super::{ToolOutput, Toolbox};
use polyonga_core::{Document, ObjectId, project};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewProject {
    #[serde(default)]
    discard_changes: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenProject {
    path: PathBuf,
    #[serde(default)]
    discard_changes: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveProject {
    path: Option<PathBuf>,
    #[serde(default)]
    overwrite: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportModel {
    path: PathBuf,
    ids: Option<Vec<ObjectId>>,
    #[serde(default)]
    overwrite: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportModel {
    path: PathBuf,
}

fn check_target(path: &Path, overwrite: bool) -> Result<(), String> {
    if !path.is_absolute() {
        return Err("use an absolute path".into());
    }
    if path.exists() && !overwrite {
        return Err(format!("{} already exists; ask the user before setting overwrite", path.display()));
    }
    Ok(())
}

impl Toolbox {
    fn check_discard(&self, discard: bool) -> Result<(), String> {
        if self.session.lock().is_dirty() && !discard {
            return Err(
                "the open project has unsaved changes; save it or ask the user before setting discard_changes".into()
            );
        }
        Ok(())
    }

    pub(super) fn new_project(&mut self, args: NewProject) -> Result<ToolOutput, String> {
        self.check_discard(args.discard_changes)?;
        self.session.lock().open(Document::default(), None);
        Ok(ToolOutput::text("started an empty project"))
    }

    pub(super) fn open_project(&mut self, args: OpenProject) -> Result<ToolOutput, String> {
        self.check_discard(args.discard_changes)?;
        let doc = project::load(&args.path)?;
        self.session.lock().open(doc, Some(args.path));
        self.get_scene()
    }

    pub(super) fn save_project(&mut self, args: SaveProject) -> Result<ToolOutput, String> {
        let mut session = self.session.lock();
        let path = match args.path {
            Some(path) => {
                if path.extension().is_none_or(|e| e != project::EXTENSION) {
                    return Err(format!("the file name must end in .{}", project::EXTENSION));
                }
                if session.path.as_ref() != Some(&path) {
                    check_target(&path, args.overwrite)?;
                }
                path
            }
            None => session.path.clone().ok_or("the project was never saved; give a path")?,
        };
        project::save(session.doc(), &path)?;
        session.path = Some(path.clone());
        session.mark_saved();
        Ok(ToolOutput::text(format!("saved to {}", path.display())))
    }

    pub(super) fn export_model(&mut self, args: ExportModel) -> Result<ToolOutput, String> {
        check_target(&args.path, args.overwrite)?;
        let doc = self.session.lock().doc().clone();
        polyonga_export::export(&doc, args.ids.as_deref(), &args.path)?;
        Ok(ToolOutput::text(format!("exported to {}", args.path.display())))
    }

    pub(super) fn import_model(&mut self, args: ImportModel) -> Result<ToolOutput, String> {
        let model = polyonga_export::import(&args.path)?;
        let ids = self.edit(|doc| doc.merge(&model))?;
        self.session.lock().selection.clone_from(&ids);
        self.report(&ids)
    }
}
