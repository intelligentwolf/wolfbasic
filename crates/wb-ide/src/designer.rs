use crate::project::{IdeFormEntry, IdeProject, default_event_for_control, ensure_event_handler};
use egui::{Color32, CornerRadius, Key, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use wb_runtime::forms::RuntimeForm;
use wb_syntax::{ControlDef, PropValue, px_to_twips, twips_to_px};
use wb_ui::{
    ToolKind, WolfTheme, control_rect_in_form, ole_color_to_color32, paint_form_design_chrome,
    render_control,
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
            && let Some(entry) = project.forms.get(form_idx)
            && cidx < entry.form.controls.len()
        {
            project.push_undo();
            project.forms[form_idx].form.controls.remove(cidx);
            project.forms[form_idx].dirty = true;
            self.selection = DesignerSelection::Form;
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
                let client_rect =
                    paint_form_design_chrome(ui.painter(), outer_rect, &caption, theme);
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
                let mut ctrl_rects = Vec::with_capacity(rt_form.controls.len());
                for ctrl in &rt_form.controls {
                    ctrl_rects.push(control_rect_in_form(&rt_form, ctrl, client_rect.left_top()));
                }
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
                        if let Some(ctrl) = entry_mut.form.controls.get(hit_idx).cloned() {
                            let is_arr = entry_mut
                                .form
                                .controls
                                .iter()
                                .filter(|c| c.name.eq_ignore_ascii_case(&ctrl.name))
                                .count()
                                > 1
                                || ctrl.get_prop("Index").is_some();
                            let ev = default_event_for_control(&ctrl.control_type);
                            let line = ensure_event_handler(
                                &mut entry_mut.form.code,
                                &ctrl.name,
                                ev,
                                is_arr,
                            );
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
                            let nx = self.snap(self.drag_start_rect.left() - client_rect.left() + delta.x);
                            let ny = self.snap(self.drag_start_rect.top() - client_rect.top() + delta.y);
                            if let Some(ctrl) = project.forms[form_idx].form.controls.get_mut(cidx) {
                                ctrl.properties.insert("Left".to_string(), PropValue::Int(px_to_twips(nx.max(0.0))));
                                ctrl.properties.insert("Top".to_string(), PropValue::Int(px_to_twips(ny.max(0.0))));
                                project.forms[form_idx].dirty = true;
                            }
                        }
                        DragMode::ResizeHandle(cidx, hidx) => {
                            let nr = apply_handle_delta(self.drag_start_rect, hidx, delta);
                            let nx = self.snap(nr.left() - client_rect.left()).max(0.0);
                            let ny = self.snap(nr.top() - client_rect.top()).max(0.0);
                            let nw = self.snap(nr.width()).max(16.0);
                            let nh = self.snap(nr.height()).max(16.0);
                            if let Some(ctrl) = project.forms[form_idx].form.controls.get_mut(cidx) {
                                ctrl.properties.insert("Left".to_string(), PropValue::Int(px_to_twips(nx)));
                                ctrl.properties.insert("Top".to_string(), PropValue::Int(px_to_twips(ny)));
                                ctrl.properties.insert("Width".to_string(), PropValue::Int(px_to_twips(nw)));
                                ctrl.properties.insert("Height".to_string(), PropValue::Int(px_to_twips(nh)));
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
                        self.selection =
                            DesignerSelection::Control(entry_mut.form.controls.len() - 1);
                        self.active_tool = ToolKind::Pointer;
                    }
                    self.drag_mode = DragMode::None;
                }
            });

        action
    }
}

fn create_new_control(
    entry: &IdeFormEntry,
    tool: ToolKind,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) -> ControlDef {
    let prefix = tool.default_prefix();
    let mut n = 1usize;
    while entry
        .form
        .controls
        .iter()
        .any(|c| c.name.eq_ignore_ascii_case(&format!("{prefix}{n}")))
    {
        n += 1;
    }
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
        ToolKind::StatusBar => {
            ctrl.properties
                .insert("SimpleText".to_string(), PropValue::String("Ready".to_string()));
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
