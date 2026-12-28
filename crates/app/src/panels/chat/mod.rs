//! Conversation with the chosen AI, which edits the open project.

mod composer;
mod messages;
mod service;

use crate::ai_access::Access;
use crate::dialogs::Dialog;
use crate::dialogs::ai::{AiDialog, AiTab};
use crate::editor::Editor;
use crate::icons::Icon;
use crate::system;
use crate::widgets::{accent_button, card, icon_button, title, wide_button};
use composer::Wish;
use eframe::egui::{Align, Button, Layout, RichText, ScrollArea, Stroke, Ui, vec2};
use messages::{Message, State, Steps, StepsAction};
use polyonga_ai::chat::{Chat, ChatEvent, Provider, prepare_key_file};
use polyonga_core::Session;
use service::Status;

#[derive(Default)]
pub struct ChatPanel {
    chat: Option<Chat>,
    /// The service that answers in `chat`.
    provider: Option<Provider>,
    messages: Vec<Message>,
    /// The project when the last message was sent.
    before: Option<State>,
    /// Where the steps of the running answer are listed.
    steps: Option<usize>,
    input: String,
    is_busy: bool,
    /// How tall the field and its buttons were in the last frame.
    composer_height: f32,
    access: Access,
}

const EXAMPLES: [&str; 3] = ["chat.example1", "chat.example2", "chat.example3"];

impl ChatPanel {
    /// Takes over a running conversation, for tests.
    pub fn with_chat(chat: Chat) -> Self {
        Self { chat: Some(chat), ..Self::default() }
    }

    /// Shows a finished answer without an AI, for tests.
    pub fn replay(&mut self, prompt: &str, tools: &[&str], session: &mut Session, work: impl FnOnce(&mut Session)) {
        self.messages.push(Message::User(prompt.into()));
        self.before = Some(State::of(session));
        work(session);
        for tool in tools {
            self.add_step((*tool).into(), session);
        }
        self.finish(session);
    }

    /// Takes in what happened since the last frame, even while the panel is hidden.
    pub fn receive(&mut self, ed: &Editor, session: &Session) {
        let Some(chat) = &self.chat else { return };
        let events: Vec<ChatEvent> = chat.events.try_iter().collect();
        for event in events {
            match event {
                ChatEvent::Text(text) => self.messages.push(Message::Assistant(text)),
                ChatEvent::Tool(tool) => self.add_step(tool, session),
                ChatEvent::Done => self.finish(session),
                ChatEvent::Failed(e) => {
                    self.finish(session);
                    self.messages.push(Message::Problem(ed.i18n().error(&e)));
                }
            }
        }
    }

    fn add_step(&mut self, tool: String, session: &Session) {
        if let Some(Message::Steps(steps)) = self.steps.and_then(|i| self.messages.get_mut(i)) {
            if steps.tools.last() != Some(&tool) {
                steps.tools.push(tool);
            }
            return;
        }
        self.steps = Some(self.messages.len());
        let before = self.before.clone().unwrap_or_else(|| State::of(session));
        self.messages.push(Message::Steps(Steps { tools: vec![tool], before, after: None }));
    }

