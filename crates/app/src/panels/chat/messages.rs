//! What was said and done in a conversation, and how it looks.

use crate::editor::Editor;
use crate::icons::Icon;
use crate::theme::RADIUS;
use crate::widgets::{card, icon_row, title};
use eframe::egui::{Button, Color32, CornerRadius, Frame, Label, Margin, RichText, Spinner, Stroke, Ui, vec2};
use polyonga_core::{Document, Session};

/// How many steps are listed. Long answers can have dozens.
const SHOWN_STEPS: usize = 6;

/// The project at one point of the conversation.
#[derive(Clone)]
pub struct State {
    doc: Document,
    revision: u64,
}

impl State {
    pub fn of(session: &Session) -> Self {
        Self { doc: session.doc().clone(), revision: session.revision() }
    }
}

/// What an answer did to the project.
pub struct Steps {
    /// Names of the tools, without direct repetitions.
    pub tools: Vec<String>,
    pub before: State,
    /// Revision after the answer. Missing while it is running.
    pub after: Option<u64>,
}

pub enum Message {
    User(String),
    Assistant(String),
    Note(String),
    Problem(String),
    Steps(Steps),
}

/// What the user wants to do with the changes of an answer.
pub enum StepsAction {
    /// Go back to this revision.
    Undo(u64),
    /// Look at what changed since this state.
    Show(Document),
}

impl Message {
    pub fn show(&self, ui: &mut Ui, ed: &Editor, session: &Session) -> Option<StepsAction> {
        let theme = ed.theme();
        match self {
            Self::User(text) => {
                let frame = Frame::new()
                    .fill(theme.accent.gamma_multiply(0.22))
                    .stroke(Stroke::new(1.0, theme.accent.gamma_multiply(0.12)))
                    .corner_radius(CornerRadius { se: 3, ..CornerRadius::same(RADIUS + 3) })
                    .outer_margin(Margin { left: 28, ..Margin::ZERO })
                    .inner_margin(Margin::symmetric(10, 8));
                bubble(ui, frame, title(text), theme.text);
            }
            Self::Assistant(text) => {
                bubble(ui, Frame::new().inner_margin(Margin::symmetric(2, 4)), RichText::new(text), theme.text);
            }
            Self::Note(text) => {
                bubble(ui, Frame::new().inner_margin(2), RichText::new(text).small(), theme.weak);
            }
            Self::Problem(text) => {
                let edge = Stroke::new(1.0, theme.card_edge);
                let frame = Frame::new().fill(theme.card).stroke(edge).corner_radius(RADIUS + 2).inner_margin(10);
                bubble(ui, frame, RichText::new(text), theme.danger);
            }
            Self::Steps(steps) => return steps.show(ui, ed, session),
        }
        None
    }
}

fn bubble(ui: &mut Ui, frame: Frame, text: RichText, color: Color32) {
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add(Label::new(text.color(color)).wrap().selectable(true));
    });
}

impl Steps {
    fn show(&self, ui: &mut Ui, ed: &Editor, session: &Session) -> Option<StepsAction> {
        let (i18n, theme) = (ed.i18n(), ed.theme());
        let mut action = None;
        card(ui, &theme, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            ui.label(title(i18n.t("chat.steps")));
            let hidden = self.tools.len().saturating_sub(SHOWN_STEPS);
            if hidden > 0 {
                ui.label(RichText::new(format!("+{hidden}")).small().weak());
            }
            for (index, tool) in self.tools.iter().enumerate().skip(hidden) {
                if self.after.is_none() && index + 1 == self.tools.len() {
                    ui.horizontal(|ui| {
                        ui.add(Spinner::new().size(13.0));
                        ui.label(RichText::new(i18n.sub("ai", tool)).weak());
                    });
                } else {
                    icon_row(ui, Icon::Check, theme.good, RichText::new(i18n.sub("ai_done", tool)));
                }
            }
            // Later changes of the user must not be lost.
            let is_latest = self.after == Some(session.revision());
            if is_latest && session.can_undo_to(self.before.revision) {
                ui.add_space(3.0);
                ui.horizontal(|ui| {
                    let button = |key: &str| Button::new(i18n.t(key)).min_size(vec2(0.0, 28.0));
                    if ui.add(button("chat.undo")).clicked() {
                        action = Some(StepsAction::Undo(self.before.revision));
                    }
                    if ui.add(button("chat.show")).clicked() {
                        action = Some(StepsAction::Show(self.before.doc.clone()));
                    }
                });
            }
        });
        action
    }
}
