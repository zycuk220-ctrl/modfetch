//! Палитра и стили: две минималистичные монохромные темы — тёмная и светлая.

use eframe::egui::style::WidgetVisuals;
use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle, Vec2,
    Visuals,
};

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub panel: Color32,
    pub panel_alt: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub accent_hover: Color32,
    pub accent_active: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub chip_bg: Color32,
}

impl Palette {
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                dark,
                bg: Color32::from_rgb(9, 9, 11),
                panel: Color32::from_rgb(17, 17, 20),
                panel_alt: Color32::from_rgb(28, 28, 33),
                border: Color32::from_rgb(39, 39, 42),
                text: Color32::from_rgb(250, 250, 250),
                muted: Color32::from_rgb(161, 161, 170),
                faint: Color32::from_rgb(113, 113, 122),
                accent: Color32::from_rgb(250, 250, 250),
                on_accent: Color32::from_rgb(9, 9, 11),
                accent_hover: Color32::from_rgb(228, 228, 231),
                accent_active: Color32::from_rgb(212, 212, 216),
                success: Color32::from_rgb(74, 222, 128),
                warning: Color32::from_rgb(251, 191, 36),
                danger: Color32::from_rgb(248, 113, 113),
                chip_bg: Color32::from_rgb(28, 28, 33),
            }
        } else {
            Self {
                dark,
                bg: Color32::from_rgb(255, 255, 255),
                panel: Color32::from_rgb(250, 250, 250),
                panel_alt: Color32::from_rgb(244, 244, 245),
                border: Color32::from_rgb(228, 228, 231),
                text: Color32::from_rgb(24, 24, 27),
                muted: Color32::from_rgb(82, 82, 91),
                faint: Color32::from_rgb(113, 113, 122),
                accent: Color32::from_rgb(24, 24, 27),
                on_accent: Color32::from_rgb(255, 255, 255),
                accent_hover: Color32::from_rgb(39, 39, 42),
                accent_active: Color32::from_rgb(63, 63, 70),
                success: Color32::from_rgb(21, 128, 61),
                warning: Color32::from_rgb(180, 83, 9),
                danger: Color32::from_rgb(185, 28, 28),
                chip_bg: Color32::from_rgb(244, 244, 245),
            }
        }
    }

    /// Цвет фона при наведении на нейтральный элемент.
    pub fn hover_bg(&self) -> Color32 {
        blend(
            self.panel_alt,
            self.accent,
            if self.dark { 0.09 } else { 0.06 },
        )
    }

    /// Цвет фона нажатого нейтрального элемента.
    pub fn active_bg(&self) -> Color32 {
        blend(
            self.panel_alt,
            self.accent,
            if self.dark { 0.15 } else { 0.11 },
        )
    }

    /// Полупрозрачный оттенок цвета на фоне панели (для плашек).
    pub fn tint(&self, color: Color32, amount: f32) -> Color32 {
        blend(self.panel, color, amount)
    }
}

pub fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

