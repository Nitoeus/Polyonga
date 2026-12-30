use crate::theme::Theme;
use eframe::egui::{self, Align2, Area, Id, Order, RichText};
use std::time::{Duration, Instant};

const LIFETIME: Duration = Duration::from_secs(5);
const MAX_VISIBLE: usize = 4;

struct Toast {
    text: String,
    is_error: bool,
    born: Instant,
}

impl Toast {
    /// Long messages stay longer, one second for every 20 letters.
    fn lifetime(&self) -> Duration {
        LIFETIME + Duration::from_secs(self.text.chars().count().saturating_sub(60) as u64 / 20)
    }
}

/// Short messages at the bottom of the 3D view.
#[derive(Default)]
pub struct Toasts(Vec<Toast>);

impl Toasts {
    pub fn info(&mut self, text: impl Into<String>) {
        self.push(text.into(), false);
    }

    pub fn error(&mut self, text: impl Into<String>) {
        let text = text.into();
        polyonga_core::log::write(&text);
        self.push(text, true);
    }

    fn push(&mut self, text: String, is_error: bool) {
        // A repeated message only stays longer.
        self.0.retain(|t| t.text != text);
        self.0.push(Toast { text, is_error, born: Instant::now() });
        if self.0.len() > MAX_VISIBLE {
            self.0.remove(0);
        }
    }

    pub fn last(&self) -> Option<&str> {
        self.0.last().map(|t| t.text.as_str())
    }

    pub fn show(&mut self, ctx: &egui::Context, theme: &Theme, view: egui::Rect) {
        self.0.retain(|t| t.born.elapsed() < t.lifetime());
        if self.0.is_empty() {
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(250));
        Area::new(Id::unique("toasts"))
            .order(Order::Tooltip)
            .interactable(false)
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(view.center_bottom())
            .show(ctx, |ui| {
                // As wide as the longest message, not wider.
                let font = egui::TextStyle::Body.resolve(ui.style());
                let limit = view.width().min(520.0) - 28.0;
                let measure =
                    |t: &Toast| ui.painter().layout(t.text.clone(), font.clone(), theme.text, limit).size().x.ceil();
                let width = self.0.iter().map(measure).fold(0.0, f32::max);
                ui.set_max_width(width + 30.0);
                ui.vertical_centered(|ui| {
                    for toast in &self.0 {
                        let color = if toast.is_error { theme.danger } else { theme.text };
                        theme.float_frame().inner_margin(egui::Margin::symmetric(14, 9)).show(ui, |ui| {
                            ui.label(RichText::new(&toast.text).color(color));
                        });
                    }
                });
            });
    }
}
