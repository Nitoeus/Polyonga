//! State of the editor apart from the project itself.

use crate::actions::Action;
use crate::alone::Hidden;
use crate::along::AlongTool;
use crate::animating::Animating;
use crate::baking::Baking;
use crate::check::MeshCheck;
use crate::dialogs::Dialog;
use crate::draw2d::Draw2d;
use crate::files::FileTask;
use crate::i18n::I18n;
use crate::mesh_edit::MeshEdit;
use crate::morphing::Morphing;
use crate::opening::HoleTool;
use crate::painting::Painting;
use crate::placing::Placing;
use crate::repeat::Repeat;
use crate::rigging::Rigging;
use crate::scatter::ScatterTool;
use crate::scene::{SceneState, Selected};
use crate::sculpt::Sculpt;
use crate::settings::Settings;
use crate::theme::Theme;
use crate::toasts::Toasts;
use crate::tour::Tour;
use crate::uv_view::UvPage;
use crate::viewport::Typing;
use crate::weighting::Weighting;
use crate::workspace::{Resting, Workspace};
use glam::Vec3;
use polyonga_core::library::Library;
use polyonga_core::palette::Rgb;
use polyonga_core::{Evaluated, Evaluator, Instance, Look, Object, ObjectId, Session, Side};
use polyonga_render::Camera;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    Select,
    #[default]
    Move,
    Rotate,
    Scale,
    Paint,
    /// Reads a color of the model.
    Pick,
    /// Chooses the object that is painted with a brush.
    Canvas,
    Measure,
}

/// Colors that are offered again.
const MAX_USED_COLORS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeftTab {
    Add,
    Scene,
    Chat,
    Colors,
    Bones,
    Clips,
}

impl LeftTab {
    /// Key of the title.
    pub fn title(self) -> &'static str {
        match self {
            Self::Add => "parts.title",
            Self::Scene => "tab.scene",
            Self::Chat => "chat.title",
            Self::Colors => "tab.colors",
            Self::Bones => "tab.bones",
            Self::Clips => "tab.clips",
        }
    }
}

pub struct Editor {
    pub settings: Settings,
    pub library: Library,
    pub evaluator: Evaluator,
    pub check: MeshCheck,
    pub camera: Camera,
    /// Width divided by height of the 3D view.
    pub aspect: f32,
    pub tool: Tool,
    pub mesh_edit: Option<MeshEdit>,
    pub sculpt: Option<Sculpt>,
    pub painting: Option<Painting>,
    pub baking: Option<Baking>,
    pub rigging: Rigging,
    pub weighting: Weighting,
    pub animating: Animating,
    pub placing: Option<Placing>,
    /// Opens doors and windows.
    pub hole: Option<HoleTool>,
    /// Spreads copies over a surface.
    pub scatter: Option<ScatterTool>,
    /// Puts copies along a line.
    pub along: Option<AlongTool>,
    /// Changes one shape key of an object.
    pub morphing: Morphing,
    /// Copies that can be repeated.
    pub repeat: Repeat,
    /// Colors and edges that were copied for other shapes.
    pub look: Option<Look>,
    /// Number of the project that the modes belong to.
    pub(crate) project: u64,
    /// Set while only a part of the model is shown.
    pub alone: Option<Hidden>,
    /// The newest object, to notice others.
    pub(crate) last_object: Option<ObjectId>,
    /// Side whose picture is shown in the settings.
    pub reference: Side,
    pub draw2d: Option<Draw2d>,
    pub uv: UvPage,
    pub dialog: Option<Dialog>,
    /// Names of the AI programs that can use Polyonga.
    pub connected: Vec<&'static str>,
    /// Palette color used by the paint tool and for new shapes.
    pub swatch: u16,
    /// Colors that were painted with brushes, the last one first.
    pub used_colors: Vec<Rgb>,
    pub left_tab: LeftTab,
    pub workspace: Workspace,
    /// What every workspace shows when it is opened again.
    pub(crate) resting: [Resting; 4],
    /// Kit whose parts are shown, or `panels::SHAPES`.
    pub kit: String,
    pub search: String,
    pub toasts: Toasts,
    pub tour: Option<Tour>,
    /// Objects on their way to the clipboard.
    pub copied: Option<String>,
    /// Text on the clipboard, for the menu.
    pub clipboard: String,
    /// Number that is typed while something is dragged.
    pub typing: Typing,
    /// Escape only ended the typing in a field in this frame.
    pub(crate) left_field: bool,
    /// Clicked places of the measure tool.
    pub measured: Vec<Vec3>,
    /// Commands collected while drawing the interface; run at the end of the frame.
    pub actions: Vec<Action>,
    /// File tasks, which run after the project lock is released.
    pub files: Vec<FileTask>,
    /// Set when the program should close; true runs the downloaded update.
    pub exit: Option<bool>,
    pub restart_requested: bool,
    /// Set after library parts changed.
    pub stale_thumbnails: bool,
    /// Edited mesh without what its modifiers make of it.
    pub(crate) cage: Option<(Arc<Object>, Arc<Evaluated>)>,
    pub(crate) scene: Vec<Instance>,
    pub(crate) scene_state: Option<SceneState>,
    pub(crate) scene_count: u64,
    pub(crate) selected: Option<Selected>,
    /// Objects whose paint was moved to other faces.
    pub(crate) carried: Vec<ObjectId>,
    pub(crate) size: Option<(u64, ObjectId, Vec3)>,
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
            check: MeshCheck::default(),
            camera: Camera::default(),
            aspect: 1.5,
            tool: Tool::default(),
            mesh_edit: None,
            sculpt: None,
            painting: None,
            baking: None,
            rigging: Rigging::default(),
            weighting: Weighting::default(),
            animating: Animating::default(),
            placing: None,
            hole: None,
            scatter: None,
            along: None,
            morphing: Morphing::default(),
            repeat: Repeat::default(),
            look: None,
            project: 0,
            alone: None,
            last_object: None,
            reference: Side::Front,
            draw2d: None,
            uv: UvPage::default(),
            dialog: None,
            connected: Vec::new(),
            swatch: 0,
            used_colors: Vec::new(),
            left_tab: LeftTab::Add,
            workspace: Workspace::default(),
            resting: Resting::ALL,
            search: String::new(),
            toasts,
            tour: None,
            copied: None,
            clipboard: String::new(),
            typing: Typing::default(),
            left_field: false,
            measured: Vec::new(),
            actions: Vec::new(),
            files: Vec::new(),
            exit: None,
            restart_requested: false,
            stale_thumbnails: false,
            cage: None,
            scene: Vec::new(),
            scene_state: None,
            scene_count: 0,
            selected: None,
            carried: Vec::new(),
            size: None,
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

