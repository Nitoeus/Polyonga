use crate::actions::Action;
use crate::editor::Editor;
use crate::theme::bold;
use crate::widgets::{card, check, number, percent, tabs, tint_button, title};
use eframe::egui::{Align, Layout, ProgressBar, RichText, Ui, vec2};
use polyonga_core::{BAKE_SIZES, Session};
use std::time::Duration;

/// Part of the picture that the pieces usually cover.
const COVERED: f32 = 0.6;

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &Session) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let progress = ed.baking.as_ref().and_then(|b| b.progress());
    ui.horizontal(|ui| {
        ui.label(RichText::new(i18n.t("bake.title")).font(bold(15.0)));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button(i18n.t("action.cancel")).clicked() {
                ed.act(Action::ToggleBaking);
            }
        });
    });
    let area = if progress.is_none() { ed.bake_area(session) } else { 0.0 };
    ui.add_enabled_ui(progress.is_none(), |ui| {
        let plan = &mut ed.uv.bake;
        card(ui, &theme, |ui| {
            ui.label(title(i18n.t("bake.size")));
            let names = BAKE_SIZES.map(|s| s.to_string());
            let sizes: [_; 3] = std::array::from_fn(|i| (BAKE_SIZES[i], names[i].as_str()));
            tabs(ui, &theme, &mut plan.size, &sizes);
            if area > 0.0 {
                let density = plan.size as f32 * (COVERED / area).sqrt();
                let text = format!("≈ {} {}", i18n.number(density.round() as usize), i18n.t("bake.density"));
                ui.label(RichText::new(text).small().weak());
            }
        });
        card(ui, &theme, |ui| {
            check(ui, &theme, &mut plan.colors, i18n.t("bake.colors"));
            check(ui, &theme, &mut plan.shadow, i18n.t("bake.shadow"));
            if plan.shadow {
                percent(ui, i18n.t("painting.strength"), &mut plan.strength, 1);
                number(ui, i18n.t("bake.distance"), &mut plan.distance, 0.01, 0.01..=100.0);
            }
        });
        ui.label(RichText::new(i18n.t("bake.hint")).small().weak());
    });
    if let Some(part) = progress {
        ui.add(ProgressBar::new(part).fill(theme.accent).desired_height(8.0));
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    } else {
        let is_ready = area > 0.0 && (ed.uv.bake.colors || ed.uv.bake.shadow);
        let size = vec2(ui.available_width(), 32.0);
        let start = |ui: &mut Ui| ui.add_sized(size, tint_button(&theme, i18n.t("bake.start")));
        if ui.add_enabled_ui(is_ready, start).inner.clicked() {
            let ctx = ui.ctx().clone();
            let result = ed.start_baking(session, move || ctx.request_repaint());
            ed.report(result);
        }
    }
}
