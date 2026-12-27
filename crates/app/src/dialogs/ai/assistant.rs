//! The AI that answers in the chat.

use crate::ai_access::Access;
use crate::editor::Editor;
use crate::system;
use crate::widgets::{button_pair, card, row, text_field, title, wide_button};
use eframe::egui::{ComboBox, RichText, ScrollArea, Ui};
use polyonga_ai::chat::{Protocol, Provider, list_models, prepare_key_file};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

enum Models {
    Loading(Receiver<Result<Vec<String>, String>>),
    Ready(Vec<String>),
    Failed(String),
}

#[derive(Default)]
pub struct Assistant {
    form: Option<Provider>,
    /// Models of the service with this id.
    models: Option<(String, Models)>,
    access: Access,
}

/// List with all services. Returns true when the user chose another one.
pub fn picker(ui: &mut Ui, ed: &mut Editor, width: f32) -> bool {
    let i18n = ed.i18n();
    let current = ed.settings.ai.current();
    let mut chosen = None;
    let list = ComboBox::from_id_salt("ai provider").selected_text(&current.name).width(width).height(400.0);
    let list = list.show_ui(ui, |ui| {
        for provider in ed.settings.ai.all() {
            if ui.selectable_label(provider.id == current.id, &provider.name).clicked() {
                chosen = Some(provider.id);
            }
        }
    });
    crate::widgets::name(ui, &list.response, i18n.t("settings.provider"));
    let Some(id) = chosen.filter(|id| *id != current.id) else { return false };
    ed.settings.ai.provider = id;
    true
}

impl Assistant {
    pub fn show(&mut self, ui: &mut Ui, ed: &mut Editor) {
        // The form needs the whole space, or its fields would be out of sight.
        if self.form.is_some() {
            self.custom(ui, ed);
            return;
        }
        let (i18n, theme) = (ed.i18n(), ed.theme());
        card(ui, &theme, |ui| {
            row(ui, i18n.t("settings.provider"), |ui| {
                let width = ui.available_width();
                picker(ui, ed, width);
            });
            let provider = ed.settings.ai.current();
            if provider.protocol == Protocol::Claude {
                row(ui, i18n.t("settings.model"), |ui| ui.label(&provider.model));
            } else {
                self.model(ui, ed, &provider);
            }
            let sent = if provider.is_local() { "settings.sent_local" } else { "settings.sent" };
            ui.label(RichText::new(i18n.t(sent).replace("{host}", &provider.host())).small().weak());
            if provider.is_custom() && ui.button(i18n.t("settings.remove_provider")).clicked() {
                ed.settings.ai.remove_current();
            }
        });
        let provider = ed.settings.ai.current();
        if !provider.key_name.is_empty() {
            card(ui, &theme, |ui| self.key(ui, ed, &provider));
        }
        self.custom(ui, ed);
    }

    fn model(&mut self, ui: &mut Ui, ed: &mut Editor, provider: &Provider) {
        let (i18n, theme) = (ed.i18n(), ed.theme());
        let mut model = provider.model.clone();
        let label = i18n.t("settings.model");
        if row(ui, label, |ui| text_field(ui, label, &mut model, i18n.t("settings.model_hint"))).changed() {
            ed.settings.ai.set_model(&model);
        }
        if self.models.as_ref().is_some_and(|(id, _)| *id != provider.id) {
            self.models = None;
        }
        if let Some((_, state)) = &mut self.models
            && let Models::Loading(receiver) = state
        {
            match receiver.try_recv() {
                Ok(Ok(list)) => *state = Models::Ready(list),
                Ok(Err(e)) => *state = Models::Failed(e),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => *state = Models::Failed("the AI lists no models".into()),
            }
        }
        match &self.models {
            None => {
                if wide_button(ui, i18n.t("settings.show_models")).clicked() {
                    self.load_models(ui, provider);
                }
            }
            Some((_, Models::Loading(_))) => {
                ui.spinner();
            }
            Some((_, Models::Failed(e))) => {
                ui.label(RichText::new(i18n.error(e)).color(theme.danger));
                if wide_button(ui, i18n.t("settings.show_models")).clicked() {
                    self.load_models(ui, provider);
                }
            }
            Some((_, Models::Ready(list))) => {
                ScrollArea::vertical().id_salt("models").max_height(130.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for name in list {
                        if ui.selectable_label(*name == provider.model, name).clicked() {
                            ed.settings.ai.set_model(name);
                        }
                    }
                });
            }
        }
    }

    fn load_models(&mut self, ui: &Ui, provider: &Provider) {
        let (sender, receiver) = channel();
        let (ctx, copy) = (ui.ctx().clone(), provider.clone());
        std::thread::spawn(move || {
            // Nobody waits for the list any more when the dialog was closed.
            let _ = sender.send(list_models(&copy));
            ctx.request_repaint();
        });
        self.models = Some((provider.id.clone(), Models::Loading(receiver)));
    }

    fn key(&mut self, ui: &mut Ui, ed: &mut Editor, provider: &Provider) {
        let (i18n, theme) = (ed.i18n(), ed.theme());
        let has_access = self.access.check(provider);
        ui.label(title(i18n.t("settings.key")));
        if has_access {
            ui.label(RichText::new(i18n.t("settings.key_found")).color(theme.good));
        } else {
            ui.label(i18n.t("settings.key_missing").replace("{key}", &provider.key_name));
        }
        ui.label(RichText::new(i18n.t("settings.key_hint")).small().weak());
        if wide_button(ui, i18n.t("settings.open_keys")).clicked() {
            let result = prepare_key_file(&provider.key_name).and_then(|path| system::edit_text(&path));
            ed.report(result);
        }
    }

    fn custom(&mut self, ui: &mut Ui, ed: &mut Editor) {
        let (i18n, theme) = (ed.i18n(), ed.theme());
        let Some(form) = &mut self.form else {
            if wide_button(ui, i18n.t("settings.add_provider")).clicked() {
                self.form = Some(Provider::default());
            }
            return;
        };
        let clicked = card(ui, &theme, |ui| {
            ui.label(title(i18n.t("settings.add_provider")));
            ui.label(RichText::new(i18n.t("settings.add_provider_hint")).small().weak());
            let mut field = |label: &'static str, text: &mut String, hint: &str| {
                row(ui, label, |ui| text_field(ui, label, text, hint));
            };
            field(i18n.t("prop.name"), &mut form.name, "");
            field(i18n.t("settings.address"), &mut form.base_url, "https://example.com/v1");
            field(i18n.t("settings.model"), &mut form.model, i18n.t("settings.model_hint"));
            field(i18n.t("settings.key_name"), &mut form.key_name, i18n.t("settings.key_name_hint"));
            button_pair(ui, [i18n.t("action.cancel"), i18n.t("settings.add")], [true, true])
        });
        match clicked {
            Some(0) => self.form = None,
            Some(_) => {
                let result = ed.settings.ai.add(form);
                if ed.report(result).is_some() {
                    self.form = None;
                }
            }
            None => {}
        }
    }
}
