//! A short tour for the first start. Every step ends as soon as the user has done it.

use crate::actions::Action;
use crate::dialogs::Dialog;
use crate::editor::Editor;
use crate::theme::Theme;
use crate::widgets::{primary_button, title};
use crate::workspace::Workspace;
use eframe::egui::{self, Align, Area, Button, Color32, Context, Id, Layout, Order, Rect, RichText, Sense, Ui, vec2};
use polyonga_core::{Document, Example, Object, Session};
use polyonga_render::Camera;

const WIDTH: f32 = 268.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Look,
    Add,
    Move,
    Color,
    Export,
    /// Tells what else there is.
    End,
}

impl Step {
    pub const ALL: [Self; 6] = [Self::Look, Self::Add, Self::Move, Self::Color, Self::Export, Self::End];

    /// Name of its texts.
    pub fn id(self) -> &'static str {
        match self {
            Self::Look => "look",
            Self::Add => "add",
            Self::Move => "move",
            Self::Color => "color",
            Self::Export => "export",
            Self::End => "end",
        }
    }

    fn next(self) -> Self {
        Self::ALL[(self as usize + 1).min(Self::ALL.len() - 1)]
    }
}

/// How everything was when a step began.
struct Before {
    camera: Camera,
    doc: Document,
}

#[derive(Default)]
pub struct Tour {
    step: Option<Step>,
    before: Option<Before>,
}

impl Tour {
    pub fn step(&self) -> Step {
        self.step.unwrap_or(Step::Look)
    }

    fn go_on(&mut self) {
        (self.step, self.before) = (Some(self.step().next()), None);
    }

    /// Goes on when the user did what the step asks for.
    fn watch(&mut self, ed: &Editor, session: &Session) {
        let (doc, step) = (session.doc(), self.step());
        let before = self.before.get_or_insert_with(|| Before { camera: ed.camera, doc: doc.clone() });
        let any = |is_changed: fn(&Object, &Object) -> bool| {
            doc.objects().iter().any(|new| before.doc.get(new.id).is_some_and(|old| is_changed(old, new)))
        };
        let is_done = match step {
            Step::Look => (ed.camera.yaw, ed.camera.pitch) != (before.camera.yaw, before.camera.pitch),
            Step::Add => doc.objects().iter().any(|new| before.doc.get(new.id).is_none()),
            Step::Move => any(|old, new| old.transform != new.transform),
            Step::Color => {
                any(|old, new| old.colors != new.colors || old.shape != new.shape || old.painted != new.painted)
                    || doc.palette != before.doc.palette
            }
            Step::Export => matches!(ed.dialog, Some(Dialog::Model(_))),
            Step::End => false,
        };
        if is_done {
            self.go_on();
        }
    }
}

impl Editor {
    pub fn start_tour(&mut self) {
        self.enter(Workspace::Model);
        self.tour = Some(Tour::default());
    }

    pub fn end_tour(&mut self) {
        self.tour = None;
        self.settings.tour = false;
    }
}

/// The card with the current step, in the upper left corner of the 3D view. Returns its place.
pub fn show(ctx: &Context, ed: &mut Editor, session: &Session, view: Rect) -> Option<Rect> {
    let mut tour = ed.tour.take()?;
    // A step ends after the mouse button was released, not in the middle of it.
    if !ctx.input(|i| i.pointer.any_down()) {
        tour.watch(ed, session);
    }
    // Windows for exporting and the like need all attention.
    if ed.dialog.is_some() || ed.draw2d.is_some() {
        ed.tour = Some(tour);
        return None;
    }
    let theme = ed.theme();
    let area = Area::new(Id::unique("tour")).order(Order::Middle).constrain_to(view);
    let is_over = area.fixed_pos(view.left_top() + vec2(12.0, 0.0)).show(ctx, |ui| {
        theme.float_frame().inner_margin(14).show(ui, |ui| {
            ui.set_width(WIDTH.min(view.width() - 60.0));
            card(ui, ed, &mut tour, &theme)
        })
    });
    if is_over.inner.inner {
        ed.end_tour();
    } else {
        ed.tour = Some(tour);
    }
    Some(is_over.response.rect)
}

/// Returns whether the tour is over.
fn card(ui: &mut Ui, ed: &mut Editor, tour: &mut Tour, theme: &Theme) -> bool {
    let (i18n, step) = (ed.i18n(), tour.step());
    ui.label(title(i18n.sub("tour", step.id())));
    ui.add(egui::Label::new(RichText::new(i18n.sub("tour.text", step.id())).color(theme.weak)).wrap());
    if step == Step::End {
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| examples(ui, ed));
    }
    ui.add_space(6.0);
    let mut is_over = false;
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 30.0), Layout::right_to_left(Align::Center), |ui| {
        if step == Step::End {
            is_over = primary_button(ui, theme, i18n.t("tour.finish")).clicked();
        } else {
            if ui.button(i18n.t("tour.next")).clicked() {
                tour.go_on();
            }
            let skip = Button::new(RichText::new(i18n.t("tour.skip")).color(theme.weak)).fill(Color32::TRANSPARENT);
            is_over = ui.add(skip).clicked();
        }
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| dots(ui, step, theme));
    });
    is_over
}

/// One dot for every step.
fn dots(ui: &mut Ui, step: Step, theme: &Theme) {
    ui.spacing_mut().item_spacing.x = 5.0;
    for other in &Step::ALL[..Step::ALL.len() - 1] {
        let (rect, _) = ui.allocate_exact_size(vec2(7.0, 7.0), Sense::hover());
        let color = if (*other as usize) <= step as usize { theme.accent } else { theme.hover };
        ui.painter().circle_filled(rect.center(), 3.5, color);
    }
}

/// A button for every example project.
pub fn examples(ui: &mut Ui, ed: &mut Editor) {
    for example in Example::all() {
        if ui.button(example.name.get(ed.i18n().0)).clicked() {
            ed.act(Action::Example(&example.id));
        }
    }
}
