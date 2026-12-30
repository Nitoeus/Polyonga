//! Design tokens. Surfaces are separated by contrast, spacing and soft shadows, and edges that are barely lighter.

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle, vec2};

pub const RADIUS: u8 = 8;
/// Corners of the panels around the 3D view.
pub const PANEL_RADIUS: u8 = 10;
/// Font family of titles, installed by `fonts`.
pub const BOLD: &str = "bold";
pub const GAP: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub dark: bool,
    /// Behind the panels.
    pub base: Color32,
    pub panel: Color32,
    /// Outline of panels, hardly different from their surface.
    pub panel_edge: Color32,
    /// Controls and cards on a panel.
    pub raised: Color32,
    pub hover: Color32,
    /// Group of settings on a panel, and the controls on such a card.
    pub card: Color32,
    pub card_edge: Color32,
    pub field: Color32,
    /// Text fields and wells.
    pub sunken: Color32,
    pub sunken_edge: Color32,
    /// Outline of what floats over other things: dialogs, menus and tools.
    pub float_edge: Color32,
    pub text: Color32,
    pub weak: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    /// What is switched on. The solid accent is kept for the one main action.
    pub tint: Color32,
    pub on_tint: Color32,
    /// Selection in the 3D view; has to stand out from green models and the green axis.
    pub selected: Color32,
    pub danger: Color32,
    pub good: Color32,
    /// 3D view background and grid.
    pub sky: Color32,
    pub grid: Color32,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

impl Theme {
    pub const DARK: Self = Self {
        dark: true,
        base: rgb(0x0e1013),
        panel: rgb(0x1d2027),
        panel_edge: rgb(0x23262e),
        raised: rgb(0x2a2e38),
        hover: rgb(0x363b48),
        card: rgb(0x262a33),
        card_edge: rgb(0x2c303a),
        field: rgb(0x191c22),
        sunken: rgb(0x16181e),
        sunken_edge: rgb(0x1c1f26),
        float_edge: rgb(0x2a2e37),
        text: rgb(0xe8eaf0),
        weak: rgb(0x9aa1b1),
        accent: rgb(0x45c9a5),
        on_accent: rgb(0x06241d),
        tint: rgb(0x24423d),
        on_tint: rgb(0x6fdcbd),
        selected: rgb(0xffa640),
        danger: rgb(0xff6b62),
        good: rgb(0x5fd08a),
        sky: rgb(0x2c313c),
        grid: rgb(0x7b8498),
    };

    pub const LIGHT: Self = Self {
        dark: false,
        base: rgb(0xd2d7e0),
        panel: rgb(0xf0f2f6),
        panel_edge: rgb(0xe8ebf1),
        raised: rgb(0xe3e6ed),
        hover: rgb(0xd5dae4),
        card: rgb(0xffffff),
        card_edge: rgb(0xebeef3),
        field: rgb(0xedf0f5),
        sunken: rgb(0xffffff),
        sunken_edge: rgb(0xe8ebf1),
        float_edge: rgb(0xe4e8ee),
        text: rgb(0x20242e),
        weak: rgb(0x5d6578),
        accent: rgb(0x0f7f6b),
        on_accent: rgb(0xffffff),
        tint: rgb(0xcfe7e1),
        on_tint: rgb(0x0a5c4d),
        selected: rgb(0xd96a00),
        danger: rgb(0xc9302c),
        good: rgb(0x1f8a4c),
        sky: rgb(0xe6eaf1),
        grid: rgb(0x8790a5),
    };

    pub fn of(dark: bool) -> Self {
        if dark { Self::DARK } else { Self::LIGHT }
    }

    pub fn shadow(&self) -> Shadow {
        Shadow {
            offset: [0, 6],
            blur: 22,
            spread: 0,
            color: Color32::from_black_alpha(if self.dark { 110 } else { 45 }),
        }
    }

    pub fn panel_frame(&self) -> egui::Frame {
        egui::Frame::new()
            .fill(self.panel)
            .stroke(Stroke::new(1.0, self.panel_edge))
            .corner_radius(PANEL_RADIUS)
            .inner_margin(Margin::same(12))
    }

