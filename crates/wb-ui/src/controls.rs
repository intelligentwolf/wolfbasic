use crate::icons::{ToolKind, paint_tool_icon};
use crate::theme::{WolfTheme, ole_color_to_color32};
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::collections::HashMap;
use wb_runtime::browser::{
    BoxStyle, DocBlock, FormFieldKind, ImageSlot, InlineSpan, NavItem, WebBrowserState,
};
use wb_runtime::forms::{DrawCommand, RuntimeControl, RuntimeForm, is_tab_control};
use wb_runtime::Variant;
use wb_syntax::twips_to_px;

#[derive(Debug, Clone)]
pub enum UiEvent {
    Click {
        form: String,
        control: String,
        index: Option<i64>,
    },
    DblClick {
        form: String,
        control: String,
        index: Option<i64>,
    },
    Change {
        form: String,
        control: String,
        index: Option<i64>,
        text: String,
    },
    CheckChanged {
        form: String,
        control: String,
        index: Option<i64>,
        value: i64,
    },
    OptionSelected {
        form: String,
        control: String,
        index: Option<i64>,
    },
    ListClick {
        form: String,
        control: String,
        index: Option<i64>,
        list_index: i64,
    },
    ScrollChange {
        form: String,
        control: String,
        index: Option<i64>,
        value: i64,
    },
    Scroll {
        form: String,
        control: String,
        index: Option<i64>,
    },
    DropDown {
        form: String,
        control: String,
        index: Option<i64>,
    },
    FocusGained {
        form: String,
        control_id: usize,
    },
    KeyPress {
        form: String,
        control: Option<(String, Option<i64>)>,
        key_ascii: i16,
    },
    KeyDown {
        form: String,
        control: Option<(String, Option<i64>)>,
        key_code: i16,
        shift: i16,
    },
    KeyUp {
        form: String,
        control: Option<(String, Option<i64>)>,
        key_code: i16,
        shift: i16,
    },
    MouseDown {
        form: String,
        control: String,
        index: Option<i64>,
        button: i16,
        shift: i16,
        x: f32,
        y: f32,
    },
    MouseMove {
        form: String,
        control: String,
        index: Option<i64>,
        button: i16,
        shift: i16,
        x: f32,
        y: f32,
    },
    MouseUp {
        form: String,
        control: String,
        index: Option<i64>,
        button: i16,
        shift: i16,
        x: f32,
        y: f32,
    },
    GridRowColChange {
        form: String,
        control: String,
        index: Option<i64>,
        last_row: usize,
        last_col: usize,
        new_row: usize,
    },
    GridHeadClick {
        form: String,
        control: String,
        index: Option<i64>,
        col_idx: usize,
    },
    GridCellEdited {
        form: String,
        control: String,
        index: Option<i64>,
        row_idx: usize,
        col_idx: usize,
        new_val: String,
    },
    DataNavigate {
        form: String,
        control_id: usize,
        action: i16,
    },
    ListViewItemClick {
        form: String,
        control: String,
        index: Option<i64>,
        control_id: usize,
        item_idx: usize,
    },
    ListViewColumnClick {
        form: String,
        control: String,
        index: Option<i64>,
        control_id: usize,
        col_idx: usize,
    },
    TreeViewNodeClick {
        form: String,
        control: String,
        index: Option<i64>,
        control_id: usize,
        node_id: usize,
    },
    TreeViewExpand {
        form: String,
        control: String,
        index: Option<i64>,
        control_id: usize,
        node_id: usize,
        expanded: bool,
    },
    TabClick {
        form: String,
        control: String,
        index: Option<i64>,
    },
    StatusPanelClick {
        form: String,
        control: String,
        index: Option<i64>,
        control_id: usize,
        panel_idx: usize,
    },
    FormMouseDown {
        form: String,
        button: i16,
        shift: i16,
        x: f32,
        y: f32,
    },
    FormMouseMove {
        form: String,
        button: i16,
        shift: i16,
        x: f32,
        y: f32,
    },
    FormMouseUp {
        form: String,
        button: i16,
        shift: i16,
        x: f32,
        y: f32,
    },
    FormClick {
        form: String,
    },
    FormDblClick {
        form: String,
    },
    FormResize {
        form: String,
    },
    BrowserNavigate {
        form: String,
        control_id: usize,
        url: String,
    },
    BrowserBack {
        form: String,
        control_id: usize,
    },
    BrowserForward {
        form: String,
        control_id: usize,
    },
    BrowserRefresh {
        form: String,
        control_id: usize,
    },
    BrowserStop {
        form: String,
        control_id: usize,
    },
    BrowserHome {
        form: String,
        control_id: usize,
    },
    BrowserSubmitForm {
        form: String,
        control_id: usize,
        form_idx: usize,
        submit_field_idx: Option<usize>,
    },
}

#[derive(Debug, Clone)]
pub struct TabStripLayout {
    pub tab_rects: Vec<(usize, Rect)>,
    pub body_rect: Rect,
}

/// Computes individual tab header rectangles and the remaining body rectangle for `TabStrip` / `SSTab`.
/// Honors `placement` (0 Top, 1 Bottom, 2 Left, 3 Right), `multirow`, `tabfixedwidth`, and `tabfixedheight`.
pub fn compute_tabstrip_layout(ctrl: &RuntimeControl, rect: Rect) -> TabStripLayout {
    let placement = ctrl.get_i64("placement", 0);
    let multirow = ctrl.get_bool("multirow", false);
    let fixed_w = twips_to_px(ctrl.get_i64("tabfixedwidth", 0));
    let fixed_h = twips_to_px(ctrl.get_i64("tabfixedheight", 0));
    let font_pt = ctrl
        .props
        .get("fontsize")
        .and_then(|v| v.to_double().ok())
        .unwrap_or(9.5)
        .clamp(7.0, 36.0) as f32;
    let default_tab_h = (font_pt + 15.0).clamp(22.0, 36.0);
    let tab_h = if fixed_h > 0.0 {
        fixed_h.clamp(16.0, rect.height().max(16.0))
    } else {
        default_tab_h
    };
    let mut tab_rects = Vec::with_capacity(ctrl.tabs.len());

    if ctrl.tabs.is_empty() {
        return TabStripLayout {
            tab_rects,
            body_rect: rect,
        };
    }

    let is_vertical = matches!(placement, 2 | 3);
    if !is_vertical {
        // Horizontal strips (Top = 0, Bottom = 1)
        let max_w = (rect.width() - 4.0).max(24.0);
        let mut rows: Vec<Vec<(usize, f32)>> = vec![Vec::new()];
        let mut cur_x = 0.0f32;
        for (ti, tab) in ctrl.tabs.iter().enumerate() {
            let natural = (tab.caption.chars().count() as f32 * (font_pt * 0.72 + 1.0) + 22.0)
                .clamp(48.0, 180.0);
            let tw = if fixed_w > 0.0 {
                fixed_w.clamp(28.0, max_w)
            } else {
                natural.min(max_w)
            };
            if multirow && !rows.last().unwrap().is_empty() && cur_x + tw > max_w {
                rows.push(Vec::new());
                cur_x = 0.0;
            }
            rows.last_mut().unwrap().push((ti, tw));
            cur_x += tw + 2.0;
        }
        let strip_h = (rows.len() as f32 * tab_h).min(rect.height().max(tab_h));
        let body_rect = if placement == 1 {
            // Bottom
            Rect::from_min_max(
                rect.left_top(),
                Pos2::new(rect.right(), (rect.bottom() - strip_h).max(rect.top())),
            )
        } else {
            // Top
            Rect::from_min_max(
                Pos2::new(rect.left(), (rect.top() + strip_h).min(rect.bottom())),
                rect.right_bottom(),
            )
        };
        for (ri, row) in rows.iter().enumerate() {
            let y = if placement == 1 {
                // Bottom: active row closest to body (ri=0 nearest body)
                body_rect.bottom() + ri as f32 * tab_h
            } else {
                // Top: last row nearest body
                rect.top() + (rows.len() - 1 - ri) as f32 * tab_h
            };
            let mut x = rect.left() + 2.0;
            for &(ti, tw) in row {
                if !multirow && x + 8.0 >= rect.right() {
                    break;
                }
                let w = tw.min((rect.right() - x).max(0.0));
                let tr = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, tab_h));
                tab_rects.push((ti, tr));
                x += w + 2.0;
            }
        }
        tab_rects.sort_by_key(|(ti, _)| *ti);
        TabStripLayout {
            tab_rects,
            body_rect,
        }
    } else {
        // Vertical strips (Left = 2, Right = 3)
        let col_w = if fixed_w > 0.0 {
            fixed_w.clamp(44.0, (rect.width() * 0.6).max(44.0))
        } else {
            ctrl.tabs
                .iter()
                .map(|t| (t.caption.chars().count() as f32 * (font_pt * 0.72 + 1.0) + 20.0).clamp(60.0, 140.0))
                .fold(64.0f32, f32::max)
                .min((rect.width() * 0.5).max(52.0))
        };
        let max_h = (rect.height() - 4.0).max(20.0);
        let mut cols: Vec<Vec<usize>> = vec![Vec::new()];
        let mut cur_y = 0.0f32;
        for ti in 0..ctrl.tabs.len() {
            if multirow && !cols.last().unwrap().is_empty() && cur_y + tab_h > max_h {
                cols.push(Vec::new());
                cur_y = 0.0;
            }
            cols.last_mut().unwrap().push(ti);
            cur_y += tab_h + 2.0;
        }
        let strip_w = (cols.len() as f32 * col_w).min(rect.width().max(col_w));
        let body_rect = if placement == 3 {
            // Right
            Rect::from_min_max(
                rect.left_top(),
                Pos2::new((rect.right() - strip_w).max(rect.left()), rect.bottom()),
            )
        } else {
            // Left
            Rect::from_min_max(
                Pos2::new((rect.left() + strip_w).min(rect.right()), rect.top()),
                rect.right_bottom(),
            )
        };
        for (ci, col) in cols.iter().enumerate() {
            let x = if placement == 3 {
                body_rect.right() + ci as f32 * col_w
            } else {
                rect.left() + (cols.len() - 1 - ci) as f32 * col_w
            };
            let mut y = rect.top() + 2.0;
            for &ti in col {
                if !multirow && y + 8.0 >= rect.bottom() {
                    break;
                }
                let h = tab_h.min((rect.bottom() - y).max(0.0));
                let tr = Rect::from_min_size(Pos2::new(x, y), Vec2::new(col_w, h));
                tab_rects.push((ti, tr));
                y += h + 2.0;
            }
        }
        tab_rects.sort_by_key(|(ti, _)| *ti);
        TabStripLayout {
            tab_rects,
            body_rect,
        }
    }
}

/// Parses VB6 `&` accelerator mnemonics (e.g. `"&Save"` -> `("Save", Some(0))`, `"A && B"` -> `("A & B", None)`).
pub fn parse_vb_mnemonic(text: &str, enabled: bool) -> (String, Option<usize>) {
    if !enabled {
        return (text.to_string(), None);
    }
    let mut out = String::with_capacity(text.len());
    let mut underline_char_idx: Option<usize> = None;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '&' {
            if let Some(&next) = chars.peek() {
                if next == '&' {
                    chars.next();
                    out.push('&');
                } else {
                    if underline_char_idx.is_none() {
                        underline_char_idx = Some(out.chars().count());
                    }
                    chars.next();
                    out.push(next);
                }
            } else {
                out.push('&');
            }
        } else {
            out.push(ch);
        }
    }
    (out, underline_char_idx)
}

#[derive(Debug, Clone)]
struct TextStyle {
    font: FontId,
    color: Color32,
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    use_mnemonic: bool,
    wrap_width: Option<f32>,
}

impl TextStyle {
    fn from_control(ctrl: &RuntimeControl, color: Color32) -> Self {
        let font_size = ctrl
            .props
            .get("fontsize")
            .and_then(|v| v.to_double().ok())
            .unwrap_or(9.5)
            .clamp(6.0, 72.0) as f32
            + 3.0;
        let font_name_low = ctrl.get_str("fontname").to_ascii_lowercase();
        let font = if font_name_low.contains("mono")
            || font_name_low.contains("courier")
            || font_name_low.contains("consolas")
            || font_name_low.contains("fira")
            || font_name_low.contains("jetbrains")
        {
            FontId::monospace(font_size)
        } else {
            FontId::proportional(font_size)
        };
        Self {
            font,
            color,
            bold: ctrl.get_bool("fontbold", false),
            italic: ctrl.get_bool("fontitalic", false),
            underline: ctrl.get_bool("fontunderline", false),
            strike: ctrl.get_bool("fontstrikethru", false),
            use_mnemonic: ctrl.get_bool("usemnemonic", true),
            wrap_width: None,
        }
    }

    fn build_job(&self, text: &str) -> egui::text::LayoutJob {
        let (display, mnemonic_idx) = parse_vb_mnemonic(text, self.use_mnemonic);
        let mut job = egui::text::LayoutJob::default();
        if let Some(w) = self.wrap_width {
            job.wrap.max_width = w.max(8.0);
        }
        let base_fmt = egui::TextFormat {
            font_id: self.font.clone(),
            color: self.color,
            italics: self.italic,
            underline: if self.underline {
                Stroke::new(1.0, self.color)
            } else {
                Stroke::NONE
            },
            strikethrough: if self.strike {
                Stroke::new(1.0, self.color)
            } else {
                Stroke::NONE
            },
            ..Default::default()
        };
        if let Some(mi) = mnemonic_idx {
            let mut before = String::new();
            let mut mid = String::new();
            let mut after = String::new();
            for (ci, ch) in display.chars().enumerate() {
                if ci < mi {
                    before.push(ch);
                } else if ci == mi {
                    mid.push(ch);
                } else {
                    after.push(ch);
                }
            }
            if !before.is_empty() {
                job.append(&before, 0.0, base_fmt.clone());
            }
            if !mid.is_empty() {
                let mut ufmt = base_fmt.clone();
                ufmt.underline = Stroke::new(1.0, self.color);
                job.append(&mid, 0.0, ufmt);
            }
            if !after.is_empty() {
                job.append(&after, 0.0, base_fmt);
            }
        } else {
            job.append(&display, 0.0, base_fmt);
        }
        job
    }

    fn measure(&self, ui: &Ui, text: &str) -> Vec2 {
        let job = self.build_job(text);
        ui.fonts_mut(|f| f.layout_job(job)).size()
    }

    fn paint(&self, ui: &Ui, pos: Pos2, align: Align2, text: &str) {
        let needs_galley = self.italic
            || self.underline
            || self.strike
            || self.wrap_width.is_some()
            || (self.use_mnemonic && text.contains('&'));
        if !needs_galley {
            ui.painter()
                .text(pos, align, text, self.font.clone(), self.color);
            if self.bold {
                ui.painter().text(
                    Pos2::new(pos.x + 0.55, pos.y),
                    align,
                    text,
                    self.font.clone(),
                    self.color,
                );
            }
            return;
        }
        let job = self.build_job(text);
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        let sz = galley.size();
        let dx = match align.x() {
            egui::Align::Center => sz.x * 0.5,
            egui::Align::Max => sz.x,
            egui::Align::Min => 0.0,
        };
        let dy = match align.y() {
            egui::Align::Center => sz.y * 0.5,
            egui::Align::Max => sz.y,
            egui::Align::Min => 0.0,
        };
        let draw_pos = Pos2::new(pos.x - dx, pos.y - dy);
        if self.bold {
            ui.painter()
                .galley(Pos2::new(draw_pos.x + 0.55, draw_pos.y), galley.clone(), self.color);
        }
        ui.painter().galley(draw_pos, galley, self.color);
    }
}

fn paint_box_frame(
    painter: &egui::Painter,
    rect: Rect,
    fill: Color32,
    border_style: i64,
    appearance: i64,
    radius: u8,
    theme: &WolfTheme,
) {
    if fill != Color32::TRANSPARENT {
        painter.rect_filled(rect, CornerRadius::same(radius), fill);
    }
    if border_style == 0 {
        return;
    }
    let cr = CornerRadius::same(radius);
    if appearance == 0 {
        // Flat
        painter.rect_stroke(
            rect,
            cr,
            Stroke::new(1.0, theme.text_primary.gamma_multiply(0.75)),
            StrokeKind::Inside,
        );
    } else {
        // 3D sunken frame
        painter.rect_stroke(
            rect,
            cr,
            Stroke::new(1.0, theme.control_border),
            StrokeKind::Inside,
        );
        painter.line_segment(
            [
                Pos2::new(rect.left() + 1.0, rect.top() + 1.0),
                Pos2::new(rect.right() - 1.0, rect.top() + 1.0),
            ],
            Stroke::new(1.0, theme.control_shadow),
        );
        painter.line_segment(
            [
                Pos2::new(rect.left() + 1.0, rect.top() + 1.0),
                Pos2::new(rect.left() + 1.0, rect.bottom() - 1.0),
            ],
            Stroke::new(1.0, theme.control_shadow),
        );
    }
}

fn paint_ellipse(painter: &egui::Painter, rect: Rect, fill: Color32, stroke: Stroke) {
    let cx = rect.center().x;
    let cy = rect.center().y;
    let rx = (rect.width() * 0.5).max(1.0);
    let ry = (rect.height() * 0.5).max(1.0);
    const SEGMENTS: usize = 48;
    let mut pts = Vec::with_capacity(SEGMENTS);
    for i in 0..SEGMENTS {
        let theta = (i as f32 / SEGMENTS as f32) * std::f32::consts::TAU;
        pts.push(Pos2::new(cx + rx * theta.cos(), cy + ry * theta.sin()));
    }
    if fill != Color32::TRANSPARENT {
        painter.add(egui::Shape::convex_polygon(pts.clone(), fill, Stroke::NONE));
    }
    if stroke.width > 0.0 && stroke.color != Color32::TRANSPARENT {
        painter.add(egui::Shape::closed_line(pts, stroke));
    }
}

pub fn mouse_pointer_to_cursor(ptr: i64) -> Option<egui::CursorIcon> {
    match ptr {
        1 => Some(egui::CursorIcon::Default),
        2 => Some(egui::CursorIcon::Crosshair),
        3 => Some(egui::CursorIcon::Text),
        4 | 99 => Some(egui::CursorIcon::PointingHand),
        5 | 15 => Some(egui::CursorIcon::AllScroll),
        6 => Some(egui::CursorIcon::ResizeNeSw),
        7 | 10 => Some(egui::CursorIcon::ResizeVertical),
        8 => Some(egui::CursorIcon::ResizeNwSe),
        9 => Some(egui::CursorIcon::ResizeHorizontal),
        11 => Some(egui::CursorIcon::Wait),
        12 => Some(egui::CursorIcon::NoDrop),
        13 => Some(egui::CursorIcon::Progress),
        14 => Some(egui::CursorIcon::Help),
        _ => None,
    }
}

/// Checks whether a control is effectively enabled (its own `Enabled` and every ancestor container's `Enabled`).
pub fn effective_control_enabled(form: &RuntimeForm, ctrl: &RuntimeControl) -> bool {
    if !form.get_bool("enabled", true) || !ctrl.get_bool("enabled", true) {
        return false;
    }
    let mut cur_parent = ctrl.parent_name.as_deref();
    while let Some(pname) = cur_parent {
        if let Some(pctrl) = form.controls.iter().find(|c| c.name.eq_ignore_ascii_case(pname)) {
            if !pctrl.get_bool("enabled", true) {
                return false;
            }
            cur_parent = pctrl.parent_name.as_deref();
        } else {
            break;
        }
    }
    true
}

pub fn is_focusable_control(ctrl: &RuntimeControl) -> bool {
    let ty = ctrl.control_type.to_ascii_lowercase();
    matches!(
        ty.as_str(),
        "vb.commandbutton"
            | "vb.textbox"
            | "vb.checkbox"
            | "vb.optionbutton"
            | "vb.listbox"
            | "vb.combobox"
            | "vb.hscrollbar"
            | "vb.vscrollbar"
            | "msflexgridlib.msflexgrid"
            | "msflexgrid"
            | "msdatagridlib.datagrid"
            | "datagrid"
            | "mscomctllib.listview"
            | "listview"
            | "mscomctllib.treeview"
            | "treeview"
            | "mscomctllib.tabstrip"
            | "tabstrip"
            | "tabdlg.sstab"
            | "sstab"
            | "mscomctllib.slider"
            | "slider"
            | "shdocvwctl.webbrowser"
            | "shdocvw.webbrowser"
            | "vb.webbrowser"
            | "webbrowser"
    )
}

/// Returns focusable control IDs sorted by `(TabIndex, creation_order)`.
pub fn ordered_tab_stop_ids(form: &RuntimeForm) -> Vec<usize> {
    let mut list: Vec<(i64, usize, usize)> = form
        .controls
        .iter()
        .enumerate()
        .filter(|(_, c)| {
            is_focusable_control(c)
                && c.get_bool("visible", true)
                && c.get_bool("tabstop", true)
                && effective_control_enabled(form, c)
        })
        .map(|(ord, c)| (c.get_i64("tabindex", ord as i64), ord, c.id))
        .collect();
    list.sort_by_key(|&(ti, ord, _)| (ti, ord));
    list.into_iter().map(|(_, _, id)| id).collect()
}

pub fn next_tab_stop_id(
    form: &RuntimeForm,
    current: Option<usize>,
    reverse: bool,
) -> Option<usize> {
    let order = ordered_tab_stop_ids(form);
    if order.is_empty() {
        return None;
    }
    let Some(cur_id) = current else {
        return if reverse {
            order.last().copied()
        } else {
            order.first().copied()
        };
    };
    let Some(pos) = order.iter().position(|&id| id == cur_id) else {
        return if reverse {
            order.last().copied()
        } else {
            order.first().copied()
        };
    };
    let next_pos = if reverse {
        (pos + order.len() - 1) % order.len()
    } else {
        (pos + 1) % order.len()
    };
    Some(order[next_pos])
}

