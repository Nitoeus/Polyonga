//! Windows that ask or tell something.

pub mod ai;
mod help;
mod recover;
pub mod search;
mod settings;

use crate::editor::Editor;
use crate::files::FileTask;
use crate::model_export::ModelDialog;
use crate::picture::PictureDialog;
use crate::recovery::{Offer, Recovery};
use crate::theme::Theme;
use crate::updater::Updater;
use crate::widgets::{primary_button, row, text_field};
use crate::workspace::Workspace;
use ai::AiDialog;
use eframe::egui::{self, Align, Button, Id, Layout, Modal, RichText, Ui, vec2};
use polyonga_core::{Document, Example, Session};
use polyonga_render::Renderer;
use search::Search;
use std::path::PathBuf;

/// What happens after the open project was saved or given up.
#[derive(Clone, Debug, PartialEq)]
pub enum Next {
    New,
    /// Without a path the user is asked for a file.
    Open(Option<PathBuf>),
    Example(&'static str),
    Quit,
    /// Close and install a downloaded version.
    Restart,
}

pub enum Dialog {
    Unsaved(Next),
    Recover(Box<Offer>),
    SavePart { kit: String, name: String },
    Picture(Box<PictureDialog>),
    Model(Box<ModelDialog>),
    Settings,
    Ai(Box<AiDialog>),
    Help,
    Search(Search),
}

impl Editor {
    /// Continues with `next`, asking first when there are unsaved changes.
    pub fn leave(&mut self, session: &mut Session, next: Next) {
        if session.is_dirty() {
            self.dialog = Some(Dialog::Unsaved(next));
        } else {
            self.go(session, next);
        }
    }

    pub fn go(&mut self, session: &mut Session, next: Next) {
        if next != Next::Open(None) {
            self.report(Recovery::discard());
        }
        match next {
            Next::New => {
                session.open(Document::default(), None);
                self.enter_project(session);
                self.frame(session);
            }
            Next::Example(id) => {
                let result = self.open_example(session, id);
                self.report(result);
            }
            Next::Open(None) => self.files.push(FileTask::Open),
            Next::Open(Some(path)) => self.files.push(FileTask::OpenPath(path)),
            Next::Quit => self.exit = Some(false),
            Next::Restart => self.exit = Some(true),
        }
    }
}

impl Editor {
    fn open_example(&mut self, session: &mut Session, id: &str) -> Result<(), String> {
        let example = Example::find(id)?;
        session.open(example.build(&self.library, self.settings.lang)?, None);
        self.enter_project(session);
        let is_moving = example.has_clips();
        self.enter(if is_moving { Workspace::Animate } else { Workspace::Model });
        session.selection = session.doc().objects().iter().filter(|o| o.rig.is_some()).map(|o| o.id).collect();
        self.follow_clip(session);
        self.animating.is_playing = is_moving;
        self.frame(session);
        Ok(())
    }
}

/// Buttons at the bottom of a dialog; returns which one was clicked.
fn buttons(ui: &mut Ui, theme: &Theme, primary: &str, others: &[&str]) -> Option<usize> {
    let mut clicked = None;
    footer(ui, |ui| {
        if primary_button(ui, theme, primary).clicked() {
            clicked = Some(0);
        }
        for (i, text) in others.iter().enumerate() {
            if ui.add(Button::new(*text).min_size(vec2(0.0, 30.0))).clicked() {
                clicked = Some(i + 1);
            }
        }
    });
    clicked
}

/// Row at the lower right of a dialog; the main button comes first.
pub fn footer(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.add_space(8.0);
    let size = vec2(ui.available_width(), 30.0);
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), add);
}

pub fn show(
    ctx: &egui::Context,
    ed: &mut Editor,
    session: &mut Session,
    renderer: &mut Renderer,
    updater: &mut Updater,
) {
    let Some(mut dialog) = ed.dialog.take() else { return };
    let mut keep = true;
    let response = Modal::new(Id::unique("dialog")).frame(ed.theme().dialog_frame()).show(ctx, |ui| {
        ui.set_width(match dialog {
            Dialog::Picture(_) => 540.0,
            Dialog::Model(_) => 640.0,
            Dialog::Ai(_) => 480.0,
            _ => 440.0,
        });
        keep = match &mut dialog {
            Dialog::Unsaved(next) => unsaved(ui, ed, session, next),
            Dialog::Recover(offer) => recover::show(ui, ed, session, offer),
            Dialog::SavePart { kit, name } => save_part(ui, ed, session, kit, name),
            Dialog::Picture(picture) => picture.show(ui, ed, session, renderer),
            Dialog::Model(model) => model.show(ui, ed, session, renderer),
            Dialog::Settings => settings::show(ui, ed, updater),
            Dialog::Ai(dialog) => dialog.show(ui, ed),
            Dialog::Help => help::show(ui, ed),
            Dialog::Search(search) => search.show(ui, ed, session),
        };
    });
    // Recovering needs a decision; everything else can be dismissed.
    let dismissed = response.should_close() && !matches!(dialog, Dialog::Recover(_));
    if keep && !dismissed && ed.dialog.is_none() {
        ed.dialog = Some(dialog);
    }
}

fn unsaved(ui: &mut Ui, ed: &mut Editor, session: &mut Session, next: &Next) -> bool {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    ui.heading(i18n.t("unsaved.title"));
    ui.label(i18n.t("unsaved.text"));
    match buttons(ui, &theme, i18n.t("action.save"), &[i18n.t("unsaved.discard"), i18n.t("action.cancel")]) {
        Some(0) => ed.files.push(FileTask::Save(Some(next.clone()))),
        Some(1) => ed.go(session, next.clone()),
        Some(_) => {}
        None => return true,
    }
    false
}

fn save_part(ui: &mut Ui, ed: &mut Editor, session: &Session, kit: &mut String, name: &mut String) -> bool {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    ui.heading(i18n.t("action.save_part").trim_end_matches('…'));
    ui.label(RichText::new(i18n.t("part.hint")).weak());
    ui.add_space(4.0);
    row(ui, i18n.t("prop.name"), |ui| text_field(ui, i18n.t("prop.name"), name, ""));
    row(ui, i18n.t("part.kit"), |ui| text_field(ui, i18n.t("part.kit"), kit, i18n.t("part.kit_hint")));
    let own: Vec<(String, String)> = {
        let kits = ed.library.kits.iter().filter(|k| k.path.is_some());
        kits.map(|k| (k.id.clone(), k.name.get(i18n.0).to_owned())).collect()
    };
    if !own.is_empty() {
        ui.horizontal_wrapped(|ui| {
            for (_, label) in &own {
                if ui.selectable_label(kit == label, label.as_str()).clicked() {
                    kit.clone_from(label);
                }
            }
        });
    }
    match buttons(ui, &theme, i18n.t("action.save"), &[i18n.t("action.cancel")]) {
        Some(0) => {
            let result = ed.library.save_part(session.doc(), &session.selection, kit, name);
            if ed.report(result).is_none() {
                return true;
            }
            ed.kit = polyonga_core::library::slug(kit);
            ed.stale_thumbnails = true;
            ed.toasts.info(i18n.t("part.saved"));
            let doc = session.doc();
            let mut objects = session.selection.iter().flat_map(|&id| doc.subtree(id)).filter_map(|id| doc.get(id));
            if objects.any(|o| o.texture.is_some()) {
                ed.toasts.info(i18n.t("part.no_texture"));
            }
            false
        }
        Some(_) => false,
        None => true,
    }
}
