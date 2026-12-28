//! State of the editor apart from the project itself.

use crate::actions::Action;
use crate::dialogs::Dialog;
use crate::draw2d::Draw2d;
use crate::files::FileTask;
use crate::i18n::I18n;
use crate::mesh_edit::MeshEdit;
use crate::placing::Placing;
use crate::settings::Settings;
use crate::theme::Theme;
use crate::toasts::Toasts;
use polyonga_core::geometry::Bounds;
use polyonga_core::library::Library;
use polyonga_core::{Evaluator, Instance, ObjectId, Session};
use polyonga_render::Camera;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    Select,
    #[default]
    Move,
    Rotate,
    Scale,
    Paint,
}

impl Tool {
    pub const ALL: [Self; 5] = [Self::Select, Self::Move, Self::Rotate, Self::Scale, Self::Paint];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeftTab {
    Parts,
    Shapes,
    Scene,
    Chat,
}

impl LeftTab {
    /// Key of the title.
    pub fn title(self) -> &'static str {
        match self {
            Self::Parts => "tab.parts",
            Self::Shapes => "tab.shapes",
            Self::Scene => "tab.scene",
            Self::Chat => "chat.title",
        }
    }
}

pub struct Editor {
    pub settings: Settings,
    pub library: Library,
    pub evaluator: Evaluator,
    pub camera: Camera,
    /// Width divided by height of the 3D view.
    pub aspect: f32,
    pub tool: Tool,
    pub mesh_edit: Option<MeshEdit>,
    pub placing: Option<Placing>,
    pub draw2d: Option<Draw2d>,
    pub dialog: Option<Dialog>,
    /// Names of the AI programs that can use Polyonga.
    pub connected: Vec<&'static str>,
    /// Palette color used by the paint tool and for new shapes.
    pub swatch: u16,
    pub left_tab: LeftTab,
    pub kit: String,
    pub search: String,
    pub toasts: Toasts,
    /// Objects on their way to the clipboard.
    pub copied: Option<String>,
    /// Text on the clipboard, for the menu.
    pub clipboard: String,
    /// Commands collected while drawing the interface; run at the end of the frame.
    pub actions: Vec<Action>,
    /// File tasks, which run after the project lock is released.
    pub files: Vec<FileTask>,
    /// Set when the program should close; true runs the downloaded update.
    pub exit: Option<bool>,
    pub restart_requested: bool,
    /// Set after library parts changed.
    pub stale_thumbnails: bool,
    scene: Vec<Instance>,
    scene_revision: Option<u64>,
}

impl Editor {
    pub fn new(settings: Settings) -> Self {
        let library = Library::load();
        let mut toasts = Toasts::default();
        library.warnings.iter().for_each(|w| toasts.error(w));
        Self {
            settings,
            kit: library.kits.first().map(|k| k.id.clone()).unwrap_or_default(),
            library,
            evaluator: Evaluator::default(),
            camera: Camera::default(),
            aspect: 1.5,
            tool: Tool::default(),
            mesh_edit: None,
            placing: None,
            draw2d: None,
            dialog: None,
            connected: Vec::new(),
            swatch: 0,
            left_tab: LeftTab::Parts,
            search: String::new(),
            toasts,
            copied: None,
            clipboard: String::new(),
            actions: Vec::new(),
            files: Vec::new(),
            exit: None,
            restart_requested: false,
            stale_thumbnails: false,
            scene: Vec::new(),
            scene_revision: None,
        }
    }

    pub fn i18n(&self) -> I18n {
        I18n(self.settings.lang)
    }

    pub fn theme(&self) -> Theme {
        Theme::of(self.settings.dark)
    }

    pub fn act(&mut self, action: Action) {
        self.actions.push(action);
    }

    /// Shows an error message unless the result is fine.
    pub fn report<T>(&mut self, result: Result<T, String>) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(e) => {
                let text = self.i18n().error(&e);
                self.toasts.error(text);
                None
            }
        }
    }

    /// Visible shapes, evaluated again only after the project changed.
    pub fn scene(&mut self, session: &Session) -> &[Instance] {
        if self.scene_revision != Some(session.revision()) {
            self.scene = self.evaluator.scene(session.doc());
            self.scene_revision = Some(session.revision());
        }
        &self.scene
    }

    pub fn instance(&mut self, session: &Session, id: ObjectId) -> Option<Instance> {
        self.scene(session).iter().find(|i| i.id == id).cloned()
    }

    /// Instances of the selected objects and everything below them. Boolean operands
    /// only count when they are selected themselves.
    pub fn selected_instances(&mut self, session: &Session) -> Vec<Instance> {
        let ids: Vec<_> = session.selection.iter().flat_map(|&id| session.doc().subtree(id)).collect();
        let selection = &session.selection;
        let wanted = |i: &&Instance| ids.contains(&i.id) && (!i.is_operand || selection.contains(&i.id));
        self.scene(session).iter().filter(wanted).cloned().collect()
    }

    pub fn selection_bounds(&mut self, session: &Session) -> Bounds {
        self.selected_instances(session).iter().fold(Bounds::EMPTY, |b, i| b.union(i.bounds()))
    }

    pub fn model_bounds(&mut self, session: &Session) -> Bounds {
        self.scene(session).iter().filter(|i| !i.is_operand).fold(Bounds::EMPTY, |b, i| b.union(i.bounds()))
    }

    /// Moves the camera so that the selection, or else the whole model, fills the view.
    pub fn frame(&mut self, session: &Session) {
        let mut bounds = self.selection_bounds(session);
        if bounds.is_empty() {
            bounds = self.model_bounds(session);
        }
        if bounds.is_empty() {
            self.camera = Camera { projection: self.camera.projection, ..Camera::default() };
        } else {
            self.camera.frame(bounds, self.aspect);
        }
    }

    /// Selected color, corrected when another palette has fewer colors.
    pub fn active_swatch(&self, session: &Session) -> u16 {
        self.swatch.min(session.doc().palette.swatches.len().saturating_sub(1) as u16)
    }

    /// Leaves modes that only make sense for the previous project.
    pub fn reset_modes(&mut self) {
        self.mesh_edit = None;
        self.placing = None;
        self.draw2d = None;
        self.scene_revision = None;
    }

    /// Closes the edit mode when its object is gone or no longer a plain mesh.
    pub fn sync_mesh_edit(&mut self, session: &Session) {
        if let Some(edit) = &mut self.mesh_edit {
            match edit.mesh(session.doc()) {
                Some(mesh) => edit.clamp(mesh),
                None => self.mesh_edit = None,
            }
        }
    }
}
