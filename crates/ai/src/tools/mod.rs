mod catalog;
mod describe;
mod edit;
mod files;
mod preview;
mod schema;

pub use schema::{ToolDef, definitions};

use crate::SharedSession;
use polyonga_core::{Document, Evaluator, project};
use polyonga_render::Renderer;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// What a tool returns to the model.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToolOutput {
    pub text: String,
    pub png: Option<Vec<u8>>,
}

impl ToolOutput {
    fn text(text: impl Into<String>) -> Self {
        Self { text: text.into(), png: None }
    }

    fn json(value: &Value) -> Self {
        Self::text(value.to_string())
    }
}

type RendererFactory = Box<dyn Fn() -> Result<Renderer, String> + Send>;

/// Runs tool calls against a session. Each AI connection has its own toolbox.
pub struct Toolbox {
    session: SharedSession,
    evaluator: Evaluator,
    create_renderer: RendererFactory,
    renderer: Option<Renderer>,
}

impl Toolbox {
    /// The renderer is only created when the first preview is requested.
    pub fn new(
        session: SharedSession,
        create_renderer: impl Fn() -> Result<Renderer, String> + Send + 'static,
    ) -> Self {
        Self { session, evaluator: Evaluator::default(), create_renderer: Box::new(create_renderer), renderer: None }
    }

    pub fn call(&mut self, name: &str, args: Value) -> Result<ToolOutput, String> {
        match name {
            "get_catalog" => catalog::get_catalog(&self.session.lock().doc().palette),
            "get_scene" => self.get_scene(),
            "get_object" => self.get_object(parse(args)?),
            "add_objects" => self.add_objects(parse(args)?),
            "add_part" => self.add_part(parse(args)?),
            "update_objects" => self.update_objects(parse(args)?),
            "delete_objects" => self.delete_objects(parse(args)?),
            "duplicate_objects" => self.duplicate_objects(parse(args)?),
            "boolean" => self.boolean(parse(args)?),
            "group_objects" => self.group_objects(parse(args)?),
            "ungroup" => self.ungroup(parse(args)?),
            "edit_mesh" => self.edit_mesh(parse(args)?),
            "set_palette" => self.set_palette(parse(args)?),
            "undo" => self.undo(),
            "render_preview" => self.render_preview(parse(args)?),
            "new_project" => self.new_project(parse(args)?),
            "open_project" => self.open_project(parse(args)?),
            "save_project" => self.save_project(parse(args)?),
            "export_model" => self.export_model(parse(args)?),
            "import_model" => self.import_model(parse(args)?),
            _ => Err(format!("unknown tool '{name}'")),
        }
    }

    /// Runs an edit as its own undo step, even while the user drags something.
    fn edit<T>(&self, f: impl FnOnce(&mut Document) -> Result<T, String>) -> Result<T, String> {
        let mut session = self.session.lock();
        session.set_gesture(false);
        session.edit(f)
    }
}

fn parse<T: DeserializeOwned>(args: Value) -> Result<T, String> {
    let args = if args.is_null() { Value::Object(Default::default()) } else { args };
    project::check_numbers(&args)?;
    serde_json::from_value(args).map_err(|e| format!("invalid arguments: {e}"))
}
