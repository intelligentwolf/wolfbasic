use crate::icons::{ToolKind, paint_tool_icon};
use crate::theme::{WolfTheme, ole_color_to_color32};
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use wb_runtime::forms::{DrawCommand, RuntimeControl, RuntimeForm};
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
    if !design_mode && !ctrl.get_bool("visible", true) {
        return;
    }

    let enabled = ctrl.get_bool("enabled", true) || design_mode;
    let font_size = ctrl
        .props
        .get("fontsize")
        .and_then(|v| v.to_double().ok())
        .unwrap_or(9.5)
        .clamp(7.0, 36.0) as f32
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
    let font_italic = ctrl.get_bool("fontitalic", false);
    let font_underline = ctrl.get_bool("fontunderline", false);
    let font_strike = ctrl.get_bool("fontstrikethru", false);
    let tip = ctrl.get_str("tooltiptext");

    let back_raw = ctrl.get_i64("backcolor", -2147483633) as u32;
    let fore_raw = ctrl.get_i64("forecolor", -2147483630) as u32;
    let mut fg = ole_color_to_color32(fore_raw, theme);
    if !enabled {
        fg = theme.text_secondary;
    }
    let bg = ole_color_to_color32(back_raw, theme);
    let kind_low = ctrl.control_type.to_ascii_lowercase();

    match kind_low.as_str() {
        "vb.commandbutton" => {
            let caption = ctrl.get_str("caption");
            let custom_bg = ctrl.get_i64("style", 0) == 1 && back_raw != 0x8000_000F;
            if design_mode {
                let face = if custom_bg { bg } else { theme.control_face };
                paint_wolf_button(ui.painter(), rect, &caption, font, fg, face, theme, false);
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
                paint_wolf_button(ui.painter(), rect, &caption, font, fg, face, theme, hovered);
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
            if back_style != 0 {
                let fill = if back_raw == 0x8000_000F {
                    Color32::TRANSPARENT
                } else {
                    bg
                };
                if fill != Color32::TRANSPARENT {
                    ui.painter().rect_filled(rect, CornerRadius::ZERO, fill);
                }
            }
            if ctrl.get_i64("borderstyle", 0) == 1 {
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::same(2),
                    Stroke::new(1.0, theme.border),
                    StrokeKind::Inside,
                );
            }
            let align = match ctrl.get_i64("alignment", 0) {
                1 => Align2::RIGHT_CENTER,
                2 => Align2::CENTER_CENTER,
                _ => Align2::LEFT_CENTER,
            };
            let pos = match ctrl.get_i64("alignment", 0) {
                1 => Pos2::new(rect.right() - 4.0, rect.center().y),
                2 => rect.center(),
                _ => Pos2::new(rect.left() + 4.0, rect.center().y),
            };
            paint_styled_text(
                ui,
                pos,
                align,
                &caption,
                font,
                fg,
                font_italic,
                font_underline,
                font_strike,
            );
            if !design_mode && enabled {
                let mut resp = ui.interact(
                    rect,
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
            let pw = ctrl.get_str("passwordchar");
            let align = match ctrl.get_i64("alignment", 0) {
                1 => egui::Align::Max,
                2 => egui::Align::Center,
                _ => egui::Align::Min,
            };
            let fill = if back_raw == 0x8000_000F {
                theme.elevated_bg
            } else {
                bg
            };
            ui.painter().rect_filled(rect, CornerRadius::same(2), fill);
            if ctrl.get_i64("borderstyle", 1) != 0 {
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::same(2),
                    Stroke::new(1.0, theme.control_border),
                    StrokeKind::Inside,
                );
            }
            if design_mode {
                let shown = if !pw.is_empty() {
                    pw.repeat(text.chars().count())
                } else {
                    text
                };
                let (dalign, dpos) = match align {
                    egui::Align::Max => (Align2::RIGHT_CENTER, Pos2::new(rect.right() - 6.0, rect.center().y)),
                    egui::Align::Center => (Align2::CENTER_CENTER, rect.center()),
                    egui::Align::Min => (Align2::LEFT_CENTER, Pos2::new(rect.left() + 6.0, rect.center().y)),
                };
                paint_styled_text(
                    ui,
                    dpos,
                    dalign,
                    &shown,
                    font,
                    fg,
                    font_italic,
                    font_underline,
                    font_strike,
                );
            } else {
                let inner = rect.shrink2(Vec2::new(4.0, 2.0));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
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
                let mut edit = if multiline {
                    egui::TextEdit::multiline(&mut text)
                        .font(font)
                        .text_color(fg)
                        .align(multi_align)
                        .frame(egui::Frame::NONE)
                        .desired_width(inner.width())
                        .interactive(enabled && !locked)
                } else {
                    egui::TextEdit::singleline(&mut text)
                        .font(font)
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
                let mut resp = child.add_sized(inner.size(), edit);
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
            let mut checked = ctrl.get_i64("value", 0) != 0;
            let box_rect = Rect::from_min_size(
                Pos2::new(rect.left() + 2.0, rect.center().y - 7.0),
                Vec2::splat(14.0),
            );
            ui.painter()
                .rect_filled(box_rect, CornerRadius::same(2), theme.elevated_bg);
            ui.painter().rect_stroke(
                box_rect,
                CornerRadius::same(2),
                Stroke::new(1.2, theme.control_border),
                StrokeKind::Inside,
            );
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
            }
            ui.painter().text(
                Pos2::new(box_rect.right() + 6.0, rect.center().y),
                Align2::LEFT_CENTER,
                &caption,
                font,
                fg,
            );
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
                    checked = !checked;
                    let v = if checked { 1 } else { 0 };
                    let _ = ctrl.set_prop("value", Variant::Long(v as i32));
                    events.push(UiEvent::CheckChanged {
                        form: form_name.to_string(),
                        control: ctrl.name.clone(),
                        index: ctrl.index,
                        value: v,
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
            let center = Pos2::new(rect.left() + 9.0, rect.center().y);
            ui.painter().circle_filled(center, 7.0, theme.elevated_bg);
            ui.painter()
                .circle_stroke(center, 7.0, Stroke::new(1.2, theme.control_border));
            if selected {
                ui.painter().circle_filled(center, 3.6, theme.brand_accent);
            }
            ui.painter().text(
                Pos2::new(center.x + 12.0, rect.center().y),
                Align2::LEFT_CENTER,
                &caption,
                font,
                fg,
            );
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
            let frame_rect = Rect::from_min_max(
                Pos2::new(rect.left(), rect.top() + 8.0),
                rect.right_bottom(),
            );
            if back_raw != 0x8000_000F {
                ui.painter().rect_filled(frame_rect, CornerRadius::same(4), bg);
            }
            ui.painter().rect_stroke(
                frame_rect,
                CornerRadius::same(4),
                Stroke::new(1.0, theme.border),
                StrokeKind::Inside,
            );
            if !caption.is_empty() {
                let text_bg = Rect::from_min_size(
                    Pos2::new(rect.left() + 8.0, rect.top()),
                    Vec2::new((caption.len() as f32 * 7.5 + 8.0).min(rect.width() - 16.0), 16.0),
                );
                let label_bg = if back_raw != 0x8000_000F { bg } else { theme.form_surface };
                ui.painter().rect_filled(text_bg, CornerRadius::ZERO, label_bg);
                paint_styled_text(
                    ui,
                    Pos2::new(rect.left() + 12.0, rect.top() + 8.0),
                    Align2::LEFT_CENTER,
                    &caption,
                    font,
                    fg,
                    font_italic,
                    font_underline,
                    font_strike,
                );
            }
        }
        "vb.listbox" => {
            let fill = if back_raw == 0x8000_000F { theme.elevated_bg } else { bg };
            ui.painter().rect_filled(rect, CornerRadius::same(2), fill);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(2),
                Stroke::new(1.0, theme.control_border),
                StrokeKind::Inside,
            );
            let sel = ctrl.get_i64("listindex", -1);
            let row_h = 20.0;
            let visible_rows = (rect.height() / row_h).floor() as usize;
            let painter = ui.painter().with_clip_rect(rect.shrink(2.0));
            let mut clicked_row: Option<(usize, String)> = None;
            for (i, item) in ctrl.list_items.iter().take(visible_rows.max(1)).enumerate() {
                let row_rect = Rect::from_min_size(
                    Pos2::new(rect.left() + 2.0, rect.top() + 2.0 + i as f32 * row_h),
                    Vec2::new(rect.width() - 4.0, row_h),
                );
                let is_sel = sel == i as i64;
                if is_sel {
                    painter.rect_filled(row_rect, CornerRadius::same(2), theme.selection_accent);
                }
                painter.text(
                    Pos2::new(row_rect.left() + 6.0, row_rect.center().y),
                    Align2::LEFT_CENTER,
                    item,
                    font.clone(),
                    if is_sel { Color32::WHITE } else { fg },
                );
                if !design_mode && enabled {
                    let r = ui.interact(
                        row_rect,
                        ui.make_persistent_id(("wb_lst_row", form_name, ctrl.id, i)),
                        Sense::click(),
                    );
                    if r.clicked() {
                        clicked_row = Some((i, item.clone()));
                        events.push(UiEvent::ListClick {
                            form: form_name.to_string(),
                            control: ctrl.name.clone(),
                            index: ctrl.index,
                            list_index: i as i64,
                        });
                    }
                    if r.double_clicked() {
                        events.push(UiEvent::DblClick {
                            form: form_name.to_string(),
                            control: ctrl.name.clone(),
                            index: ctrl.index,
                        });
                    }
                }
            }
            if let Some((i, item)) = clicked_row {
                let _ = ctrl.set_prop("listindex", Variant::Long(i as i32));
                let _ = ctrl.set_prop("text", Variant::String(item));
            }
        }
        "vb.combobox" => {
            let text = ctrl.get_str("text");
            if design_mode {
                ui.painter().rect_filled(rect, CornerRadius::same(2), theme.elevated_bg);
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::same(2),
                    Stroke::new(1.0, theme.control_border),
                    StrokeKind::Inside,
                );
                ui.painter().text(
                    Pos2::new(rect.left() + 6.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    &text,
                    font,
                    fg,
                );
                let ax = rect.right() - 12.0;
                let ay = rect.center().y;
                ui.painter().line_segment(
                    [Pos2::new(ax - 4.0, ay - 2.0), Pos2::new(ax, ay + 2.5)],
                    Stroke::new(1.4, fg),
                );
                ui.painter().line_segment(
                    [Pos2::new(ax + 4.0, ay - 2.0), Pos2::new(ax, ay + 2.5)],
                    Stroke::new(1.4, fg),
                );
            } else {
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                let selected_label = if text.is_empty() {
                    "Select...".to_string()
                } else {
                    text.clone()
                };
                egui::ComboBox::from_id_salt(("wb_cbo", form_name, ctrl.id))
                    .selected_text(selected_label)
                    .width(rect.width())
                    .show_ui(&mut child, |ui| {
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
                    });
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
            render_grid_control(ui, form_name, ctrl, rect, font, fg, theme, design_mode, is_datagrid, events);
        }
        "mscomctllib.listview" | "listview" => {
            render_listview_control(ui, form_name, ctrl, rect, font, fg, theme, design_mode, enabled, events);
        }
        "mscomctllib.treeview" | "treeview" => {
            render_treeview_control(ui, form_name, ctrl, rect, font, fg, theme, design_mode, enabled, events);
        }
        "mscomctllib.progressbar" | "progressbar" => {
            render_progressbar_control(ui, ctrl, rect, theme);
        }
        "mscomctllib.slider" | "slider" => {
            render_slider_control(ui, form_name, ctrl, rect, theme, design_mode, enabled, events);
        }
        "mscomctllib.tabstrip" | "tabstrip" => {
            render_tabstrip_control(ui, form_name, ctrl, rect, font, fg, theme, design_mode, enabled, events);
        }
        "mscomctllib.statusbar" | "statusbar" => {
            render_statusbar_control(ui, form_name, ctrl, rect, font, fg, theme, design_mode, enabled, events);
        }
        "vb.data" | "data" | "msadodclib.adodc" | "adodc" => {
            render_data_control(ui, form_name, ctrl, rect, font, fg, theme, design_mode, enabled, events);
        }
        "vb.picturebox" => {
            let fill = if back_raw == 0x8000_000F {
                theme.elevated_bg
            } else {
                bg
            };
            ui.painter().rect_filled(rect, CornerRadius::same(2), fill);
            if ctrl.get_i64("borderstyle", 1) == 1 {
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::same(2),
                    Stroke::new(1.0, theme.control_border),
                    StrokeKind::Inside,
                );
            }
            let painter = ui.painter().with_clip_rect(rect.shrink(1.0));
            for cmd in &ctrl.draw_commands {
                paint_draw_command(&painter, rect.left_top(), cmd, theme);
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
            match shape_kind {
                2 | 3 => {
                    let rad = (rect.width().min(rect.height())) * 0.5;
                    if fill != Color32::TRANSPARENT {
                        ui.painter().circle_filled(rect.center(), rad, fill);
                    }
                    ui.painter().circle_stroke(rect.center(), rad, stroke);
                }
                4 | 5 => {
                    if fill != Color32::TRANSPARENT {
                        ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
                    }
                    ui.painter()
                        .rect_stroke(rect, CornerRadius::same(8), stroke, StrokeKind::Inside);
                }
                _ => {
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
            let origin = rect.left_top();
            ui.painter().line_segment(
                [Pos2::new(origin.x, origin.y), Pos2::new(origin.x + (x2 - x1).abs().max(rect.width()), origin.y + (y2 - y1).abs())],
                Stroke::new(border_w, ole_color_to_color32(border_raw, theme)),
            );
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
            let min = ctrl.get_i64("min", 0) as f32;
            let max = ctrl.get_i64("max", 100).max(ctrl.get_i64("min", 0) + 1) as f32;
            let val = ctrl.get_i64("value", 0) as f32;
            let t = ((val - min) / (max - min)).clamp(0.0, 1.0);
            let thumb = if is_horiz {
                let tw = (rect.width() * 0.2).max(18.0).min(rect.width());
                let x = rect.left() + t * (rect.width() - tw);
                Rect::from_min_size(Pos2::new(x, rect.top() + 2.0), Vec2::new(tw, rect.height() - 4.0))
            } else {
                let th = (rect.height() * 0.2).max(18.0).min(rect.height());
                let y = rect.top() + t * (rect.height() - th);
                Rect::from_min_size(Pos2::new(rect.left() + 2.0, y), Vec2::new(rect.width() - 4.0, th))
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
                let resp = ui.interact(
                    rect,
                    ui.make_persistent_id(("wb_scr", form_name, ctrl.id)),
                    Sense::click_and_drag(),
                );
                if (resp.clicked() || resp.dragged()) && resp.interact_pointer_pos().is_some() {
                    let pos = resp.interact_pointer_pos().unwrap();
                    let nt = if is_horiz {
                        ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0)
                    } else {
                        ((pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0)
                    };
                    let nv = (min + nt * (max - min)).round() as i64;
                    let _ = ctrl.set_prop("value", Variant::Long(nv as i32));
                    events.push(UiEvent::ScrollChange {
                        form: form_name.to_string(),
                        control: ctrl.name.clone(),
                        index: ctrl.index,
                        value: nv,
                    });
                }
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
}

#[allow(clippy::too_many_arguments)]
fn paint_styled_text(
    ui: &Ui,
    pos: Pos2,
    align: Align2,
    text: &str,
    font: FontId,
    fg: Color32,
    italic: bool,
    underline: bool,
    strike: bool,
) {
    if !italic && !underline && !strike {
        ui.painter().text(pos, align, text, font, fg);
        return;
    }
    let mut job = egui::text::LayoutJob::default();
    let fmt = egui::TextFormat {
        font_id: font,
        color: fg,
        italics: italic,
        underline: if underline {
            Stroke::new(1.0, fg)
        } else {
            Stroke::NONE
        },
        strikethrough: if strike {
            Stroke::new(1.0, fg)
        } else {
            Stroke::NONE
        },
        ..Default::default()
    };
    job.append(text, 0.0, fmt);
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
    ui.painter()
        .galley(Pos2::new(pos.x - dx, pos.y - dy), galley, fg);
}

#[allow(clippy::too_many_arguments)]
fn paint_wolf_button(
    painter: &egui::Painter,
    rect: Rect,
    caption: &str,
    font: FontId,
    fg: Color32,
    face: Color32,
    theme: &WolfTheme,
    hovered: bool,
) {
    painter.rect_filled(rect, CornerRadius::same(3), face);
    // Tactile subtle bottom bevel lip (original Wolf Basic styling)
    let lip = Rect::from_min_max(
        Pos2::new(rect.left() + 1.0, rect.bottom() - 2.0),
        Pos2::new(rect.right() - 1.0, rect.bottom()),
    );
    painter.rect_filled(lip, CornerRadius::ZERO, theme.control_shadow);
    let border_col = if hovered {
        theme.selection_accent
    } else {
        theme.control_border
    };
    painter.rect_stroke(
        rect,
        CornerRadius::same(3),
        Stroke::new(1.0, border_col),
        StrokeKind::Inside,
    );
    painter.text(rect.center(), Align2::CENTER_CENTER, caption, font, fg);
}

pub fn paint_draw_command(
    painter: &egui::Painter,
    origin: Pos2,
    cmd: &DrawCommand,
    theme: &WolfTheme,
) {
    match cmd {
        DrawCommand::PSet { x, y, color } => {
            let p = Pos2::new(origin.x + twips_to_px(*x as i64), origin.y + twips_to_px(*y as i64));
            painter.circle_filled(p, 1.5, ole_color_to_color32(*color, theme));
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
                    Stroke::new(1.5, c),
                    StrokeKind::Inside,
                );
            } else {
                painter.line_segment([p1, p2], Stroke::new(1.5, c));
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
            painter.circle_stroke(c, r, Stroke::new(1.5, ole_color_to_color32(*color, theme)));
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
    font: FontId,
    fg: Color32,
    theme: &WolfTheme,
    design_mode: bool,
    is_datagrid: bool,
    events: &mut Vec<UiEvent>,
) {
    ui.painter().rect_filled(rect, CornerRadius::same(2), theme.elevated_bg);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(2),
        Stroke::new(1.0, theme.control_border),
        StrokeKind::Inside,
    );

    let rows = ctrl.grid.rows.max(1);
    let cols = ctrl.grid.cols.max(1);
    let row_h = (rect.height() / (rows.min(12) as f32)).clamp(18.0, 26.0);
    let col_w = (rect.width() / (cols as f32)).max(24.0);
    let fixed_rows = ctrl.grid.fixed_rows;
    let fixed_cols = ctrl.grid.fixed_cols;
    let cur_row = ctrl.grid.cur_row;
    let cur_col = ctrl.grid.cur_col;

    let clip_painter = ui.painter().with_clip_rect(rect.shrink(1.0));
    let mut clicked_cell: Option<(usize, usize)> = None;

    for r in 0..rows {
        let y0 = rect.top() + (r as f32) * row_h;
        if y0 >= rect.bottom() {
            break;
        }
        let y1 = (y0 + row_h).min(rect.bottom());
        for c in 0..cols {
            let x0 = rect.left() + (c as f32) * col_w;
            if x0 >= rect.right() {
                break;
            }
            let x1 = (x0 + col_w).min(rect.right());
            let cell_rect = Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1));
            let is_fixed = r < fixed_rows || c < fixed_cols;
            let is_active = !is_fixed && r == cur_row && c == cur_col;

            if is_fixed {
                clip_painter.rect_filled(cell_rect, CornerRadius::ZERO, theme.recessed_bg);
            } else if is_active && !design_mode {
                clip_painter.rect_filled(cell_rect, CornerRadius::ZERO, theme.selection_accent.gamma_multiply(0.2));
            }
            clip_painter.rect_stroke(
                cell_rect,
                CornerRadius::ZERO,
                Stroke::new(0.6, theme.border),
                StrokeKind::Inside,
            );

            if !design_mode && is_datagrid && is_active && ctrl.grid.allow_update && r >= fixed_rows {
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

            if !design_mode {
                let resp = ui.interact(
                    cell_rect,
                    ui.make_persistent_id(("wb_gcell", form_name, ctrl.id, r, c)),
                    Sense::click(),
                );
                if resp.clicked() {
                    clicked_cell = Some((r, c));
                }
            }
        }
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
    font: FontId,
    fg: Color32,
    theme: &WolfTheme,
    design_mode: bool,
    enabled: bool,
    events: &mut Vec<UiEvent>,
) {
    ui.painter().rect_filled(rect, CornerRadius::same(2), theme.elevated_bg);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(2),
        Stroke::new(1.0, theme.control_border),
        StrokeKind::Inside,
    );

    let inner = rect.shrink(2.0);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
    let mut clicked_col: Option<usize> = None;
    let mut clicked_row: Option<usize> = None;

    child.vertical(|ui| {
        let cols = ctrl.list_view.columns.clone();
        if !cols.is_empty() {
            ui.horizontal(|ui| {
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
            .max_height((inner.height() - 22.0).max(20.0))
            .show(ui, |ui| {
                for (ri, item) in ctrl.list_view.items.iter().enumerate() {
                    let selected = ctrl.list_view.selected_idx == Some(ri) || item.selected;
                    let mut line = item.text.clone();
                    for sub in &item.sub_items {
                        line.push_str("  |  ");
                        line.push_str(sub);
                    }
                    let resp = ui.selectable_label(selected, egui::RichText::new(line).font(font.clone()).color(fg));
                    if !design_mode && enabled && resp.clicked() {
                        clicked_row = Some(ri);
                    }
                }
            });
    });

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
    out: &mut Vec<(usize, usize, String, bool, bool)>,
) {
    for n in nodes.iter().filter(|n| n.parent_id == parent_id) {
        let has_children = nodes.iter().any(|c| c.parent_id == Some(n.id));
        out.push((n.id, depth, n.text.clone(), has_children, n.expanded));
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
    font: FontId,
    fg: Color32,
    theme: &WolfTheme,
    design_mode: bool,
    enabled: bool,
    events: &mut Vec<UiEvent>,
) {
    ui.painter().rect_filled(rect, CornerRadius::same(2), theme.elevated_bg);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(2),
        Stroke::new(1.0, theme.control_border),
        StrokeKind::Inside,
    );
    let mut visible_nodes = Vec::new();
    collect_visible_tv_nodes(&ctrl.tree_view.nodes, None, 0, &mut visible_nodes);

    let mut toggle_id: Option<(usize, bool)> = None;
    let mut select_id: Option<usize> = None;

    let inner = rect.shrink(3.0);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
    egui::ScrollArea::vertical()
        .id_salt(("wb_tv", form_name, ctrl.id))
        .max_height(inner.height())
        .show(&mut child, |ui| {
            for (nid, depth, text, has_children, expanded) in visible_nodes {
                ui.horizontal(|ui| {
                    ui.add_space(depth as f32 * 14.0);
                    if has_children {
                        let sym = if expanded { "▾" } else { "▸" };
                        if ui.small_button(sym).clicked() && !design_mode && enabled {
                            toggle_id = Some((nid, !expanded));
                        }
                    } else {
                        ui.add_space(18.0);
                    }
                    let sel = ctrl.tree_view.selected_id == Some(nid);
                    if ui
                        .selectable_label(sel, egui::RichText::new(&text).font(font.clone()).color(fg))
                        .clicked()
                        && !design_mode
                        && enabled
                    {
                        select_id = Some(nid);
                    }
                });
            }
        });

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
    theme: &WolfTheme,
) {
    ui.painter().rect_filled(rect, CornerRadius::same(3), theme.recessed_bg);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(3),
        Stroke::new(1.0, theme.control_border),
        StrokeKind::Inside,
    );
    let min = ctrl.get_i64("min", 0) as f32;
    let max = ctrl.get_i64("max", 100).max(ctrl.get_i64("min", 0) + 1) as f32;
    let val = ctrl.get_i64("value", 0) as f32;
    let frac = ((val - min) / (max - min)).clamp(0.0, 1.0);
    let inner = rect.shrink(2.0);
    let fill_rect = if ctrl.get_i64("orientation", 0) == 1 {
        let fh = inner.height() * frac;
        Rect::from_min_max(Pos2::new(inner.left(), inner.bottom() - fh), inner.right_bottom())
    } else {
        Rect::from_min_size(inner.left_top(), Vec2::new(inner.width() * frac, inner.height()))
    };
    if frac > 0.0 {
        ui.painter().rect_filled(fill_rect, CornerRadius::same(2), theme.brand_accent);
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
    let min = ctrl.get_i64("min", 0) as f32;
    let max = ctrl.get_i64("max", 10).max(ctrl.get_i64("min", 0) + 1) as f32;
    let val = ctrl.get_i64("value", 0) as f32;
    let t = ((val - min) / (max - min)).clamp(0.0, 1.0);

    let y = rect.center().y;
    let track = Rect::from_min_size(
        Pos2::new(rect.left() + 6.0, y - 2.0),
        Vec2::new((rect.width() - 12.0).max(8.0), 4.0),
    );
    ui.painter().rect_filled(track, CornerRadius::same(2), theme.recessed_bg);
    ui.painter().rect_stroke(track, CornerRadius::same(2), Stroke::new(1.0, theme.border), StrokeKind::Inside);

    let kx = track.left() + t * track.width();
    let knob = Rect::from_center_size(Pos2::new(kx, y), Vec2::new(12.0, (rect.height() - 4.0).clamp(14.0, 22.0)));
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

#[allow(clippy::too_many_arguments)]
fn render_tabstrip_control(
    ui: &mut Ui,
    form_name: &str,
    ctrl: &mut RuntimeControl,
    rect: Rect,
    font: FontId,
    fg: Color32,
    theme: &WolfTheme,
    design_mode: bool,
    enabled: bool,
    events: &mut Vec<UiEvent>,
) {
    let tab_h = 24.0;
    let body = Rect::from_min_max(
        Pos2::new(rect.left(), (rect.top() + tab_h).min(rect.bottom())),
        rect.right_bottom(),
    );
    ui.painter().rect_filled(body, CornerRadius::same(2), theme.form_surface);
    ui.painter().rect_stroke(body, CornerRadius::same(2), Stroke::new(1.0, theme.control_border), StrokeKind::Inside);

    let mut x = rect.left() + 2.0;
    let mut clicked_tab = None;
    for (ti, tab) in ctrl.tabs.iter().enumerate() {
        let tw = (tab.caption.len() as f32 * 8.0 + 22.0).clamp(54.0, 140.0);
        if x + 10.0 >= rect.right() {
            break;
        }
        let tr = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(tw.min(rect.right() - x), tab_h));
        let active = ctrl.selected_tab == ti;
        let fill = if active { theme.form_surface } else { theme.recessed_bg };
        ui.painter().rect_filled(tr, CornerRadius::same(2), fill);
        ui.painter().rect_stroke(tr, CornerRadius::same(2), Stroke::new(1.0, if active { theme.brand_accent } else { theme.border }), StrokeKind::Inside);
        ui.painter().text(tr.center(), Align2::CENTER_CENTER, &tab.caption, font.clone(), fg);
        if !design_mode && enabled {
            let resp = ui.interact(tr, ui.make_persistent_id(("wb_tab", form_name, ctrl.id, ti)), Sense::click());
            if resp.clicked() {
                clicked_tab = Some(ti);
            }
        }
        x += tw + 2.0;
    }

    if let Some(ti) = clicked_tab {
        ctrl.selected_tab = ti;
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
    font: FontId,
    fg: Color32,
    theme: &WolfTheme,
    design_mode: bool,
    enabled: bool,
    events: &mut Vec<UiEvent>,
) {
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
    font: FontId,
    fg: Color32,
    theme: &WolfTheme,
    design_mode: bool,
    enabled: bool,
    events: &mut Vec<UiEvent>,
) {
    ui.painter().rect_filled(rect, CornerRadius::same(2), theme.control_face);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(2),
        Stroke::new(1.0, theme.control_border),
        StrokeKind::Inside,
    );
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
