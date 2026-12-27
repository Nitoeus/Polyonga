//! Conversation with the chosen AI, which edits the open project.

use crate::ai_access::Access;
use crate::dialogs::Dialog;
use crate::dialogs::ai::{AiDialog, AiTab, picker};
use crate::editor::Editor;
use crate::icons::Icon;
use crate::system;
use crate::theme::RADIUS;
use crate::widgets::{accent_button, card, icon_button, name, primary_button, title, wide_button};
use eframe::egui::{
    Align, Button, Color32, Frame, Id, Key, Layout, Modifiers, RichText, ScrollArea, TextEdit, Ui, vec2,
};
use polyonga_ai::chat::{Chat, ChatEvent, Provider, prepare_key_file};

#[derive(Clone, Copy, PartialEq)]
enum From {
    User,
    Assistant,
    Tool,
    Problem,
}

#[derive(Default)]
pub struct ChatPanel {
    chat: Option<Chat>,
    /// The service that answers in `chat`.
    provider: Option<Provider>,
    messages: Vec<(From, String)>,
    input: String,
    is_busy: bool,
    access: Access,
}

const EXAMPLES: [&str; 3] = ["chat.example1", "chat.example2", "chat.example3"];

impl ChatPanel {
    /// Takes over a running conversation, for tests.
    pub fn with_chat(chat: Chat) -> Self {
        Self { chat: Some(chat), ..Self::default() }
    }