/// Renders a VB6 control at `rect` inside `ui` using the shared Wolf Basic retained renderer.
///
/// When `design_mode` is `true`, controls render visually 1:1 without stealing mouse input,
/// and non-visual components like `VB.Timer` show a crisp design badge.
pub fn render_control(
    ui: &mut Ui,
    form_name: &str,
    ctrl: &mut RuntimeControl,
    rect: Rect,
    theme: &WolfTheme,
    design_mode: bool,
    events: &mut Vec<UiEvent>,
) {
    render_control_ex(
        ui,
        form_name,
        ctrl,
        rect,
        theme,
        design_mode,
        true,
        false,
        false,
        events,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn render_control_ex(
    ui: &mut Ui,
    form_name: &str,
    ctrl: &mut RuntimeControl,
    rect: Rect,
    theme: &WolfTheme,
    design_mode: bool,
    parent_enabled: bool,
    is_focused: bool,
    request_focus: bool,
    events: &mut Vec<UiEvent>,
) {
    if !design_mode && !ctrl.get_bool("visible", true) {
        return;
    }

    let enabled = (ctrl.get_bool("enabled", true) && parent_enabled) || design_mode;
    let back_raw = ctrl.get_i64("backcolor", -2147483633) as u32;
    let fore_raw = ctrl.get_i64("forecolor", -2147483630) as u32;
    let mut fg = ole_color_to_color32(fore_raw, theme);
    if !enabled {
        fg = theme.text_secondary;
    }
    let bg = ole_color_to_color32(back_raw, theme);
    let ts = TextStyle::from_control(ctrl, fg);
    let font = ts.font.clone();
    let tip = ctrl.get_str("tooltiptext");
    let appearance = ctrl.get_i64("appearance", 1);
    let kind_low = ctrl.control_type.to_ascii_lowercase();

    // Universal MousePointer cursor for interactive runtime controls
    if !design_mode && let Some(p) = ui.input(|i| i.pointer.hover_pos()) && rect.contains(p)
        && let Some(icon) = mouse_pointer_to_cursor(ctrl.get_i64("mousepointer", 0))
    {
        ui.ctx().set_cursor_icon(icon);
    }

    match kind_low.as_str() {
        "vb.commandbutton" => {
            let caption = ctrl.get_str("caption");
            let custom_bg = ctrl.get_i64("style", 0) == 1 && back_raw != 0x8000_000F;
            let is_default = ctrl.get_bool("default", false);
            if design_mode {
                let face = if custom_bg { bg } else { theme.control_face };
                paint_wolf_button(ui, rect, &caption, &ts, face, theme, false, appearance, is_default);
            } else {
                let id = ui.make_persistent_id(("wb_btn", form_name, ctrl.id));
                let mut resp = ui.interact(rect, id, if enabled { Sense::click() } else { Sense::hover() });
                if !tip.is_empty() {
                    resp = resp.on_hover_text(&tip);
                }
                let hovered = enabled && resp.hovered();
                let face = if resp.is_pointer_button_down_on() {
                    theme.recessed_bg
                } else if custom_bg {
                    bg
                } else if hovered {
                    theme.elevated_bg
                } else {
                    theme.control_face
                };
                paint_wolf_button(ui, rect, &caption, &ts, face, theme, hovered, appearance, is_default);
                if enabled {
                    emit_pointer_and_focus(ui, &resp, rect, form_name, ctrl, events);
                    if resp.clicked() {
                        events.push(UiEvent::Click {
                            form: form_name.to_string(),
                            control: ctrl.name.clone(),
                            index: ctrl.index,
                        });
                    }
                }
            }
        }
        "vb.label" => {
            let caption = ctrl.get_str("caption");
            let back_style = ctrl.get_i64("backstyle", 1);
            let border_style = ctrl.get_i64("borderstyle", 0);
            let word_wrap = ctrl.get_bool("wordwrap", false);
            let auto_size = ctrl.get_bool("autosize", false);
            let mut draw_ts = ts.clone();
            if word_wrap {
                draw_ts.wrap_width = Some((rect.width() - 8.0).max(8.0));
            }
            let draw_rect = if auto_size {
                let measured = draw_ts.measure(ui, &caption);
                let aw = (measured.x + 10.0).max(16.0);
                let ah = (measured.y + 6.0).max(16.0);
                let align_code = ctrl.get_i64("alignment", 0);
                let left = match align_code {
                    1 => rect.right() - aw,
                    2 => rect.center().x - aw * 0.5,
                    _ => rect.left(),
                };
                Rect::from_min_size(Pos2::new(left, rect.top()), Vec2::new(aw, ah))
            } else {
                rect
            };
            let fill = if back_style != 0 {
                bg
            } else {
                Color32::TRANSPARENT
            };
            paint_box_frame(ui.painter(), draw_rect, fill, border_style, appearance, 2, theme);
            let (align, pos) = if word_wrap {
                match ctrl.get_i64("alignment", 0) {
                    1 => (Align2::RIGHT_TOP, Pos2::new(draw_rect.right() - 4.0, draw_rect.top() + 3.0)),
                    2 => (Align2::CENTER_TOP, Pos2::new(draw_rect.center().x, draw_rect.top() + 3.0)),
                    _ => (Align2::LEFT_TOP, Pos2::new(draw_rect.left() + 4.0, draw_rect.top() + 3.0)),
                }
            } else {
                match ctrl.get_i64("alignment", 0) {
                    1 => (Align2::RIGHT_CENTER, Pos2::new(draw_rect.right() - 4.0, draw_rect.center().y)),
                    2 => (Align2::CENTER_CENTER, draw_rect.center()),
                    _ => (Align2::LEFT_CENTER, Pos2::new(draw_rect.left() + 4.0, draw_rect.center().y)),
                }
            };
            draw_ts.paint(ui, pos, align, &caption);
            if !design_mode && enabled {
                let mut resp = ui.interact(
                    draw_rect,
                    ui.make_persistent_id(("wb_lbl", form_name, ctrl.id)),
                    Sense::click(),
                );
                if !tip.is_empty() {
                    resp = resp.on_hover_text(&tip);
                }
                if resp.clicked() {
                    events.push(UiEvent::Click {
                        form: form_name.to_string(),
                        control: ctrl.name.clone(),
                        index: ctrl.index,
                    });
                }
            }
        }
        "vb.textbox" => {
            let mut text = ctrl.get_str("text");
            let multiline = ctrl.get_bool("multiline", false);
            let locked = ctrl.get_bool("locked", false);
            let max_len = ctrl.get_i64("maxlength", 0).max(0) as usize;
            let scrollbars = ctrl.get_i64("scrollbars", 0);
            let border_style = ctrl.get_i64("borderstyle", 1);
            let pw = ctrl.get_str("passwordchar");
            let align = match ctrl.get_i64("alignment", 0) {
                1 => egui::Align::Max,
                2 => egui::Align::Center,
                _ => egui::Align::Min,
            };
            let fill = ole_color_to_color32(back_raw, theme);
            paint_box_frame(ui.painter(), rect, fill, border_style, appearance, 2, theme);
            let mut draw_ts = ts.clone();
            draw_ts.use_mnemonic = false;
            if design_mode {
                let shown = if !pw.is_empty() {
                    pw.repeat(text.chars().count())
                } else {
                    text
                };
                if multiline {
                    draw_ts.wrap_width = Some((rect.width() - 12.0).max(8.0));
                }
                let (dalign, dpos) = match (multiline, align) {
                    (true, egui::Align::Max) => (Align2::RIGHT_TOP, Pos2::new(rect.right() - 6.0, rect.top() + 4.0)),
                    (true, egui::Align::Center) => (Align2::CENTER_TOP, Pos2::new(rect.center().x, rect.top() + 4.0)),
                    (true, egui::Align::Min) => (Align2::LEFT_TOP, Pos2::new(rect.left() + 6.0, rect.top() + 4.0)),
                    (false, egui::Align::Max) => (Align2::RIGHT_CENTER, Pos2::new(rect.right() - 6.0, rect.center().y)),
                    (false, egui::Align::Center) => (Align2::CENTER_CENTER, rect.center()),
                    (false, egui::Align::Min) => (Align2::LEFT_CENTER, Pos2::new(rect.left() + 6.0, rect.center().y)),
                };
                let mut clipped = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(2.0)));
                clipped.set_clip_rect(rect.shrink(2.0));
                draw_ts.paint(&clipped, dpos, dalign, &shown);
            } else {
                let inner = rect.shrink2(Vec2::new(4.0, 2.0));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
                child.set_clip_rect(inner);
                let multi_align = match align {
                    egui::Align::Max => Align2::RIGHT_TOP,
                    egui::Align::Center => Align2::CENTER_TOP,
                    egui::Align::Min => Align2::LEFT_TOP,
                };
                let single_align = match align {
                    egui::Align::Max => Align2::RIGHT_CENTER,
                    egui::Align::Center => Align2::CENTER_CENTER,
                    egui::Align::Min => Align2::LEFT_CENTER,
                };
                let te_id = ui.make_persistent_id(("wb_txt", form_name, ctrl.id));
                let mut resp = if multiline && scrollbars != 0 {
                    let h_scr = matches!(scrollbars, 1 | 3);
                    let v_scr = matches!(scrollbars, 2 | 3);
                    egui::ScrollArea::new([h_scr, v_scr])
                        .id_salt(("wb_txt_scr", form_name, ctrl.id))
                        .auto_shrink([false, false])
                        .show(&mut child, |ui| {
                            let mut edit = egui::TextEdit::multiline(&mut text)
                                .id(te_id)
                                .font(font.clone())
                                .text_color(fg)
                                .align(multi_align)
                                .frame(egui::Frame::NONE)
                                .desired_width(inner.width())
                                .interactive(enabled && !locked);
                            if max_len > 0 {
                                edit = edit.char_limit(max_len);
                            }
                            ui.add_sized(inner.size(), edit)
                        })
                        .inner
                } else {
                    let mut edit = if multiline {
                        egui::TextEdit::multiline(&mut text)
                            .id(te_id)
                            .font(font.clone())
                            .text_color(fg)
                            .align(multi_align)
                            .frame(egui::Frame::NONE)
                            .desired_width(inner.width())
                            .interactive(enabled && !locked)
                    } else {
                        egui::TextEdit::singleline(&mut text)
                            .id(te_id)
                            .font(font.clone())
                            .text_color(fg)
                            .align(single_align)
                            .password(!pw.is_empty())
                            .frame(egui::Frame::NONE)
                            .desired_width(inner.width())
                            .interactive(enabled && !locked)
                    };
                    if max_len > 0 {
                        edit = edit.char_limit(max_len);
                    }
                    child.add_sized(inner.size(), edit)
                };
                if request_focus && enabled {
                    resp.request_focus();
                } else if !is_focused && resp.has_focus() {
                    // Leave natural clicks to trigger FocusGained below.
                }
                if !tip.is_empty() {
                    resp = resp.on_hover_text(&tip);
                }
                if resp.gained_focus() || resp.clicked() {
                    events.push(UiEvent::FocusGained {
                        form: form_name.to_string(),
                        control_id: ctrl.id,
                    });
                }
                if resp.changed() {
                    let _ = ctrl.set_prop("text", Variant::String(text.clone()));
                    events.push(UiEvent::Change {
                        form: form_name.to_string(),
                        control: ctrl.name.clone(),
                        index: ctrl.index,
                        text,
                    });
                }
            }
        }
        "vb.checkbox" => {
            let caption = ctrl.get_str("caption");
            let val = ctrl.get_i64("value", 0);
            let checked = val == 1;
            let grayed = val == 2;
            let graphical = ctrl.get_i64("style", 0) == 1;
            let right_align = ctrl.get_i64("alignment", 0) == 1;
            if graphical {
                let face = if checked {
                    theme.recessed_bg
                } else if back_raw != 0x8000_000F {
                    bg
                } else {
                    theme.control_face
                };
                paint_wolf_button(ui, rect, &caption, &ts, face, theme, checked, appearance, checked);
            } else {
                if back_raw != 0x8000_000F {
                    ui.painter().rect_filled(rect, CornerRadius::ZERO, bg);
                }
                let box_x = if right_align {
                    rect.right() - 16.0
                } else {
                    rect.left() + 2.0
                };
                let box_rect = Rect::from_min_size(
                    Pos2::new(box_x, rect.center().y - 7.0),
                    Vec2::splat(14.0),
                );
                let box_fill = if grayed { theme.recessed_bg } else { theme.elevated_bg };
                paint_box_frame(ui.painter(), box_rect, box_fill, 1, appearance, 2, theme);
                if checked {
                    ui.painter().line_segment(
                        [
                            Pos2::new(box_rect.left() + 3.0, box_rect.center().y),
                            Pos2::new(box_rect.center().x - 1.0, box_rect.bottom() - 3.0),
                        ],
                        Stroke::new(2.0, theme.brand_accent),
                    );
                    ui.painter().line_segment(
                        [
                            Pos2::new(box_rect.center().x - 1.0, box_rect.bottom() - 3.0),
                            Pos2::new(box_rect.right() - 3.0, box_rect.top() + 3.0),
                        ],
                        Stroke::new(2.0, theme.brand_accent),
                    );
                } else if grayed {
                    let bar = Rect::from_center_size(box_rect.center(), Vec2::new(8.0, 3.0));
                    ui.painter()
                        .rect_filled(bar, CornerRadius::same(1), theme.text_secondary);
                }
                let (tpos, talign) = if right_align {
                    (Pos2::new(box_rect.left() - 6.0, rect.center().y), Align2::RIGHT_CENTER)
                } else {
                    (Pos2::new(box_rect.right() + 6.0, rect.center().y), Align2::LEFT_CENTER)
                };
                ts.paint(ui, tpos, talign, &caption);
            }
            if !design_mode && enabled {
                let mut resp = ui.interact(
                    rect,
                    ui.make_persistent_id(("wb_chk", form_name, ctrl.id)),
                    Sense::click(),
                );
                if !tip.is_empty() {
                    resp = resp.on_hover_text(&tip);
                }
                if resp.clicked() {
                    let v = if val == 0 { 1 } else { 0 };
                    let _ = ctrl.set_prop("value", Variant::Long(v));
                    events.push(UiEvent::FocusGained {
                        form: form_name.to_string(),
                        control_id: ctrl.id,
                    });
                    events.push(UiEvent::CheckChanged {
                        form: form_name.to_string(),
                        control: ctrl.name.clone(),
                        index: ctrl.index,
                        value: v as i64,
                    });
                    events.push(UiEvent::Click {
                        form: form_name.to_string(),
                        control: ctrl.name.clone(),
                        index: ctrl.index,
                    });
                }
            }
        }
        "vb.optionbutton" => {
            let caption = ctrl.get_str("caption");
            let selected = ctrl.get_bool("value", false);
            let graphical = ctrl.get_i64("style", 0) == 1;
            let right_align = ctrl.get_i64("alignment", 0) == 1;
            if graphical {
                let face = if selected {
                    theme.recessed_bg
                } else if back_raw != 0x8000_000F {
                    bg
                } else {
                    theme.control_face
                };
                paint_wolf_button(ui, rect, &caption, &ts, face, theme, selected, appearance, selected);
            } else {
                if back_raw != 0x8000_000F {
                    ui.painter().rect_filled(rect, CornerRadius::ZERO, bg);
                }
                let cx = if right_align {
                    rect.right() - 9.0
                } else {
                    rect.left() + 9.0
                };
                let center = Pos2::new(cx, rect.center().y);
                ui.painter().circle_filled(center, 7.0, theme.elevated_bg);
                ui.painter()
                    .circle_stroke(center, 7.0, Stroke::new(1.2, if appearance == 0 { theme.text_primary } else { theme.control_border }));
                if selected {
                    ui.painter().circle_filled(center, 3.6, theme.brand_accent);
                }
                let (tpos, talign) = if right_align {
                    (Pos2::new(center.x - 12.0, rect.center().y), Align2::RIGHT_CENTER)
                } else {
                    (Pos2::new(center.x + 12.0, rect.center().y), Align2::LEFT_CENTER)
                };
                ts.paint(ui, tpos, talign, &caption);
            }
            if !design_mode && enabled {
                let mut resp = ui.interact(
                    rect,
                    ui.make_persistent_id(("wb_opt", form_name, ctrl.id)),
                    Sense::click(),
                );
                if !tip.is_empty() {
                    resp = resp.on_hover_text(&tip);
                }
                if resp.clicked() {
                    events.push(UiEvent::FocusGained {
                        form: form_name.to_string(),
                        control_id: ctrl.id,
                    });
                    events.push(UiEvent::OptionSelected {
                        form: form_name.to_string(),
                        control: ctrl.name.clone(),
                        index: ctrl.index,
                    });
                    events.push(UiEvent::Click {
                        form: form_name.to_string(),
                        control: ctrl.name.clone(),
                        index: ctrl.index,
                    });
                }
            }
        }
        "vb.frame" => {
            let caption = ctrl.get_str("caption");
            let border_style = ctrl.get_i64("borderstyle", 1);
            let frame_rect = Rect::from_min_max(
                Pos2::new(rect.left(), rect.top() + 8.0),
                rect.right_bottom(),
            );
            let fill = if back_raw != 0x8000_000F {
                bg
            } else {
                Color32::TRANSPARENT
            };
            paint_box_frame(ui.painter(), frame_rect, fill, border_style, appearance, 4, theme);
            if !caption.is_empty() {
                let m = ts.measure(ui, &caption);
                let text_bg = Rect::from_min_size(
                    Pos2::new(rect.left() + 8.0, rect.top()),
                    Vec2::new((m.x + 8.0).min((rect.width() - 16.0).max(8.0)), m.y.max(16.0)),
                );
                let label_bg = if back_raw != 0x8000_000F { bg } else { theme.form_surface };
                ui.painter().rect_filled(text_bg, CornerRadius::ZERO, label_bg);
                ts.paint(
                    ui,
                    Pos2::new(rect.left() + 12.0, rect.top() + 8.0),
                    Align2::LEFT_CENTER,
                    &caption,
                );
            }
        }
        "vb.listbox" => {
            let border_style = ctrl.get_i64("borderstyle", 1);
            let fill = ole_color_to_color32(back_raw, theme);
            paint_box_frame(ui.painter(), rect, fill, border_style, appearance, 2, theme);
            let sel = ctrl.get_i64("listindex", -1);
            let checkbox_style = ctrl.get_i64("style", 0) == 1;
            let multiselect = ctrl.get_i64("multiselect", 0);
            let num_cols = ctrl.get_i64("columns", 0).max(0) as usize;
            if ctrl.list_selected.len() != ctrl.list_items.len() {
                ctrl.list_selected.resize(ctrl.list_items.len(), false);
            }
            let row_h = (font.size + 8.0).max(20.0);
            let inner = rect.shrink(2.0);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
            child.set_clip_rect(inner);
            let mut clicked_row: Option<(usize, String, bool, bool)> = None;
            let mut dbl_row = false;
            let items = ctrl.list_items.clone();
            let selected_flags = ctrl.list_selected.clone();

            egui::ScrollArea::vertical()
                .id_salt(("wb_lst_scr", form_name, ctrl.id))
                .auto_shrink([false, false])
                .show(&mut child, |ui| {
                    let cols = if num_cols > 1 { num_cols } else { 1 };
                    let col_w = (inner.width() / cols as f32).max(40.0);
                    let rows_needed = items.len().div_ceil(cols);
                    for r_idx in 0..rows_needed {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            for c_idx in 0..cols {
                                let i = if cols > 1 {
                                    c_idx * rows_needed + r_idx
                                } else {
                                    r_idx
                                };
                                let Some(item) = items.get(i) else {
                                    continue;
                                };
                                let is_sel = if multiselect != 0 {
                                    selected_flags.get(i).copied().unwrap_or(false)
                                } else {
                                    sel == i as i64
                                };
                                let (row_rect, r) = ui.allocate_exact_size(
                                    Vec2::new(col_w, row_h),
                                    if !design_mode && enabled {
                                        Sense::click()
                                    } else {
                                        Sense::hover()
                                    },
                                );
                                if is_sel {
                                    ui.painter().rect_filled(
                                        row_rect,
                                        CornerRadius::same(2),
                                        theme.selection_accent,
                                    );
                                }
                                let mut tx = row_rect.left() + 6.0;
                                if checkbox_style {
                                    let br = Rect::from_min_size(
                                        Pos2::new(row_rect.left() + 4.0, row_rect.center().y - 6.0),
                                        Vec2::splat(12.0),
                                    );
                                    ui.painter().rect_filled(br, CornerRadius::same(1), theme.elevated_bg);
                                    ui.painter().rect_stroke(br, CornerRadius::same(1), Stroke::new(1.0, theme.control_border), StrokeKind::Inside);
                                    if selected_flags.get(i).copied().unwrap_or(false) {
                                        ui.painter().line_segment(
                                            [Pos2::new(br.left() + 2.0, br.center().y), Pos2::new(br.center().x - 0.5, br.bottom() - 2.5)],
                                            Stroke::new(1.6, theme.brand_accent),
                                        );
                                        ui.painter().line_segment(
                                            [Pos2::new(br.center().x - 0.5, br.bottom() - 2.5), Pos2::new(br.right() - 2.0, br.top() + 2.5)],
                                            Stroke::new(1.6, theme.brand_accent),
                                        );
                                    }
                                    tx = br.right() + 5.0;
                                }
                                let row_ts = TextStyle {
                                    color: if is_sel { Color32::WHITE } else { fg },
                                    use_mnemonic: false,
                                    ..ts.clone()
                                };
                                row_ts.paint(
                                    ui,
                                    Pos2::new(tx, row_rect.center().y),
                                    Align2::LEFT_CENTER,
                                    item,
                                );
                                if !design_mode && enabled {
                                    if r.clicked() {
                                        let mods = ui.input(|inp| inp.modifiers);
                                        clicked_row = Some((i, item.clone(), mods.ctrl, mods.shift));
                                    }
                                    if r.double_clicked() {
                                        dbl_row = true;
                                    }
                                }
                            }
                        });
                    }
                });

            if let Some((i, item, ctrl_down, shift_down)) = clicked_row {
                if multiselect == 1 || checkbox_style {
                    let cur = ctrl.list_selected.get(i).copied().unwrap_or(false);
                    ctrl.list_selected[i] = !cur;
                } else if multiselect == 2 {
                    if shift_down && sel >= 0 {
                        let a = (sel as usize).min(i);
                        let b = (sel as usize).max(i);
                        for (idx, flag) in ctrl.list_selected.iter_mut().enumerate() {
                            *flag = idx >= a && idx <= b;
                        }
                    } else if ctrl_down {
                        ctrl.list_selected[i] = !ctrl.list_selected[i];
                    } else {
                        for (idx, flag) in ctrl.list_selected.iter_mut().enumerate() {
                            *flag = idx == i;
                        }
                    }
                } else {
                    for (idx, flag) in ctrl.list_selected.iter_mut().enumerate() {
                        *flag = idx == i;
                    }
                }
                ctrl.props
                    .insert("listindex".to_string(), Variant::Long(i as i32));
                ctrl.props
                    .insert("text".to_string(), Variant::String(item));
                events.push(UiEvent::FocusGained {
                    form: form_name.to_string(),
                    control_id: ctrl.id,
                });
                events.push(UiEvent::ListClick {
                    form: form_name.to_string(),
                    control: ctrl.name.clone(),
                    index: ctrl.index,
                    list_index: i as i64,
                });
            }
            if dbl_row {
                events.push(UiEvent::DblClick {
                    form: form_name.to_string(),
                    control: ctrl.name.clone(),
                    index: ctrl.index,
                });
            }
        }
        "vb.combobox" => {
            let mut text = ctrl.get_str("text");
            let style_mode = ctrl.get_i64("style", 0); // 0 Dropdown Combo, 1 Simple Combo, 2 Dropdown List
            let locked = ctrl.get_bool("locked", false);
            let fill = ole_color_to_color32(back_raw, theme);
            let mut draw_ts = ts.clone();
            draw_ts.use_mnemonic = false;

            if design_mode {
                let top_h = if style_mode == 1 { 26.0f32.min(rect.height()) } else { rect.height() };
                let top_rect = Rect::from_min_size(rect.left_top(), Vec2::new(rect.width(), top_h));
                paint_box_frame(ui.painter(), top_rect, fill, 1, appearance, 2, theme);
                draw_ts.paint(
                    ui,
                    Pos2::new(top_rect.left() + 6.0, top_rect.center().y),
                    Align2::LEFT_CENTER,
                    &text,
                );
                if style_mode != 1 {
                    let ax = top_rect.right() - 12.0;
                    let ay = top_rect.center().y;
                    ui.painter().line_segment(
                        [Pos2::new(ax - 4.0, ay - 2.0), Pos2::new(ax, ay + 2.5)],
                        Stroke::new(1.4, fg),
                    );
                    ui.painter().line_segment(
                        [Pos2::new(ax + 4.0, ay - 2.0), Pos2::new(ax, ay + 2.5)],
                        Stroke::new(1.4, fg),
                    );
                } else if rect.height() > top_h + 6.0 {
                    let list_rect = Rect::from_min_max(
                        Pos2::new(rect.left(), rect.top() + top_h),
                        rect.right_bottom(),
                    );
                    paint_box_frame(ui.painter(), list_rect, fill, 1, appearance, 2, theme);
                    for (i, item) in ctrl.list_items.iter().take(4).enumerate() {
                        draw_ts.paint(
                            ui,
                            Pos2::new(list_rect.left() + 6.0, list_rect.top() + 12.0 + i as f32 * 18.0),
                            Align2::LEFT_CENTER,
                            item,
                        );
                    }
                }
            } else if style_mode == 1 {
                // Simple Combo: editable box + always-visible list below
                let top_h = 26.0f32.min(rect.height());
                let top_rect = Rect::from_min_size(rect.left_top(), Vec2::new(rect.width(), top_h));
                paint_box_frame(ui.painter(), top_rect, fill, 1, appearance, 2, theme);
                let inner_top = top_rect.shrink2(Vec2::new(4.0, 2.0));
                let mut child_top = ui.new_child(egui::UiBuilder::new().max_rect(inner_top));
                let er = child_top.add_sized(
                    inner_top.size(),
                    egui::TextEdit::singleline(&mut text)
                        .id(ui.make_persistent_id(("wb_cbo_ed", form_name, ctrl.id)))
                        .font(font.clone())
                        .text_color(fg)
                        .frame(egui::Frame::NONE)
                        .interactive(enabled && !locked),
                );
                if request_focus && enabled {
                    er.request_focus();
                }
                if er.gained_focus() || er.clicked() {
                    events.push(UiEvent::FocusGained {
                        form: form_name.to_string(),
                        control_id: ctrl.id,
                    });
                }
                if er.changed() {
                    let _ = ctrl.set_prop("text", Variant::String(text.clone()));
                    events.push(UiEvent::Change {
                        form: form_name.to_string(),
                        control: ctrl.name.clone(),
                        index: ctrl.index,
                        text: text.clone(),
                    });
                }
                let list_rect = Rect::from_min_max(
                    Pos2::new(rect.left(), rect.top() + top_h),
                    rect.right_bottom(),
                );
                if list_rect.height() > 12.0 {
                    paint_box_frame(ui.painter(), list_rect, fill, 1, appearance, 2, theme);
                    let mut child_l = ui.new_child(egui::UiBuilder::new().max_rect(list_rect.shrink(2.0)));
                    let items = ctrl.list_items.clone();
                    let mut pick = None;
                    egui::ScrollArea::vertical()
                        .id_salt(("wb_cbo_sl", form_name, ctrl.id))
                        .show(&mut child_l, |ui| {
                            for (i, item) in items.iter().enumerate() {
                                if ui
                                    .selectable_label(
                                        item == &text,
                                        egui::RichText::new(item).font(font.clone()).color(fg),
                                    )
                                    .clicked()
                                    && enabled
                                {
                                    pick = Some((i, item.clone()));
                                }
                            }
                        });
                    if let Some((i, item)) = pick {
                        let _ = ctrl.set_prop("text", Variant::String(item));
                        let _ = ctrl.set_prop("listindex", Variant::Long(i as i32));
                        events.push(UiEvent::ListClick {
                            form: form_name.to_string(),
                            control: ctrl.name.clone(),
                            index: ctrl.index,
                            list_index: i as i64,
                        });
                    }
                }
            } else if style_mode == 0 {
                // Dropdown Combo: editable text input + popup arrow button
                let btn_w = 22.0;
                paint_box_frame(ui.painter(), rect, fill, 1, appearance, 2, theme);
                let ed_rect = Rect::from_min_max(
                    Pos2::new(rect.left() + 4.0, rect.top() + 2.0),
                    Pos2::new((rect.right() - btn_w - 2.0).max(rect.left() + 12.0), rect.bottom() - 2.0),
                );
                let mut child_ed = ui.new_child(egui::UiBuilder::new().max_rect(ed_rect));
                let er = child_ed.add_sized(
                    ed_rect.size(),
                    egui::TextEdit::singleline(&mut text)
                        .id(ui.make_persistent_id(("wb_cbo_ed", form_name, ctrl.id)))
                        .font(font.clone())
                        .text_color(fg)
                        .frame(egui::Frame::NONE)
                        .interactive(enabled && !locked),
                );
                if request_focus && enabled {
                    er.request_focus();
                }
                if er.gained_focus() || er.clicked() {
                    events.push(UiEvent::FocusGained {
                        form: form_name.to_string(),
                        control_id: ctrl.id,
                    });
                }
                if er.changed() {
                    let _ = ctrl.set_prop("text", Variant::String(text.clone()));
                    events.push(UiEvent::Change {
                        form: form_name.to_string(),
                        control: ctrl.name.clone(),
                        index: ctrl.index,
                        text: text.clone(),
                    });
                }
                let btn_rect = Rect::from_min_max(
                    Pos2::new(rect.right() - btn_w, rect.top() + 1.0),
                    Pos2::new(rect.right() - 1.0, rect.bottom() - 1.0),
                );
                let mut child_btn = ui.new_child(egui::UiBuilder::new().max_rect(btn_rect));
                let items = ctrl.list_items.clone();
                let mut pick = None;
                let mb = child_btn.add_enabled_ui(enabled, |ui| {
                    ui.menu_button("▾", |ui| {
                        for (i, item) in items.iter().enumerate() {
                            if ui.selectable_label(item == &text, item).clicked() {
                                pick = Some((i, item.clone()));
                                ui.close();
                            }
                        }
                    })
                });
                if mb.inner.response.clicked() {
                    events.push(UiEvent::DropDown {
                        form: form_name.to_string(),
                        control: ctrl.name.clone(),
                        index: ctrl.index,
                    });
                }
                if let Some((i, item)) = pick {
                    let _ = ctrl.set_prop("text", Variant::String(item));
                    let _ = ctrl.set_prop("listindex", Variant::Long(i as i32));
                    events.push(UiEvent::ListClick {
                        form: form_name.to_string(),
                        control: ctrl.name.clone(),
                        index: ctrl.index,
                        list_index: i as i64,
                    });
                }
            } else {
                // Style 2: Dropdown List (non-editable)
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                let selected_label = if text.is_empty() {
                    "Select...".to_string()
                } else {
                    text.clone()
                };
                let cb_resp = child.add_enabled_ui(enabled, |ui| {
                    egui::ComboBox::from_id_salt(("wb_cbo", form_name, ctrl.id))
                        .selected_text(selected_label)
                        .width(rect.width())
                        .show_ui(ui, |ui| {
                            let items = ctrl.list_items.clone();
                            for (i, item) in items.iter().enumerate() {
                                if ui.selectable_label(item == &text, item).clicked() {
                                    let _ = ctrl.set_prop("text", Variant::String(item.clone()));
                                    let _ = ctrl.set_prop("listindex", Variant::Long(i as i32));
                                    events.push(UiEvent::ListClick {
                                        form: form_name.to_string(),
                                        control: ctrl.name.clone(),
                                        index: ctrl.index,
                                        list_index: i as i64,
                                    });
                                }
                            }
                        })
                });
                if cb_resp.inner.response.clicked() {
                    events.push(UiEvent::DropDown {
                        form: form_name.to_string(),
                        control: ctrl.name.clone(),
                        index: ctrl.index,
                    });
                }
            }
        }
        "vb.timer" => {
            if design_mode {
                paint_design_badge(ui.painter(), rect, theme, ToolKind::Timer);
            }
        }
        "inetctlsobjects.inet" | "inet" => {
            if design_mode {
                paint_design_badge(ui.painter(), rect, theme, ToolKind::Inet);
            }
        }
        "mswinsocklib.winsock" | "winsock" => {
            if design_mode {
                paint_design_badge(ui.painter(), rect, theme, ToolKind::Winsock);
            }
        }
        "mscomdlg.commondialog" | "commondialog" => {
            if design_mode {
                paint_design_badge(ui.painter(), rect, theme, ToolKind::CommonDialog);
            }
        }
        "msflexgridlib.msflexgrid" | "msflexgrid" | "msdatagridlib.datagrid" | "datagrid" => {
            let is_datagrid = kind_low.ends_with("datagrid");
            render_grid_control(ui, form_name, ctrl, rect, &ts, fg, back_raw, appearance, theme, design_mode, enabled, is_datagrid, events);
        }
        "mscomctllib.listview" | "listview" => {
            render_listview_control(ui, form_name, ctrl, rect, &ts, fg, back_raw, appearance, theme, design_mode, enabled, events);
        }
        "mscomctllib.treeview" | "treeview" => {
            render_treeview_control(ui, form_name, ctrl, rect, &ts, fg, back_raw, appearance, theme, design_mode, enabled, events);
        }
        "mscomctllib.progressbar" | "progressbar" => {
            render_progressbar_control(ui, ctrl, rect, appearance, theme);
        }
        "mscomctllib.slider" | "slider" => {
            render_slider_control(ui, form_name, ctrl, rect, theme, design_mode, enabled, events);
        }
        "mscomctllib.tabstrip" | "tabstrip" | "tabdlg.sstab" | "sstab" => {
            render_tabstrip_control(ui, form_name, ctrl, rect, &ts, fg, back_raw, bg, appearance, theme, design_mode, enabled, events);
        }
        "mscomctllib.statusbar" | "statusbar" => {
            render_statusbar_control(ui, form_name, ctrl, rect, &ts, fg, theme, design_mode, enabled, events);
        }
        "vb.data" | "data" | "msadodclib.adodc" | "adodc" => {
            render_data_control(ui, form_name, ctrl, rect, &ts, fg, back_raw, bg, appearance, theme, design_mode, enabled, events);
        }
        "vb.picturebox" => {
            let fill = ole_color_to_color32(back_raw, theme);
            let border_style = ctrl.get_i64("borderstyle", 1);
            paint_box_frame(ui.painter(), rect, fill, border_style, appearance, 2, theme);
            let painter = ui.painter().with_clip_rect(rect.shrink(1.0));
            let dw = (ctrl.get_i64("drawwidth", 1).max(1) as f32).min(12.0);
            for cmd in &ctrl.draw_commands {
                paint_draw_command_ex(&painter, rect.left_top(), cmd, dw, theme);
            }
        }
        "vb.shape" => {
            let shape_kind = ctrl.get_i64("shape", 0);
            let back_style = ctrl.get_i64("backstyle", 0);
            let fill_style = ctrl.get_i64("fillstyle", 1);
            let border_raw = ctrl.get_i64("bordercolor", -2147483640) as u32;
            let border_w = (ctrl.get_i64("borderwidth", 1).max(1) as f32).min(12.0);
            let fill_raw = ctrl.get_i64("fillcolor", 0) as u32;
            let fill = if fill_style == 0 {
                ole_color_to_color32(fill_raw, theme)
            } else if back_style == 1 {
                bg
            } else {
                Color32::TRANSPARENT
            };
            let stroke = Stroke::new(border_w, ole_color_to_color32(border_raw, theme));
            let square_rect = {
                let side = rect.width().min(rect.height()).max(4.0);
                Rect::from_center_size(rect.center(), Vec2::splat(side))
            };
            match shape_kind {
                1 => {
                    // Square
                    if fill != Color32::TRANSPARENT {
                        ui.painter().rect_filled(square_rect, CornerRadius::ZERO, fill);
                    }
                    ui.painter()
                        .rect_stroke(square_rect, CornerRadius::ZERO, stroke, StrokeKind::Inside);
                }
                2 => {
                    // Oval (true ellipse)
                    paint_ellipse(ui.painter(), rect, fill, stroke);
                }
                3 => {
                    // Circle
                    let rad = (square_rect.width() * 0.5).max(1.0);
                    if fill != Color32::TRANSPARENT {
                        ui.painter().circle_filled(square_rect.center(), rad, fill);
                    }
                    ui.painter().circle_stroke(square_rect.center(), rad, stroke);
                }
                4 => {
                    // Rounded Rectangle
                    if fill != Color32::TRANSPARENT {
                        ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
                    }
                    ui.painter()
                        .rect_stroke(rect, CornerRadius::same(8), stroke, StrokeKind::Inside);
                }
                5 => {
                    // Rounded Square
                    if fill != Color32::TRANSPARENT {
                        ui.painter().rect_filled(square_rect, CornerRadius::same(8), fill);
                    }
                    ui.painter()
                        .rect_stroke(square_rect, CornerRadius::same(8), stroke, StrokeKind::Inside);
                }
                _ => {
                    // Rectangle
                    if fill != Color32::TRANSPARENT {
                        ui.painter().rect_filled(rect, CornerRadius::ZERO, fill);
                    }
                    ui.painter()
                        .rect_stroke(rect, CornerRadius::ZERO, stroke, StrokeKind::Inside);
                }
            }
        }
        "vb.line" => {
            let x1 = twips_to_px(ctrl.get_i64("x1", 0));
            let y1 = twips_to_px(ctrl.get_i64("y1", 0));
            let x2 = twips_to_px(ctrl.get_i64("x2", 1000));
            let y2 = twips_to_px(ctrl.get_i64("y2", 0));
            let border_raw = ctrl.get_i64("bordercolor", -2147483640) as u32;
            let border_w = (ctrl.get_i64("borderwidth", 1).max(1) as f32).min(12.0);
            let min_x = x1.min(x2);
            let min_y = y1.min(y2);
            let p1 = Pos2::new(rect.left() + (x1 - min_x), rect.top() + (y1 - min_y));
            let p2 = Pos2::new(rect.left() + (x2 - min_x), rect.top() + (y2 - min_y));
            ui.painter()
                .line_segment([p1, p2], Stroke::new(border_w, ole_color_to_color32(border_raw, theme)));
        }
        "vb.hscrollbar" | "vb.vscrollbar" => {
            let is_horiz = kind_low == "vb.hscrollbar";
            ui.painter()
                .rect_filled(rect, CornerRadius::same(2), theme.recessed_bg);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(2),
                Stroke::new(1.0, theme.border),
                StrokeKind::Inside,
            );
            let min_i = ctrl.get_i64("min", 0);
            let max_i = ctrl.get_i64("max", 100).max(min_i + 1);
            let min = min_i as f32;
            let max = max_i as f32;
            let val_i = ctrl.get_i64("value", 0).clamp(min_i, max_i);
            let val = val_i as f32;
            let small_chg = ctrl.get_i64("smallchange", 1).max(1);
            let large_chg = ctrl.get_i64("largechange", 10).max(1);
            let btn_sz = if is_horiz {
                rect.height().clamp(14.0, (rect.width() * 0.25).max(14.0))
            } else {
                rect.width().clamp(14.0, (rect.height() * 0.25).max(14.0))
            };
            let (dec_rect, inc_rect, track_rect) = if is_horiz {
                (
                    Rect::from_min_size(rect.left_top(), Vec2::new(btn_sz, rect.height())),
                    Rect::from_min_size(Pos2::new(rect.right() - btn_sz, rect.top()), Vec2::new(btn_sz, rect.height())),
                    Rect::from_min_max(Pos2::new(rect.left() + btn_sz, rect.top()), Pos2::new((rect.right() - btn_sz).max(rect.left() + btn_sz), rect.bottom())),
                )
            } else {
                (
                    Rect::from_min_size(rect.left_top(), Vec2::new(rect.width(), btn_sz)),
                    Rect::from_min_size(Pos2::new(rect.left(), rect.bottom() - btn_sz), Vec2::new(rect.width(), btn_sz)),
                    Rect::from_min_max(Pos2::new(rect.left(), rect.top() + btn_sz), Pos2::new(rect.right(), (rect.bottom() - btn_sz).max(rect.top() + btn_sz))),
                )
            };
            for (br, sym) in [(dec_rect, if is_horiz { "◀" } else { "▲" }), (inc_rect, if is_horiz { "▶" } else { "▼" })] {
                ui.painter().rect_filled(br, CornerRadius::same(1), theme.control_face);
                ui.painter().rect_stroke(br, CornerRadius::same(1), Stroke::new(0.8, theme.control_border), StrokeKind::Inside);
                ui.painter().text(br.center(), Align2::CENTER_CENTER, sym, FontId::proportional(9.5), fg);
            }
            let t = ((val - min) / (max - min)).clamp(0.0, 1.0);
            let thumb = if is_horiz {
                let tw = (track_rect.width() * 0.22).max(14.0).min(track_rect.width().max(4.0));
                let x = track_rect.left() + t * (track_rect.width() - tw).max(0.0);
                Rect::from_min_size(Pos2::new(x, track_rect.top() + 2.0), Vec2::new(tw, (track_rect.height() - 4.0).max(4.0)))
            } else {
                let th = (track_rect.height() * 0.22).max(14.0).min(track_rect.height().max(4.0));
                let y = track_rect.top() + t * (track_rect.height() - th).max(0.0);
                Rect::from_min_size(Pos2::new(track_rect.left() + 2.0, y), Vec2::new((track_rect.width() - 4.0).max(4.0), th))
            };
            ui.painter()
                .rect_filled(thumb, CornerRadius::same(2), theme.control_face);
            ui.painter().rect_stroke(
                thumb,
                CornerRadius::same(2),
                Stroke::new(1.0, theme.control_border),
                StrokeKind::Inside,
            );
            if !design_mode && enabled {
                let dec_r = ui.interact(dec_rect, ui.make_persistent_id(("wb_scr_dec", form_name, ctrl.id)), Sense::click());
                let inc_r = ui.interact(inc_rect, ui.make_persistent_id(("wb_scr_inc", form_name, ctrl.id)), Sense::click());
                let trk_r = ui.interact(track_rect, ui.make_persistent_id(("wb_scr", form_name, ctrl.id)), Sense::click_and_drag());
                let mut new_val = None;
                let mut emit_scroll = false;
                if dec_r.clicked() {
                    new_val = Some((val_i - small_chg).clamp(min_i, max_i));
                } else if inc_r.clicked() {
                    new_val = Some((val_i + small_chg).clamp(min_i, max_i));
                } else if trk_r.dragged() && let Some(pos) = trk_r.interact_pointer_pos() {
                    let nt = if is_horiz {
                        ((pos.x - track_rect.left()) / track_rect.width().max(1.0)).clamp(0.0, 1.0)
                    } else {
                        ((pos.y - track_rect.top()) / track_rect.height().max(1.0)).clamp(0.0, 1.0)
                    };
                    new_val = Some(((min + nt * (max - min)).round() as i64).clamp(min_i, max_i));
                    emit_scroll = true;
                } else if trk_r.clicked() && let Some(pos) = trk_r.interact_pointer_pos() {
                    let before_thumb = if is_horiz {
                        pos.x < thumb.left()
                    } else {
                        pos.y < thumb.top()
                    };
                    let after_thumb = if is_horiz {
                        pos.x > thumb.right()
                    } else {
                        pos.y > thumb.bottom()
                    };
                    if before_thumb {
                        new_val = Some((val_i - large_chg).clamp(min_i, max_i));
                    } else if after_thumb {
                        new_val = Some((val_i + large_chg).clamp(min_i, max_i));
                    }
                }
                if let Some(nv) = new_val {
                    let _ = ctrl.set_prop("value", Variant::Long(nv as i32));
                    if emit_scroll {
                        events.push(UiEvent::Scroll {
                            form: form_name.to_string(),
                            control: ctrl.name.clone(),
                            index: ctrl.index,
                        });
                    }
                    events.push(UiEvent::ScrollChange {
                        form: form_name.to_string(),
                        control: ctrl.name.clone(),
                        index: ctrl.index,
                        value: nv,
                    });
                }
            }
        }
        "shdocvwctl.webbrowser" | "shdocvw.webbrowser" | "vb.webbrowser" | "webbrowser" => {
            render_webbrowser_design_preview(ui, ctrl, rect, font, fg, theme);
        }
        other if ToolKind::from_control_type(other).is_some_and(ToolKind::is_non_visual) => {
            if design_mode
                && let Some(tool) = ToolKind::from_control_type(other)
            {
                paint_design_badge(ui.painter(), rect, theme, tool);
            }
        }
        _ => {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(2), theme.recessed_bg);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(2),
                Stroke::new(1.0, theme.border),
                StrokeKind::Inside,
            );
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                &ctrl.name,
                font,
                theme.text_secondary,
            );
        }
    }

    if !design_mode
        && !tip.is_empty()
        && !matches!(
            kind_low.as_str(),
            "vb.frame"
                | "vb.commandbutton"
                | "vb.label"
                | "vb.textbox"
                | "vb.checkbox"
                | "vb.optionbutton"
                | "vb.timer"
                | "inetctlsobjects.inet"
                | "inet"
                | "mswinsocklib.winsock"
                | "winsock"
                | "mscomdlg.commondialog"
                | "commondialog"
        )
        && !wb_runtime::wolfkit::is_wolf_component_type(&kind_low)
    {
        let tip_resp = ui.interact(
            rect,
            ui.make_persistent_id(("wb_tip_hover", form_name, ctrl.id)),
            Sense::hover(),
        );
        tip_resp.on_hover_text(&tip);
    }

    if !design_mode && is_focused && is_focusable_control(ctrl) {
        ui.painter().rect_stroke(
            rect.shrink(1.0),
            CornerRadius::same(2),
            Stroke::new(1.2, theme.selection_accent),
            StrokeKind::Inside,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_wolf_button(
    ui: &Ui,
    rect: Rect,
    caption: &str,
    ts: &TextStyle,
    face: Color32,
    theme: &WolfTheme,
    hovered: bool,
    appearance: i64,
    is_default: bool,
) {
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(3), face);
    if appearance != 0 {
        // Tactile subtle bottom bevel lip (original Wolf Basic styling)
        let lip = Rect::from_min_max(
            Pos2::new(rect.left() + 1.0, rect.bottom() - 2.0),
            Pos2::new(rect.right() - 1.0, rect.bottom()),
        );
        painter.rect_filled(lip, CornerRadius::ZERO, theme.control_shadow);
    }
    let (border_w, border_col) = if hovered {
        (1.2, theme.selection_accent)
    } else if is_default {
        (1.6, theme.brand_accent)
    } else {
        (1.0, theme.control_border)
    };
    painter.rect_stroke(
        rect,
        CornerRadius::same(3),
        Stroke::new(border_w, border_col),
        StrokeKind::Inside,
    );
    ts.paint(ui, rect.center(), Align2::CENTER_CENTER, caption);
}

pub fn paint_draw_command(
    painter: &egui::Painter,
    origin: Pos2,
    cmd: &DrawCommand,
    theme: &WolfTheme,
) {
    paint_draw_command_ex(painter, origin, cmd, 1.5, theme);
}

pub fn paint_draw_command_ex(
    painter: &egui::Painter,
    origin: Pos2,
    cmd: &DrawCommand,
    draw_width: f32,
    theme: &WolfTheme,
) {
    let sw = draw_width.clamp(1.0, 12.0);
    match cmd {
        DrawCommand::PSet { x, y, color } => {
            let p = Pos2::new(origin.x + twips_to_px(*x as i64), origin.y + twips_to_px(*y as i64));
            painter.circle_filled(p, sw.max(1.5), ole_color_to_color32(*color, theme));
        }
        DrawCommand::Line {
            x1,
            y1,
            x2,
            y2,
            color,
            filled_box,
            box_only,
        } => {
            let p1 = Pos2::new(
                origin.x + twips_to_px(*x1 as i64),
                origin.y + twips_to_px(*y1 as i64),
            );
            let p2 = Pos2::new(
                origin.x + twips_to_px(*x2 as i64),
                origin.y + twips_to_px(*y2 as i64),
            );
            let c = ole_color_to_color32(*color, theme);
            if *filled_box {
                painter.rect_filled(Rect::from_two_pos(p1, p2), CornerRadius::ZERO, c);
            } else if *box_only {
                painter.rect_stroke(
                    Rect::from_two_pos(p1, p2),
                    CornerRadius::ZERO,
                    Stroke::new(sw, c),
                    StrokeKind::Inside,
                );
            } else {
                painter.line_segment([p1, p2], Stroke::new(sw, c));
            }
        }
        DrawCommand::Circle {
            cx,
            cy,
            radius,
            color,
        } => {
            let c = Pos2::new(
                origin.x + twips_to_px(*cx as i64),
                origin.y + twips_to_px(*cy as i64),
            );
            let r = twips_to_px(*radius as i64).max(1.0);
            painter.circle_stroke(c, r, Stroke::new(sw, ole_color_to_color32(*color, theme)));
        }
        DrawCommand::PrintText { x, y, text, color } => {
            let p = Pos2::new(
                origin.x + twips_to_px(*x as i64),
                origin.y + twips_to_px(*y as i64),
            );
            painter.text(
                p,
                Align2::LEFT_TOP,
                text,
                FontId::proportional(13.0),
                ole_color_to_color32(*color, theme),
            );
        }
    }
}

/// Computes all control rectangles inside `client_rect`, honoring container nesting (`Frame`,
/// `PictureBox`, `TabStrip`/`SSTab`), `VB.Line` coordinates (`X1,Y1,X2,Y2`), and top-level `Align` docking.
pub fn compute_form_control_rects(form: &RuntimeForm, client_rect: Rect) -> Vec<Rect> {
    let mut rects = Vec::with_capacity(form.controls.len());
    let mut dock = client_rect;
    for ctrl in &form.controls {
        let align = if ctrl.parent_name.is_none() {
            ctrl.get_i64("align", 0)
        } else {
            0
        };
        let is_vis = ctrl.get_bool("visible", true);
        if align != 0 && is_vis && !is_tab_control(&ctrl.control_type) {
            let w = twips_to_px(ctrl.get_i64("width", 1215)).max(12.0);
            let h = twips_to_px(ctrl.get_i64("height", 375)).max(12.0);
            let r = match align {
                1 => {
                    // Top
                    let rh = h.min(dock.height().max(12.0));
                    let r = Rect::from_min_size(dock.left_top(), Vec2::new(dock.width(), rh));
                    dock.min.y = (dock.min.y + rh).min(dock.max.y);
                    r
                }
                2 => {
                    // Bottom
                    let rh = h.min(dock.height().max(12.0));
                    let r = Rect::from_min_size(
                        Pos2::new(dock.left(), dock.bottom() - rh),
                        Vec2::new(dock.width(), rh),
                    );
                    dock.max.y = (dock.max.y - rh).max(dock.min.y);
                    r
                }
                3 => {
                    // Left
                    let rw = w.min(dock.width().max(12.0));
                    let r = Rect::from_min_size(dock.left_top(), Vec2::new(rw, dock.height()));
                    dock.min.x = (dock.min.x + rw).min(dock.max.x);
                    r
                }
                4 => {
                    // Right
                    let rw = w.min(dock.width().max(12.0));
                    let r = Rect::from_min_size(
                        Pos2::new(dock.right() - rw, dock.top()),
                        Vec2::new(rw, dock.height()),
                    );
                    dock.max.x = (dock.max.x - rw).max(dock.min.x);
                    r
                }
                _ => control_rect_in_form(form, ctrl, client_rect.left_top()),
            };
            rects.push(r);
        } else {
            rects.push(control_rect_in_form(form, ctrl, client_rect.left_top()));
        }
    }
    rects
}

/// Computes the client-relative pixel rectangle of a control (handling container parents like `VB.Frame`).
pub fn control_rect_in_form(form: &RuntimeForm, ctrl: &RuntimeControl, client_origin: Pos2) -> Rect {
    let mut ox = 0.0f32;
    let mut oy = 0.0f32;
    let mut cur_parent = ctrl.parent_name.as_deref();
    while let Some(pname) = cur_parent {
        if let Some(pctrl) = form.controls.iter().find(|c| c.name.eq_ignore_ascii_case(pname)) {
            ox += twips_to_px(pctrl.get_i64("left", 0));
            oy += twips_to_px(pctrl.get_i64("top", 0));
            cur_parent = pctrl.parent_name.as_deref();
        } else {
            break;
        }
    }
    if ctrl.control_type.eq_ignore_ascii_case("VB.Line") {
        let x1 = twips_to_px(ctrl.get_i64("x1", 0));
        let y1 = twips_to_px(ctrl.get_i64("y1", 0));
        let x2 = twips_to_px(ctrl.get_i64("x2", 1000));
        let y2 = twips_to_px(ctrl.get_i64("y2", 0));
        let min_x = x1.min(x2);
        let min_y = y1.min(y2);
        let w = (x2 - x1).abs().max(8.0);
        let h = (y2 - y1).abs().max(8.0);
        return Rect::from_min_size(
            Pos2::new(client_origin.x + ox + min_x, client_origin.y + oy + min_y),
            Vec2::new(w, h),
        );
    }
    let left = client_origin.x + ox + twips_to_px(ctrl.get_i64("left", 0));
    let top = client_origin.y + oy + twips_to_px(ctrl.get_i64("top", 0));
    let width = twips_to_px(ctrl.get_i64("width", 1215)).max(12.0);
    let height = twips_to_px(ctrl.get_i64("height", 375)).max(12.0);
    Rect::from_min_size(Pos2::new(left, top), Vec2::new(width, height))
}

/// Captures pointer + keyboard events targeting the active form or its focused control.
pub fn collect_form_input_events(
    ui: &Ui,
    form: &RuntimeForm,
    client_rect: Rect,
    client_resp: &egui::Response,
    focused_ctl: Option<(String, Option<i64>)>,
    events: &mut Vec<UiEvent>,
) {
    let shift = current_shift_mask(ui);
    if client_resp.clicked() {
        events.push(UiEvent::FormClick {
            form: form.name.clone(),
        });
    }
    if client_resp.double_clicked() {
        events.push(UiEvent::FormDblClick {
            form: form.name.clone(),
        });
    }
    if let Some(pos) = client_resp.interact_pointer_pos() {
        let rx = (pos.x - client_rect.left()) * 15.0;
        let ry = (pos.y - client_rect.top()) * 15.0;
        let btn = current_button_mask(ui);
        if client_resp.drag_started() {
            events.push(UiEvent::FormMouseDown {
                form: form.name.clone(),
                button: btn.max(1),
                shift,
                x: rx,
                y: ry,
            });
        } else if client_resp.dragged() {
            events.push(UiEvent::FormMouseMove {
                form: form.name.clone(),
                button: btn,
                shift,
                x: rx,
                y: ry,
            });
        } else if client_resp.drag_stopped() {
            events.push(UiEvent::FormMouseUp {
                form: form.name.clone(),
                button: 1,
                shift,
                x: rx,
                y: ry,
            });
        }
    }

    let raw_events = ui.input(|i| i.events.clone());
    for ev in raw_events {
        match ev {
            egui::Event::Text(s) => {
                for ch in s.chars() {
                    let ascii = ch as u32;
                    if ascii <= 255 {
                        events.push(UiEvent::KeyPress {
                            form: form.name.clone(),
                            control: focused_ctl.clone(),
                            key_ascii: ascii as i16,
                        });
                    }
                }
            }
            egui::Event::Key {
                key,
                pressed,
                modifiers,
                repeat: false,
                ..
            } => {
                if let Some(kc) = egui_key_to_vb(key) {
                    let sh = modifiers_to_vb(modifiers);
                    if pressed {
                        events.push(UiEvent::KeyDown {
                            form: form.name.clone(),
                            control: focused_ctl.clone(),
                            key_code: kc,
                            shift: sh,
                        });
                    } else {
                        events.push(UiEvent::KeyUp {
                            form: form.name.clone(),
                            control: focused_ctl.clone(),
                            key_code: kc,
                            shift: sh,
                        });
                    }
                }
            }
            _ => {}
        }
    }
}

fn modifiers_to_vb(m: egui::Modifiers) -> i16 {
    (if m.shift { 1 } else { 0 }) | (if m.ctrl { 2 } else { 0 }) | (if m.alt { 4 } else { 0 })
}

fn current_shift_mask(ui: &Ui) -> i16 {
    ui.input(|i| modifiers_to_vb(i.modifiers))
}

fn current_button_mask(ui: &Ui) -> i16 {
    ui.input(|i| {
        let mut mask = 0i16;
        if i.pointer.button_down(egui::PointerButton::Primary) {
            mask |= 1;
        }
        if i.pointer.button_down(egui::PointerButton::Secondary) {
            mask |= 2;
        }
        if i.pointer.button_down(egui::PointerButton::Middle) {
            mask |= 4;
        }
        mask
    })
}

fn emit_pointer_and_focus(
    ui: &Ui,
    resp: &egui::Response,
    rect: Rect,
    form_name: &str,
    ctrl: &RuntimeControl,
    events: &mut Vec<UiEvent>,
) {
    if resp.clicked() || resp.gained_focus() {
        events.push(UiEvent::FocusGained {
            form: form_name.to_string(),
            control_id: ctrl.id,
        });
    }
    if resp.double_clicked() {
        events.push(UiEvent::DblClick {
            form: form_name.to_string(),
            control: ctrl.name.clone(),
            index: ctrl.index,
        });
    }
    if let Some(pos) = resp.interact_pointer_pos() {
        let rx = (pos.x - rect.left()) * 15.0;
        let ry = (pos.y - rect.top()) * 15.0;
        let shift = current_shift_mask(ui);
        let btn = current_button_mask(ui);
        if resp.drag_started() {
            events.push(UiEvent::MouseDown {
                form: form_name.to_string(),
                control: ctrl.name.clone(),
                index: ctrl.index,
                button: btn.max(1),
                shift,
                x: rx,
                y: ry,
            });
        } else if resp.drag_stopped() {
            events.push(UiEvent::MouseUp {
                form: form_name.to_string(),
                control: ctrl.name.clone(),
                index: ctrl.index,
                button: 1,
                shift,
                x: rx,
                y: ry,
            });
        }
    }
}

fn egui_key_to_vb(key: egui::Key) -> Option<i16> {
    use egui::Key;
    Some(match key {
        Key::Backspace => 8,
        Key::Tab => 9,
        Key::Enter => 13,
        Key::Escape => 27,
        Key::Space => 32,
        Key::PageUp => 33,
        Key::PageDown => 34,
        Key::End => 35,
        Key::Home => 36,
        Key::ArrowLeft => 37,
        Key::ArrowUp => 38,
        Key::ArrowRight => 39,
        Key::ArrowDown => 40,
        Key::Delete => 46,
        Key::Num0 => 48,
        Key::Num1 => 49,
        Key::Num2 => 50,
        Key::Num3 => 51,
        Key::Num4 => 52,
        Key::Num5 => 53,
        Key::Num6 => 54,
        Key::Num7 => 55,
        Key::Num8 => 56,
        Key::Num9 => 57,
        Key::A => 65,
        Key::B => 66,
        Key::C => 67,
        Key::D => 68,
        Key::E => 69,
        Key::F => 70,
        Key::G => 71,
        Key::H => 72,
        Key::I => 73,
        Key::J => 74,
        Key::K => 75,
        Key::L => 76,
        Key::M => 77,
        Key::N => 78,
        Key::O => 79,
        Key::P => 80,
        Key::Q => 81,
        Key::R => 82,
        Key::S => 83,
        Key::T => 84,
        Key::U => 85,
        Key::V => 86,
        Key::W => 87,
        Key::X => 88,
        Key::Y => 89,
        Key::Z => 90,
        Key::F1 => 112,
        Key::F2 => 113,
        Key::F3 => 114,
        Key::F4 => 115,
        Key::F5 => 116,
        Key::F6 => 117,
        Key::F7 => 118,
        Key::F8 => 119,
        Key::F9 => 120,
        Key::F10 => 121,
        Key::F11 => 122,
        Key::F12 => 123,
        _ => return None,
    })
}

fn paint_design_badge(painter: &egui::Painter, rect: Rect, theme: &WolfTheme, tool: ToolKind) {
    painter.rect_filled(rect, CornerRadius::same(4), theme.recessed_bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0, theme.border),
        StrokeKind::Inside,
    );
    paint_tool_icon(
        painter,
        rect.shrink(4.0),
        tool,
        theme.text_primary,
        theme.brand_accent,
    );
}

