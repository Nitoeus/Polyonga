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
    check_targets(&[path], overwrite)
}

/// Names all files that would be replaced, so that the user knows what the question is about.
fn check_targets(paths: &[&Path], overwrite: bool) -> Result<(), String> {
    if !paths.iter().all(|path| path.is_absolute()) {
        return Err("use an absolute path".into());
    }
    let taken: Vec<_> = paths.iter().filter(|p| p.exists()).map(|p| p.display().to_string()).collect();
    if taken.is_empty() || overwrite {
        return Ok(());
    }
    let verb = if taken.len() == 1 { "exists" } else { "exist" };
    Err(format!("{} already {verb}; ask the user before setting overwrite", taken.join(", ")))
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
        let is_complete = Format::from_path(&args.path).is_some_and(Format::is_complete);
        // Files that come with others are checked together with them.
        check_target(&args.path, args.overwrite || is_complete)?;
        let doc = self.session.lock().doc().clone();
        let mut others = Vec::new();
        let summary = if is_complete {
            let package = Package::new(&doc, args.ids.as_deref(), options)?;
            let files = package.files(&args.path)?;
            check_targets(&files.iter().map(|f| &*f.path).collect::<Vec<_>>(), args.overwrite)?;
            polyonga_export::save(&files)?;
            others.extend(files.into_iter().skip(1).map(|file| file.path));
            package.summary()
        } else {
            polyonga_export::export(&doc, args.ids.as_deref(), &args.path, options)?
        };
        let Summary { triangles, bones, clips, levels, bodies } = summary;
        let mut text = format!("exported {triangles} triangles");
        if bones > 0 {
            text += &format!(", {bones} bones and {clips} clips");
        }
        if bodies > 0 {
            text += &format!(", {bodies} collision shapes");
        }
        text += &format!(" to {}", args.path.display());
        let (far, pictures) = others.split_at(levels.len());
        for (path, triangles) in far.iter().zip(levels) {
            text += &format!("; {triangles} triangles to {}", path.display());
        }
        for path in pictures {
            text += &format!("; picture to {}", path.display());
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
