//! Places the bars, the panels and the 3D view in the window.

use crate::app::App;
use crate::editor::{Editor, LeftTab};
use crate::hints::welcome;
use crate::panels;
use crate::theme::GAP;
use crate::timeline;
use crate::tour;
use crate::uv_view;
use crate::viewport::View;
use crate::workspace::Workspace;
use eframe::egui::{CentralPanel, Frame, Margin, Panel, Rect, Ui, UiBuilder, emath::GuiRounding};
use polyonga_ai::chat::Chat;
use polyonga_core::Session;

const TOP: f32 = 50.0;
const STATUS: f32 = 26.0;

impl App {
    /// Returns the part of the 3D view where messages can appear.
    pub(crate) fn layout(&mut self, ui: &mut Ui, session: &mut Session) -> Rect {
        let theme = self.editor.theme();
        self.chat.receive(&self.editor, session);
        ui.painter().rect_filled(ui.max_rect(), 0.0, theme.base);
        // Every panel keeps its distance to its neighbors and to the window.
        let gap = GAP as i8;
        let bar = theme.panel_frame().inner_margin(Margin::symmetric(12, 0));
        let bar = bar.outer_margin(Margin { bottom: 0, ..Margin::same(gap) });
        Panel::top("top bar").frame(bar).exact_size(TOP + GAP).show_separator_line(false).show(ui, |ui| {
            panels::top_bar(ui, &mut self.editor, session, &mut self.updater);
        });
        let status = Frame::new().inner_margin(Margin::symmetric(18, 0));
        Panel::bottom("status").frame(status).exact_size(STATUS).show_separator_line(false).show(ui, |ui| {
            panels::status(ui, &self.editor, session);
        });
        self.left(ui, session);
        let ed = &mut self.editor;
        if ed.workspace == Workspace::Animate && ed.chosen_clip(session).is_some() {
            let frame = theme.panel_frame().inner_margin(Margin::symmetric(12, 8));
            let frame = frame.outer_margin(Margin { top: 0, bottom: 0, ..Margin::same(gap) });
            let highest = (ui.available_height() * 0.5).max(130.0);
            let below = Panel::bottom("timeline").frame(frame).show_separator_line(false);
            below.default_size(196.0).size_range(120.0..=highest).show(ui, |ui| timeline::show(ui, ed, session));
        }
        if panels::has_inspector(ed) {
            let frame = theme.panel_frame().inner_margin(10).outer_margin(side(ed, session, true));
            let width = panels::inspector_width(ed, ui.ctx().content_rect().width());
            let right = Panel::right("inspector").frame(frame).exact_size(width + GAP).show_separator_line(false);
            right.show(ui, |ui| panels::inspector(ui, ed, session));
        }
        let around = Margin { bottom: side(ed, session, true).bottom, ..Margin::same(gap) };
        let view = CentralPanel::no_frame().frame(Frame::new().outer_margin(around));
        view.show(ui, |ui| self.view(ui, session)).inner
    }

    fn left(&mut self, ui: &mut Ui, session: &mut Session) {
        let toolbox = self.toolbox();
        let ed = &mut self.editor;
        // Leaves at least half of a small window to the 3D view.
        let widest = (ui.available_width() * 0.24).clamp(190.0, 420.0);
        let frame = ed.theme().panel_frame().outer_margin(side(ed, session, false));
        let left = Panel::left("left").frame(frame).show_separator_line(false);
        left.default_size(290.0 + GAP).size_range(190.0 + GAP..=widest + GAP).show(ui, |ui| {
            panels::rail(ui, ed);
            let renderer = self.viewport.renderer();
            match ed.left_tab {
                LeftTab::Add => panels::library(ui, ed, session, &mut self.thumbnails, renderer),
                LeftTab::Scene => panels::outliner(ui, ed, session),
                LeftTab::Colors => panels::colors(ui, ed, session),
                LeftTab::Bones => panels::bones(ui, ed, session),
                LeftTab::Clips => panels::clips(ui, ed, session),
                LeftTab::Chat => {
                    let repaint = ui.ctx().clone();
                    let start = move |provider| Chat::start(provider, toolbox, move || repaint.request_repaint());
                    self.chat.show(ui, ed, session, start);
                }
            }
        });
    }

    /// The 3D view with everything that floats over it.
    fn view(&mut self, ui: &mut Ui, session: &mut Session) -> Rect {
        let ed = &mut self.editor;
        let all = ui.available_rect_before_wrap().round_ui();
        let (space, flat) = uv_view::split(ed, all);
        let mut rect = self.viewport.show(&mut ui.new_child(UiBuilder::new().max_rect(space)), ed, session);
        ui.advance_cursor_after_rect(all);
        uv_view::follow(ed, session);
        if let Some(flat) = flat {
            uv_view::show(ui, ed, session, flat);
        }
        let view = View { rect, camera: ed.camera };
        // The Color workspace has its palette on the left.
        if ed.workspace == Workspace::Model {
            rect.max.y = panels::palette(ui.ctx(), ed, session, rect).top();
        }
        rect.max.y -= 8.0;
        if session.doc().objects().is_empty()
            && session.doc().references().is_empty()
            && ed.placing.is_none()
            && ed.tour.is_none()
        {
            welcome(ui, ed, rect);
        }
        let tools = panels::tools(ui.ctx(), ed, session, rect);
        if !panels::has_inspector(ed) {
            panels::inspector_button(ui.ctx(), ed, rect);
        }
        panels::alone_bar(ui.ctx(), ed, rect);
        let below_tools = rect.with_min_y(tools + 8.0);
        panels::morph_bar(ui.ctx(), ed, session, below_tools);
        let card = tour::show(ui.ctx(), ed, session, below_tools);
        panels::quick_bar(ui.ctx(), ed, session, &view, below_tools, card);
        rect
    }
}

/// Space around a panel at the side of the window. The status bar and the timeline are close
/// enough below it.
fn side(ed: &Editor, session: &Session, is_right: bool) -> Margin {
    let has_timeline = is_right && ed.workspace == Workspace::Animate && ed.chosen_clip(session).is_some();
    let (left, right) = if is_right { (0, GAP as i8) } else { (GAP as i8, 0) };
    Margin { left, right, top: GAP as i8, bottom: if has_timeline { GAP as i8 } else { 0 } }
}