#[allow(clippy::too_many_arguments)]
fn render_grid_control(
    ui: &mut Ui,
    form_name: &str,
    ctrl: &mut RuntimeControl,
    rect: Rect,
    ts: &TextStyle,
    fg: Color32,
    back_raw: u32,
    appearance: i64,
    theme: &WolfTheme,
    design_mode: bool,
    enabled: bool,
    is_datagrid: bool,
    events: &mut Vec<UiEvent>,
) {
    let font = ts.font.clone();
    let fill = ole_color_to_color32(back_raw, theme);
    paint_box_frame(ui.painter(), rect, fill, 1, appearance, 2, theme);

    let mut top_y = rect.top();
    if is_datagrid {
        let cap = ctrl.get_str("caption");
        if !cap.is_empty() && rect.height() > 44.0 {
            let bar_r = Rect::from_min_size(rect.left_top(), Vec2::new(rect.width(), 20.0));
            ui.painter().rect_filled(bar_r, CornerRadius::same(1), theme.form_titlebar);
            ui.painter().text(
                Pos2::new(bar_r.left() + 6.0, bar_r.center().y),
                Align2::LEFT_CENTER,
                cap,
                font.clone(),
                theme.form_titlebar_text,
            );
            top_y += 20.0;
        }
    }

    let show_col_headers = if is_datagrid {
        ctrl.get_bool("columnheaders", true)
    } else {
        true
    };
    let show_rec_sel = is_datagrid && ctrl.get_bool("recordselectors", true);
    let rec_sel_w = if show_rec_sel { 18.0 } else { 0.0 };
    let grid_lines = ctrl.get_bool("gridlines", true);
    let sel_mode = ctrl.get_i64("selectionmode", 0);
    let allow_resize = ctrl.get_i64("allowuserresizing", 0);
    let fixed_bg_raw = ctrl.get_i64("backcolorfixed", -2147483633) as u32;
    let fixed_bg = if fixed_bg_raw == 0x8000_000F {
        theme.recessed_bg
    } else {
        ole_color_to_color32(fixed_bg_raw, theme)
    };

    let rows = ctrl.grid.rows.max(1);
    let cols = ctrl.grid.cols.max(1);
    let body_rect = Rect::from_min_max(Pos2::new(rect.left(), top_y), rect.right_bottom());
    let row_h = (body_rect.height() / (rows.min(12) as f32)).clamp(18.0, 26.0);
    let fixed_rows = if show_col_headers {
        ctrl.grid.fixed_rows
    } else {
        0
    };
    let fixed_cols = ctrl.grid.fixed_cols;
    let cur_row = ctrl.grid.cur_row;
    let cur_col = ctrl.grid.cur_col;

    if ctrl.grid.col_widths.len() < cols {
        ctrl.grid.col_widths.resize(cols, 96.0);
    }
    let total_w: f32 = ctrl.grid.col_widths.iter().take(cols).copied().sum::<f32>().max(1.0);
    let avail_w = (body_rect.width() - rec_sel_w).max(24.0);
    let col_widths: Vec<f32> = if allow_resize == 1 || allow_resize == 3 {
        ctrl.grid.col_widths.iter().take(cols).copied().map(|w| w.max(28.0)).collect()
    } else {
        ctrl.grid.col_widths.iter().take(cols).copied().map(|w| (w / total_w) * avail_w).collect()
    };

    let clip_painter = ui.painter().with_clip_rect(body_rect.shrink(1.0));
    let mut clicked_cell: Option<(usize, usize)> = None;
    let mut resize_delta: Option<(usize, f32)> = None;
    let mut delete_row: Option<usize> = None;
    let mut do_add_new = false;

    let start_r = if show_col_headers { 0 } else { ctrl.grid.fixed_rows.min(rows - 1) };
    let mut visual_r = 0usize;
    for r in start_r..rows {
        let y0 = body_rect.top() + (visual_r as f32) * row_h;
        visual_r += 1;
        if y0 >= body_rect.bottom() {
            break;
        }
        let y1 = (y0 + row_h).min(body_rect.bottom());

        if show_rec_sel {
            let sr = Rect::from_min_max(Pos2::new(body_rect.left(), y0), Pos2::new(body_rect.left() + rec_sel_w, y1));
            clip_painter.rect_filled(sr, CornerRadius::ZERO, fixed_bg);
            if grid_lines {
                clip_painter.rect_stroke(sr, CornerRadius::ZERO, Stroke::new(0.6, theme.border), StrokeKind::Inside);
            }
            if r >= fixed_rows && r == cur_row {
                clip_painter.text(sr.center(), Align2::CENTER_CENTER, "▸", FontId::proportional(10.0), theme.brand_accent);
                if !design_mode && enabled && ctrl.grid.allow_delete {
                    let dr = ui.interact(sr, ui.make_persistent_id(("wb_gdel", form_name, ctrl.id, r)), Sense::click())
                        .on_hover_text("Click to delete row");
                    if dr.double_clicked() {
                        delete_row = Some(r);
                    }
                }
            }
        }

        let mut x0 = body_rect.left() + rec_sel_w;
        for c in 0..cols {
            let cw = col_widths[c];
            if x0 >= body_rect.right() {
                break;
            }
            let x1 = (x0 + cw).min(body_rect.right());
            let cell_rect = Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1));
            let is_fixed = r < fixed_rows || c < fixed_cols;
            let is_active = !is_fixed && r == cur_row && c == cur_col;
            let is_band = !is_fixed
                && ((sel_mode == 1 && r == cur_row) || (sel_mode == 2 && c == cur_col));

            if is_fixed {
                clip_painter.rect_filled(cell_rect, CornerRadius::ZERO, fixed_bg);
            } else if (is_active || is_band) && !design_mode {
                clip_painter.rect_filled(cell_rect, CornerRadius::ZERO, theme.selection_accent.gamma_multiply(0.22));
            }
            if grid_lines {
                clip_painter.rect_stroke(
                    cell_rect,
                    CornerRadius::ZERO,
                    Stroke::new(0.6, theme.border),
                    StrokeKind::Inside,
                );
            }

            if !design_mode && enabled && is_datagrid && is_active && ctrl.grid.allow_update && r >= fixed_rows {
                let mut val = ctrl.grid.get_cell(r, c);
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(cell_rect.shrink(1.0)));
                let ed = egui::TextEdit::singleline(&mut val)
                    .font(font.clone())
                    .text_color(fg)
                    .frame(egui::Frame::NONE);
                let er = child.add_sized(cell_rect.shrink(1.0).size(), ed);
                if er.changed() {
                    ctrl.grid.set_cell(r, c, val.clone());
                    events.push(UiEvent::GridCellEdited {
                        form: form_name.to_string(),
                        control: ctrl.name.clone(),
                        index: ctrl.index,
                        row_idx: r,
                        col_idx: c,
                        new_val: val,
                    });
                }
            } else {
                let text = if is_datagrid && r == 0 && c < ctrl.grid.col_captions.len() {
                    ctrl.grid.col_captions[c].clone()
                } else {
                    ctrl.grid.get_cell(r, c)
                };
                clip_painter.text(
                    Pos2::new(cell_rect.left() + 4.0, cell_rect.center().y),
                    Align2::LEFT_CENTER,
                    text,
                    font.clone(),
                    fg,
                );
            }

            if !design_mode && enabled {
                let resp = ui.interact(
                    cell_rect,
                    ui.make_persistent_id(("wb_gcell", form_name, ctrl.id, r, c)),
                    Sense::click(),
                );
                if resp.clicked() {
                    clicked_cell = Some((r, c));
                }
                if r < fixed_rows && (allow_resize == 1 || allow_resize == 3) {
                    let edge_r = Rect::from_min_max(Pos2::new(x1 - 3.0, y0), Pos2::new(x1 + 3.0, y1));
                    let rr = ui.interact(
                        edge_r,
                        ui.make_persistent_id(("wb_gres", form_name, ctrl.id, c)),
                        Sense::drag(),
                    );
                    if rr.hovered() || rr.dragged() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    }
                    if rr.dragged() {
                        resize_delta = Some((c, rr.drag_delta().x));
                    }
                }
            }
            x0 += cw;
        }
    }

    if !design_mode && enabled && is_datagrid && ctrl.grid.allow_add_new {
        let add_y = body_rect.top() + (visual_r as f32) * row_h;
        if add_y + 18.0 <= body_rect.bottom() {
            let add_r = Rect::from_min_size(Pos2::new(body_rect.left(), add_y), Vec2::new(body_rect.width().min(120.0), 18.0));
            let ar = ui.interact(add_r, ui.make_persistent_id(("wb_gadd", form_name, ctrl.id)), Sense::click());
            clip_painter.text(Pos2::new(add_r.left() + 6.0, add_r.center().y), Align2::LEFT_CENTER, "+ New Row", FontId::proportional(11.0), theme.brand_accent);
            if ar.clicked() {
                do_add_new = true;
            }
        }
    }

    if let Some((c, dx)) = resize_delta
        && c < ctrl.grid.col_widths.len()
    {
        ctrl.grid.col_widths[c] = (ctrl.grid.col_widths[c] + dx).max(28.0);
    }
    if let Some(dr) = delete_row {
        ctrl.grid.remove_item(dr);
        ctrl.props.insert("rows".to_string(), Variant::Long(ctrl.grid.rows as i32));
    }
    if do_add_new {
        ctrl.grid.resize(ctrl.grid.rows + 1, ctrl.grid.cols);
        ctrl.grid.cur_row = ctrl.grid.rows - 1;
        ctrl.props.insert("rows".to_string(), Variant::Long(ctrl.grid.rows as i32));
    }

    if let Some((r, c)) = clicked_cell {
        events.push(UiEvent::FocusGained {
            form: form_name.to_string(),
            control_id: ctrl.id,
        });
        if r < fixed_rows && is_datagrid {
            events.push(UiEvent::GridHeadClick {
                form: form_name.to_string(),
                control: ctrl.name.clone(),
                index: ctrl.index,
                col_idx: c,
            });
        } else {
            let last_r = ctrl.grid.cur_row;
            let last_c = ctrl.grid.cur_col;
            ctrl.grid.cur_row = r;
            ctrl.grid.cur_col = c;
            events.push(UiEvent::GridRowColChange {
                form: form_name.to_string(),
                control: ctrl.name.clone(),
                index: ctrl.index,
                last_row: last_r,
                last_col: last_c,
                new_row: r,
            });
            events.push(UiEvent::Click {
                form: form_name.to_string(),
                control: ctrl.name.clone(),
                index: ctrl.index,
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_listview_control(
    ui: &mut Ui,
    form_name: &str,
    ctrl: &mut RuntimeControl,
    rect: Rect,
    ts: &TextStyle,
    fg: Color32,
    back_raw: u32,
    appearance: i64,
    theme: &WolfTheme,
    design_mode: bool,
    enabled: bool,
    events: &mut Vec<UiEvent>,
) {
    let font = ts.font.clone();
    let fill = ole_color_to_color32(back_raw, theme);
    paint_box_frame(ui.painter(), rect, fill, 1, appearance, 2, theme);

    let view = ctrl.get_i64("view", 3); // 0 Icon, 1 SmallIcon, 2 List, 3 Report
    let hide_headers = ctrl.get_bool("hidecolumnheaders", false);
    let grid_lines = ctrl.get_bool("gridlines", true);
    let full_row = ctrl.get_bool("fullrowselect", true);
    let checkboxes = ctrl.get_bool("checkboxes", false);

    let inner = rect.shrink(2.0);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
    child.set_clip_rect(inner);
    let mut clicked_col: Option<usize> = None;
    let mut clicked_row: Option<usize> = None;
    let mut toggle_check: Option<usize> = None;

    child.vertical(|ui| {
        let cols = ctrl.list_view.columns.clone();
        if view == 3 && !hide_headers && !cols.is_empty() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for (ci, col) in cols.iter().enumerate() {
                    let w = (col.width.clamp(48.0, inner.width())).min(inner.width() / cols.len().max(1) as f32 + 40.0);
                    let (hr, hresp) = ui.allocate_exact_size(Vec2::new(w, 20.0), Sense::click());
                    ui.painter().rect_filled(hr, CornerRadius::ZERO, theme.recessed_bg);
                    ui.painter().rect_stroke(hr, CornerRadius::ZERO, Stroke::new(0.6, theme.border), StrokeKind::Inside);
                    ui.painter().text(
                        Pos2::new(hr.left() + 4.0, hr.center().y),
                        Align2::LEFT_CENTER,
                        &col.text,
                        font.clone(),
                        fg,
                    );
                    if !design_mode && enabled && hresp.clicked() {
                        clicked_col = Some(ci);
                    }
                }
            });
        }
        egui::ScrollArea::vertical()
            .id_salt(("wb_lv", form_name, ctrl.id))
            .max_height((inner.height() - if view == 3 && !hide_headers { 22.0 } else { 2.0 }).max(20.0))
            .show(ui, |ui| {
                if view == 0 || view == 1 {
                    // Icon / SmallIcon grid
                    let tile_w = if view == 0 { 84.0 } else { 130.0 };
                    let tile_h = if view == 0 { 54.0 } else { 24.0 };
                    ui.horizontal_wrapped(|ui| {
                        for (ri, item) in ctrl.list_view.items.iter().enumerate() {
                            let selected = ctrl.list_view.selected_idx == Some(ri) || item.selected;
                            let (tr, resp) = ui.allocate_exact_size(Vec2::new(tile_w, tile_h), Sense::click());
                            if selected {
                                ui.painter().rect_filled(tr, CornerRadius::same(3), theme.selection_accent.gamma_multiply(0.35));
                            }
                            if view == 0 {
                                let icon_r = Rect::from_center_size(Pos2::new(tr.center().x, tr.top() + 18.0), Vec2::splat(20.0));
                                ui.painter().rect_filled(icon_r, CornerRadius::same(3), theme.brand_accent.gamma_multiply(0.75));
                                ui.painter().text(Pos2::new(tr.center().x, tr.bottom() - 12.0), Align2::CENTER_CENTER, &item.text, font.clone(), fg);
                            } else {
                                let icon_r = Rect::from_min_size(Pos2::new(tr.left() + 4.0, tr.center().y - 6.0), Vec2::splat(12.0));
                                ui.painter().rect_filled(icon_r, CornerRadius::same(2), theme.brand_accent.gamma_multiply(0.75));
                                ui.painter().text(Pos2::new(icon_r.right() + 5.0, tr.center().y), Align2::LEFT_CENTER, &item.text, font.clone(), fg);
                            }
                            if !design_mode && enabled && resp.clicked() {
                                clicked_row = Some(ri);
                            }
                        }
                    });
                } else if view == 2 {
                    // List view
                    for (ri, item) in ctrl.list_view.items.iter().enumerate() {
                        let selected = ctrl.list_view.selected_idx == Some(ri) || item.selected;
                        ui.horizontal(|ui| {
                            if checkboxes {
                                let mut chk = item.checked;
                                if ui.checkbox(&mut chk, "").changed() && !design_mode && enabled {
                                    toggle_check = Some(ri);
                                }
                            }
                            let resp = ui.selectable_label(selected, egui::RichText::new(&item.text).font(font.clone()).color(fg));
                            if !design_mode && enabled && resp.clicked() {
                                clicked_row = Some(ri);
                            }
                        });
                    }
                } else {
                    // Report view
                    let row_h = (font.size + 8.0).max(20.0);
                    let col_count = cols.len().max(1);
                    for (ri, item) in ctrl.list_view.items.iter().enumerate() {
                        let selected = ctrl.list_view.selected_idx == Some(ri) || item.selected;
                        let (row_r, resp) = ui.allocate_exact_size(Vec2::new(inner.width(), row_h), Sense::click());
                        if selected && full_row {
                            ui.painter().rect_filled(row_r, CornerRadius::ZERO, theme.selection_accent.gamma_multiply(0.32));
                        }
                        if grid_lines {
                            ui.painter().rect_stroke(row_r, CornerRadius::ZERO, Stroke::new(0.4, theme.border), StrokeKind::Inside);
                        }
                        let mut x = row_r.left();
                        for ci in 0..col_count {
                            let w = cols.get(ci)
                                .map(|c| (c.width.clamp(48.0, inner.width())).min(inner.width() / col_count as f32 + 40.0))
                                .unwrap_or(inner.width());
                            let cell_r = Rect::from_min_size(Pos2::new(x, row_r.top()), Vec2::new(w, row_h));
                            if ci == 0 && selected && !full_row {
                                ui.painter().rect_filled(cell_r, CornerRadius::ZERO, theme.selection_accent.gamma_multiply(0.32));
                            }
                            let mut tx = cell_r.left() + 4.0;
                            if ci == 0 && checkboxes {
                                let br = Rect::from_min_size(Pos2::new(tx, cell_r.center().y - 6.0), Vec2::splat(12.0));
                                ui.painter().rect_filled(br, CornerRadius::same(1), theme.elevated_bg);
                                ui.painter().rect_stroke(br, CornerRadius::same(1), Stroke::new(1.0, theme.control_border), StrokeKind::Inside);
                                if item.checked {
                                    ui.painter().line_segment([Pos2::new(br.left() + 2.0, br.center().y), Pos2::new(br.center().x - 0.5, br.bottom() - 2.5)], Stroke::new(1.6, theme.brand_accent));
                                    ui.painter().line_segment([Pos2::new(br.center().x - 0.5, br.bottom() - 2.5), Pos2::new(br.right() - 2.0, br.top() + 2.5)], Stroke::new(1.6, theme.brand_accent));
                                }
                                if !design_mode && enabled {
                                    let cr = ui.interact(br, ui.make_persistent_id(("wb_lv_chk", form_name, ctrl.id, ri)), Sense::click());
                                    if cr.clicked() {
                                        toggle_check = Some(ri);
                                    }
                                }
                                tx = br.right() + 5.0;
                            }
                            let text = if ci == 0 {
                                item.text.as_str()
                            } else {
                                item.sub_items.get(ci - 1).map(|s| s.as_str()).unwrap_or("")
                            };
                            let cp = ui.painter().with_clip_rect(cell_r);
                            cp.text(Pos2::new(tx, cell_r.center().y), Align2::LEFT_CENTER, text, font.clone(), fg);
                            x += w;
                        }
                        if !design_mode && enabled && resp.clicked() {
                            clicked_row = Some(ri);
                        }
                    }
                }
            });
    });

    if let Some(ri) = toggle_check
        && let Some(it) = ctrl.list_view.items.get_mut(ri)
    {
        it.checked = !it.checked;
    }
    if let Some(ci) = clicked_col {
        events.push(UiEvent::FocusGained {
            form: form_name.to_string(),
            control_id: ctrl.id,
        });
        events.push(UiEvent::ListViewColumnClick {
            form: form_name.to_string(),
            control: ctrl.name.clone(),
            index: ctrl.index,
            control_id: ctrl.id,
            col_idx: ci,
        });
    }
    if let Some(ri) = clicked_row {
        ctrl.list_view.selected_idx = Some(ri);
        for (i, it) in ctrl.list_view.items.iter_mut().enumerate() {
            it.selected = i == ri;
        }
        events.push(UiEvent::FocusGained {
            form: form_name.to_string(),
            control_id: ctrl.id,
        });
        events.push(UiEvent::ListViewItemClick {
            form: form_name.to_string(),
            control: ctrl.name.clone(),
            index: ctrl.index,
            control_id: ctrl.id,
            item_idx: ri,
        });
        events.push(UiEvent::Click {
            form: form_name.to_string(),
            control: ctrl.name.clone(),
            index: ctrl.index,
        });
    }
}

fn collect_visible_tv_nodes(
    nodes: &[wb_runtime::forms::TvNode],
    parent_id: Option<usize>,
    depth: usize,
    out: &mut Vec<(usize, usize, String, bool, bool, bool)>,
) {
    for n in nodes.iter().filter(|n| n.parent_id == parent_id) {
        let has_children = nodes.iter().any(|c| c.parent_id == Some(n.id));
        out.push((n.id, depth, n.text.clone(), has_children, n.expanded, n.checked));
        if has_children && n.expanded {
            collect_visible_tv_nodes(nodes, Some(n.id), depth + 1, out);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_treeview_control(
    ui: &mut Ui,
    form_name: &str,
    ctrl: &mut RuntimeControl,
    rect: Rect,
    ts: &TextStyle,
    fg: Color32,
    back_raw: u32,
    appearance: i64,
    theme: &WolfTheme,
    design_mode: bool,
    enabled: bool,
    events: &mut Vec<UiEvent>,
) {
    let font = ts.font.clone();
    let fill = ole_color_to_color32(back_raw, theme);
    paint_box_frame(ui.painter(), rect, fill, 1, appearance, 2, theme);

    let line_style = ctrl.get_i64("linestyle", 1); // 0 TreeLines, 1 RootLines
    let indent_px = (ctrl.get_i64("indentation", 28) as f32).clamp(10.0, 48.0);
    let checkboxes = ctrl.get_bool("checkboxes", false);

    let mut visible_nodes = Vec::new();
    collect_visible_tv_nodes(&ctrl.tree_view.nodes, None, 0, &mut visible_nodes);

    let mut toggle_id: Option<(usize, bool)> = None;
    let mut select_id: Option<usize> = None;
    let mut check_id: Option<usize> = None;

    let inner = rect.shrink(3.0);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
    child.set_clip_rect(inner);
    let row_h = (font.size + 8.0).max(20.0);
    egui::ScrollArea::vertical()
        .id_salt(("wb_tv", form_name, ctrl.id))
        .max_height(inner.height())
        .show(&mut child, |ui| {
            for (nid, depth, text, has_children, expanded, checked) in visible_nodes {
                let (row_r, _) = ui.allocate_exact_size(Vec2::new(inner.width(), row_h), Sense::hover());
                let x_base = row_r.left() + depth as f32 * (indent_px * 0.65);
                if depth > 0 || line_style == 1 {
                    let cy = row_r.center().y;
                    let lx = (x_base - 8.0).max(row_r.left() + 4.0);
                    ui.painter().line_segment([Pos2::new(lx, row_r.top()), Pos2::new(lx, row_r.bottom())], Stroke::new(0.8, theme.border));
                    ui.painter().line_segment([Pos2::new(lx, cy), Pos2::new(x_base + 4.0, cy)], Stroke::new(0.8, theme.border));
                }
                let mut cur_x = x_base + 4.0;
                if has_children {
                    let sym_r = Rect::from_min_size(Pos2::new(cur_x, row_r.center().y - 8.0), Vec2::splat(16.0));
                    let sym = if expanded { "▾" } else { "▸" };
                    ui.painter().text(sym_r.center(), Align2::CENTER_CENTER, sym, FontId::proportional(11.0), fg);
                    if !design_mode && enabled {
                        let sr = ui.interact(sym_r, ui.make_persistent_id(("wb_tv_exp", form_name, ctrl.id, nid)), Sense::click());
                        if sr.clicked() {
                            toggle_id = Some((nid, !expanded));
                        }
                    }
                    cur_x += 18.0;
                } else {
                    cur_x += 14.0;
                }
                if checkboxes {
                    let br = Rect::from_min_size(Pos2::new(cur_x, row_r.center().y - 6.0), Vec2::splat(12.0));
                    ui.painter().rect_filled(br, CornerRadius::same(1), theme.elevated_bg);
                    ui.painter().rect_stroke(br, CornerRadius::same(1), Stroke::new(1.0, theme.control_border), StrokeKind::Inside);
                    if checked {
                        ui.painter().line_segment([Pos2::new(br.left() + 2.0, br.center().y), Pos2::new(br.center().x - 0.5, br.bottom() - 2.5)], Stroke::new(1.6, theme.brand_accent));
                        ui.painter().line_segment([Pos2::new(br.center().x - 0.5, br.bottom() - 2.5), Pos2::new(br.right() - 2.0, br.top() + 2.5)], Stroke::new(1.6, theme.brand_accent));
                    }
                    if !design_mode && enabled {
                        let cr = ui.interact(br, ui.make_persistent_id(("wb_tv_chk", form_name, ctrl.id, nid)), Sense::click());
                        if cr.clicked() {
                            check_id = Some(nid);
                        }
                    }
                    cur_x += 17.0;
                }
                let lbl_r = Rect::from_min_max(Pos2::new(cur_x, row_r.top()), row_r.right_bottom());
                let sel = ctrl.tree_view.selected_id == Some(nid);
                if sel {
                    ui.painter().rect_filled(lbl_r, CornerRadius::same(2), theme.selection_accent);
                }
                ui.painter().text(
                    Pos2::new(lbl_r.left() + 4.0, lbl_r.center().y),
                    Align2::LEFT_CENTER,
                    &text,
                    font.clone(),
                    if sel { Color32::WHITE } else { fg },
                );
                if !design_mode && enabled {
                    let lr = ui.interact(lbl_r, ui.make_persistent_id(("wb_tv_lbl", form_name, ctrl.id, nid)), Sense::click());
                    if lr.clicked() {
                        select_id = Some(nid);
                    }
                }
            }
        });

    if let Some(nid) = check_id
        && let Some(n) = ctrl.tree_view.nodes.iter_mut().find(|n| n.id == nid)
    {
        n.checked = !n.checked;
    }
    if let Some((nid, new_exp)) = toggle_id {
        if let Some(n) = ctrl.tree_view.nodes.iter_mut().find(|n| n.id == nid) {
            n.expanded = new_exp;
        }
        events.push(UiEvent::TreeViewExpand {
            form: form_name.to_string(),
            control: ctrl.name.clone(),
            index: ctrl.index,
            control_id: ctrl.id,
            node_id: nid,
            expanded: new_exp,
        });
    }
    if let Some(nid) = select_id {
        ctrl.tree_view.selected_id = Some(nid);
        events.push(UiEvent::FocusGained {
            form: form_name.to_string(),
            control_id: ctrl.id,
        });
        events.push(UiEvent::TreeViewNodeClick {
            form: form_name.to_string(),
            control: ctrl.name.clone(),
            index: ctrl.index,
            control_id: ctrl.id,
            node_id: nid,
        });
        events.push(UiEvent::Click {
            form: form_name.to_string(),
            control: ctrl.name.clone(),
            index: ctrl.index,
        });
    }
}

fn render_progressbar_control(
    ui: &mut Ui,
    ctrl: &RuntimeControl,
    rect: Rect,
    appearance: i64,
    theme: &WolfTheme,
) {
    let border_style = ctrl.get_i64("borderstyle", 1);
    paint_box_frame(ui.painter(), rect, theme.recessed_bg, border_style, appearance, 3, theme);
    let min = ctrl.get_i64("min", 0) as f32;
    let max = ctrl.get_i64("max", 100).max(ctrl.get_i64("min", 0) + 1) as f32;
    let val = ctrl.get_i64("value", 0) as f32;
    let frac = ((val - min) / (max - min)).clamp(0.0, 1.0);
    let vertical = ctrl.get_i64("orientation", 0) == 1;
    let smooth = ctrl.get_i64("scrolling", 1) == 1;
    let inner = rect.shrink(2.0);
    if frac <= 0.0 {
        return;
    }
    if smooth {
        let fill_rect = if vertical {
            let fh = inner.height() * frac;
            Rect::from_min_max(Pos2::new(inner.left(), inner.bottom() - fh), inner.right_bottom())
        } else {
            Rect::from_min_size(inner.left_top(), Vec2::new(inner.width() * frac, inner.height()))
        };
        ui.painter().rect_filled(fill_rect, CornerRadius::same(2), theme.brand_accent);
    } else {
        // Standard segmented blocks
        let seg = 10.0;
        let gap = 2.0;
        let step = seg + gap;
        if vertical {
            let max_h = inner.height() * frac;
            let mut y = inner.bottom();
            while y - 2.0 > inner.bottom() - max_h {
                let top = (y - seg).max(inner.top());
                let br = Rect::from_min_max(Pos2::new(inner.left(), top), Pos2::new(inner.right(), y));
                ui.painter().rect_filled(br, CornerRadius::same(1), theme.brand_accent);
                y -= step;
            }
        } else {
            let max_w = inner.width() * frac;
            let mut x = inner.left();
            while x + 2.0 < inner.left() + max_w {
                let right = (x + seg).min(inner.right());
                let br = Rect::from_min_max(Pos2::new(x, inner.top()), Pos2::new(right, inner.bottom()));
                ui.painter().rect_filled(br, CornerRadius::same(1), theme.brand_accent);
                x += step;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_slider_control(
    ui: &mut Ui,
    form_name: &str,
    ctrl: &mut RuntimeControl,
    rect: Rect,
    theme: &WolfTheme,
    design_mode: bool,
    enabled: bool,
    events: &mut Vec<UiEvent>,
) {
    let min_i = ctrl.get_i64("min", 0);
    let max_i = ctrl.get_i64("max", 10).max(min_i + 1);
    let min = min_i as f32;
    let max = max_i as f32;
    let val = ctrl.get_i64("value", 0).clamp(min_i, max_i) as f32;
    let t = ((val - min) / (max - min)).clamp(0.0, 1.0);
    let vertical = ctrl.get_i64("orientation", 0) == 1;
    let tick_style = ctrl.get_i64("tickstyle", 0); // 0 Bottom/Right, 1 Top/Left, 2 Both, 3 None
    let tick_freq = ctrl.get_i64("tickfrequency", 1).max(1) as f32;

    if vertical {
        let cx = rect.center().x;
        let track = Rect::from_min_size(
            Pos2::new(cx - 2.0, rect.top() + 8.0),
            Vec2::new(4.0, (rect.height() - 16.0).max(8.0)),
        );
        ui.painter().rect_filled(track, CornerRadius::same(2), theme.recessed_bg);
        ui.painter().rect_stroke(track, CornerRadius::same(2), Stroke::new(1.0, theme.border), StrokeKind::Inside);
        if tick_style != 3 {
            let mut tv = min;
            while tv <= max + 0.01 {
                let frac = (tv - min) / (max - min);
                let ty = track.bottom() - frac * track.height();
                if matches!(tick_style, 0 | 2) {
                    ui.painter().line_segment([Pos2::new(track.right() + 3.0, ty), Pos2::new(track.right() + 7.0, ty)], Stroke::new(1.0, theme.text_secondary));
                }
                if matches!(tick_style, 1 | 2) {
                    ui.painter().line_segment([Pos2::new(track.left() - 7.0, ty), Pos2::new(track.left() - 3.0, ty)], Stroke::new(1.0, theme.text_secondary));
                }
                tv += tick_freq;
            }
        }
        let ky = track.bottom() - t * track.height();
        let knob = Rect::from_center_size(Pos2::new(cx, ky), Vec2::new((rect.width() - 6.0).clamp(14.0, 22.0), 12.0));
        ui.painter().rect_filled(knob, CornerRadius::same(2), theme.control_face);
        ui.painter().rect_stroke(knob, CornerRadius::same(2), Stroke::new(1.1, theme.brand_accent), StrokeKind::Inside);

        if !design_mode && enabled {
            let resp = ui.interact(rect, ui.make_persistent_id(("wb_slider", form_name, ctrl.id)), Sense::click_and_drag());
            if (resp.dragged() || resp.clicked()) && let Some(pos) = resp.interact_pointer_pos() {
                let nt = ((track.bottom() - pos.y) / track.height().max(1.0)).clamp(0.0, 1.0);
                let nv = (min + nt * (max - min)).round() as i64;
                let _ = ctrl.set_prop("value", Variant::Long(nv as i32));
                if resp.dragged() {
                    events.push(UiEvent::Scroll { form: form_name.to_string(), control: ctrl.name.clone(), index: ctrl.index });
                }
                events.push(UiEvent::ScrollChange { form: form_name.to_string(), control: ctrl.name.clone(), index: ctrl.index, value: nv });
            }
        }
    } else {
        let y = rect.center().y;
        let track = Rect::from_min_size(
            Pos2::new(rect.left() + 8.0, y - 2.0),
            Vec2::new((rect.width() - 16.0).max(8.0), 4.0),
        );
        ui.painter().rect_filled(track, CornerRadius::same(2), theme.recessed_bg);
        ui.painter().rect_stroke(track, CornerRadius::same(2), Stroke::new(1.0, theme.border), StrokeKind::Inside);
        if tick_style != 3 {
            let mut tv = min;
            while tv <= max + 0.01 {
                let frac = (tv - min) / (max - min);
                let tx = track.left() + frac * track.width();
                if matches!(tick_style, 0 | 2) {
                    ui.painter().line_segment([Pos2::new(tx, track.bottom() + 3.0), Pos2::new(tx, track.bottom() + 7.0)], Stroke::new(1.0, theme.text_secondary));
                }
                if matches!(tick_style, 1 | 2) {
                    ui.painter().line_segment([Pos2::new(tx, track.top() - 7.0), Pos2::new(tx, track.top() - 3.0)], Stroke::new(1.0, theme.text_secondary));
                }
                tv += tick_freq;
            }
        }
        let kx = track.left() + t * track.width();
        let knob = Rect::from_center_size(Pos2::new(kx, y), Vec2::new(12.0, (rect.height() - 6.0).clamp(14.0, 22.0)));
        ui.painter().rect_filled(knob, CornerRadius::same(2), theme.control_face);
        ui.painter().rect_stroke(knob, CornerRadius::same(2), Stroke::new(1.1, theme.brand_accent), StrokeKind::Inside);

        if !design_mode && enabled {
            let resp = ui.interact(
                rect,
                ui.make_persistent_id(("wb_slider", form_name, ctrl.id)),
                Sense::click_and_drag(),
            );
            if (resp.dragged() || resp.clicked())
                && let Some(pos) = resp.interact_pointer_pos()
            {
                let nt = ((pos.x - track.left()) / track.width().max(1.0)).clamp(0.0, 1.0);
                let nv = (min + nt * (max - min)).round() as i64;
                let _ = ctrl.set_prop("value", Variant::Long(nv as i32));
                if resp.dragged() {
                    events.push(UiEvent::Scroll {
                        form: form_name.to_string(),
                        control: ctrl.name.clone(),
                        index: ctrl.index,
                    });
                }
                events.push(UiEvent::ScrollChange {
                    form: form_name.to_string(),
                    control: ctrl.name.clone(),
                    index: ctrl.index,
                    value: nv,
                });
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_tabstrip_control(
    ui: &mut Ui,
    form_name: &str,
    ctrl: &mut RuntimeControl,
    rect: Rect,
    ts: &TextStyle,
    _fg: Color32,
    back_raw: u32,
    bg: Color32,
    appearance: i64,
    theme: &WolfTheme,
    design_mode: bool,
    enabled: bool,
    events: &mut Vec<UiEvent>,
) {
    let layout = compute_tabstrip_layout(ctrl, rect);
    let placement = ctrl.get_i64("placement", 0); // 0 Top, 1 Bottom, 2 Left, 3 Right
    let style = ctrl.get_i64("style", 0); // 0 Tabs, 1 Buttons, 2 FlatButtons
    let body_fill = if back_raw != 0x8000_000F {
        bg
    } else {
        theme.form_surface
    };

    if layout.body_rect.height() > 2.0 && layout.body_rect.width() > 2.0 {
        paint_box_frame(ui.painter(), layout.body_rect, body_fill, 1, appearance, 2, theme);
    }

    let mut clicked_tab = None;
    for (ti, tr) in layout.tab_rects {
        let Some(tab) = ctrl.tabs.get(ti) else {
            continue;
        };
        let active = ctrl.selected_tab == ti;
        match style {
            1 => {
                // Buttons
                let btn_r = tr.shrink(1.5);
                let fill = if active {
                    theme.elevated_bg
                } else {
                    theme.control_face
                };
                ui.painter().rect_filled(btn_r, CornerRadius::same(3), fill);
                let border_col = if active {
                    theme.brand_accent
                } else {
                    theme.control_border
                };
                ui.painter().rect_stroke(
                    btn_r,
                    CornerRadius::same(3),
                    Stroke::new(if active { 1.4 } else { 1.0 }, border_col),
                    StrokeKind::Inside,
                );
            }
            2 => {
                // FlatButtons
                let fill = if active {
                    body_fill
                } else {
                    Color32::TRANSPARENT
                };
                if fill != Color32::TRANSPARENT {
                    ui.painter().rect_filled(tr, CornerRadius::same(2), fill);
                }
                if active {
                    let bar = match placement {
                        1 => [Pos2::new(tr.left() + 2.0, tr.top() + 1.0), Pos2::new(tr.right() - 2.0, tr.top() + 1.0)],
                        2 => [Pos2::new(tr.right() - 1.5, tr.top() + 2.0), Pos2::new(tr.right() - 1.5, tr.bottom() - 2.0)],
                        3 => [Pos2::new(tr.left() + 1.5, tr.top() + 2.0), Pos2::new(tr.left() + 1.5, tr.bottom() - 2.0)],
                        _ => [Pos2::new(tr.left() + 2.0, tr.bottom() - 1.5), Pos2::new(tr.right() - 2.0, tr.bottom() - 1.5)],
                    };
                    ui.painter().line_segment(bar, Stroke::new(2.2, theme.brand_accent));
                }
            }
            _ => {
                // Classic attached folder Tabs
                let fill = if active { body_fill } else { theme.recessed_bg };
                ui.painter().rect_filled(tr, CornerRadius::same(2), fill);
                ui.painter().rect_stroke(
                    tr,
                    CornerRadius::same(2),
                    Stroke::new(1.0, if active { theme.control_border } else { theme.border }),
                    StrokeKind::Inside,
                );
                if active {
                    // Seamlessly connect active tab to body_rect + crisp brand accent strip
                    let (seam, accent_strip) = match placement {
                        1 => (
                            [Pos2::new(tr.left() + 1.0, tr.top()), Pos2::new(tr.right() - 1.0, tr.top())],
                            [Pos2::new(tr.left() + 1.0, tr.bottom() - 1.0), Pos2::new(tr.right() - 1.0, tr.bottom() - 1.0)],
                        ),
                        2 => (
                            [Pos2::new(tr.right(), tr.top() + 1.0), Pos2::new(tr.right(), tr.bottom() - 1.0)],
                            [Pos2::new(tr.left() + 1.0, tr.top() + 1.0), Pos2::new(tr.left() + 1.0, tr.bottom() - 1.0)],
                        ),
                        3 => (
                            [Pos2::new(tr.left(), tr.top() + 1.0), Pos2::new(tr.left(), tr.bottom() - 1.0)],
                            [Pos2::new(tr.right() - 1.0, tr.top() + 1.0), Pos2::new(tr.right() - 1.0, tr.bottom() - 1.0)],
                        ),
                        _ => (
                            [Pos2::new(tr.left() + 1.0, tr.bottom()), Pos2::new(tr.right() - 1.0, tr.bottom())],
                            [Pos2::new(tr.left() + 1.0, tr.top() + 1.0), Pos2::new(tr.right() - 1.0, tr.top() + 1.0)],
                        ),
                    };
                    ui.painter().line_segment(seam, Stroke::new(2.0, body_fill));
                    ui.painter().line_segment(accent_strip, Stroke::new(2.0, theme.brand_accent));
                }
            }
        }
        let tab_ts = TextStyle {
            bold: ts.bold || active,
            ..ts.clone()
        };
        tab_ts.paint(ui, tr.center(), Align2::CENTER_CENTER, &tab.caption);
        if !design_mode && enabled {
            let resp = ui.interact(
                tr,
                ui.make_persistent_id(("wb_tab", form_name, ctrl.id, ti)),
                Sense::click(),
            );
            if resp.clicked() {
                clicked_tab = Some(ti);
            }
        }
    }

    if let Some(ti) = clicked_tab {
        ctrl.selected_tab = ti;
        ctrl.props.insert("tab".to_string(), Variant::Long(ti as i32));
        events.push(UiEvent::FocusGained {
            form: form_name.to_string(),
            control_id: ctrl.id,
        });
        events.push(UiEvent::TabClick {
            form: form_name.to_string(),
            control: ctrl.name.clone(),
            index: ctrl.index,
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn render_statusbar_control(
    ui: &mut Ui,
    form_name: &str,
    ctrl: &RuntimeControl,
    rect: Rect,
    ts: &TextStyle,
    fg: Color32,
    theme: &WolfTheme,
    design_mode: bool,
    enabled: bool,
    events: &mut Vec<UiEvent>,
) {
    let font = ts.font.clone();
    ui.painter().rect_filled(rect, CornerRadius::same(1), theme.recessed_bg);
    ui.painter().rect_stroke(rect, CornerRadius::same(1), Stroke::new(1.0, theme.border), StrokeKind::Inside);
    if ctrl.get_i64("style", 0) == 1 || ctrl.status_panels.is_empty() {
        let stext = ctrl.get_str("simpletext");
        ui.painter().text(
            Pos2::new(rect.left() + 6.0, rect.center().y),
            Align2::LEFT_CENTER,
            stext,
            font,
            fg,
        );
        return;
    }

    let mut x = rect.left();
    for (pi, p) in ctrl.status_panels.iter().enumerate() {
        let pw = p.width.clamp(50.0, (rect.right() - x).max(16.0));
        let pr = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(pw, rect.height()));
        ui.painter().rect_stroke(pr, CornerRadius::ZERO, Stroke::new(0.8, theme.border), StrokeKind::Inside);
        ui.painter().text(
            Pos2::new(pr.left() + 6.0, pr.center().y),
            Align2::LEFT_CENTER,
            &p.text,
            font.clone(),
            fg,
        );
        if !design_mode && enabled {
            let resp = ui.interact(pr, ui.make_persistent_id(("wb_sbp", form_name, ctrl.id, pi)), Sense::click());
            if resp.clicked() {
                events.push(UiEvent::StatusPanelClick {
                    form: form_name.to_string(),
                    control: ctrl.name.clone(),
                    index: ctrl.index,
                    control_id: ctrl.id,
                    panel_idx: pi,
                });
            }
        }
        x += pw;
        if x >= rect.right() {
            break;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_data_control(
    ui: &mut Ui,
    form_name: &str,
    ctrl: &RuntimeControl,
    rect: Rect,
    ts: &TextStyle,
    fg: Color32,
    back_raw: u32,
    bg: Color32,
    appearance: i64,
    theme: &WolfTheme,
    design_mode: bool,
    enabled: bool,
    events: &mut Vec<UiEvent>,
) {
    let font = ts.font.clone();
    let face = if back_raw != 0x8000_000F { bg } else { theme.control_face };
    paint_box_frame(ui.painter(), rect, face, 1, appearance, 2, theme);
    let btn_w = (rect.height() * 0.95).clamp(18.0, 26.0);
    let btns: [(&str, i16, Rect); 4] = [
        ("|<", 1, Rect::from_min_size(rect.left_top(), Vec2::new(btn_w, rect.height()))),
        ("<", 2, Rect::from_min_size(Pos2::new(rect.left() + btn_w, rect.top()), Vec2::new(btn_w, rect.height()))),
        (">", 3, Rect::from_min_size(Pos2::new(rect.right() - 2.0 * btn_w, rect.top()), Vec2::new(btn_w, rect.height()))),
        (">|", 4, Rect::from_min_size(Pos2::new(rect.right() - btn_w, rect.top()), Vec2::new(btn_w, rect.height()))),
    ];

    let cap = ctrl.get_str("caption");
    let center_label = if design_mode {
        if cap.is_empty() { ctrl.name.clone() } else { cap }
    } else if ctrl.data_record_count > 0 {
        format!("{cap} ({}/{})", ctrl.data_record_pos.max(0), ctrl.data_record_count)
    } else {
        format!("{cap} (0)")
    };
    let mid_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 2.0 * btn_w, rect.top()),
        Pos2::new((rect.right() - 2.0 * btn_w).max(rect.left() + 2.0 * btn_w), rect.bottom()),
    );
    ui.painter().rect_filled(mid_rect, CornerRadius::ZERO, theme.elevated_bg);
    ui.painter().text(mid_rect.center(), Align2::CENTER_CENTER, center_label, font.clone(), fg);

    for (sym, action, br) in btns {
        ui.painter().rect_stroke(br, CornerRadius::ZERO, Stroke::new(0.8, theme.control_border), StrokeKind::Inside);
        ui.painter().text(br.center(), Align2::CENTER_CENTER, sym, font.clone(), fg);
        if !design_mode && enabled {
            let resp = ui.interact(br, ui.make_persistent_id(("wb_dat", form_name, ctrl.id, action)), Sense::click());
            if resp.clicked() {
                events.push(UiEvent::DataNavigate {
                    form: form_name.to_string(),
                    control_id: ctrl.id,
                    action,
                });
            }
        }
    }
}

fn render_webbrowser_design_preview(
    ui: &mut Ui,
    ctrl: &RuntimeControl,
    rect: Rect,
    font: FontId,
    fg: Color32,
    theme: &WolfTheme,
) {
    ui.painter()
        .rect_filled(rect, CornerRadius::same(3), theme.elevated_bg);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(3),
        Stroke::new(1.0, theme.control_border),
        StrokeKind::Inside,
    );

    let show_toolbar = ctrl.get_bool("toolbar", true);
    let show_address = ctrl.get_bool("addressbar", true);
    let show_bar = show_toolbar || show_address;
    let show_status = ctrl.get_bool("statusbar", true);
    let bar_h = if show_bar && rect.height() > 56.0 {
        26.0
    } else {
        0.0
    };
    let status_h = if show_status && rect.height() > 72.0 {
        20.0
    } else {
        0.0
    };

    let raw_url = ctrl.get_str("url");
    let display_url = if raw_url.trim().is_empty() {
        let loc = ctrl.get_str("locationurl");
        if loc.trim().is_empty() {
            "about:blank".to_string()
        } else {
            loc
        }
    } else {
        raw_url
    };

    if bar_h > 0.0 {
        let bar_rect = Rect::from_min_size(rect.left_top(), Vec2::new(rect.width(), bar_h));
        ui.painter()
            .rect_filled(bar_rect, CornerRadius::same(2), theme.control_face);
        ui.painter().line_segment(
            [
                Pos2::new(bar_rect.left(), bar_rect.bottom()),
                Pos2::new(bar_rect.right(), bar_rect.bottom()),
            ],
            Stroke::new(1.0, theme.border),
        );
        let mut url_left = bar_rect.left() + 6.0;
        if show_toolbar {
            ui.painter().text(
                Pos2::new(bar_rect.left() + 8.0, bar_rect.center().y),
                Align2::LEFT_CENTER,
                "<  >  @",
                FontId::monospace(11.0),
                theme.text_secondary,
            );
            url_left = bar_rect.left() + 58.0;
        }
        if show_address {
            let url_box = Rect::from_min_max(
                Pos2::new(url_left.min(bar_rect.right() - 4.0), bar_rect.top() + 3.0),
                Pos2::new(bar_rect.right() - 6.0, bar_rect.bottom() - 3.0),
            );
            if url_box.width() > 24.0 {
                ui.painter()
                    .rect_filled(url_box, CornerRadius::same(2), theme.recessed_bg);
                ui.painter().rect_stroke(
                    url_box,
                    CornerRadius::same(2),
                    Stroke::new(0.8, theme.control_border),
                    StrokeKind::Inside,
                );
                let clipped = ui.painter().with_clip_rect(url_box.shrink(2.0));
                clipped.text(
                    Pos2::new(url_box.left() + 6.0, url_box.center().y),
                    Align2::LEFT_CENTER,
                    &display_url,
                    FontId::proportional(11.5),
                    fg,
                );
            }
        }
    }

    if status_h > 0.0 {
        let st_rect = Rect::from_min_size(
            Pos2::new(rect.left(), rect.bottom() - status_h),
            Vec2::new(rect.width(), status_h),
        );
        ui.painter()
            .rect_filled(st_rect, CornerRadius::same(2), theme.recessed_bg);
        ui.painter().line_segment(
            [
                Pos2::new(st_rect.left(), st_rect.top()),
                Pos2::new(st_rect.right(), st_rect.top()),
            ],
            Stroke::new(0.8, theme.border),
        );
        ui.painter().text(
            Pos2::new(st_rect.left() + 8.0, st_rect.center().y),
            Align2::LEFT_CENTER,
            "WebBrowser Ready",
            FontId::proportional(10.5),
            theme.text_secondary,
        );
    }

    let body_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 4.0, rect.top() + bar_h + 4.0),
        Pos2::new(rect.right() - 4.0, rect.bottom() - status_h - 4.0),
    );
    if body_rect.height() > 28.0 && body_rect.width() > 40.0 {
        let icon_rect = Rect::from_center_size(
            Pos2::new(body_rect.center().x, body_rect.center().y - 12.0),
            Vec2::splat(26.0),
        );
        paint_tool_icon(
            ui.painter(),
            icon_rect,
            ToolKind::WebBrowser,
            theme.text_secondary,
            theme.brand_accent,
        );
        let clipped = ui.painter().with_clip_rect(body_rect);
        clipped.text(
            Pos2::new(body_rect.center().x, body_rect.center().y + 12.0),
            Align2::CENTER_CENTER,
            format!("{} ({display_url})", ctrl.name),
            font,
            theme.text_secondary,
        );
    }
}

/// Interactive runtime renderer for `SHDocVwCtl.WebBrowser` / `WebBrowser`.
#[allow(clippy::too_many_arguments)]
pub fn render_webbrowser_runtime(
    ui: &mut Ui,
    form_name: &str,
    ctrl: &mut RuntimeControl,
    wb: &mut WebBrowserState,
    textures: &mut HashMap<String, egui::TextureHandle>,
    rect: Rect,
    theme: &WolfTheme,
    events: &mut Vec<UiEvent>,
) {
    if !ctrl.get_bool("visible", true) {
        return;
    }
    let enabled = ctrl.get_bool("enabled", true);

    ui.painter()
        .rect_filled(rect, CornerRadius::same(3), theme.elevated_bg);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(3),
        Stroke::new(1.0, theme.control_border),
        StrokeKind::Inside,
    );

    let show_nav_buttons = ctrl.get_bool("toolbar", true);
    let show_address_bar = ctrl.get_bool("addressbar", true);
    let show_toolbar = show_nav_buttons || show_address_bar;
    let show_status = ctrl.get_bool("statusbar", true);
    let bar_h = if show_toolbar && rect.height() > 64.0 {
        30.0
    } else {
        0.0
    };
    let status_h = if show_status && rect.height() > 80.0 {
        22.0
    } else {
        0.0
    };

    // 1. Optional Navigation & Address Bar
    if bar_h > 0.0 {
        let bar_rect = Rect::from_min_size(
            Pos2::new(rect.left() + 1.0, rect.top() + 1.0),
            Vec2::new((rect.width() - 2.0).max(20.0), bar_h),
        );
        ui.painter()
            .rect_filled(bar_rect, CornerRadius::same(2), theme.control_face);
        ui.painter().line_segment(
            [
                Pos2::new(bar_rect.left(), bar_rect.bottom()),
                Pos2::new(bar_rect.right(), bar_rect.bottom()),
            ],
            Stroke::new(1.0, theme.border),
        );

        let inner_bar = bar_rect.shrink2(Vec2::new(6.0, 3.0));
        let mut bar_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner_bar)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        bar_ui.set_clip_rect(inner_bar);
        if !enabled {
            bar_ui.disable();
        }

        if show_nav_buttons {
            if bar_ui
                .add_enabled(enabled && wb.can_go_back(), egui::Button::new("◀"))
                .on_hover_text("Back")
                .clicked()
            {
                events.push(UiEvent::BrowserBack {
                    form: form_name.to_string(),
                    control_id: ctrl.id,
                });
            }
            if bar_ui
                .add_enabled(enabled && wb.can_go_forward(), egui::Button::new("▶"))
                .on_hover_text("Forward")
                .clicked()
            {
                events.push(UiEvent::BrowserForward {
                    form: form_name.to_string(),
                    control_id: ctrl.id,
                });
            }
            if wb.busy {
                if bar_ui.button("✕").on_hover_text("Stop loading").clicked() {
                    events.push(UiEvent::BrowserStop {
                        form: form_name.to_string(),
                        control_id: ctrl.id,
                    });
                }
            } else if bar_ui.button("↻").on_hover_text("Refresh page").clicked() {
                events.push(UiEvent::BrowserRefresh {
                    form: form_name.to_string(),
                    control_id: ctrl.id,
                });
            }
            if bar_ui.button("⌂").on_hover_text("Home").clicked() {
                events.push(UiEvent::BrowserHome {
                    form: form_name.to_string(),
                    control_id: ctrl.id,
                });
            }
        }

        if show_address_bar {
            let go_reserve = 42.0;
            let addr_w = (bar_ui.available_width() - go_reserve).max(40.0);
            let addr_resp = bar_ui.add_sized(
                [addr_w, inner_bar.height() - 2.0],
                egui::TextEdit::singleline(&mut wb.address_input)
                    .hint_text("https://wolfbasic.com/ or about:wolfbasic"),
            );
            let enter_pressed = addr_resp.lost_focus()
                && bar_ui.input(|i| i.key_pressed(egui::Key::Enter));
            let go_clicked = bar_ui.button("Go").clicked();
            if (enter_pressed || go_clicked) && !wb.address_input.trim().is_empty() {
                events.push(UiEvent::BrowserNavigate {
                    form: form_name.to_string(),
                    control_id: ctrl.id,
                    url: wb.address_input.trim().to_string(),
                });
            }
        }
    }

    // 2. Loading accent progress strip
    let progress_h = if wb.busy { 3.0 } else { 0.0 };
    if wb.busy {
        let track = Rect::from_min_size(
            Pos2::new(rect.left() + 1.0, rect.top() + 1.0 + bar_h),
            Vec2::new((rect.width() - 2.0).max(4.0), progress_h),
        );
        ui.painter()
            .rect_filled(track, CornerRadius::ZERO, theme.recessed_bg);
        let frac = if wb.progress_max > 0 {
            (wb.progress as f32 / wb.progress_max as f32).clamp(0.08, 1.0)
        } else {
            0.35
        };
        let fill = Rect::from_min_size(
            track.left_top(),
            Vec2::new(track.width() * frac, track.height()),
        );
        ui.painter()
            .rect_filled(fill, CornerRadius::ZERO, theme.brand_accent);
    }

    // 3. Bottom Status Bar
    if status_h > 0.0 {
        let st_rect = Rect::from_min_size(
            Pos2::new(rect.left() + 1.0, rect.bottom() - 1.0 - status_h),
            Vec2::new((rect.width() - 2.0).max(20.0), status_h),
        );
        ui.painter()
            .rect_filled(st_rect, CornerRadius::same(2), theme.recessed_bg);
        ui.painter().line_segment(
            [
                Pos2::new(st_rect.left(), st_rect.top()),
                Pos2::new(st_rect.right(), st_rect.top()),
            ],
            Stroke::new(0.8, theme.border),
        );
        let badge = if wb.offline {
            "Offline".to_string()
        } else if wb.busy {
            "Loading…".to_string()
        } else if wb.status_code > 0 {
            format!("HTTP {}", wb.status_code)
        } else {
            String::new()
        };
        let clipped = ui.painter().with_clip_rect(st_rect.shrink(2.0));
        clipped.text(
            Pos2::new(st_rect.left() + 8.0, st_rect.center().y),
            Align2::LEFT_CENTER,
            &wb.status_text,
            FontId::proportional(11.0),
            theme.text_secondary,
        );
        if !badge.is_empty() && st_rect.width() > 140.0 {
            clipped.text(
                Pos2::new(st_rect.right() - 8.0, st_rect.center().y),
                Align2::RIGHT_CENTER,
                badge,
                FontId::monospace(10.5),
                theme.text_secondary,
            );
        }
    }

    // 4. Scrollable HTML5 + CSS3 Document Viewport
    let viewport_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 2.0, rect.top() + 1.0 + bar_h + progress_h),
        Pos2::new(rect.right() - 2.0, rect.bottom() - 1.0 - status_h),
    );
    if viewport_rect.width() < 16.0 || viewport_rect.height() < 16.0 {
        return;
    }

    // Paint page canvas with resolved CSS background (default crisp light paper for unstyled pages)
    let page_bg = rgba_to_color32(wb.document.page_style.bg_color);
    let page_text = rgba_to_color32(wb.document.page_style.text_color);
    let page_link = rgba_to_color32(wb.document.page_style.link_color);
    ui.painter()
        .rect_filled(viewport_rect, CornerRadius::ZERO, page_bg);

    let mut vp_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(viewport_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    vp_ui.set_clip_rect(viewport_rect);
    if !enabled {
        vp_ui.disable();
    }

    let mut scroll = egui::ScrollArea::vertical()
        .id_salt(("wb_doc_scroll", form_name, ctrl.id))
        .auto_shrink([false, false]);
    if wb.scroll_to_top && wb.scroll_to_anchor.is_none() {
        scroll = scroll.vertical_scroll_offset(0.0);
        wb.scroll_to_top = false;
    } else if wb.scroll_to_anchor.is_some() {
        wb.scroll_to_top = false;
    }

    let blocks = wb.document.blocks.clone();
    let max_content_w = (viewport_rect.width() - 24.0).max(60.0);
    let ctrl_id = ctrl.id;

    scroll.show(&mut vp_ui, |ui| {
        egui::Frame::new().inner_margin(10.0).show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 8.0);
            ui.set_max_width(max_content_w);

            if let Some(err_msg) = wb.error_message.clone() {
                egui::Frame::new()
                    .fill(theme.recessed_bg)
                    .stroke(Stroke::new(1.2, theme.danger))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(12.0)
                    .show(ui, |ui| {
                        ui.colored_label(
                            theme.danger,
                            egui::RichText::new("Could not load page").strong().size(15.0),
                        );
                        ui.label(
                            egui::RichText::new(&wb.address_input)
                                .monospace()
                                .size(12.0)
                                .color(theme.text_secondary),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(&err_msg)
                                .size(13.0)
                                .color(theme.text_primary),
                        );
                        ui.add_space(6.0);
                        if ui.button("Retry").clicked() {
                            let retry_url = if wb.address_input.trim().is_empty() {
                                wb.location_url.clone()
                            } else {
                                wb.address_input.trim().to_string()
                            };
                            events.push(UiEvent::BrowserNavigate {
                                form: form_name.to_string(),
                                control_id: ctrl_id,
                                url: retry_url,
                            });
                        }
                    });
                ui.add_space(6.0);
            }

            let mut rctx = BrowserRenderCtx {
                wb,
                textures,
                theme,
                form_name,
                control_id: ctrl_id,
                page_text,
                page_link,
                page_bg,
                events,
                salt_counter: 0,
            };
            render_doc_blocks(ui, &blocks, max_content_w, &mut rctx);
        });
    });
}

fn rgba_to_color32(c: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

fn box_frame_from_css(style: &BoxStyle, page_bg: Color32, theme: &WolfTheme) -> egui::Frame {
    let mut frame = egui::Frame::new();
    if let Some(bg) = style.bg_color {
        let c = rgba_to_color32(bg);
        if c.a() > 0 && c != page_bg {
            frame = frame.fill(c);
        }
    }
    if let Some(bc) = style.border_color {
        if !style.border_top_only && !style.border_bottom_only {
            frame = frame.stroke(Stroke::new(1.0, rgba_to_color32(bc)));
        }
    } else if style.bg_color.is_some() && style.radius >= 4.0 {
        frame = frame.stroke(Stroke::new(1.0, theme.border.gamma_multiply(0.45)));
    }
    if style.radius > 0.0 {
        frame = frame.corner_radius(CornerRadius::same(style.radius.round().clamp(0.0, 16.0) as u8));
    }
    let pad = if style.padding >= 2.0 {
        style.padding.min(18.0)
    } else if style.bg_color.is_some() || style.border_color.is_some() {
        8.0
    } else {
        0.0
    };
    if pad > 0.0 {
        frame = frame.inner_margin(pad);
    }
    frame
}

fn compute_image_draw_size(
    decoded_w: u32,
    decoded_h: u32,
    width_hint: Option<u32>,
    height_hint: Option<u32>,
    max_content_w: f32,
) -> Vec2 {
    let dw = decoded_w.max(1) as f32;
    let dh = decoded_h.max(1) as f32;
    let (mut nat_w, mut nat_h) = match (width_hint, height_hint) {
        (Some(w), Some(h)) => (w.max(1) as f32, h.max(1) as f32),
        (Some(w), None) => {
            let nw = w.max(1) as f32;
            (nw, nw * (dh / dw))
        }
        (None, Some(h)) => {
            let nh = h.max(1) as f32;
            (nh * (dw / dh), nh)
        }
        (None, None) => (dw, dh),
    };
    if nat_w > max_content_w && max_content_w > 1.0 {
        let scale = max_content_w / nat_w;
        nat_w *= scale;
        nat_h *= scale;
    }
    Vec2::new(nat_w.max(1.0), nat_h.max(1.0))
}

struct BrowserRenderCtx<'a> {
    wb: &'a mut WebBrowserState,
    textures: &'a mut HashMap<String, egui::TextureHandle>,
    theme: &'a WolfTheme,
    form_name: &'a str,
    control_id: usize,
    page_text: Color32,
    page_link: Color32,
    page_bg: Color32,
    events: &'a mut Vec<UiEvent>,
    salt_counter: usize,
}

impl<'a> BrowserRenderCtx<'a> {
    fn next_salt(&mut self) -> usize {
        self.salt_counter += 1;
        self.salt_counter
    }

    fn maybe_scroll_anchor(&mut self, ui: &Ui, id: Option<&str>, rect: Rect) {
        if let Some(target) = self.wb.scroll_to_anchor.as_deref()
            && let Some(block_id) = id
            && block_id.eq_ignore_ascii_case(target)
        {
            ui.scroll_to_rect(rect, Some(egui::Align::TOP));
            self.wb.scroll_to_anchor = None;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_image(
        &mut self,
        ui: &mut Ui,
        src: &str,
        alt: &str,
        link_href: Option<&str>,
        width_hint: Option<u32>,
        height_hint: Option<u32>,
        max_w: f32,
    ) {
        match self.wb.images.get(src) {
            Some(ImageSlot::Ready(decoded)) => {
                let tex = self.textures.entry(src.to_string()).or_insert_with(|| {
                    let cimg = egui::ColorImage::from_rgba_unmultiplied(
                        [decoded.width as usize, decoded.height as usize],
                        &decoded.rgba,
                    );
                    ui.ctx().load_texture(
                        format!("wb_img_{src}"),
                        cimg,
                        egui::TextureOptions::LINEAR,
                    )
                });
                let draw_sz = compute_image_draw_size(
                    decoded.width,
                    decoded.height,
                    width_hint,
                    height_hint,
                    max_w,
                );
                let sense = if link_href.is_some() {
                    Sense::click()
                } else {
                    Sense::hover()
                };
                let (img_rect, mut resp) = ui.allocate_exact_size(draw_sz, sense);
                ui.painter().image(
                    tex.id(),
                    img_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                if !alt.is_empty() {
                    resp = resp.on_hover_text(alt);
                }
                if let Some(href) = link_href {
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        self.wb.status_text = href.to_string();
                    }
                    if resp.clicked() {
                        self.events.push(UiEvent::BrowserNavigate {
                            form: self.form_name.to_string(),
                            control_id: self.control_id,
                            url: href.to_string(),
                        });
                    }
                }
            }
            Some(ImageSlot::Pending) => {
                let label = if alt.is_empty() {
                    "Loading image…".to_string()
                } else {
                    format!("Loading image: {alt}…")
                };
                ui.label(
                    egui::RichText::new(label)
                        .italics()
                        .size(12.0)
                        .color(self.page_text.gamma_multiply(0.7)),
                );
            }
            Some(ImageSlot::Failed) | None => {
                if !alt.is_empty() {
                    let txt = if link_href.is_some() {
                        alt.to_string()
                    } else {
                        format!("[Image: {alt}]")
                    };
                    if let Some(href) = link_href {
                        let resp = ui.add(
                            egui::Label::new(
                                egui::RichText::new(txt).strong().color(self.page_link),
                            )
                            .sense(Sense::click()),
                        );
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            self.events.push(UiEvent::BrowserNavigate {
                                form: self.form_name.to_string(),
                                control_id: self.control_id,
                                url: href.to_string(),
                            });
                        }
                    } else {
                        ui.label(
                            egui::RichText::new(txt)
                                .size(12.0)
                                .color(self.page_text.gamma_multiply(0.7)),
                        );
                    }
                }
            }
        }
    }
}

fn render_doc_blocks(
    ui: &mut Ui,
    blocks: &[DocBlock],
    max_content_w: f32,
    rctx: &mut BrowserRenderCtx<'_>,
) {
    for block in blocks {
        let salt = rctx.next_salt();
        match block {
            DocBlock::Heading { level, spans, id } => {
                let sz = match level {
                    1 => 24.0,
                    2 => 19.0,
                    3 => 16.0,
                    4 => 14.5,
                    _ => 13.5,
                };
                ui.add_space(if *level <= 2 { 6.0 } else { 3.0 });
                let r = render_inline_spans(ui, spans, sz, true, max_content_w, rctx);
                rctx.maybe_scroll_anchor(ui, id.as_deref(), r);
                if *level == 1 {
                    ui.add_space(2.0);
                    let sep_y = ui.cursor().top();
                    let xr = ui.available_rect_before_wrap();
                    ui.painter().line_segment(
                        [Pos2::new(xr.left(), sep_y), Pos2::new(xr.left() + max_content_w, sep_y)],
                        Stroke::new(1.0, rctx.page_text.gamma_multiply(0.18)),
                    );
                    ui.add_space(4.0);
                }
            }
            DocBlock::Paragraph { spans, id } => {
                let r = render_inline_spans(ui, spans, 14.0, false, max_content_w, rctx);
                rctx.maybe_scroll_anchor(ui, id.as_deref(), r);
            }
            DocBlock::ListItem {
                depth,
                ordered_num,
                spans,
            } => {
                let indent = (*depth as f32 * 16.0).min(80.0);
                let item_w = (max_content_w - indent - 22.0).max(40.0);
                ui.horizontal_top(|ui| {
                    if indent > 0.0 {
                        ui.add_space(indent);
                    }
                    let marker = match ordered_num {
                        Some(n) => format!("{n}."),
                        None => "•".to_string(),
                    };
                    ui.label(
                        egui::RichText::new(marker)
                            .strong()
                            .size(14.0)
                            .color(rctx.page_link),
                    );
                    ui.vertical(|ui| {
                        render_inline_spans(ui, spans, 14.0, false, item_w, rctx);
                    });
                });
            }
            DocBlock::BlockQuote { spans } => {
                let fill = if rctx.page_bg.r() < 80 {
                    Color32::from_rgb(0x1D, 0x23, 0x2B)
                } else {
                    Color32::from_rgb(0xF3, 0xF4, 0xF6)
                };
                egui::Frame::new()
                    .fill(fill)
                    .stroke(Stroke::new(1.0, rctx.page_link))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(10.0)
                    .show(ui, |ui| {
                        render_inline_spans(
                            ui,
                            spans,
                            13.5,
                            false,
                            (max_content_w - 24.0).max(40.0),
                            rctx,
                        );
                    });
            }
            DocBlock::CodeBlock { code, spans, style } => {
                let fallback_fill = if rctx.page_bg.r() < 80 {
                    Color32::from_rgb(0x11, 0x14, 0x19)
                } else {
                    Color32::from_rgb(0xF0, 0xF2, 0xF5)
                };
                let fill = style
                    .bg_color
                    .map(rgba_to_color32)
                    .unwrap_or(fallback_fill);
                let stroke_col = style
                    .border_color
                    .map(rgba_to_color32)
                    .unwrap_or_else(|| rctx.page_text.gamma_multiply(0.2));
                egui::Frame::new()
                    .fill(fill)
                    .stroke(Stroke::new(1.0, stroke_col))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(10.0)
                    .show(ui, |ui| {
                        egui::ScrollArea::horizontal()
                            .id_salt(("wb_pre", rctx.form_name, rctx.control_id, salt))
                            .show(ui, |ui| {
                                if !spans.is_empty() {
                                    let mut job = egui::text::LayoutJob::default();
                                    for sp in spans {
                                        let mut fmt = span_to_text_format(
                                            sp,
                                            12.5,
                                            false,
                                            rctx.page_text,
                                            rctx.page_link,
                                            fill,
                                        );
                                        fmt.font_id = FontId::monospace(12.0);
                                        fmt.background = Color32::TRANSPARENT;
                                        job.append(&sp.text, 0.0, fmt);
                                    }
                                    ui.label(job);
                                } else {
                                    ui.label(
                                        egui::RichText::new(code)
                                            .monospace()
                                            .size(12.0)
                                            .color(rctx.page_text),
                                    );
                                }
                            });
                    });
            }
            DocBlock::HorizontalRule => {
                let y = ui.cursor().top() + 3.0;
                let r = ui.available_rect_before_wrap();
                ui.painter().line_segment(
                    [Pos2::new(r.left(), y), Pos2::new(r.left() + max_content_w, y)],
                    Stroke::new(1.0, rctx.page_text.gamma_multiply(0.2)),
                );
                ui.add_space(6.0);
            }
            DocBlock::Image {
                src,
                alt,
                link_href,
                width_hint,
                height_hint,
            } => {
                rctx.render_image(
                    ui,
                    src,
                    alt,
                    link_href.as_deref(),
                    *width_hint,
                    *height_hint,
                    max_content_w,
                );
            }
            DocBlock::Table { headers, rows } => {
                let cell_w = (max_content_w / headers.len().max(1) as f32 - 12.0).max(60.0);
                egui::Frame::new()
                    .stroke(Stroke::new(1.0, rctx.page_text.gamma_multiply(0.22)))
                    .corner_radius(CornerRadius::same(3))
                    .inner_margin(6.0)
                    .show(ui, |ui| {
                        egui::Grid::new(("wb_tbl", rctx.form_name, rctx.control_id, salt))
                            .striped(true)
                            .spacing([12.0, 6.0])
                            .show(ui, |ui| {
                                if !headers.is_empty() {
                                    for hcell in headers {
                                        render_inline_spans(ui, hcell, 13.0, true, cell_w, rctx);
                                    }
                                    ui.end_row();
                                }
                                for row in rows {
                                    for cell in row {
                                        render_inline_spans(ui, cell, 13.0, false, cell_w, rctx);
                                    }
                                    ui.end_row();
                                }
                            });
                    });
            }
            DocBlock::FormControl {
                form_idx,
                field_idx,
            } => {
                let mut trigger_submit: Option<Option<usize>> = None;
                let mut trigger_reset = false;
                if let Some(dom_form) = rctx.wb.document.forms.get_mut(*form_idx)
                    && let Some(field) = dom_form.fields.get_mut(*field_idx)
                    && !field.hidden
                {
                    match &field.kind {
                        FormFieldKind::TextInput {
                            password,
                            placeholder,
                        } => {
                            let w = max_content_w.min(280.0);
                            let resp = ui.add_sized(
                                [w, 24.0],
                                egui::TextEdit::singleline(&mut field.value)
                                    .password(*password)
                                    .hint_text(placeholder),
                            );
                            if resp.lost_focus()
                                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                            {
                                trigger_submit = Some(None);
                            }
                        }
                        FormFieldKind::TextArea { rows } => {
                            let w = max_content_w.min(360.0);
                            ui.add_sized(
                                [w, (*rows as f32 * 18.0).clamp(54.0, 180.0)],
                                egui::TextEdit::multiline(&mut field.value).desired_rows(*rows),
                            );
                        }
                        FormFieldKind::Checkbox => {
                            let lbl = if field.name.is_empty() {
                                field.id.clone()
                            } else {
                                field.name.clone()
                            };
                            ui.checkbox(&mut field.checked, lbl);
                        }
                        FormFieldKind::Select { options } => {
                            let cur_text = options
                                .iter()
                                .find(|(v, _)| v == &field.value)
                                .map(|(_, t)| t.clone())
                                .unwrap_or_else(|| field.value.clone());
                            egui::ComboBox::from_id_salt((
                                "wb_sel",
                                rctx.form_name,
                                rctx.control_id,
                                *form_idx,
                                *field_idx,
                            ))
                            .selected_text(cur_text)
                            .show_ui(ui, |ui| {
                                for (opt_val, opt_label) in options {
                                    ui.selectable_value(
                                        &mut field.value,
                                        opt_val.clone(),
                                        opt_label,
                                    );
                                }
                            });
                        }
                        FormFieldKind::SubmitButton { label } => {
                            if ui.button(label).clicked() {
                                trigger_submit = Some(Some(*field_idx));
                            }
                        }
                        FormFieldKind::ResetButton { label } => {
                            if ui.button(label).clicked() {
                                trigger_reset = true;
                            }
                        }
                    }
                }
                if trigger_reset {
                    rctx.wb.reset_form(*form_idx);
                }
                if let Some(sub_idx) = trigger_submit {
                    rctx.events.push(UiEvent::BrowserSubmitForm {
                        form: rctx.form_name.to_string(),
                        control_id: rctx.control_id,
                        form_idx: *form_idx,
                        submit_field_idx: sub_idx,
                    });
                }
            }
            DocBlock::Container {
                id,
                style,
                children,
            } => {
                let frame = box_frame_from_css(style, rctx.page_bg, rctx.theme);
                let pad_total = if style.padding >= 2.0 {
                    style.padding.min(18.0) * 2.0
                } else if style.bg_color.is_some() || style.border_color.is_some() {
                    16.0
                } else {
                    0.0
                };
                let target_w = style
                    .max_width
                    .map(|mw| mw.min(max_content_w))
                    .unwrap_or(max_content_w);
                let inner_w = (target_w - pad_total).max(60.0);
                let fr = frame.show(ui, |ui| {
                    ui.set_min_width(inner_w.min(max_content_w));
                    ui.set_max_width(inner_w);
                    render_doc_blocks(ui, children, inner_w, rctx);
                });
                if let Some(bc) = style.border_color {
                    let bcol = rgba_to_color32(bc);
                    if style.border_top_only {
                        ui.painter().line_segment(
                            [fr.response.rect.left_top(), fr.response.rect.right_top()],
                            Stroke::new(1.0, bcol),
                        );
                    } else if style.border_bottom_only {
                        ui.painter().line_segment(
                            [fr.response.rect.left_bottom(), fr.response.rect.right_bottom()],
                            Stroke::new(1.0, bcol),
                        );
                    }
                }
                rctx.maybe_scroll_anchor(ui, id.as_deref(), fr.response.rect);
            }
            DocBlock::Columns {
                id,
                col_weights,
                gap,
                style,
                columns,
            } => {
                let frame = box_frame_from_css(style, rctx.page_bg, rctx.theme);
                let pad_total = if style.padding >= 2.0 {
                    style.padding.min(18.0) * 2.0
                } else {
                    0.0
                };
                let outer_w = (max_content_w - pad_total).max(80.0);
                let fr = frame.show(ui, |ui| {
                    let raw_n = columns.len().max(1);
                    let min_col_w = 190.0;
                    let max_fit = ((outer_w + *gap) / (min_col_w + *gap)).floor().max(1.0) as usize;
                    let active_n = raw_n.min(max_fit);
                    if active_n <= 1 {
                        for col_blocks in columns {
                            render_doc_blocks(ui, col_blocks, outer_w, rctx);
                        }
                    } else {
                        let total_gap = *gap * (active_n - 1) as f32;
                        let usable = (outer_w - total_gap).max(80.0);
                        let weights: Vec<f32> = (0..active_n)
                            .map(|i| col_weights.get(i).copied().unwrap_or(1.0).max(0.2))
                            .collect();
                        let wsum: f32 = weights.iter().sum();
                        let mut col_idx = 0usize;
                        while col_idx < columns.len() {
                            let end = (col_idx + active_n).min(columns.len());
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = *gap;
                                for (local_i, col_blocks) in
                                    columns[col_idx..end].iter().enumerate()
                                {
                                    let cw = (usable * (weights[local_i] / wsum)).max(60.0);
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(cw, 0.0),
                                        egui::Layout::top_down(egui::Align::Min),
                                        |ui| {
                                            ui.set_width(cw);
                                            render_doc_blocks(ui, col_blocks, cw, rctx);
                                        },
                                    );
                                }
                            });
                            col_idx = end;
                            if col_idx < columns.len() {
                                ui.add_space(*gap * 0.6);
                            }
                        }
                    }
                });
                rctx.maybe_scroll_anchor(ui, id.as_deref(), fr.response.rect);
            }
            DocBlock::NavBar { id, items, style } => {
                let frame = box_frame_from_css(style, rctx.page_bg, rctx.theme);
                let fr = frame.show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(10.0, 6.0);
                        for item in items {
                            match item {
                                NavItem::Image {
                                    src,
                                    alt,
                                    link_href,
                                    width_hint,
                                    height_hint,
                                } => {
                                    rctx.render_image(
                                        ui,
                                        src,
                                        alt,
                                        link_href.as_deref(),
                                        *width_hint,
                                        *height_hint,
                                        max_content_w.min(260.0),
                                    );
                                }
                                NavItem::Span(sp) => {
                                    render_inline_chip_or_link(ui, sp, 13.5, false, rctx);
                                }
                            }
                        }
                    });
                });
                rctx.maybe_scroll_anchor(ui, id.as_deref(), fr.response.rect);
            }
        }
    }
}

fn render_inline_chip_or_link(
    ui: &mut Ui,
    sp: &InlineSpan,
    base_size: f32,
    force_bold: bool,
    rctx: &mut BrowserRenderCtx<'_>,
) {
    let sz = if sp.style.small {
        (base_size - 2.0).max(10.0)
    } else {
        base_size
    };
    let mut rt = egui::RichText::new(sp.text.trim()).size(sz);
    if force_bold || sp.style.bold {
        rt = rt.strong();
    }
    if sp.style.italic {
        rt = rt.italics();
    }
    if sp.style.code {
        rt = rt.monospace();
    }
    let text_col = sp
        .style
        .color
        .map(rgba_to_color32)
        .unwrap_or_else(|| {
            if sp.style.link_href.is_some() {
                rctx.page_link
            } else {
                rctx.page_text
            }
        });
    rt = rt.color(text_col);

    if sp.style.button_padding {
        let mut btn = egui::Button::new(rt).corner_radius(CornerRadius::same(6));
        if let Some(bg) = sp.style.bg_color {
            btn = btn.fill(rgba_to_color32(bg));
        }
        if let Some(bc) = sp.style.border_color {
            btn = btn.stroke(Stroke::new(1.0, rgba_to_color32(bc)));
        }
        let resp = ui.add(btn);
        if let Some(ref href) = sp.style.link_href {
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                rctx.wb.status_text = href.clone();
            }
            if resp.clicked() {
                rctx.events.push(UiEvent::BrowserNavigate {
                    form: rctx.form_name.to_string(),
                    control_id: rctx.control_id,
                    url: href.clone(),
                });
            }
            let _ = resp.on_hover_text(href);
        }
    } else if let Some(ref href) = sp.style.link_href {
        if !sp.style.no_underline {
            rt = rt.underline();
        }
        let resp = ui.add(egui::Label::new(rt).sense(Sense::click()));
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            rctx.wb.status_text = href.clone();
        }
        if resp.clicked() {
            rctx.events.push(UiEvent::BrowserNavigate {
                form: rctx.form_name.to_string(),
                control_id: rctx.control_id,
                url: href.clone(),
            });
        }
        let _ = resp.on_hover_text(href);
    } else {
        ui.label(rt);
    }
}

