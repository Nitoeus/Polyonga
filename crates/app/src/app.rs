use crate::actions::{self, Action};
use crate::dialogs::{self, Next};
use crate::draw2d;
use crate::editor::Editor;
use crate::files;
use crate::fonts;
use crate::panels::{self, chat::ChatPanel};
use crate::picture::PictureDialog;
use crate::recovery::Recovery;
use crate::settings::Settings;
use crate::shortcuts;
use crate::system::Clipboard;
use crate::thumbnails::Thumbnails;
use crate::updater::Updater;
use crate::viewport::Viewport;
use crate::widgets::{end_names, has_typed_name};
use eframe::egui::{self, ViewportCommand};
use eframe::egui_wgpu::RenderState;
use polyonga_ai::live::LiveServer;
use polyonga_ai::{SharedSession, Toolbox};
use polyonga_core::project;
use polyonga_render::Renderer;
use std::path::PathBuf;

pub struct App {
    pub shared: SharedSession,
    pub editor: Editor,
    pub updater: Updater,
    pub chat: ChatPanel,
    pub(crate) viewport: Viewport,
    pub(crate) thumbnails: Thumbnails,
    pub(crate) render_state: RenderState,
    pub(crate) live: Option<LiveServer>,
    pub(crate) recovery: Recovery,
    pub(crate) clipboard: Clipboard,
    /// Settings as they are on disk.
    pub(crate) saved_settings: Settings,
    title: String,
    pub(crate) window: Option<[f32; 2]>,
    pub(crate) maximized: bool,
    /// False in tests, which must not touch the user's files.
    pub(crate) is_running: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Result<Self, String> {
        let render_state =
            cc.wgpu_render_state.clone().ok_or("Polyonga needs a graphics card driver with DirectX 12 or Vulkan")?;
        let (settings, warning) = Settings::load();
        let mut editor = Editor::new(settings.clone());
        if let Some(warning) = warning {
            editor.toasts.error(warning);
        }
        fonts::install(&cc.egui_ctx);
        editor.theme().apply(&cc.egui_ctx);
        Ok(Self {
            shared: SharedSession::default(),
            editor,
            updater: Updater::default(),
            chat: ChatPanel::default(),
            viewport: Viewport::new(render_state.clone()),
            thumbnails: Thumbnails::new(render_state.clone()),
            render_state,
            live: None,
            recovery: Recovery::default(),
            clipboard: Clipboard::default(),
            saved_settings: settings,
            title: String::new(),
            window: None,
            maximized: false,
            is_running: false,
        })
    }

    pub fn open_at_start(&mut self, path: PathBuf) {
        let is_project = path.extension().is_some_and(|e| e == project::EXTENSION || e == project::OLD_EXTENSION);
        if is_project {
            // Directly, because leaving the empty project would remove the recovery file.
            let result = files::open(&mut self.editor, &self.shared, &path);
            self.editor.report(result);
        } else {
            files::receive(&mut self.editor, &mut self.shared.lock(), path);
        }
    }

    pub(crate) fn toolbox(&self) -> Toolbox {
        let (device, queue) = (self.render_state.device.clone(), self.render_state.queue.clone());
        Toolbox::new(self.shared.clone(), move || Ok(Renderer::new(device.clone(), queue.clone())))
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.sync_services(ctx);
        let theme = self.editor.theme();
        if ctx.global_style().visuals.panel_fill != theme.panel {
            theme.apply(ctx);
        }
        let wants_to_close = ctx.input(|i| i.viewport().close_requested());
        if wants_to_close && self.editor.exit.is_none() && has_typed_name(ctx) {
            // The name has to reach the project before anybody asks whether that is saved.
            end_names(ctx, true);
            self.editor.act(Action::Quit);
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        } else if wants_to_close && self.editor.exit.is_none() {
            let shared = self.shared.clone();
            let mut session = shared.lock();
            self.editor.leave(&mut session, Next::Quit);
            if self.editor.exit.is_none() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.thumbnails.begin_frame();
        // An AI can save parts as well.
        self.editor.stale_thumbnails |= self.editor.library.refresh();
        if std::mem::take(&mut self.editor.stale_thumbnails) {
            self.thumbnails.clear();
        }
        let shared = self.shared.clone();
        {
            let mut session = shared.lock();
            let session = &mut *session;
            // Everything between pressing and releasing the mouse is one undo step, with what
            // moves in the last moment.
            if ctx.input(|i| i.pointer.primary_pressed()) {
                session.set_gesture(false);
            }
            let is_held = ctx.input(|i| i.pointer.any_down() || i.pointer.any_released());
            session.set_gesture(is_held || ctx.text_edit_focused());
            self.editor.receive_baked(session);
            self.editor.sync_modes(session);
            self.editor.sync_morph(session);
            if self.editor.sync_clip(session, ctx.input(|i| i.time)) {
                ctx.request_repaint();
            }
            shortcuts::run(&ctx, &mut self.editor, session);
            let dropped = ctx.input(|i| i.raw.dropped_files.clone());
            let can_receive = self.editor.dialog.is_none() && !dropped.is_empty();
            if can_receive {
                end_names(&ctx, true);
            }
            let view = self.layout(ui, session);
            end_names(&ctx, false);
            for file in dropped.into_iter().filter(|_| can_receive) {
                files::receive(&mut self.editor, session, file.path().to_owned());
            }
            draw2d::show(&ctx, &mut self.editor, session);
            dialogs::show(&ctx, &mut self.editor, session, self.viewport.renderer(), &mut self.updater);
            Updater::take_restart(&mut self.editor, session);
            for action in std::mem::take(&mut self.editor.actions) {
                actions::run(&mut self.editor, session, action);
                ctx.request_repaint();
            }
            let theme = self.editor.theme();
            self.editor.toasts.show(&ctx, &theme, view);
            self.set_title(&ctx, session);
        }
        for task in std::mem::take(&mut self.editor.files) {
            files::run(&mut self.editor, &shared, task);
            ctx.request_repaint();
        }
        self.sync_clipboard(&ctx);
        self.watch_window(&ctx);
        self.finish(&ctx);
    }

    fn on_exit(&mut self) {
        self.save_window();
    }
}

impl App {
    fn set_title(&mut self, ctx: &egui::Context, session: &polyonga_core::Session) {
        let title = format!("{} - Polyonga", panels::title(&self.editor, session));
        if title != self.title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    fn finish(&mut self, ctx: &egui::Context) {
        match self.editor.exit {
            Some(true) => {
                let result = self.updater.install();
                if self.editor.report(result).is_none() {
                    self.editor.exit = None;
                    return;
                }
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Some(false) => ctx.send_viewport_cmd(ViewportCommand::Close),
            None => {}
        }
    }

    /// Picture with the settings of its dialog, as a PNG file.
    pub fn picture(&mut self, dialog: &PictureDialog, session: &polyonga_core::Session) -> Result<Vec<u8>, String> {
        dialog.png(&mut self.editor, session, self.viewport.renderer())
    }
}
