mod along;
mod animate;
mod arrange;
mod bake;
mod catalog;
mod check;
mod clip_keys;
mod clips;
mod describe;
mod edit;
mod file_schema;
mod files;
mod limits;
mod mesh;
mod opening;
mod paint;
mod palette;
mod parts;
mod preview;
mod reference;
mod rig;
mod scatter;
mod schema;
mod sculpt;
mod shape_keys;
mod texture;
mod topics;
mod weights;

pub use schema::{ToolDef, definitions};

use crate::SharedSession;
use polyonga_core::{Document, Evaluator, Session, project};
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

    fn json(mut value: Value) -> Self {
        shorten(&mut value);
        Self::text(value.to_string())
    }
}

/// Writes 0.4 instead of 0.4000000059604645, which is what a 32-bit number becomes in JSON,
/// and 1 instead of 1.0.
fn shorten(value: &mut Value) {
    match value {
        Value::Number(n) if n.is_f64() => {
            let short = n.as_f64().and_then(|n| (n as f32).to_string().parse::<f64>().ok());
            match short {
                Some(whole) if whole.fract() == 0.0 && whole.abs() < 1e9 => *n = (whole as i64).into(),
                Some(short) => *n = serde_json::Number::from_f64(short).unwrap_or_else(|| n.clone()),
                None => {}
            }
        }
        Value::Array(list) => list.iter_mut().for_each(shorten),
        Value::Object(map) => map.values_mut().for_each(shorten),
        _ => {}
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
        limits::check_args(name, &args)?;
        self.run(name, args).map_err(|e| match e.starts_with(WRONG_ARGS) {
            true => format!("{e}. get_catalog with the topic {name} explains the fields"),
            false => e,
        })
    }

    fn run(&mut self, name: &str, args: Value) -> Result<ToolOutput, String> {
        match name {
            "get_catalog" => catalog::get_catalog(parse(args)?, &self.session.lock().doc().palette),
            "get_scene" => self.get_scene(),
            "get_object" => self.get_object(parse(args)?),
            "add_objects" => self.add_objects(parse(args)?),
            "add_part" => self.add_part(parse(args)?),
            "update_objects" => self.update_objects(parse(args)?),
            "delete_objects" => self.delete_objects(parse(args)?),
            "duplicate_objects" => self.duplicate_objects(parse(args)?),
            "boolean" => self.boolean(parse(args)?),
            "cut_hole" => self.cut_hole(parse(args)?),
            "arrange_objects" => self.arrange_objects(parse(args)?),
            "measure" => self.measure(parse(args)?),
            "group_objects" => self.group_objects(parse(args)?),
            "ungroup" => self.ungroup(parse(args)?),
            "edit_mesh" => self.edit_mesh(parse(args)?),
            "sculpt" => self.sculpt(parse(args)?),
            "unwrap" => self.unwrap_objects(parse(args)?),
            "set_texture" => self.set_texture(parse(args)?),
            "scatter" => self.scatter(parse(args)?),
            "set_reference" => self.set_reference(parse(args)?),
            "paint" => self.paint(parse(args)?),
            "bake" => self.bake(parse(args)?),
            "rig" => self.rig(parse(args)?),
            "paint_weights" => self.paint_weights(parse(args)?),
            "animate" => self.animate(parse(args)?),
            "check_mesh" => self.check_mesh(parse(args)?),
            "set_palette" => self.set_palette(parse(args)?),
            "undo" => self.undo(parse(args)?),
            "render_preview" => self.render_preview(parse(args)?),
            "new_project" => self.new_project(parse(args)?),
            "open_project" => self.open_project(parse(args)?),
            "save_project" => self.save_project(parse(args)?),
            "save_part" => self.save_part(parse(args)?),
            "export_model" => self.export_model(parse(args)?),
            "save_picture" => self.save_picture(parse(args)?),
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

    /// Several edits that are one undo step, and that change nothing when one of them fails.
    /// Shape keys follow after each of them, so they stay exact.
    fn edit_in_steps<T>(
        &mut self,
        f: impl FnOnce(&mut Session, &mut Evaluator) -> Result<T, String>,
    ) -> Result<T, String> {
        let evaluator = &mut self.evaluator;
        let mut session = self.session.lock();
        session.set_gesture(false);
        session.edit_in_steps(|steps| f(steps, evaluator))
    }
}

const WRONG_ARGS: &str = "invalid arguments";

fn parse<T: DeserializeOwned>(args: Value) -> Result<T, String> {
    let args = if args.is_null() { Value::Object(Default::default()) } else { args };
    project::check_numbers(&args)?;
    serde_json::from_value(args).map_err(|e| format!("{WRONG_ARGS}: {e}"))
}