fn render_inline_spans(
    ui: &mut Ui,
    spans: &[InlineSpan],
    base_size: f32,
    force_bold: bool,
    max_width: f32,
    rctx: &mut BrowserRenderCtx<'_>,
) -> Rect {
    if spans.is_empty() {
        return Rect::NOTHING;
    }
    // If any span is a styled button/badge pill, lay out with wrapping widgets
    if spans.iter().any(|s| s.style.button_padding) {
        return ui
            .horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                for sp in spans {
                    render_inline_chip_or_link(ui, sp, base_size, force_bold, rctx);
                }
            })
            .response
            .rect;
    }

    // Single wrapped LayoutJob + Galley glyph hit-testing so inline links wrap cleanly!
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = max_width.max(40.0);
    let mut link_ranges: Vec<(usize, usize, String)> = Vec::new();
    let mut char_cursor = 0usize;
    let code_bg = if rctx.page_bg.r() < 80 {
        Color32::from_rgb(0x11, 0x14, 0x19)
    } else {
        Color32::from_rgb(0xEC, 0xEE, 0xF2)
    };
    for sp in spans {
        let count = sp.text.chars().count();
        if let Some(ref href) = sp.style.link_href {
            link_ranges.push((char_cursor, char_cursor + count, href.clone()));
        }
        char_cursor += count;
        job.append(
            &sp.text,
            0.0,
            span_to_text_format(
                sp,
                base_size,
                force_bold,
                rctx.page_text,
                rctx.page_link,
                code_bg,
            ),
        );
    }

    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let has_links = !link_ranges.is_empty();
    let (galley_rect, resp) = ui.allocate_exact_size(
        galley.size(),
        if has_links {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    ui.painter()
        .galley(galley_rect.min, galley.clone(), rctx.page_text);

    if has_links
        && let Some(ptr) = resp.hover_pos()
        && galley_rect.contains(ptr)
    {
        let local = ptr - galley_rect.min;
        let cc = galley.cursor_from_pos(local);
        let cidx = cc.index.0;
        // Verify pointer is actually over a glyph horizontally (not empty right margin of a line)
        let over_glyph = galley.rows.iter().any(|row| {
            let rrect = row.rect();
            local.y >= rrect.top()
                && local.y <= rrect.bottom()
                && row.glyphs.iter().any(|g| {
                    let gx = row.pos.x + g.pos.x;
                    local.x >= gx && local.x <= gx + g.advance_width + 1.5
                })
        });
        if over_glyph
            && let Some((_, _, href)) = link_ranges
                .iter()
                .find(|(start, end, _)| cidx >= *start && cidx < *end)
                .or_else(|| {
                    link_ranges
                        .iter()
                        .find(|(start, end, _)| cidx >= *start && cidx <= *end)
                })
        {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            rctx.wb.status_text = href.clone();
            if resp.clicked() {
                rctx.events.push(UiEvent::BrowserNavigate {
                    form: rctx.form_name.to_string(),
                    control_id: rctx.control_id,
                    url: href.clone(),
                });
            }
        }
    }
    galley_rect
}

fn span_to_text_format(
    sp: &InlineSpan,
    base_size: f32,
    force_bold: bool,
    page_text: Color32,
    page_link: Color32,
    code_bg: Color32,
) -> egui::TextFormat {
    let mut sz = if sp.style.small {
        (base_size - 2.0).max(10.0)
    } else {
        base_size
    };
    if force_bold || sp.style.bold {
        sz += 0.4;
    }
    let font_id = if sp.style.code {
        FontId::monospace((sz - 0.5).max(10.0))
    } else {
        FontId::proportional(sz)
    };
    let color = sp
        .style
        .color
        .map(rgba_to_color32)
        .unwrap_or(if sp.style.link_href.is_some() {
            page_link
        } else {
            page_text
        });
    let show_underline = sp.style.underline || (sp.style.link_href.is_some() && !sp.style.no_underline);
    egui::TextFormat {
        font_id,
        color,
        background: if sp.style.code {
            code_bg
        } else {
            Color32::TRANSPARENT
        },
        italics: sp.style.italic,
        underline: if show_underline {
            Stroke::new(1.0, color)
        } else {
            Stroke::NONE
        },
        strikethrough: if sp.style.strikethrough {
            Stroke::new(1.0, color)
        } else {
            Stroke::NONE
        },
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wb_syntax::{ControlDef, FormDef, PropValue};

    #[test]
    fn tabstrip_layout_honors_all_placements_multirow_and_fixed_sizes() {
        let mut def = ControlDef::new("MSComctlLib.TabStrip", "ts1");
        def.properties.insert(
            "TabCaptions".to_string(),
            PropValue::String("General|Network|Security|Advanced".to_string()),
        );
        def.properties.insert("TabFixedWidth".to_string(), PropValue::Int(1200)); // 80px
        def.properties.insert("TabFixedHeight".to_string(), PropValue::Int(360)); // 24px
        def.properties.insert("MultiRow".to_string(), PropValue::Bool(true));

        let rect = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(200.0, 140.0));

        // Top placement: wraps 4x80px tabs across 2 rows inside 200px width
        def.properties.insert("Placement".to_string(), PropValue::Int(0));
        let top_ctrl = RuntimeControl::from_def(1, &def, None);
        let top_layout = compute_tabstrip_layout(&top_ctrl, rect);
        assert_eq!(top_layout.tab_rects.len(), 4);
        assert!((top_layout.body_rect.top() - (rect.top() + 48.0)).abs() < 0.5);
        assert!(top_layout.tab_rects[0].1.bottom() <= top_layout.body_rect.top() + 0.5);

        // Bottom placement
        def.properties.insert("Placement".to_string(), PropValue::Int(1));
        let bot_ctrl = RuntimeControl::from_def(1, &def, None);
        let bot_layout = compute_tabstrip_layout(&bot_ctrl, rect);
        assert!(bot_layout.body_rect.bottom() < rect.bottom());
        assert!(bot_layout.tab_rects[0].1.top() >= bot_layout.body_rect.bottom() - 0.5);

        // Left placement
        def.properties.insert("Placement".to_string(), PropValue::Int(2));
        let left_ctrl = RuntimeControl::from_def(1, &def, None);
        let left_layout = compute_tabstrip_layout(&left_ctrl, rect);
        assert!(left_layout.body_rect.left() > rect.left());
        assert!(left_layout.tab_rects[0].1.right() <= left_layout.body_rect.left() + 0.5);

        // Right placement
        def.properties.insert("Placement".to_string(), PropValue::Int(3));
        let right_ctrl = RuntimeControl::from_def(1, &def, None);
        let right_layout = compute_tabstrip_layout(&right_ctrl, rect);
        assert!(right_layout.body_rect.right() < rect.right());
        assert!(right_layout.tab_rects[0].1.left() >= right_layout.body_rect.right() - 0.5);
    }

    #[test]
    fn form_control_rects_dock_edges_and_compute_diagonal_line_bounds() {
        let mut sb = ControlDef::new("MSComctlLib.StatusBar", "sb1");
        sb.properties.insert("Align".to_string(), PropValue::Int(2)); // Bottom
        sb.properties.insert("Height".to_string(), PropValue::Int(360)); // 24px

        let mut top_pic = ControlDef::new("VB.PictureBox", "picTop");
        top_pic.properties.insert("Align".to_string(), PropValue::Int(1)); // Top
        top_pic.properties.insert("Height".to_string(), PropValue::Int(450)); // 30px

        let mut line = ControlDef::new("VB.Line", "lin1");
        line.properties.insert("X1".to_string(), PropValue::Int(150)); // 10px
        line.properties.insert("Y1".to_string(), PropValue::Int(300)); // 20px
        line.properties.insert("X2".to_string(), PropValue::Int(750)); // 50px
        line.properties.insert("Y2".to_string(), PropValue::Int(900)); // 60px

        let form_def = FormDef {
            name: "frmDock".to_string(),
            controls: vec![sb, top_pic, line],
            ..Default::default()
        };
        let rt = RuntimeForm::from_def(&form_def);
        let client = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(400.0, 300.0));
        let rects = compute_form_control_rects(&rt, client);

        assert!((rects[0].bottom() - 300.0).abs() < 0.5);
        assert!((rects[0].width() - 400.0).abs() < 0.5);
        assert!((rects[1].top() - 0.0).abs() < 0.5);
        assert!((rects[1].width() - 400.0).abs() < 0.5);
        assert!((rects[2].left() - 10.0).abs() < 0.5);
        assert!((rects[2].top() - 20.0).abs() < 0.5);
        assert!((rects[2].width() - 40.0).abs() < 0.5);
        assert!((rects[2].height() - 40.0).abs() < 0.5);
    }

    #[test]
    fn parse_vb_mnemonic_handles_ampersands() {
        assert_eq!(parse_vb_mnemonic("&Save", true), ("Save".to_string(), Some(0)));
        assert_eq!(parse_vb_mnemonic("Save &As...", true), ("Save As...".to_string(), Some(5)));
        assert_eq!(parse_vb_mnemonic("A && B", true), ("A & B".to_string(), None));
        assert_eq!(parse_vb_mnemonic("&Raw", false), ("&Raw".to_string(), None));
    }

    #[test]
    fn tab_order_respects_tabindex_tabstop_visible_and_enabled() {
        let mut c0 = ControlDef::new("VB.TextBox", "txtSecond");
        c0.properties.insert("TabIndex".to_string(), PropValue::Int(2));
        let mut c1 = ControlDef::new("VB.TextBox", "txtFirst");
        c1.properties.insert("TabIndex".to_string(), PropValue::Int(0));
        let mut c2 = ControlDef::new("VB.TextBox", "txtNoStop");
        c2.properties.insert("TabIndex".to_string(), PropValue::Int(1));
        c2.properties.insert("TabStop".to_string(), PropValue::Bool(false));
        let mut c3 = ControlDef::new("VB.CommandButton", "cmdHidden");
        c3.properties.insert("TabIndex".to_string(), PropValue::Int(3));
        c3.properties.insert("Visible".to_string(), PropValue::Bool(false));
        let mut c4 = ControlDef::new("VB.CommandButton", "cmdDisabled");
        c4.properties.insert("TabIndex".to_string(), PropValue::Int(4));
        c4.properties.insert("Enabled".to_string(), PropValue::Bool(false));

        let rt = RuntimeForm::from_def(&FormDef {
            name: "frmTab".to_string(),
            controls: vec![c0, c1, c2, c3, c4],
            ..Default::default()
        });
        let order = ordered_tab_stop_ids(&rt);
        assert_eq!(order, vec![2, 1]); // txtFirst (id=2, TabIndex=0), txtSecond (id=1, TabIndex=2)
        assert_eq!(next_tab_stop_id(&rt, Some(2), false), Some(1));
        assert_eq!(next_tab_stop_id(&rt, Some(1), false), Some(2));
        assert_eq!(next_tab_stop_id(&rt, Some(2), true), Some(1));
    }

    #[test]
    fn browser_image_size_preserves_aspect_ratio() {
        // Only height=28 given for a 400x100 logo -> width scales proportionally to 112px
        let sz = compute_image_draw_size(400, 100, None, Some(28), 600.0);
        assert!((sz.y - 28.0).abs() < 0.01);
        assert!((sz.x - 112.0).abs() < 0.01);

        // Only width=200 given for a 400x100 logo -> height scales to 50px
        let sz2 = compute_image_draw_size(400, 100, Some(200), None, 600.0);
        assert!((sz2.x - 200.0).abs() < 0.01);
        assert!((sz2.y - 50.0).abs() < 0.01);

        // Clamps down proportionally when wider than max_content_w
        let sz3 = compute_image_draw_size(1200, 600, None, None, 300.0);
        assert!((sz3.x - 300.0).abs() < 0.01);
        assert!((sz3.y - 150.0).abs() < 0.01);
    }
}
