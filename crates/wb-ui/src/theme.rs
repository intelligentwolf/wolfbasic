use egui::{Color32, CornerRadius, Stroke, Visuals};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    ForgeLight,
    ForgeDark,
}

#[derive(Debug, Clone)]
pub struct WolfTheme {
    pub mode: ThemeMode,
    pub canvas_bg: Color32,
    pub panel_bg: Color32,
    pub recessed_bg: Color32,
    pub elevated_bg: Color32,
    pub border: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub brand_accent: Color32,
    pub brand_accent_hover: Color32,
    pub selection_accent: Color32,
    pub grid_dot: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub form_surface: Color32,
    pub form_titlebar: Color32,
    pub form_titlebar_text: Color32,
    pub control_face: Color32,
    pub control_border: Color32,
    pub control_shadow: Color32,
}

impl WolfTheme {
    pub fn from_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::ForgeLight => Self {
                mode,
                canvas_bg: Color32::from_rgb(0xF2, 0xF0, 0xEC),
                panel_bg: Color32::from_rgb(0xFA, 0xF9, 0xF7),
                recessed_bg: Color32::from_rgb(0xE6, 0xE3, 0xDC),
                elevated_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                border: Color32::from_rgb(0xC8, 0xC2, 0xB8),
                text_primary: Color32::from_rgb(0x1E, 0x24, 0x2B),
                text_secondary: Color32::from_rgb(0x4F, 0x5A, 0x66),
                brand_accent: Color32::from_rgb(0xC2, 0x5E, 0x12),
                brand_accent_hover: Color32::from_rgb(0xA6, 0x4E, 0x0C),
                selection_accent: Color32::from_rgb(0x2E, 0x5E, 0x8A),
                grid_dot: Color32::from_rgb(0xB8, 0xB1, 0xA6),
                success: Color32::from_rgb(0x1E, 0x7A, 0x45),
                warning: Color32::from_rgb(0xB0, 0x6A, 0x00),
                danger: Color32::from_rgb(0xB9, 0x2B, 0x2B),
                form_surface: Color32::from_rgb(0xEE, 0xEB, 0xE5),
                form_titlebar: Color32::from_rgb(0x26, 0x35, 0x45),
                form_titlebar_text: Color32::from_rgb(0xF7, 0xF8, 0xFA),
                control_face: Color32::from_rgb(0xF6, 0xF4, 0xF0),
                control_border: Color32::from_rgb(0xAE, 0xA7, 0x9B),
                control_shadow: Color32::from_rgb(0x94, 0x8C, 0x7F),
            },
            ThemeMode::ForgeDark => Self {
                mode,
                canvas_bg: Color32::from_rgb(0x15, 0x19, 0x1E),
                panel_bg: Color32::from_rgb(0x1D, 0x23, 0x2B),
                recessed_bg: Color32::from_rgb(0x11, 0x14, 0x19),
                elevated_bg: Color32::from_rgb(0x26, 0x2E, 0x38),
                border: Color32::from_rgb(0x37, 0x41, 0x4E),
                text_primary: Color32::from_rgb(0xED, 0xF0, 0xF4),
                text_secondary: Color32::from_rgb(0xA5, 0xB0, 0xBD),
                brand_accent: Color32::from_rgb(0xE0, 0x7B, 0x2A),
                brand_accent_hover: Color32::from_rgb(0xF0, 0x8B, 0x3A),
                selection_accent: Color32::from_rgb(0x4A, 0x88, 0xC2),
                grid_dot: Color32::from_rgb(0x3D, 0x47, 0x54),
                success: Color32::from_rgb(0x3F, 0xA8, 0x6B),
                warning: Color32::from_rgb(0xD9, 0x90, 0x26),
                danger: Color32::from_rgb(0xE0, 0x52, 0x52),
                form_surface: Color32::from_rgb(0x22, 0x28, 0x31),
                form_titlebar: Color32::from_rgb(0x1A, 0x24, 0x30),
                form_titlebar_text: Color32::from_rgb(0xED, 0xF0, 0xF4),
                control_face: Color32::from_rgb(0x2D, 0x35, 0x42),
                control_border: Color32::from_rgb(0x4D, 0x59, 0x69),
                control_shadow: Color32::from_rgb(0x11, 0x15, 0x1B),
            },
        }
    }
}

pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode) -> WolfTheme {
    let t = WolfTheme::from_mode(mode);
    let egui_theme = match mode {
        ThemeMode::ForgeLight => egui::Theme::Light,
        ThemeMode::ForgeDark => egui::Theme::Dark,
    };
    ctx.set_theme(egui_theme);
    ctx.style_mut_of(egui_theme, |style| {
        let mut vis = match mode {
            ThemeMode::ForgeLight => Visuals::light(),
            ThemeMode::ForgeDark => Visuals::dark(),
        };
        vis.panel_fill = t.panel_bg;
        vis.window_fill = t.panel_bg;
        vis.extreme_bg_color = t.elevated_bg;
        vis.faint_bg_color = t.recessed_bg;
        vis.override_text_color = Some(t.text_primary);
        vis.selection.bg_fill = t.selection_accent;
        vis.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        vis.widgets.noninteractive.bg_fill = t.panel_bg;
        vis.widgets.noninteractive.bg_stroke = Stroke::new(1.0, t.border);
        vis.widgets.noninteractive.fg_stroke = Stroke::new(1.0, t.text_primary);
        vis.widgets.inactive.bg_fill = t.control_face;
        vis.widgets.inactive.bg_stroke = Stroke::new(1.0, t.control_border);
        vis.widgets.inactive.fg_stroke = Stroke::new(1.0, t.text_primary);
        vis.widgets.hovered.bg_fill = t.elevated_bg;
        vis.widgets.hovered.bg_stroke = Stroke::new(1.0, t.selection_accent);
        vis.widgets.hovered.fg_stroke = Stroke::new(1.0, t.text_primary);
        vis.widgets.active.bg_fill = t.recessed_bg;
        vis.widgets.active.bg_stroke = Stroke::new(1.0, t.brand_accent);
        vis.widgets.active.fg_stroke = Stroke::new(1.0, t.text_primary);
        vis.window_corner_radius = CornerRadius::same(4);
        vis.widgets.noninteractive.corner_radius = CornerRadius::same(3);
        vis.widgets.inactive.corner_radius = CornerRadius::same(3);
        vis.widgets.hovered.corner_radius = CornerRadius::same(3);
        vis.widgets.active.corner_radius = CornerRadius::same(3);

        style.visuals = vis;
        style.spacing.item_spacing = egui::vec2(6.0, 4.0);
        style.spacing.button_padding = egui::vec2(8.0, 4.0);
    });
    t
}

/// Converts a VB6 OLE color (`&H00BBGGRR` or `&H800000xx` system color) to `egui::Color32`.
pub fn ole_color_to_color32(ole: u32, theme: &WolfTheme) -> Color32 {
    if (ole & 0x8000_0000) != 0 {
        let idx = ole & 0xFF;
        return match idx {
            0x05 => theme.elevated_bg,      // vbWindowBackground
            0x08 | 0x12 => theme.text_primary, // vbWindowText / vbButtonText
            0x0F => theme.form_surface,     // vbButtonFace
            0x0D => theme.selection_accent, // vbHighlight
            0x0E => Color32::WHITE,         // vbHighlightText
            0x02 => theme.form_titlebar,    // vbActiveTitleBar
            _ => theme.form_surface,
        };
    }
    let r = (ole & 0xFF) as u8;
    let g = ((ole >> 8) & 0xFF) as u8;
    let b = ((ole >> 16) & 0xFF) as u8;
    Color32::from_rgb(r, g, b)
}
