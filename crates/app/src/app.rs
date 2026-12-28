use crate::actions;
use crate::dialogs::{self, Next};
use crate::draw2d;
use crate::editor::{Editor, LeftTab};
use crate::files;
use crate::fonts;
use crate::panels::{self, chat::ChatPanel};
use crate::picture::PictureDialog;
use crate::recovery::Recovery;
use crate::settings::Settings;
use crate::shortcuts;
use crate::system::Clipboard;
use crate::theme::GAP;
use crate::thumbnails::Thumbnails;
use crate::updater::Updater;
use crate::viewport::{View, Viewport};
use eframe::egui::{self, Align2, CentralPanel, FontId, Frame, Margin, Panel, Rect, ViewportCommand};
use eframe::egui_wgpu::RenderState;
use polyonga_ai::chat::Chat;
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
    viewport: Viewport,
    thumbnails: Thumbnails,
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
        if wants_to_close && self.editor.exit.is_none() {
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
        if std::mem::take(&mut self.editor.stale_thumbnails) {
            self.thumbnails.clear();
        }
        let shared = self.shared.clone();
        {
            let mut session = shared.lock();
            let session = &mut *session;
            // Everything between pressing and releasing the mouse is one undo step.
            session.set_gesture(ctx.input(|i| i.pointer.any_down()) || ctx.text_edit_focused());
            self.editor.sync_mesh_edit(session);
            shortcuts::run(&ctx, &mut self.editor);
            if self.editor.dialog.is_none() {
                for file in ctx.input(|i| i.raw.dropped_files.clone()) {
                    files::receive(&mut self.editor, session, file.path().to_owned());
                }
            }
            let view = self.layout(ui, session);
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
    /// Returns the part of the 3D view where messages can appear.
    fn layout(&mut self, ui: &mut egui::Ui, session: &mut polyonga_core::Session) -> Rect {
        let theme = self.editor.theme();
        let i18n = self.editor.i18n();
        let toolbox = self.toolbox();
        let ed = &mut self.editor;
        self.chat.receive(ed, session);
        ui.painter().rect_filled(ui.max_rect(), 0.0, theme.base);
        // Every panel keeps its distance to the left, to the one above and to the window.
        let gap = GAP as i8;
        let around = Margin { right: 0, ..Margin::same(gap) };
        let bar = theme.panel_frame().inner_margin(Margin::symmetric(12, 0));
        let bar = bar.outer_margin(Margin { bottom: 0, ..Margin::same(gap) });
        Panel::top("top bar").frame(bar).exact_size(50.0 + GAP).show_separator_line(false).show(ui, |ui| {
            panels::top_bar(ui, ed, session, &mut self.updater);
        });
        let rail = theme.panel_frame().inner_margin(Margin::symmetric(5, 6)).outer_margin(around);
        Panel::left("rail").frame(rail).exact_size(74.0 + GAP).show_separator_line(false).show(ui, |ui| {
            panels::rail(ui, ed);
        });
        // Leaves at least half of a small window to the 3D view.
        let widest = (ui.available_width() * 0.26).clamp(190.0, 420.0);
        let side = Panel::left("left").frame(theme.panel_frame().outer_margin(around)).show_separator_line(false);
        side.default_size(280.0 + GAP).size_range(190.0 + GAP..=widest + GAP).show(ui, |ui| {
            if ed.left_tab != LeftTab::Chat {
                ui.heading(i18n.t(ed.left_tab.title()));
                ui.add_space(2.0);
            }
            let renderer = self.viewport.renderer();
            match ed.left_tab {
                LeftTab::Parts => panels::parts(ui, ed, &mut self.thumbnails, renderer),
                LeftTab::Shapes => panels::shapes(ui, ed, session, &mut self.thumbnails, renderer),
                LeftTab::Scene => panels::outliner(ui, ed, session),
                LeftTab::Chat => {
                    let repaint = ui.ctx().clone();
                    let start = move |provider| Chat::start(provider, toolbox, move || repaint.request_repaint());
                    self.chat.show(ui, ed, session, start);
                }
            }
        });
        let view = CentralPanel::no_frame().frame(Frame::new().outer_margin(Margin::same(gap)));
        view.show(ui, |ui| {
            let mut rect = self.viewport.show(ui, ed, session);
            let view = View { rect, camera: ed.camera };
            let palette = panels::palette(ui.ctx(), ed, session, rect);
            rect.max.y = palette.top() - 8.0;
            hint(ui, ed, rect);
            rect.max.y -= 28.0;
            if session.doc().objects().is_empty() && ed.placing.is_none() {
                welcome(ui, ed, rect);
            }
            let mut free = rect;
            let panel = panels::inspector(ui.ctx(), ed, session, rect);
            if let Some(used) = panel {
                free.max.x = used.left();
            }
            // The tools only move aside when the panel would cover them.
            let is_narrow = rect.width() < panels::inspector_width(rect) * 2.0 + 340.0;
            panels::tools(ui.ctx(), ed, if is_narrow { free } else { rect });
            let below_tools = rect.with_min_y(rect.top() + 60.0);
            panels::quick_bar(ui.ctx(), ed, session, &view, below_tools, panel);
            rect
        })
        .inner
    }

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

/// Tells how to begin while the project is empty.
fn welcome(ui: &egui::Ui, ed: &Editor, rect: Rect) {
    let (painter, theme, i18n) = (ui.painter_at(rect), ed.theme(), ed.i18n());
    let text = format!("{}\n{}", i18n.t("hint.add"), i18n.t("hint.ai"));
    let galley = painter.layout(text, FontId::proportional(14.0), theme.weak, (rect.width() - 40.0).min(380.0));
    let area = Align2::CENTER_CENTER.anchor_size(rect.center(), galley.size());
    painter.rect_filled(area.expand(12.0), 10.0, theme.sky.gamma_multiply(0.85));
    painter.galley(area.min, galley, theme.weak);
}

/// One line about what the mouse does right now.
fn hint(ui: &egui::Ui, ed: &Editor, rect: Rect) {
    let i18n = ed.i18n();
    let key = if ui.input(|i| !i.raw.hovered_files.is_empty()) {
        "hint.drop"
    } else if ed.placing.is_some() {
        "hint.placing"
    } else if ed.mesh_edit.is_some() {
        "hint.mesh"
    } else if ed.tool == crate::editor::Tool::Paint {
        "hint.paint"
    } else {
        "hint.view"
    };
    let (painter, theme) = (ui.painter_at(rect), ed.theme());
    let galley = painter.layout_no_wrap(i18n.t(key).to_owned(), FontId::proportional(12.0), theme.weak);
    let area = Align2::CENTER_BOTTOM.anchor_size(rect.center_bottom(), galley.size());
    // Keeps the text readable in front of a model.
    painter.rect_filled(area.expand2(egui::vec2(8.0, 2.0)), 6.0, theme.sky.gamma_multiply(0.8));
    painter.galley(area.min, galley, theme.weak);
}