    fn finish(&mut self, session: &Session) {
        self.is_busy = false;
        if let Some(Message::Steps(steps)) = self.steps.take().and_then(|i| self.messages.get_mut(i)) {
            steps.after = Some(session.revision());
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        ed: &mut Editor,
        session: &mut Session,
        start: impl FnOnce(Provider) -> Result<Chat, String>,
    ) {
        let provider = ed.settings.ai.current();
        let status = if self.is_busy {
            Status::Working
        } else if !self.access.check(&provider) {
            Status::NeedsKey
        } else if provider.model.trim().is_empty() {
            Status::NeedsModel
        } else {
            Status::Ready
        };
        self.header(ui, ed, status);
        if self.chat.is_none() {
            setup(ui, ed, &provider, status);
        }
        // The conversation gets the room that the composer leaves.
        let height = ui.available_height() - self.composer_height - ui.spacing().item_spacing.y;
        let size = vec2(ui.available_width(), height.max(0.0));
        let layout = Layout::top_down(Align::Min);
        let action = ui.allocate_ui_with_layout(size, layout, |ui| self.history(ui, ed, session)).inner;
        match action {
            Some(StepsAction::Undo(revision)) => {
                session.undo_to(revision);
            }
            Some(StepsAction::Show(before)) => {
                let doc = session.doc();
                let changed = doc.objects().iter().filter(|o| before.get(o.id) != Some(*o));
                session.selection = changed.map(|o| o.id).collect();
                ed.frame(session);
            }
            None => {}
        }
        let composer = ui.scope(|ui| composer::show(ui, ed, session, &mut self.input, self.is_busy));
        let height = composer.response.rect.height();
        if height != self.composer_height {
            self.composer_height = height;
            ui.ctx().request_repaint();
        }
        match composer.inner {
            Some(Wish::Send) => self.send(ed, session, start),
            Some(Wish::Stop) => {
                if let Some(chat) = &self.chat {
                    chat.stop();
                }
            }
            None => {}
        }
    }

    /// The service and what concerns the whole conversation.
    fn header(&mut self, ui: &mut Ui, ed: &mut Editor, status: Status) {
        let (i18n, theme) = (ed.i18n(), ed.theme());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let can_restart = !self.messages.is_empty() && !self.is_busy;
            let width = ui.available_width() - if can_restart { 68.0 } else { 34.0 };
            ui.add_enabled_ui(!self.is_busy, |ui| service::card(ui, ed, status, width));
            if can_restart && icon_button(ui, &theme, Icon::Plus, i18n.t("chat.new"), false).clicked() {
                *self = Self { input: std::mem::take(&mut self.input), ..Self::default() };
            }
            if icon_button(ui, &theme, Icon::Settings, i18n.t("settings.ai_open"), false).clicked() {
                open_settings(ed, AiTab::Assistant);
            }
        });
    }

    fn history(&mut self, ui: &mut Ui, ed: &Editor, session: &Session) -> Option<StepsAction> {
        let (i18n, theme) = (ed.i18n(), ed.theme());
        let mut action = None;
        ScrollArea::vertical().auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
            if self.messages.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new(i18n.t("chat.intro")).weak());
                ui.add_space(4.0);
                for key in EXAMPLES {
                    let button = Button::new(i18n.t(key)).wrap().min_size(vec2(ui.available_width(), 32.0));
                    if ui.add(button.fill(theme.card).stroke(Stroke::new(1.0, theme.card_edge))).clicked() {
                        self.input = i18n.t(key).into();
                    }
                }
            }
            for message in &self.messages {
                action = message.show(ui, ed, session).or(action.take());
            }
        });
        action
    }

    fn send(&mut self, ed: &Editor, session: &Session, start: impl FnOnce(Provider) -> Result<Chat, String>) {
        let prompt = self.input.trim().to_owned();
        let provider = ed.settings.ai.current();
        if self.provider.as_ref().is_some_and(|p| *p != provider) {
            // Another AI cannot continue the conversation, but it sees the project.
            self.chat = None;
            self.provider = None;
            if !self.messages.is_empty() {
                let text = ed.i18n().t("chat.switched").replace("{name}", &provider.name);
                self.messages.push(Message::Note(text));
            }
        }
        if self.chat.is_none() {
            match start(provider.clone()) {
                Ok(chat) => {
                    self.chat = Some(chat);
                    self.provider = Some(provider);
                }
                Err(e) => {
                    self.messages.push(Message::Problem(ed.i18n().error(&e)));
                    return;
                }
            }
        }
        let Some(chat) = &self.chat else { return };
        match chat.send(&prompt) {
            Ok(()) => {
                self.messages.push(Message::User(prompt));
                self.before = Some(State::of(session));
                self.input.clear();
                self.is_busy = true;
            }
            Err(e) => {
                self.messages.push(Message::Problem(ed.i18n().error(&e)));
                self.chat = None;
            }
        }
    }
}

fn open_settings(ed: &mut Editor, tab: AiTab) {
    ed.dialog = Some(Dialog::Ai(Box::new(AiDialog::new(tab))));
}

/// Shows the missing step, if there is one, before the user writes a message.
fn setup(ui: &mut Ui, ed: &mut Editor, provider: &Provider, status: Status) {
    if status == Status::Ready {
        return;
    }
    let (i18n, theme) = (ed.i18n(), ed.theme());
    card(ui, &theme, |ui| {
        ui.label(title(i18n.t("chat.setup")));
        let size = vec2(ui.available_width(), 30.0);
        if status == Status::NeedsKey {
            ui.label(i18n.t("settings.key_missing").replace("{key}", &provider.key_name));
            if ui.add_sized(size, accent_button(&theme, i18n.t("settings.open_keys"))).clicked() {
                let result = prepare_key_file(&provider.key_name).and_then(|path| system::edit_text(&path));
                ed.report(result);
            }
        } else {
            ui.label(i18n.t("chat.need_model").replace("{name}", &provider.name));
            if ui.add_sized(size, accent_button(&theme, i18n.t("chat.pick_model"))).clicked() {
                open_settings(ed, AiTab::Assistant);
            }
        }
        ui.label(RichText::new(i18n.t("chat.or_program")).small().weak());
        if wide_button(ui, i18n.t("chat.connect_program")).clicked() {
            open_settings(ed, AiTab::Programs);
        }
    });
}
