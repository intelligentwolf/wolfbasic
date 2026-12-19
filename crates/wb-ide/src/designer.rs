use crate::project::{IdeFormEntry, IdeProject, default_event_for_control, ensure_event_handler};
use egui::{Color32, CornerRadius, Key, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use wb_runtime::forms::{RuntimeForm, is_tab_control};
use wb_syntax::{ControlDef, PropValue, px_to_twips, twips_to_px};
use wb_ui::{
    ToolKind, WolfTheme, compute_form_control_rects, compute_tabstrip_layout,
    ole_color_to_color32, paint_form_design_chrome_ex, render_control,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DesignerSelection {
    Form,
    Control(usize), // index into form.controls
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragMode {
    None,
    MoveControl(usize),
    ResizeHandle(usize, usize), // (ctrl_idx, handle_idx 0..8)
    ResizeForm,
    PlaceNew(ToolKind),
}

pub struct FormDesignerState {
    pub active_tool: ToolKind,
    pub selection: DesignerSelection,
    pub snap_to_grid: bool,
    pub grid_size_px: f32,
    drag_mode: DragMode,
    drag_origin_ptr: Pos2,
    drag_start_rect: Rect,
}

impl Default for FormDesignerState {
    fn default() -> Self {
        Self {
            active_tool: ToolKind::Pointer,
            selection: DesignerSelection::Form,
            snap_to_grid: true,
            grid_size_px: 8.0,
            drag_mode: DragMode::None,
            drag_origin_ptr: Pos2::ZERO,
            drag_start_rect: Rect::NOTHING,
        }
    }
}

pub enum DesignerAction {
    None,
    JumpToCode { line: usize },
}

impl FormDesignerState {
    pub fn snap(&self, v: f32) -> f32 {
        if self.snap_to_grid && self.grid_size_px > 1.0 {
            (v / self.grid_size_px).round() * self.grid_size_px
        } else {
            v.round()
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        project: &mut IdeProject,
        form_idx: usize,
        theme: &WolfTheme,
    ) -> DesignerAction {
        let mut action = DesignerAction::None;

        if ui.input(|i| i.key_pressed(Key::Escape)) {
            self.active_tool = ToolKind::Pointer;
            self.drag_mode = DragMode::None;
        }

        if ui.input(|i| i.key_pressed(Key::Delete))
            && !ui.ctx().egui_wants_keyboard_input()
            && let DesignerSelection::Control(cidx) = self.selection
            && project.forms.get(form_idx).is_some()
        {
            project.push_undo();
            if project.forms[form_idx].form.remove_control_by_flat_idx(cidx) {
                project.forms[form_idx].dirty = true;
                self.selection = DesignerSelection::Form;
            }
        }

        let Some(entry) = project.forms.get(form_idx).cloned() else {
            return action;
        };

        let cw = twips_to_px(
            entry
                .form
                .properties
                .get("ClientWidth")
                .and_then(|v| v.as_i64())
                .unwrap_or(7200),
        )
        .max(200.0);
        let ch = twips_to_px(
            entry
                .form
                .properties
                .get("ClientHeight")
                .and_then(|v| v.as_i64())
                .unwrap_or(4800),
        )
        .max(140.0);

        egui::ScrollArea::both()
            .id_salt("designer_scroll")
            .show(ui, |ui| {
                let avail = ui.available_size();
                let canvas_size = Vec2::new((cw + 96.0).max(avail.x), (ch + 96.0).max(avail.y));
                let (canvas_rect, canvas_resp) =
                    ui.allocate_exact_size(canvas_size, Sense::click_and_drag());
                ui.painter()
                    .rect_filled(canvas_rect, CornerRadius::ZERO, theme.canvas_bg);

                let form_origin = canvas_rect.left_top() + Vec2::new(28.0, 24.0);
                let title_h = 26.0;
                let outer_rect =
                    Rect::from_min_size(form_origin, Vec2::new(cw, ch + title_h));
                let raw_caption = entry
                    .form
                    .properties
                    .get("Caption")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&entry.form.name);
                let caption = if project.is_console() {
                    format!("{raw_caption}  [Hidden at Runtime — Console Component Host]")
                } else {
                    raw_caption.to_string()
                };
                let border_style = entry
                    .form
                    .properties
                    .get("BorderStyle")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(2);
                let control_box = entry
                    .form
                    .properties
                    .get("ControlBox")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                let min_button = entry
                    .form
                    .properties
                    .get("MinButton")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                let max_button = entry
                    .form
                    .properties
                    .get("MaxButton")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                let client_rect = paint_form_design_chrome_ex(
                    ui.painter(),
                    outer_rect,
                    &caption,
                    border_style,
                    control_box,
                    min_button,
                    max_button,
                    theme,
                );
                if let Some(bc) = entry
                    .form
                    .properties
                    .get("BackColor")
                    .and_then(|v| v.as_color())
                    && bc != 0x8000_000F
                {
                    ui.painter().rect_filled(
                        client_rect,
                        CornerRadius::ZERO,
                        ole_color_to_color32(bc, theme),
                    );
                }

                // Alignment dot grid
                let step = self.grid_size_px.max(4.0);
                let mut gx = client_rect.left() + step;
                while gx < client_rect.right() - 2.0 {
                    let mut gy = client_rect.top() + step;
                    while gy < client_rect.bottom() - 2.0 {
                        ui.painter()
                            .circle_filled(Pos2::new(gx, gy), 0.9, theme.grid_dot);
                        gy += step;
                    }
                    gx += step;
                }

                // Render controls via the exact shared retained renderer!
                let mut rt_form = RuntimeForm::from_def(&entry.form);
                let mut dummy_events = Vec::new();
                let ctrl_rects = compute_form_control_rects(&rt_form, client_rect);
                let form_name = rt_form.name.clone();
                for (i, ctrl) in rt_form.controls.iter_mut().enumerate() {
                    render_control(
                        ui,
                        &form_name,
                        ctrl,
                        ctrl_rects[i],
                        theme,
                        true,
                        &mut dummy_events,
                    );
                }

                // Paint selection handles
                match self.selection {
                    DesignerSelection::Form => {
                        paint_selection_outline(ui.painter(), outer_rect, theme.selection_accent);
                        let br_handle = Rect::from_center_size(outer_rect.right_bottom(), Vec2::splat(9.0));
                        ui.painter().rect_filled(br_handle, CornerRadius::same(1), theme.brand_accent);
                    }
                    DesignerSelection::Control(cidx) => {
                        if let Some(&r) = ctrl_rects.get(cidx) {
                            paint_selection_outline(ui.painter(), r, theme.selection_accent);
                            for hr in handle_rects(r) {
                                ui.painter()
                                    .rect_filled(hr, CornerRadius::same(1), theme.selection_accent);
                                ui.painter().rect_stroke(
                                    hr,
                                    CornerRadius::same(1),
                                    Stroke::new(1.0, Color32::WHITE),
                                    StrokeKind::Inside,
                                );
                            }
                        }
                    }
                }

                // Handle pointer interactions on canvas
                let ptr = ui.input(|i| i.pointer.hover_pos());
                let primary_down = ui.input(|i| i.pointer.primary_down());
                let primary_pressed = ui.input(|i| i.pointer.primary_pressed());
                let primary_released = ui.input(|i| i.pointer.primary_released());

                if primary_pressed
                    && canvas_resp.hovered()
                    && let Some(p) = ptr
                {
                    if self.active_tool != ToolKind::Pointer {
                        self.drag_mode = DragMode::PlaceNew(self.active_tool);
                        self.drag_origin_ptr = p;
                        self.drag_start_rect = Rect::from_two_pos(p, p);
                    } else {
                        // Check resize handles first if a control is selected
                        let mut hit_something = false;
                        if let DesignerSelection::Control(cidx) = self.selection
                            && let Some(&r) = ctrl_rects.get(cidx)
                        {
                            for (hidx, hr) in handle_rects(r).into_iter().enumerate() {
                                if hr.expand(4.0).contains(p) {
                                    project.push_undo();
                                    self.drag_mode = DragMode::ResizeHandle(cidx, hidx);
                                    self.drag_origin_ptr = p;
                                    self.drag_start_rect = r;
                                    hit_something = true;
                                    break;
                                }
                            }
                        }
                        if !hit_something {
                            // Check form bottom-right resize handle
                            let form_br = Rect::from_center_size(
                                outer_rect.right_bottom(),
                                Vec2::splat(14.0),
                            );
                            if form_br.contains(p) {
                                project.push_undo();
                                self.drag_mode = DragMode::ResizeForm;
                                self.drag_origin_ptr = p;
                                self.drag_start_rect = client_rect;
                                hit_something = true;
                            }
                        }
                        if !hit_something {
                            // Hit-test controls topmost first
                            if let Some(hit_idx) = ctrl_rects.iter().rposition(|r| r.contains(p)) {
                                self.selection = DesignerSelection::Control(hit_idx);
                                project.push_undo();
                                self.drag_mode = DragMode::MoveControl(hit_idx);
                                self.drag_origin_ptr = p;
                                self.drag_start_rect = ctrl_rects[hit_idx];
                            } else {
                                self.selection = DesignerSelection::Form;
                                self.drag_mode = DragMode::None;
                            }
                        }
                    }
                }

                // Double-click -> generate & jump to VB6 event handler!
                if canvas_resp.double_clicked() && let Some(p) = ptr {
                    if let Some(hit_idx) = ctrl_rects.iter().rposition(|r| r.contains(p)) {
                        self.selection = DesignerSelection::Control(hit_idx);
                        let entry_mut = &mut project.forms[form_idx];
                        if let Some(ctrl) = entry_mut.form.control_by_flat_idx(hit_idx).cloned() {
                            let is_arr = entry_mut
                                .form
                                .flat_controls_meta()
                                .iter()
                                .filter(|(_, n, _, _, _)| n.eq_ignore_ascii_case(&ctrl.name))
                                .count()
                                > 1
                                || ctrl.get_prop("Index").is_some();
                            let line = if wb_syntax::events_for_control(&ctrl.control_type).is_empty() {
                                ensure_event_handler(&mut entry_mut.form.code, "Form", "Load", false)
                            } else {
                                let ev = default_event_for_control(&ctrl.control_type);
                                ensure_event_handler(
                                    &mut entry_mut.form.code,
                                    &ctrl.name,
                                    ev,
                                    is_arr,
                                )
                            };
                            entry_mut.dirty = true;
                            action = DesignerAction::JumpToCode { line };
                        }
                    } else if outer_rect.contains(p) {
                        let entry_mut = &mut project.forms[form_idx];
                        let line =
                            ensure_event_handler(&mut entry_mut.form.code, "Form", "Load", false);
                        entry_mut.dirty = true;
                        action = DesignerAction::JumpToCode { line };
                    }
                }

                // Live drag updates
                if primary_down && let Some(p) = ptr {
                    let delta = p - self.drag_origin_ptr;
                    match self.drag_mode {
                        DragMode::MoveControl(cidx) => {
                            let (pox, poy) = parent_offset_px(&rt_form, cidx);
                            let nx = self.snap(self.drag_start_rect.left() - client_rect.left() - pox + delta.x);
                            let ny = self.snap(self.drag_start_rect.top() - client_rect.top() - poy + delta.y);
                            if let Some(ctrl) = project.forms[form_idx].form.control_by_flat_idx_mut(cidx) {
                                if ctrl.control_type.eq_ignore_ascii_case("VB.Line") {
                                    let x1 = twips_to_px(ctrl.get_i64("X1", 0));
                                    let y1 = twips_to_px(ctrl.get_i64("Y1", 0));
                                    let x2 = twips_to_px(ctrl.get_i64("X2", 1000));
                                    let y2 = twips_to_px(ctrl.get_i64("Y2", 0));
                                    let dx = nx.max(0.0) - x1.min(x2);
                                    let dy = ny.max(0.0) - y1.min(y2);
                                    ctrl.properties.insert("X1".to_string(), PropValue::Int(px_to_twips(x1 + dx)));
                                    ctrl.properties.insert("Y1".to_string(), PropValue::Int(px_to_twips(y1 + dy)));
                                    ctrl.properties.insert("X2".to_string(), PropValue::Int(px_to_twips(x2 + dx)));
                                    ctrl.properties.insert("Y2".to_string(), PropValue::Int(px_to_twips(y2 + dy)));
                                } else {
                                    ctrl.properties.insert("Left".to_string(), PropValue::Int(px_to_twips(nx.max(0.0))));
                                    ctrl.properties.insert("Top".to_string(), PropValue::Int(px_to_twips(ny.max(0.0))));
                                }
                                project.forms[form_idx].dirty = true;
                            }
                        }
                        DragMode::ResizeHandle(cidx, hidx) => {
                            let (pox, poy) = parent_offset_px(&rt_form, cidx);
                            let nr = apply_handle_delta(self.drag_start_rect, hidx, delta);
                            let nx = self.snap(nr.left() - client_rect.left() - pox).max(0.0);
                            let ny = self.snap(nr.top() - client_rect.top() - poy).max(0.0);
                            let nw = self.snap(nr.width()).max(16.0);
                            let nh = self.snap(nr.height()).max(16.0);
                            if let Some(ctrl) = project.forms[form_idx].form.control_by_flat_idx_mut(cidx) {
                                if ctrl.control_type.eq_ignore_ascii_case("VB.Line") {
                                    let x1 = twips_to_px(ctrl.get_i64("X1", 0));
                                    let y1 = twips_to_px(ctrl.get_i64("Y1", 0));
                                    let x2 = twips_to_px(ctrl.get_i64("X2", 1000));
                                    let y2 = twips_to_px(ctrl.get_i64("Y2", 0));
                                    let (nx1, nx2) = if x1 <= x2 { (nx, nx + nw) } else { (nx + nw, nx) };
                                    let (ny1, ny2) = if y1 <= y2 { (ny, ny + nh) } else { (ny + nh, ny) };
                                    ctrl.properties.insert("X1".to_string(), PropValue::Int(px_to_twips(nx1)));
                                    ctrl.properties.insert("Y1".to_string(), PropValue::Int(px_to_twips(ny1)));
                                    ctrl.properties.insert("X2".to_string(), PropValue::Int(px_to_twips(nx2)));
                                    ctrl.properties.insert("Y2".to_string(), PropValue::Int(px_to_twips(ny2)));
                                } else {
                                    ctrl.properties.insert("Left".to_string(), PropValue::Int(px_to_twips(nx)));
                                    ctrl.properties.insert("Top".to_string(), PropValue::Int(px_to_twips(ny)));
                                    ctrl.properties.insert("Width".to_string(), PropValue::Int(px_to_twips(nw)));
                                    ctrl.properties.insert("Height".to_string(), PropValue::Int(px_to_twips(nh)));
                                }
                                project.forms[form_idx].dirty = true;
                            }
                        }
                        DragMode::ResizeForm => {
                            let nw = self.snap(self.drag_start_rect.width() + delta.x).max(200.0);
                            let nh = self.snap(self.drag_start_rect.height() + delta.y).max(140.0);
                            let f = &mut project.forms[form_idx];
                            f.form.properties.insert("ClientWidth".to_string(), PropValue::Int(px_to_twips(nw)));
                            f.form.properties.insert("ClientHeight".to_string(), PropValue::Int(px_to_twips(nh)));
                            f.form.properties.insert("ScaleWidth".to_string(), PropValue::Int(px_to_twips(nw)));
                            f.form.properties.insert("ScaleHeight".to_string(), PropValue::Int(px_to_twips(nh)));
                            f.dirty = true;
                        }
                        DragMode::PlaceNew(_) => {
                            let preview = Rect::from_two_pos(self.drag_origin_ptr, p);
                            ui.painter().rect_stroke(
                                preview,
                                CornerRadius::ZERO,
                                Stroke::new(1.5, theme.brand_accent),
                                StrokeKind::Inside,
                            );
                        }
                        DragMode::None => {}
                    }
                }

                if primary_released {
                    if let DragMode::MoveControl(cidx) = self.drag_mode
                        && let Some(p) = ptr
                        && (p - self.drag_origin_ptr).length() < 3.0
                        && let Some(rt_ctrl) = rt_form.controls.get(cidx)
                        && is_tab_control(&rt_ctrl.control_type)
                        && let Some(&tab_rect) = ctrl_rects.get(cidx)
                    {
                        let layout = compute_tabstrip_layout(rt_ctrl, tab_rect);
                        if let Some((ti, _)) = layout.tab_rects.into_iter().find(|(_, tr)| tr.contains(p))
                            && let Some(ctrl) = project.forms[form_idx].form.control_by_flat_idx_mut(cidx)
                        {
                            ctrl.properties.insert("Tab".to_string(), PropValue::Int(ti as i64));
                            project.forms[form_idx].dirty = true;
                        }
                    }
                    if let DragMode::PlaceNew(tool) = self.drag_mode
                        && let Some(p) = ptr
                    {
                        let drag_rect = Rect::from_two_pos(self.drag_origin_ptr, p);
                        let default_sz = tool.default_size_px();
                        let rel_pos = if drag_rect.width() < 8.0 && drag_rect.height() < 8.0 {
                            p - client_rect.left_top()
                        } else {
                            drag_rect.left_top() - client_rect.left_top()
                        };
                        let sz = if drag_rect.width() < 8.0 && drag_rect.height() < 8.0 {
                            default_sz
                        } else {
                            Vec2::new(drag_rect.width().max(24.0), drag_rect.height().max(20.0))
                        };

                        let x = self.snap(rel_pos.x).max(0.0);
                        let y = self.snap(rel_pos.y).max(0.0);
                        let w = self.snap(sz.x).max(16.0);
                        let h = self.snap(sz.y).max(16.0);

                        project.push_undo();
                        let entry_mut = &mut project.forms[form_idx];
                        let new_ctrl = create_new_control(entry_mut, tool, x, y, w, h);
                        entry_mut.form.controls.push(new_ctrl);
                        entry_mut.dirty = true;
                        let new_flat_idx = entry_mut.form.flat_controls_meta().len().saturating_sub(1);
                        self.selection = DesignerSelection::Control(new_flat_idx);
                        self.active_tool = ToolKind::Pointer;
                    }
                    self.drag_mode = DragMode::None;
                }
            });

        action
    }
}

fn parent_offset_px(rt_form: &RuntimeForm, flat_idx: usize) -> (f32, f32) {
    let mut ox = 0.0f32;
    let mut oy = 0.0f32;
    let mut cur_parent = rt_form
        .controls
        .get(flat_idx)
        .and_then(|c| c.parent_name.as_deref());
    while let Some(pname) = cur_parent {
        if let Some(pctrl) = rt_form
            .controls
            .iter()
            .find(|c| c.name.eq_ignore_ascii_case(pname))
        {
            ox += twips_to_px(pctrl.get_i64("left", 0));
            oy += twips_to_px(pctrl.get_i64("top", 0));
            cur_parent = pctrl.parent_name.as_deref();
        } else {
            break;
        }
    }
    (ox, oy)
}

pub fn create_new_control(
    entry: &IdeFormEntry,
    tool: ToolKind,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) -> ControlDef {
    let prefix = tool.default_prefix();
    let flat = entry.form.flat_controls_meta();
    let mut n = 1usize;
    while flat
        .iter()
        .any(|(_, existing, _, _, _)| existing.eq_ignore_ascii_case(&format!("{prefix}{n}")))
    {
        n += 1;
    }
    let next_tab_index = flat.len() as i64;
    let name = format!("{prefix}{n}");
    let mut ctrl = ControlDef::new(tool.vb_type(), name.clone());
    ctrl.properties
        .insert("Left".to_string(), PropValue::Int(px_to_twips(x)));
    ctrl.properties
        .insert("Top".to_string(), PropValue::Int(px_to_twips(y)));
    ctrl.properties
        .insert("Width".to_string(), PropValue::Int(px_to_twips(w)));
    ctrl.properties
        .insert("Height".to_string(), PropValue::Int(px_to_twips(h)));
    if !tool.is_non_visual() && !matches!(tool, ToolKind::Line | ToolKind::Shape) {
        ctrl.properties
            .insert("TabIndex".to_string(), PropValue::Int(next_tab_index));
    }

    match tool {
        ToolKind::CommandButton
        | ToolKind::Label
        | ToolKind::CheckBox
        | ToolKind::OptionButton
        | ToolKind::Frame => {
            ctrl.properties
                .insert("Caption".to_string(), PropValue::String(name));
        }
        ToolKind::TextBox | ToolKind::ComboBox => {
            ctrl.properties
                .insert("Text".to_string(), PropValue::String(String::new()));
        }
        ToolKind::Timer => {
            ctrl.properties
                .insert("Interval".to_string(), PropValue::Int(1000));
        }
        ToolKind::Line => {
            ctrl.properties.insert("X1".to_string(), PropValue::Int(0));
            ctrl.properties.insert("Y1".to_string(), PropValue::Int(0));
            ctrl.properties
                .insert("X2".to_string(), PropValue::Int(px_to_twips(w)));
            ctrl.properties
                .insert("Y2".to_string(), PropValue::Int(px_to_twips(h)));
        }
        ToolKind::FlexGrid | ToolKind::DataGrid => {
            ctrl.properties.insert("Rows".to_string(), PropValue::Int(4));
            ctrl.properties.insert("Cols".to_string(), PropValue::Int(4));
            ctrl.properties.insert("FixedRows".to_string(), PropValue::Int(1));
        }
        ToolKind::ProgressBar => {
            ctrl.properties.insert("Min".to_string(), PropValue::Int(0));
            ctrl.properties.insert("Max".to_string(), PropValue::Int(100));
            ctrl.properties.insert("Value".to_string(), PropValue::Int(40));
        }
        ToolKind::Slider => {
            ctrl.properties.insert("Min".to_string(), PropValue::Int(0));
            ctrl.properties.insert("Max".to_string(), PropValue::Int(10));
            ctrl.properties.insert("Value".to_string(), PropValue::Int(3));
        }
        ToolKind::TabStrip => {
            ctrl.properties.insert("Tab".to_string(), PropValue::Int(0));
            ctrl.properties.insert("TabCount".to_string(), PropValue::Int(2));
            ctrl.properties.insert(
                "TabCaptions".to_string(),
                PropValue::String("Tab 1|Tab 2".to_string()),
            );
            ctrl.properties.insert(
                "TabKeys".to_string(),
                PropValue::String("tab1|tab2".to_string()),
            );
        }
        ToolKind::StatusBar => {
            ctrl.properties
                .insert("SimpleText".to_string(), PropValue::String("Ready".to_string()));
            ctrl.properties
                .insert("PanelTexts".to_string(), PropValue::String("Ready".to_string()));
        }
        ToolKind::WebBrowser => {
            ctrl.properties.insert(
                "URL".to_string(),
                PropValue::String("https://wolfbasic.com/".to_string()),
            );
            ctrl.properties
                .insert("HomeURL".to_string(), PropValue::String("https://wolfbasic.com/".to_string()));
            ctrl.properties
                .insert("AddressBar".to_string(), PropValue::Bool(true));
            ctrl.properties
                .insert("ToolBar".to_string(), PropValue::Bool(true));
            ctrl.properties
                .insert("StatusBar".to_string(), PropValue::Bool(true));
            ctrl.properties
                .insert("Silent".to_string(), PropValue::Bool(false));
            ctrl.properties
                .insert("Offline".to_string(), PropValue::Bool(false));
        }
        ToolKind::Inet => {
            ctrl.properties.insert("Protocol".to_string(), PropValue::Int(4));
            ctrl.properties.insert("RequestTimeout".to_string(), PropValue::Int(30));
        }
        ToolKind::Winsock => {
            ctrl.properties.insert("Protocol".to_string(), PropValue::Int(0));
            ctrl.properties.insert("LocalPort".to_string(), PropValue::Int(0));
            ctrl.properties.insert("RemotePort".to_string(), PropValue::Int(0));
        }
        ToolKind::CommonDialog => {
            ctrl.properties.insert(
                "Filter".to_string(),
                PropValue::String("All Files (*.*)|*.*".to_string()),
            );
        }
        ToolKind::WolfHttp => {
            ctrl.properties.insert("ConnectTimeout".to_string(), PropValue::Int(30));
            ctrl.properties.insert("ReadTimeout".to_string(), PropValue::Int(30));
            ctrl.properties.insert("FollowRedirects".to_string(), PropValue::Bool(true));
            ctrl.properties.insert("BasicAuth".to_string(), PropValue::Bool(false));
        }
        ToolKind::WolfHttpRequest => {
            ctrl.properties.insert("HttpVerb".to_string(), PropValue::String("GET".to_string()));
            ctrl.properties.insert("Path".to_string(), PropValue::String("/".to_string()));
            ctrl.properties.insert("ContentType".to_string(), PropValue::String("application/x-www-form-urlencoded".to_string()));
        }
        ToolKind::WolfFtp => {
            ctrl.properties.insert("Port".to_string(), PropValue::Int(21));
            ctrl.properties.insert("Username".to_string(), PropValue::String("anonymous".to_string()));
            ctrl.properties.insert("Password".to_string(), PropValue::String("guest".to_string()));
            ctrl.properties.insert("Passive".to_string(), PropValue::Bool(true));
            ctrl.properties.insert("RemoteDir".to_string(), PropValue::String("/".to_string()));
        }
        ToolKind::WolfMailMan => {
            ctrl.properties.insert("SmtpPort".to_string(), PropValue::Int(587));
            ctrl.properties.insert("StartTLS".to_string(), PropValue::Bool(true));
            ctrl.properties.insert("SmtpSsl".to_string(), PropValue::Bool(false));
        }
        ToolKind::WolfJsonObject | ToolKind::WolfJsonArray => {
            ctrl.properties.insert("EmitCompact".to_string(), PropValue::Bool(true));
        }
        ToolKind::WolfXml => {
            ctrl.properties.insert("Tag".to_string(), PropValue::String("root".to_string()));
        }
        ToolKind::WolfCsv => {
            ctrl.properties.insert("HasColumnNames".to_string(), PropValue::Bool(false));
            ctrl.properties.insert("Delimiter".to_string(), PropValue::String(",".to_string()));
        }
        ToolKind::WolfGlobal => {
            ctrl.properties.insert("DefaultUtf8".to_string(), PropValue::Bool(true));
            ctrl.properties.insert("VerboseLogging".to_string(), PropValue::Bool(false));
        }
        ToolKind::WolfCrypt => {
            ctrl.properties.insert("CryptAlgorithm".to_string(), PropValue::String("aes".to_string()));
            ctrl.properties.insert("CipherMode".to_string(), PropValue::String("cbc".to_string()));
            ctrl.properties.insert("KeyLength".to_string(), PropValue::Int(256));
            ctrl.properties.insert("EncodingMode".to_string(), PropValue::String("hex".to_string()));
            ctrl.properties.insert("HashAlgorithm".to_string(), PropValue::String("sha256".to_string()));
            ctrl.properties.insert("Charset".to_string(), PropValue::String("utf-8".to_string()));
        }
        ToolKind::WolfJwt => {
            ctrl.properties.insert("AutoCompact".to_string(), PropValue::Bool(true));
        }
        ToolKind::DataControl => {
            ctrl.properties
                .insert("Caption".to_string(), PropValue::String(name));
            ctrl.properties
                .insert("Connect".to_string(), PropValue::String(String::new()));
            ctrl.properties.insert(
                "ConnectionString".to_string(),
                PropValue::String(String::new()),
            );
            ctrl.properties
                .insert("RecordSource".to_string(), PropValue::String(String::new()));
            ctrl.properties
                .insert("ReadOnly".to_string(), PropValue::Bool(false));
        }
        _ => {}
    }
    ctrl
}

fn paint_selection_outline(painter: &egui::Painter, rect: Rect, color: Color32) {
    painter.rect_stroke(
        rect.expand(1.5),
        CornerRadius::same(1),
        Stroke::new(1.5, color),
        StrokeKind::Outside,
    );
}

fn handle_rects(r: Rect) -> [Rect; 8] {
    let sz = Vec2::splat(7.0);
    let cx = r.center().x;
    let cy = r.center().y;
    [
        Rect::from_center_size(r.left_top(), sz),
        Rect::from_center_size(Pos2::new(cx, r.top()), sz),
        Rect::from_center_size(r.right_top(), sz),
        Rect::from_center_size(Pos2::new(r.right(), cy), sz),
        Rect::from_center_size(r.right_bottom(), sz),
        Rect::from_center_size(Pos2::new(cx, r.bottom()), sz),
        Rect::from_center_size(r.left_bottom(), sz),
        Rect::from_center_size(Pos2::new(r.left(), cy), sz),
    ]
}

fn apply_handle_delta(start: Rect, handle_idx: usize, d: Vec2) -> Rect {
    let mut min = start.min;
    let mut max = start.max;
    match handle_idx {
        0 => {
            min.x += d.x;
            min.y += d.y;
        }
        1 => {
            min.y += d.y;
        }
        2 => {
            max.x += d.x;
            min.y += d.y;
        }
        3 => {
            max.x += d.x;
        }
        4 => {
            max.x += d.x;
            max.y += d.y;
        }
        5 => {
            max.y += d.y;
        }
        6 => {
            min.x += d.x;
            max.y += d.y;
        }
        7 => {
            min.x += d.x;
        }
        _ => {}
    }
    if max.x - min.x < 16.0 {
        max.x = min.x + 16.0;
    }
    if max.y - min.y < 16.0 {
        max.y = min.y + 16.0;
    }
    Rect::from_min_max(min, max)
}