    fn receive(&mut self, ed: &Editor) {
        let Some(chat) = &self.chat else { return };
        let events: Vec<ChatEvent> = chat.events.try_iter().collect();
        for event in events {
            match event {
                ChatEvent::Text(text) => self.messages.push((From::Assistant, text)),
                ChatEvent::Tool(tool) => {
                    let text = ed.i18n().sub("ai", &tool).to_owned();
                    if self.messages.last() != Some(&(From::Tool, text.clone())) {
                        self.messages.push((From::Tool, text));
                    }
                }
                ChatEvent::Done => self.is_busy = false,
                ChatEvent::Failed(e) => {
                    self.is_busy = false;
                    self.messages.push((From::Problem, ed.i18n().error(&e)));
                }
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui, ed: &mut Editor, start: impl FnOnce(Provider) -> Result<Chat, String>) {
        self.receive(ed);
        let (i18n, theme) = (ed.i18n(), ed.theme());
        ui.horizontal(|ui| {
            ui.heading(i18n.t("chat.title"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_button(ui, &theme, Icon::Settings, i18n.t("settings.ai_open"), false).clicked() {
                    ed.dialog = Some(Dialog::Ai(Box::new(AiDialog::new(AiTab::Assistant))));
                }
                if !self.messages.is_empty()
                    && !self.is_busy
                    && icon_button(ui, &theme, Icon::Plus, i18n.t("chat.new"), false).clicked()
                {
                    *self = Self::default();
                }
            });
        });
        let width = ui.available_width();
        ui.add_enabled_ui(!self.is_busy, |ui| picker(ui, ed, width));
        if self.chat.is_none() {
            self.setup(ui, ed);
        }
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            let mut send = false;
            let size = vec2(ui.available_width(), 30.0);
            ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
                if self.is_busy {
                    ui.spinner();
                    if ui.button(i18n.t("chat.stop")).clicked()
                        && let Some(chat) = &self.chat
                    {
                        chat.stop();
                    }
                } else {
                    let ready = !self.input.trim().is_empty();
                    send =
                        ui.add_enabled_ui(ready, |ui| primary_button(ui, &theme, i18n.t("chat.send")).clicked()).inner;
                }
            });
            // Enter sends, Shift+Enter starts a new line.
            let focused = ui.memory(|m| m.has_focus(Id::unique("chat input")));
            if focused && !self.is_busy && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
                send = true;
            }
            ui.visuals_mut().selection.stroke.color = theme.accent;
            let input = TextEdit::multiline(&mut self.input).hint_text(i18n.t("chat.hint")).margin(8).desired_rows(3);
            let input = ui.add(input.id(Id::unique("chat input")).desired_width(f32::INFINITY));
            name(ui, &input, i18n.t("chat.hint"));
            if send && !self.input.trim().is_empty() {
                self.send(ed, start);
            }
            ui.with_layout(Layout::top_down(Align::Min), |ui| self.history(ui, ed));
        });
    }

    /// Shows the missing step, if there is one, before the user writes a message.
    fn setup(&mut self, ui: &mut Ui, ed: &mut Editor) {
        let (i18n, theme) = (ed.i18n(), ed.theme());
        let provider = ed.settings.ai.current();
        let needs_key = !self.access.check(&provider);
        if !needs_key && !provider.model.trim().is_empty() {
            return;
        }
        card(ui, &theme, |ui| {
            ui.label(title(i18n.t("chat.setup")));
            let size = vec2(ui.available_width(), 30.0);
            if needs_key {
                ui.label(i18n.t("settings.key_missing").replace("{key}", &provider.key_name));
                if ui.add_sized(size, accent_button(&theme, i18n.t("settings.open_keys"))).clicked() {
                    let result = prepare_key_file(&provider.key_name).and_then(|path| system::edit_text(&path));
                    ed.report(result);
                }
            } else {
                ui.label(i18n.t("chat.need_model").replace("{name}", &provider.name));
                if ui.add_sized(size, accent_button(&theme, i18n.t("chat.pick_model"))).clicked() {
                    ed.dialog = Some(Dialog::Ai(Box::new(AiDialog::new(AiTab::Assistant))));
                }
            }
            ui.label(RichText::new(i18n.t("chat.or_program")).small().weak());
            if wide_button(ui, i18n.t("chat.connect_program")).clicked() {
                ed.dialog = Some(Dialog::Ai(Box::new(AiDialog::new(AiTab::Programs))));
            }
        });
    }

    fn history(&mut self, ui: &mut Ui, ed: &Editor) {
        let (i18n, theme) = (ed.i18n(), ed.theme());
        ScrollArea::vertical().auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
            if self.messages.is_empty() {
                ui.label(RichText::new(i18n.t("chat.intro")).weak());
                ui.add_space(6.0);
                for key in EXAMPLES {
                    if ui.add(Button::new(i18n.t(key)).wrap().min_size(vec2(ui.available_width(), 32.0))).clicked() {
                        self.input = i18n.t(key).into();
                    }
                }
            }
            for (from, text) in &self.messages {
                let (fill, color) = match from {
                    From::User => (theme.accent.gamma_multiply(0.25), theme.text),
                    From::Assistant => (theme.card, theme.text),
                    From::Tool => (Color32::TRANSPARENT, theme.weak),
                    From::Problem => (theme.card, theme.danger),
                };
                let margin = if *from == From::Tool { 2 } else { 9 };
                Frame::new().fill(fill).corner_radius(RADIUS + 1).inner_margin(margin).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(text).color(color));
                });
            }
        });
    }

    fn send(&mut self, ed: &Editor, start: impl FnOnce(Provider) -> Result<Chat, String>) {
        let prompt = self.input.trim().to_owned();
        let provider = ed.settings.ai.current();
        if self.provider.as_ref().is_some_and(|p| *p != provider) {
            // Another AI cannot continue the conversation, but it sees the project.
            self.chat = None;
            self.provider = None;
            if !self.messages.is_empty() {
                let text = ed.i18n().t("chat.switched").replace("{name}", &provider.name);
                self.messages.push((From::Tool, text));
            }
        }
        if self.chat.is_none() {
            match start(provider.clone()) {
                Ok(chat) => {
                    self.chat = Some(chat);
                    self.provider = Some(provider);
                }
                Err(e) => {
                    self.messages.push((From::Problem, ed.i18n().error(&e)));
                    return;
                }
            }
        }
        let Some(chat) = &self.chat else { return };
        match chat.send(&prompt) {
            Ok(()) => {
                self.messages.push((From::User, prompt));
                self.input.clear();
                self.is_busy = true;
            }
            Err(e) => {
                self.messages.push((From::Problem, ed.i18n().error(&e)));
                self.chat = None;
            }
        }
    }
}
