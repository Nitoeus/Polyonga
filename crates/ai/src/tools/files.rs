use super::{ToolOutput, Toolbox};
use polyonga_core::library::Library;
use polyonga_core::{Document, Example, Lang, ObjectId, project};
use polyonga_export::{Collision, Engine, Format, Options, Package, Pivot, Summary};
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
    path: Option<PathBuf>,
    /// Name of an example project.
    example: Option<String>,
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
    engine: Engine,
    /// Skeleton and clips instead of the current pose.
    skeleton: Option<bool>,
    merge: Option<bool>,
    pivot: Option<Pivot>,
    scale: Option<f32>,
    levels: Option<u32>,
    collision: Option<Collision>,
    collision_parts: Option<bool>,
    #[serde(default)]
    overwrite: bool,
}

impl ExportModel {
    /// What was not chosen is as usual for the engine.
    fn options(&self) -> Options {
        let usual = Options::preset(self.engine);
        Options {
            engine: self.engine,
            skeleton: self.skeleton.unwrap_or(usual.skeleton),
            merge: self.merge.unwrap_or(usual.merge),
            pivot: self.pivot.unwrap_or(usual.pivot),
            scale: self.scale.unwrap_or(usual.scale),
            levels: self.levels.unwrap_or(usual.levels),
            collision: self.collision.unwrap_or(usual.collision),
            collision_parts: self.collision_parts.unwrap_or(usual.collision_parts),
        }
        .check()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportModel {
    path: PathBuf,
}

pub(super) fn check_target(path: &Path, overwrite: bool) -> Result<(), String> {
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
        let doc = match (&args.path, &args.example) {
            (Some(path), None) => project::load(path)?,
            (None, Some(example)) => Example::find(example)?.build(&Library::load(), Lang::En)?,
            _ => return Err("open either a path or an example".into()),
        };
        self.session.lock().open(doc, args.path);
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
        let options = args.options();
        let paths = match Format::from_path(&args.path) {
            Some(format) if format.is_complete() => Package::paths(&args.path, options),
            _ => vec![args.path.clone()],
        };
        paths.iter().try_for_each(|path| check_target(path, args.overwrite))?;
        let doc = self.session.lock().doc().clone();
        let Summary { triangles, bones, clips, levels, bodies } =
            polyonga_export::export(&doc, args.ids.as_deref(), &args.path, options)?;
        let mut text = format!("exported {triangles} triangles");
        if bones > 0 {
            text += &format!(", {bones} bones and {clips} clips");
        }
        if bodies > 0 {
            text += &format!(", {bodies} collision shapes");
        }
        text += &format!(" to {}", args.path.display());
        for (path, triangles) in paths[1..].iter().zip(levels) {
            text += &format!("; {triangles} triangles to {}", path.display());
        }
        Ok(ToolOutput::text(text))
    }

    pub(super) fn import_model(&mut self, args: ImportModel) -> Result<ToolOutput, String> {
        if args.path.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")) {
            return self.import_kit(&args.path);
        }
        let model = polyonga_export::import(&args.path)?;
        let ids = self.edit(|doc| doc.merge(&model.doc))?;
        self.session.lock().selection.clone_from(&ids);
        self.report_with(&ids, &model.notes)
    }
}
