//! Conversation with Claude, which edits the open project.

use crate::editor::Editor;
use crate::icons::Icon;
use crate::theme::RADIUS;
use crate::widgets::{icon_button, name, primary_button};
use eframe::egui::{
    Align, Button, Color32, Frame, Id, Key, Layout, Modifiers, RichText, ScrollArea, TextEdit, Ui, vec2,
};
use polyonga_ai::chat::{Chat, ChatEvent};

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
    messages: Vec<(From, String)>,
    input: String,
    is_busy: bool,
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

    pub fn show(&mut self, ui: &mut Ui, ed: &mut Editor, start: impl FnOnce() -> Result<Chat, String>) {
        self.receive(ed);
        let (i18n, theme) = (ed.i18n(), ed.theme());
        ui.horizontal(|ui| {
            ui.heading(i18n.t("chat.title"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !self.messages.is_empty()
                    && !self.is_busy
                    && icon_button(ui, &theme, Icon::Plus, i18n.t("chat.new"), false).clicked()
                {
                    *self = Self::default();
                }
            });
        });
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

    fn send(&mut self, ed: &Editor, start: impl FnOnce() -> Result<Chat, String>) {
        let prompt = self.input.trim().to_owned();
        if self.chat.is_none() {
            match start() {
                Ok(chat) => self.chat = Some(chat),
                Err(e) => {
                    let help = format!("{}\n\n{e}", ed.i18n().t("chat.no_key"));
                    self.messages.push((From::Problem, help));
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