    /// Floating surface over the 3D view.
    pub fn float_frame(&self) -> egui::Frame {
        egui::Frame::new()
            .fill(self.panel)
            .stroke(Stroke::new(1.0, self.float_edge))
            .corner_radius(CornerRadius::same(RADIUS + 4))
            .inner_margin(Margin::same(6))
            .shadow(self.shadow())
    }

    pub fn dialog_frame(&self) -> egui::Frame {
        self.float_frame().corner_radius(CornerRadius::same(14)).inner_margin(Margin::same(20))
    }

    pub fn apply(&self, ctx: &egui::Context) {
        ctx.set_theme(if self.dark { egui::Theme::Dark } else { egui::Theme::Light });
        ctx.all_styles_mut(|style| self.fill_style(style));
    }

    fn fill_style(&self, style: &mut egui::Style) {
        let font = |size| FontId::new(size, FontFamily::Proportional);
        style.text_styles.insert(TextStyle::Heading, bold(18.0));
        style.text_styles.insert(TextStyle::Body, font(13.5));
        style.text_styles.insert(TextStyle::Button, font(13.5));
        style.text_styles.insert(TextStyle::Small, font(11.5));
        style.interaction.selectable_labels = false;
        style.interaction.tooltip_delay = 0.4;
        let spacing = &mut style.spacing;
        spacing.item_spacing = vec2(6.0, 6.0);
        spacing.button_padding = vec2(10.0, 5.0);
        spacing.interact_size = vec2(34.0, 28.0);
        spacing.window_margin = Margin::same(16);
        spacing.menu_margin = Margin::same(6);
        spacing.slider_width = 120.0;
        spacing.combo_width = 90.0;

        let visuals = &mut style.visuals;
        visuals.dark_mode = self.dark;
        visuals.override_text_color = None;
        visuals.weak_text_color = Some(self.weak);
        visuals.panel_fill = self.panel;
        visuals.window_fill = self.panel;
        visuals.window_stroke = Stroke::new(1.0, self.float_edge);
        visuals.window_corner_radius = CornerRadius::same(12);
        visuals.menu_corner_radius = CornerRadius::same(RADIUS + 2);
        visuals.window_shadow = self.shadow();
        visuals.popup_shadow = self.shadow();
        visuals.extreme_bg_color = self.sunken;
        visuals.text_edit_bg_color = Some(self.sunken);
        visuals.faint_bg_color = self.raised;
        visuals.code.bg_color = self.raised;
        visuals.hyperlink_color = self.accent;
        visuals.warn_fg_color = self.accent;
        visuals.error_fg_color = self.danger;
        visuals.selection.bg_fill = self.accent.gamma_multiply(if self.dark { 0.35 } else { 0.25 });
        visuals.selection.stroke = Stroke::new(1.0, self.text);
        visuals.slider_trailing_fill = true;
        visuals.indent_has_left_vline = false;

        let widgets = &mut visuals.widgets;
        let parts = [
            (&mut widgets.noninteractive, self.panel, self.text),
            (&mut widgets.inactive, self.raised, self.text),
            (&mut widgets.hovered, self.hover, self.text),
            (&mut widgets.active, self.hover, self.text),
            (&mut widgets.open, self.hover, self.text),
        ];
        for (widget, fill, text) in parts {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.bg_stroke = Stroke::NONE;
            widget.fg_stroke = Stroke::new(1.2, text);
            widget.corner_radius = CornerRadius::same(RADIUS);
            widget.expansion = 0.0;
        }
        // Slider rails and check boxes sit directly on a panel.
        visuals.widgets.inactive.bg_fill = self.hover;
    }
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(BOLD.into()))
}

/// sRGB components from 0 to 1 for the renderer.
pub fn to_array(color: Color32) -> [f32; 3] {
    [color.r(), color.g(), color.b()].map(|c| f32::from(c) / 255.0)
}

pub fn line_color(color: Color32, alpha: f32) -> [f32; 4] {
    let [r, g, b] = to_array(color);
    [r, g, b, alpha]
}
