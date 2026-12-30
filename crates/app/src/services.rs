//! Everything of the program that reaches outside of its window.

use crate::app::App;
use crate::dialogs::ai::{AiDialog, AiTab};
use crate::recovery::Recovery;
use eframe::egui::{self, OutputCommand};
use polyonga_ai::live::LiveServer;
use polyonga_core::log;

impl App {
    /// Starts everything that reaches outside of the window.
    pub fn start_services(&mut self, ctx: &egui::Context) {
        self.is_running = true;
        Recovery::claim();
        self.recovery = Recovery::offer(&mut self.editor);
        if self.editor.settings.tour {
            self.editor.start_tour();
        }
        self.editor.connected = AiDialog::new(AiTab::Programs).connected();
        if self.editor.settings.check_updates {
            self.updater.check(ctx);
        }
    }

    pub(crate) fn sync_services(&mut self, ctx: &egui::Context) {
        if !self.is_running {
            return;
        }
        if self.editor.settings.live != self.live.is_some() {
            self.live = None;
            if self.editor.settings.live {
                let repaint = ctx.clone();
                match LiveServer::start(self.toolbox(), move || repaint.request_repaint()) {
                    Ok(server) => self.live = Some(server),
                    Err(e) => {
                        self.editor.settings.live = false;
                        self.editor.toasts.error(e);
                    }
                }
            }
        }
        if self.editor.settings != self.saved_settings && !ctx.input(|i| i.pointer.any_down()) {
            let result = self.editor.settings.save();
            self.editor.report(result);
            self.saved_settings = self.editor.settings.clone();
        }
        if let Some(rest) = self.recovery.tick(&mut self.editor, &self.shared) {
            // Nothing is drawn while the user is away, but the work still has to be copied.
            ctx.request_repaint_after(rest);
        }
    }

    /// Shares copied text and objects with other programs.
    pub(crate) fn sync_clipboard(&mut self, ctx: &egui::Context) {
        if let Some(objects) = self.editor.copied.take() {
            ctx.copy_text(objects.clone());
            self.editor.clipboard = objects;
        }
        // Other programs only matter when the user comes back from them.
        if !self.is_running || !ctx.input(|i| i.focused) {
            return;
        }
        let copied = ctx.output(|o| {
            o.commands
                .iter()
                .rev()
                .find_map(|c| if let OutputCommand::CopyText(t) = c { Some(t.clone()) } else { None })
        });
        if let Some(text) = copied {
            self.clipboard.write(&text);
        } else if let Some(text) = self.clipboard.changed() {
            let is_project = text.trim_start().starts_with('{') && text.contains("\"format\"");
            self.editor.clipboard = if is_project { text.clone() } else { String::new() };
            // The interface only knows its own clipboard, so it gets a copy.
            ctx.copy_text(text);
        }
    }

    /// Remembers the window for the next start.
    pub(crate) fn watch_window(&mut self, ctx: &egui::Context) {
        ctx.input(|i| {
            let window = i.viewport();
            if window.minimized == Some(true) {
                return;
            }
            self.maximized = window.maximized.unwrap_or(false);
            if let Some(rect) = window.inner_rect.filter(|_| !self.maximized) {
                self.window = Some(rect.size().into());
            }
        });
    }

    /// Writes the last size of the window to the settings.
    pub(crate) fn save_window(&mut self) {
        if !self.is_running {
            return;
        }
        let settings = &mut self.editor.settings;
        settings.window = self.window.or(settings.window);
        settings.maximized = self.maximized;
        if let Err(e) = settings.save() {
            log::write(e);
        }
    }
}