    /// Puts a color in front of the ones that were painted with.
    pub fn note_used(&mut self, color: Rgb) {
        if self.used_colors.first() != Some(&color) {
            self.used_colors.retain(|c| *c != color);
            self.used_colors.insert(0, color);
            self.used_colors.truncate(MAX_USED_COLORS);
        }
    }

    /// Leaves the modes of a project that was opened before.
    pub fn enter_project(&mut self, session: &Session) {
        self.project = session.project();
        self.repeat = Repeat::default();
        self.morphing = Morphing::default();
        self.reset_modes();
    }

    /// Leaves modes that only make sense for the previous project.
    pub fn reset_modes(&mut self) {
        self.mesh_edit = None;
        self.sculpt = None;
        self.painting = None;
        self.baking = None;
        self.placing = None;
        self.hole = None;
        self.scatter = None;
        self.along = None;
        self.alone = None;
        self.draw2d = None;
        self.measured.clear();
        self.rigging.leave_bone();
        (self.rigging.pose, self.rigging.pose_name) = (None, String::new());
        self.weighting = Weighting::default();
        let (is_auto, shows_ghosts) = (self.animating.is_auto, self.animating.shows_ghosts);
        self.animating = Animating::default();
        (self.animating.is_auto, self.animating.shows_ghosts) = (is_auto, shows_ghosts);
        self.scene_state = None;
        self.size = None;
    }

    /// Closes the edit modes when their object is gone or no longer a plain mesh.
    pub fn sync_modes(&mut self, session: &Session) {
        // An AI can open another project at any time.
        if self.project != session.project() {
            self.enter_project(session);
        }
        self.sync_alone(session.doc());
        self.sync_bone(session);
        self.sync_weights(session);
        self.sync_hole();
        self.sync_scatter(session);
        self.sync_along(session);
        self.repeat.sync(session);
        self.sculpt.take_if(|sculpt| !sculpt.sync(session, &mut self.evaluator));
        self.painting.take_if(|painting| !painting.sync(session, &mut self.evaluator));
        if let Some(edit) = &mut self.mesh_edit {
            match edit.mesh(session.doc()) {
                Some(mesh) => {
                    edit.clamp(mesh);
                    edit.end_stale(session);
                }
                None => self.mesh_edit = None,
            }
        }
    }
}