fn visuals(p: &Palette) -> Visuals {
    let mut v = if p.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    v.dark_mode = p.dark;
    v.override_text_color = Some(p.text);
    v.panel_fill = p.bg;
    v.window_fill = p.panel;
    v.window_stroke = Stroke::new(1.0_f32, p.border);
    v.window_corner_radius = CornerRadius::same(16);
    v.menu_corner_radius = CornerRadius::same(12);
    v.window_shadow = Shadow {
        offset: [0, 14],
        blur: 36,
        spread: 0,
        color: Color32::from_black_alpha(if p.dark { 130 } else { 38 }),
    };
    v.popup_shadow = Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(if p.dark { 120 } else { 32 }),
    };
    v.extreme_bg_color = p.panel;
    v.faint_bg_color = p.panel_alt;
    v.code_bg_color = p.panel_alt;
    v.hyperlink_color = p.text;
    v.warn_fg_color = p.warning;
    v.error_fg_color = p.danger;
    v.selection = egui::style::Selection {
        bg_fill: p.tint(p.accent, 0.22),
        stroke: Stroke::new(1.0_f32, p.text),
    };

    let radius = CornerRadius::same(9);
    let w = &mut v.widgets;
    w.noninteractive = WidgetVisuals {
        bg_fill: p.panel,
        weak_bg_fill: p.panel,
        bg_stroke: Stroke::new(1.0_f32, p.border),
        fg_stroke: Stroke::new(1.0_f32, p.text),
        corner_radius: radius,
        expansion: 0.0,
    };
    w.inactive = WidgetVisuals {
        bg_fill: p.panel_alt,
        weak_bg_fill: p.panel_alt,
        bg_stroke: Stroke::new(1.0_f32, p.border),
        fg_stroke: Stroke::new(1.0_f32, p.text),
        corner_radius: radius,
        expansion: 0.0,
    };
    w.hovered = WidgetVisuals {
        bg_fill: p.hover_bg(),
        weak_bg_fill: p.hover_bg(),
        bg_stroke: Stroke::new(1.0_f32, p.faint),
        fg_stroke: Stroke::new(1.0_f32, p.text),
        corner_radius: radius,
        expansion: 0.0,
    };
    w.active = WidgetVisuals {
        bg_fill: p.active_bg(),
        weak_bg_fill: p.active_bg(),
        bg_stroke: Stroke::new(1.0_f32, p.faint),
        fg_stroke: Stroke::new(1.0_f32, p.text),
        corner_radius: radius,
        expansion: 0.0,
    };
    w.open = WidgetVisuals {
        bg_fill: p.active_bg(),
        weak_bg_fill: p.active_bg(),
        bg_stroke: Stroke::new(1.0_f32, p.faint),
        fg_stroke: Stroke::new(1.0_f32, p.text),
        corner_radius: radius,
        expansion: 0.0,
    };

    v
}

fn build_style(p: &Palette) -> egui::Style {
    let mut style = egui::Style {
        visuals: visuals(p),
        text_styles: [
            (
                TextStyle::Heading,
                FontId::new(22.0, FontFamily::Proportional),
            ),
            (TextStyle::Body, FontId::new(14.5, FontFamily::Proportional)),
            (
                TextStyle::Button,
                FontId::new(14.0, FontFamily::Proportional),
            ),
            (
                TextStyle::Small,
                FontId::new(12.0, FontFamily::Proportional),
            ),
            (
                TextStyle::Monospace,
                FontId::new(13.0, FontFamily::Monospace),
            ),
        ]
        .into(),
        ..Default::default()
    };
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 7.0);
    style.spacing.menu_margin = Margin::same(8);
    style.spacing.window_margin = Margin::same(18);
    style.spacing.scroll = egui::style::ScrollStyle::thin();
    style
}

/// Применить тему ко всему приложению.
pub fn apply(ctx: &egui::Context, dark: bool) {
    let p = Palette::new(dark);
    let style = build_style(&p);
    if dark {
        ctx.set_theme(egui::ThemePreference::Dark);
        ctx.set_style_of(egui::Theme::Dark, style);
    } else {
        ctx.set_theme(egui::ThemePreference::Light);
        ctx.set_style_of(egui::Theme::Light, style);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn themes_are_inverted() {
        let light = Palette::new(false);
        let dark = Palette::new(true);
        assert!(light.bg.r() > 240 && dark.bg.r() < 20);
        assert!(light.text.r() < 40 && dark.text.r() > 240);
        assert!(light.chip_bg.r() > 200 && dark.chip_bg.r() < 60);
    }

    #[test]
    fn blends_colors() {
        let a = Color32::from_rgb(0, 0, 0);
        let b = Color32::from_rgb(100, 200, 50);
        assert_eq!(blend(a, b, 0.0), a);
        assert_eq!(blend(a, b, 1.0), b);
        assert_eq!(blend(a, b, 0.5), Color32::from_rgb(50, 100, 25));
    }

    #[test]
    fn hover_is_visibly_different_from_base() {
        for dark in [false, true] {
            let p = Palette::new(dark);
            assert_ne!(p.hover_bg(), p.panel_alt);
            assert_ne!(p.active_bg(), p.hover_bg());
        }
    }
}
