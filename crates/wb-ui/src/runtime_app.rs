use crate::controls::{
    UiEvent, collect_form_input_events, control_rect_in_form, paint_draw_command, render_control,
    render_webbrowser_runtime,
};
use crate::theme::{ThemeMode, WolfTheme, apply_theme, ole_color_to_color32};
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Stroke, StrokeKind, Ui, Vec2};
use std::collections::HashMap;
use std::time::Instant;
use wb_compiler::ProgramBundle;
use wb_runtime::browser::{
    ImageSlot, NavigationRequest, WebBrowserState, is_webbrowser_control,
};
use wb_runtime::value::{ObjectRef, SubItemKind};
use wb_runtime::{RuntimeHost, Variant, Vm};
use wb_syntax::twips_to_px;

pub struct GuiRuntimeHost {
    pub debug_log: Vec<String>,
    pub clipboard: String,
    pub ended: bool,
}

impl GuiRuntimeHost {
    pub fn new() -> Self {
        Self {
            debug_log: Vec::new(),
            clipboard: String::new(),
            ended: false,
        }
    }
}

impl Default for GuiRuntimeHost {
    fn default() -> Self {
        Self::new()
    }
}

impl RuntimeHost for GuiRuntimeHost {
    fn msg_box(&mut self, prompt: &str, buttons: i64, title: &str) -> i64 {
        let level = match buttons & 0xF0 {
            16 => rfd::MessageLevel::Error,
            32 | 48 => rfd::MessageLevel::Warning,
            _ => rfd::MessageLevel::Info,
        };
        let btn_kind = match buttons & 0x0F {
            1 => rfd::MessageButtons::OkCancel,
            3 => rfd::MessageButtons::YesNoCancel,
            4 => rfd::MessageButtons::YesNo,
            _ => rfd::MessageButtons::Ok,
        };
        let res = rfd::MessageDialog::new()
            .set_level(level)
            .set_title(title)
            .set_description(prompt)
            .set_buttons(btn_kind)
            .show();

        match res {
            rfd::MessageDialogResult::Ok => 1,
            rfd::MessageDialogResult::Cancel => 2,
            rfd::MessageDialogResult::Yes => 6,
            rfd::MessageDialogResult::No => 7,
            rfd::MessageDialogResult::Custom(_) => 1,
        }
    }

    fn input_box(&mut self, prompt: &str, _title: &str, default: &str) -> String {
        self.debug_log
            .push(format!("[InputBox] {prompt} (default: {default})"));
        default.to_string()
    }

    fn debug_print(&mut self, text: &str) {
        self.debug_log.push(text.to_string());
    }

    fn console_write(&mut self, text: &str) {
        self.debug_log.push(text.to_string());
    }

    fn console_write_line(&mut self, text: &str) {
        self.debug_log.push(text.to_string());
    }

    fn console_write_error(&mut self, text: &str) {
        self.debug_log.push(format!("[stderr] {text}"));
    }

    fn console_clear(&mut self) {
        self.debug_log.clear();
    }

    fn beep(&mut self) {}
    fn do_events(&mut self) {}

    fn clipboard_get_text(&mut self) -> String {
        self.clipboard.clone()
    }

    fn clipboard_set_text(&mut self, text: &str) {
        self.clipboard = text.to_string();
    }

    fn on_end(&mut self) {
        self.ended = true;
    }

    fn common_dialog_open(
        &mut self,
        filter: &str,
        title: &str,
        _default_ext: &str,
        init_dir: &str,
    ) -> Option<String> {
        let mut dlg = rfd::FileDialog::new();
        if !title.is_empty() {
            dlg = dlg.set_title(title);
        }
        if !init_dir.is_empty() {
            dlg = dlg.set_directory(init_dir);
        }
        dlg = apply_vb_filters(dlg, filter);
        dlg.pick_file().map(|p| p.display().to_string())
    }

    fn common_dialog_save(
        &mut self,
        filter: &str,
        title: &str,
        _default_ext: &str,
        init_dir: &str,
        default_name: &str,
    ) -> Option<String> {
        let mut dlg = rfd::FileDialog::new();
        if !title.is_empty() {
            dlg = dlg.set_title(title);
        }
        if !init_dir.is_empty() {
            dlg = dlg.set_directory(init_dir);
        }
        if !default_name.is_empty() {
            dlg = dlg.set_file_name(default_name);
        }
        dlg = apply_vb_filters(dlg, filter);
        dlg.save_file().map(|p| p.display().to_string())
    }
}

fn apply_vb_filters(mut dlg: rfd::FileDialog, filter: &str) -> rfd::FileDialog {
    let parts: Vec<&str> = filter.split('|').collect();
    for pair in parts.as_chunks::<2>().0 {
        let name = pair[0].trim();
        let exts: Vec<String> = pair[1]
            .split(';')
            .filter_map(|pat| {
                let s = pat.trim().trim_start_matches('*').trim_start_matches('.');
                if s.is_empty() || s == "*" {
                    None
                } else {
                    Some(s.to_string())
                }
            })
            .collect();
        if !name.is_empty() && !exts.is_empty() {
            let ext_refs: Vec<&str> = exts.iter().map(|s| s.as_str()).collect();
            dlg = dlg.add_filter(name, &ext_refs);
        }
    }
    dlg
}

pub struct RuntimeSession {
    pub vm: Vm,
    pub host: GuiRuntimeHost,
    pub last_tick: Instant,
    pub error_banner: Option<String>,
    pub browser_textures: HashMap<String, egui::TextureHandle>,
}

impl RuntimeSession {
    pub fn start(bundle: ProgramBundle) -> Self {
        Self::start_with_args(bundle, Vec::new())
    }

    pub fn start_with_args(bundle: ProgramBundle, args: Vec<String>) -> Self {
        let mut vm = Vm::new(bundle);
        vm.set_command_args(args);
        let mut host = GuiRuntimeHost::new();
        let error_banner = vm.start(&mut host).err().map(|e| e.to_string());
        Self {
            vm,
            host,
            last_tick: Instant::now(),
            error_banner,
            browser_textures: HashMap::new(),
        }
    }

    pub fn tick(&mut self, ctx: &egui::Context) {
        if self.vm.ended {
            return;
        }
        let now = Instant::now();
        let delta_ms = now.duration_since(self.last_tick).as_secs_f64() * 1000.0;
        self.last_tick = now;
        if let Err(e) = self.vm.tick_timers(delta_ms, &mut self.host) {
            self.error_banner = Some(e.to_string());
        }
        let has_browser_io = self.vm.net.browsers.values().any(|wb| {
            wb.busy
                || wb
                    .images
                    .values()
                    .any(|slot| matches!(slot, ImageSlot::Pending))
        });
        let has_async_activity = has_browser_io
            || self.vm.forms.iter().any(|f| {
                f.loaded
                    && f.controls.iter().any(|c| {
                        let ty = c.control_type.to_ascii_lowercase();
                        (ty == "vb.timer"
                            && c.get_bool("enabled", true)
                            && c.get_i64("interval", 0) > 0)
                            || matches!(
                                ty.as_str(),
                                "inetctlsobjects.inet"
                                    | "inet"
                                    | "mswinsocklib.winsock"
                                    | "winsock"
                            )
                            || is_webbrowser_control(&ty)
                    })
            });
        if has_async_activity {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    /// Renders all visible forms inside `ui` (used when embedded inside Wolf Basic Studio F5 runner).
    pub fn render_embedded(&mut self, ui: &mut Ui, theme: &WolfTheme) {
        self.tick(ui.ctx());
        if let Some(ref err) = self.error_banner.clone() {
            render_error_banner(ui, theme, err, || {
                self.error_banner = None;
            });
        }
        let mut events = Vec::new();
        let mut unload_forms = Vec::new();

        {
            let Vm { forms, net, .. } = &mut self.vm;
            let browsers = &mut net.browsers;
            let textures = &mut self.browser_textures;
            for form in forms {
                if !form.loaded || !form.visible {
                    continue;
                }
                let caption = form.get_str("caption");
                let cw = twips_to_px(form.get_i64("clientwidth", 7200)).max(240.0);
                let ch = twips_to_px(form.get_i64("clientheight", 4800)).max(160.0);
                let mut open = true;
                egui::Window::new(format!("{}##rt_{}", caption, form.name))
                    .open(&mut open)
                    .default_size(Vec2::new(cw + 16.0, ch + 16.0))
                    .resizable(true)
                    .show(ui.ctx(), |ui| {
                        render_form_client_area(ui, form, browsers, textures, theme, &mut events);
                    });
                if !open {
                    unload_forms.push(form.name.clone());
                }
            }
        }

        self.dispatch_events(events, unload_forms);
    }

    /// Renders the primary visible form filling the root window (used by standalone `wb-stub` / `wb run`).
    pub fn render_standalone(&mut self, ui: &mut Ui, theme: &WolfTheme) {
        self.tick(ui.ctx());
        if let Some(ref err) = self.error_banner.clone() {
            render_error_banner(ui, theme, err, || {
                self.error_banner = None;
            });
        }

        let mut events = Vec::new();
        let mut unload_forms = Vec::new();

        let primary_name = self
            .vm
            .active_form
            .clone()
            .or_else(|| self.vm.forms.iter().find(|f| f.loaded && f.visible).map(|f| f.name.clone()));

        {
            let Vm { forms, net, .. } = &mut self.vm;
            let browsers = &mut net.browsers;
            let textures = &mut self.browser_textures;

            if let Some(ref pname) = primary_name
                && let Some(form) = forms.iter_mut().find(|f| f.name.eq_ignore_ascii_case(pname))
                && form.loaded
                && form.visible
            {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE.fill(ole_color_to_color32(
                        form.get_i64("backcolor", -2147483633) as u32,
                        theme,
                    )))
                    .show(ui, |ui| {
                        render_form_client_area(ui, form, browsers, textures, theme, &mut events);
                    });
            }

            // Render any secondary forms as sub-windows
            for form in forms {
                if !form.loaded || !form.visible {
                    continue;
                }
                if primary_name
                    .as_ref()
                    .is_some_and(|p| p.eq_ignore_ascii_case(&form.name))
                {
                    continue;
                }
                let caption = form.get_str("caption");
                let cw = twips_to_px(form.get_i64("clientwidth", 7200)).max(240.0);
                let ch = twips_to_px(form.get_i64("clientheight", 4800)).max(160.0);
                let mut open = true;
                egui::Window::new(format!("{}##rt_{}", caption, form.name))
                    .open(&mut open)
                    .default_size(Vec2::new(cw + 16.0, ch + 16.0))
                    .show(ui.ctx(), |ui| {
                        render_form_client_area(ui, form, browsers, textures, theme, &mut events);
                    });
                if !open {
                    unload_forms.push(form.name.clone());
                }
            }
        }

        self.dispatch_events(events, unload_forms);
    }

    fn dispatch_events(&mut self, events: Vec<UiEvent>, unload_forms: Vec<String>) {
        for ev in events {
            let res = match ev {
                UiEvent::Click {
                    form,
                    control,
                    index,
                } => self
                    .vm
                    .fire_control_event(&form, &control, index, "Click", Vec::new(), &mut self.host),
                UiEvent::DblClick {
                    form,
                    control,
                    index,
                } => self.vm.fire_control_event(
                    &form,
                    &control,
                    index,
                    "DblClick",
                    Vec::new(),
                    &mut self.host,
                ),
                UiEvent::Change {
                    form,
                    control,
                    index,
                    text: _,
                } => {
                    self.vm
                        .on_bound_control_edited_by_name(&form, &control, index);
                    self.vm.fire_control_event(
                        &form,
                        &control,
                        index,
                        "Change",
                        Vec::new(),
                        &mut self.host,
                    )
                }
                UiEvent::CheckChanged {
                    form,
                    control,
                    index,
                    value: _,
                } => {
                    self.vm
                        .on_bound_control_edited_by_name(&form, &control, index);
                    self.vm.fire_control_event(
                        &form,
                        &control,
                        index,
                        "Click",
                        Vec::new(),
                        &mut self.host,
                    )
                }
                UiEvent::OptionSelected {
                    form,
                    control,
                    index,
                } => {
                    if let Some(f) = self.vm.form_mut(&form)
                        && let Some(cidx) = f.find_control_idx(&control, index)
                    {
                        let parent = f.controls[cidx].parent_name.clone();
                        let cid = f.controls[cidx].id;
                        for c in &mut f.controls {
                            if c.control_type.eq_ignore_ascii_case("VB.OptionButton")
                                && c.parent_name == parent
                            {
                                let _ = c.set_prop("value", Variant::Bool(c.id == cid));
                            }
                        }
                    }
                    self.vm
                        .on_bound_control_edited_by_name(&form, &control, index);
                    Ok(())
                }
                UiEvent::ListClick {
                    form,
                    control,
                    index,
                    list_index: _,
                } => {
                    self.vm
                        .on_bound_control_edited_by_name(&form, &control, index);
                    self.vm.fire_control_event(
                        &form,
                        &control,
                        index,
                        "Click",
                        Vec::new(),
                        &mut self.host,
                    )
                }
                UiEvent::ScrollChange {
                    form,
                    control,
                    index,
                    value: _,
                } => {
                    self.vm
                        .on_bound_control_edited_by_name(&form, &control, index);
                    self.vm.fire_control_event(
                        &form,
                        &control,
                        index,
                        "Change",
                        Vec::new(),
                        &mut self.host,
                    )
                }
                UiEvent::Scroll {
                    form,
                    control,
                    index,
                } => self.vm.fire_control_event(
                    &form,
                    &control,
                    index,
                    "Scroll",
                    Vec::new(),
                    &mut self.host,
                ),
                UiEvent::DropDown {
                    form,
                    control,
                    index,
                } => self.vm.fire_control_event(
                    &form,
                    &control,
                    index,
                    "DropDown",
                    Vec::new(),
                    &mut self.host,
                ),
                UiEvent::FocusGained { form, control_id } => self
                    .vm
                    .set_focus(&form, Some(control_id), &mut self.host)
                    .map(|_| ()),
                UiEvent::KeyPress {
                    form,
                    control,
                    key_ascii,
                } => {
                    let ctl_ref = control.as_ref().map(|(n, i)| (n.as_str(), *i));
                    self.vm
                        .dispatch_key_press(&form, ctl_ref, key_ascii, &mut self.host)
                        .map(|_| ())
                }
                UiEvent::KeyDown {
                    form,
                    control,
                    key_code,
                    shift,
                } => {
                    let ctl_ref = control.as_ref().map(|(n, i)| (n.as_str(), *i));
                    self.vm
                        .dispatch_key_down_up(&form, ctl_ref, true, key_code, shift, &mut self.host)
                        .map(|_| ())
                }
                UiEvent::KeyUp {
                    form,
                    control,
                    key_code,
                    shift,
                } => {
                    let ctl_ref = control.as_ref().map(|(n, i)| (n.as_str(), *i));
                    self.vm
                        .dispatch_key_down_up(
                            &form,
                            ctl_ref,
                            false,
                            key_code,
                            shift,
                            &mut self.host,
                        )
                        .map(|_| ())
                }
                UiEvent::MouseDown {
                    form,
                    control,
                    index,
                    button,
                    shift,
                    x,
                    y,
                } => self.vm.fire_control_event(
                    &form,
                    &control,
                    index,
                    "MouseDown",
                    vec![
                        Variant::Integer(button),
                        Variant::Integer(shift),
                        Variant::Single(x),
                        Variant::Single(y),
                    ],
                    &mut self.host,
                ),
                UiEvent::MouseMove {
                    form,
                    control,
                    index,
                    button,
                    shift,
                    x,
                    y,
                } => self.vm.fire_control_event(
                    &form,
                    &control,
                    index,
                    "MouseMove",
                    vec![
                        Variant::Integer(button),
                        Variant::Integer(shift),
                        Variant::Single(x),
                        Variant::Single(y),
                    ],
                    &mut self.host,
                ),
                UiEvent::MouseUp {
                    form,
                    control,
                    index,
                    button,
                    shift,
                    x,
                    y,
                } => self.vm.fire_control_event(
                    &form,
                    &control,
                    index,
                    "MouseUp",
                    vec![
                        Variant::Integer(button),
                        Variant::Integer(shift),
                        Variant::Single(x),
                        Variant::Single(y),
                    ],
                    &mut self.host,
                ),
                UiEvent::GridRowColChange {
                    form,
                    control,
                    index,
                    last_row,
                    last_col,
                    new_row,
                } => {
                    if let Err(e) = self.vm.on_bound_grid_row_selected(
                        &form,
                        &control,
                        index,
                        new_row,
                        &mut self.host,
                    ) {
                        self.error_banner = Some(e.to_string());
                    }
                    self.vm.fire_control_event(
                        &form,
                        &control,
                        index,
                        "RowColChange",
                        vec![
                            Variant::Long(last_row as i32),
                            Variant::Integer(last_col as i16),
                        ],
                        &mut self.host,
                    )
                }
                UiEvent::GridHeadClick {
                    form,
                    control,
                    index,
                    col_idx,
                } => self.vm.fire_control_event(
                    &form,
                    &control,
                    index,
                    "HeadClick",
                    vec![Variant::Integer(col_idx as i16)],
                    &mut self.host,
                ),
                UiEvent::GridCellEdited {
                    form,
                    control,
                    index,
                    row_idx,
                    col_idx,
                    new_val,
                } => {
                    if let Err(e) = self.vm.on_bound_grid_cell_edited(
                        &form, &control, index, row_idx, col_idx, new_val,
                    ) {
                        self.error_banner = Some(e.to_string());
                    }
                    self.vm.fire_control_event(
                        &form,
                        &control,
                        index,
                        "AfterColUpdate",
                        vec![Variant::Integer(col_idx as i16)],
                        &mut self.host,
                    )
                }
                UiEvent::DataNavigate {
                    form,
                    control_id,
                    action,
                } => self
                    .vm
                    .data_navigate(&form, control_id, action, &mut self.host),
                UiEvent::ListViewItemClick {
                    form,
                    control,
                    index,
                    control_id,
                    item_idx,
                } => self.vm.fire_control_event(
                    &form,
                    &control,
                    index,
                    "ItemClick",
                    vec![Variant::Object(Some(ObjectRef::ControlSubItem {
                        form_name: form.clone(),
                        control_id,
                        kind: SubItemKind::ListItem,
                        item_idx,
                    }))],
                    &mut self.host,
                ),
                UiEvent::ListViewColumnClick {
                    form,
                    control,
                    index,
                    control_id,
                    col_idx,
                } => self.vm.fire_control_event(
                    &form,
                    &control,
                    index,
                    "ColumnClick",
                    vec![Variant::Object(Some(ObjectRef::ControlSubItem {
                        form_name: form.clone(),
                        control_id,
                        kind: SubItemKind::ColumnHeader,
                        item_idx: col_idx,
                    }))],
                    &mut self.host,
                ),
                UiEvent::TreeViewNodeClick {
                    form,
                    control,
                    index,
                    control_id,
                    node_id,
                } => self.vm.fire_control_event(
                    &form,
                    &control,
                    index,
                    "NodeClick",
                    vec![Variant::Object(Some(ObjectRef::ControlSubItem {
                        form_name: form.clone(),
                        control_id,
                        kind: SubItemKind::TreeNode,
                        item_idx: node_id,
                    }))],
                    &mut self.host,
                ),
                UiEvent::TreeViewExpand {
                    form,
                    control,
                    index,
                    control_id,
                    node_id,
                    expanded,
                } => self.vm.fire_control_event(
                    &form,
                    &control,
                    index,
                    if expanded { "Expand" } else { "Collapse" },
                    vec![Variant::Object(Some(ObjectRef::ControlSubItem {
                        form_name: form.clone(),
                        control_id,
                        kind: SubItemKind::TreeNode,
                        item_idx: node_id,
                    }))],
                    &mut self.host,
                ),
                UiEvent::TabClick {
                    form,
                    control,
                    index,
                } => self.vm.fire_control_event(
                    &form,
                    &control,
                    index,
                    "Click",
                    Vec::new(),
                    &mut self.host,
                ),
                UiEvent::StatusPanelClick {
                    form,
                    control,
                    index,
                    control_id,
                    panel_idx,
                } => self.vm.fire_control_event(
                    &form,
                    &control,
                    index,
                    "PanelClick",
                    vec![Variant::Object(Some(ObjectRef::ControlSubItem {
                        form_name: form.clone(),
                        control_id,
                        kind: SubItemKind::StatusPanel,
                        item_idx: panel_idx,
                    }))],
                    &mut self.host,
                ),
                UiEvent::FormMouseDown {
                    form,
                    button,
                    shift,
                    x,
                    y,
                } => self.vm.fire_form_event(
                    &form,
                    "MouseDown",
                    vec![
                        Variant::Integer(button),
                        Variant::Integer(shift),
                        Variant::Single(x),
                        Variant::Single(y),
                    ],
                    &mut self.host,
                ),
                UiEvent::FormMouseMove {
                    form,
                    button,
                    shift,
                    x,
                    y,
                } => self.vm.fire_form_event(
                    &form,
                    "MouseMove",
                    vec![
                        Variant::Integer(button),
                        Variant::Integer(shift),
                        Variant::Single(x),
                        Variant::Single(y),
                    ],
                    &mut self.host,
                ),
                UiEvent::FormMouseUp {
                    form,
                    button,
                    shift,
                    x,
                    y,
                } => self.vm.fire_form_event(
                    &form,
                    "MouseUp",
                    vec![
                        Variant::Integer(button),
                        Variant::Integer(shift),
                        Variant::Single(x),
                        Variant::Single(y),
                    ],
                    &mut self.host,
                ),
                UiEvent::FormClick { form } => self
                    .vm
                    .fire_form_event(&form, "Click", Vec::new(), &mut self.host),
                UiEvent::FormDblClick { form } => self
                    .vm
                    .fire_form_event(&form, "DblClick", Vec::new(), &mut self.host),
                UiEvent::FormResize { form } => self
                    .vm
                    .fire_form_event(&form, "Resize", Vec::new(), &mut self.host),
                UiEvent::BrowserNavigate {
                    form,
                    control_id,
                    url,
                } => self
                    .vm
                    .browser_navigate(
                        &form,
                        control_id,
                        NavigationRequest {
                            url,
                            flags: 0,
                            target_frame: String::new(),
                            post_data: None,
                            headers: String::new(),
                            record_history: true,
                        },
                        &mut self.host,
                    )
                    .map(|_| ()),
                UiEvent::BrowserBack { form, control_id } => self
                    .vm
                    .browser_go_back(&form, control_id, &mut self.host)
                    .map(|_| ()),
                UiEvent::BrowserForward { form, control_id } => self
                    .vm
                    .browser_go_forward(&form, control_id, &mut self.host)
                    .map(|_| ()),
                UiEvent::BrowserRefresh { form, control_id } => self
                    .vm
                    .browser_refresh(&form, control_id, &mut self.host)
                    .map(|_| ()),
                UiEvent::BrowserStop { form, control_id } => self
                    .vm
                    .browser_stop(&form, control_id, &mut self.host),
                UiEvent::BrowserHome { form, control_id } => self
                    .vm
                    .browser_go_home(&form, control_id, &mut self.host)
                    .map(|_| ()),
                UiEvent::BrowserSubmitForm {
                    form,
                    control_id,
                    form_idx,
                    submit_field_idx,
                } => self
                    .vm
                    .browser_submit_form(
                        &form,
                        control_id,
                        form_idx,
                        submit_field_idx,
                        &mut self.host,
                    )
                    .map(|_| ()),
            };
            if let Err(e) = res {
                self.error_banner = Some(e.to_string());
            }
        }
        for fname in unload_forms {
            if let Err(e) = self.vm.unload_form_with_mode(&fname, 0, &mut self.host) {
                self.error_banner = Some(e.to_string());
            }
        }
    }
}

fn render_form_client_area(
    ui: &mut Ui,
    form: &mut wb_runtime::RuntimeForm,
    browsers: &mut HashMap<(String, usize), WebBrowserState>,
    browser_textures: &mut HashMap<String, egui::TextureHandle>,
    theme: &WolfTheme,
    events: &mut Vec<UiEvent>,
) {
    // Top-level VB.Menu bar if present
    let top_menus: Vec<(String, String, Option<i64>)> = form
        .controls
        .iter()
        .filter(|c| c.control_type.eq_ignore_ascii_case("VB.Menu") && c.parent_name.is_none())
        .map(|c| (c.name.clone(), c.get_str("caption"), c.index))
        .collect();

    if !top_menus.is_empty() {
        ui.horizontal(|ui| {
            for (mname, mcap, midx) in &top_menus {
                let label = mcap.replace('&', "");
                let sub_items: Vec<(String, String, Option<i64>)> = form
                    .controls
                    .iter()
                    .filter(|c| {
                        c.control_type.eq_ignore_ascii_case("VB.Menu")
                            && c.parent_name
                                .as_deref()
                                .is_some_and(|p| p.eq_ignore_ascii_case(mname))
                    })
                    .map(|c| (c.name.clone(), c.get_str("caption"), c.index))
                    .collect();

                if sub_items.is_empty() {
                    if ui.button(label).clicked() {
                        events.push(UiEvent::Click {
                            form: form.name.clone(),
                            control: mname.clone(),
                            index: *midx,
                        });
                    }
                } else {
                    ui.menu_button(label, |ui| {
                        for (sname, scap, sidx) in sub_items {
                            if scap == "-" {
                                ui.separator();
                            } else if ui.button(scap.replace('&', "")).clicked() {
                                events.push(UiEvent::Click {
                                    form: form.name.clone(),
                                    control: sname,
                                    index: sidx,
                                });
                                ui.close();
                            }
                        }
                    });
                }
            }
        });
        ui.separator();
    }

    let cw = twips_to_px(form.get_i64("clientwidth", 7200)).max(200.0);
    let ch = twips_to_px(form.get_i64("clientheight", 4800)).max(120.0);
    let (client_rect, client_resp) = ui.allocate_exact_size(Vec2::new(cw, ch), egui::Sense::click_and_drag());

    let back_raw = form.get_i64("backcolor", -2147483633) as u32;
    let form_bg = ole_color_to_color32(back_raw, theme);
    ui.painter()
        .rect_filled(client_rect, CornerRadius::ZERO, form_bg);

    for cmd in &form.draw_commands {
        paint_draw_command(ui.painter(), client_rect.left_top(), cmd, theme);
    }

    let form_name = form.name.clone();
    let rects: Vec<Rect> = form
        .controls
        .iter()
        .map(|c| control_rect_in_form(form, c, client_rect.left_top()))
        .collect();

    let focused_ctl = form.focused_control.and_then(|fid| {
        form.controls
            .iter()
            .find(|c| c.id == fid)
            .map(|c| (c.name.clone(), c.index))
    });
    collect_form_input_events(ui, form, client_rect, &client_resp, focused_ctl, events);

    for (idx, ctrl) in form.controls.iter_mut().enumerate() {
        if ctrl.control_type.eq_ignore_ascii_case("VB.Menu") {
            continue;
        }
        if is_webbrowser_control(&ctrl.control_type) {
            let key = (form_name.to_ascii_lowercase(), ctrl.id);
            let wb = browsers.entry(key).or_default();
            render_webbrowser_runtime(
                ui,
                &form_name,
                ctrl,
                wb,
                browser_textures,
                rects[idx],
                theme,
                events,
            );
        } else {
            render_control(ui, &form_name, ctrl, rects[idx], theme, false, events);
        }
    }
}

fn render_error_banner(ui: &mut Ui, theme: &WolfTheme, msg: &str, on_dismiss: impl FnOnce()) {
    let rect = ui.available_rect_before_wrap();
    let _ = rect;
    egui::Frame::new()
        .fill(Color32::from_rgb(0x42, 0x16, 0x16))
        .stroke(Stroke::new(1.0, theme.danger))
        .inner_margin(8.0)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.colored_label(Color32::WHITE, format!("Runtime Error: {msg}"));
                if ui.button("Dismiss").clicked() {
                    on_dismiss();
                }
            });
        });
}

pub struct StandaloneRuntimeApp {
    session: RuntimeSession,
    theme: WolfTheme,
    applied_theme: bool,
}

impl StandaloneRuntimeApp {
    pub fn new(bundle: ProgramBundle) -> Self {
        Self::with_args(bundle, Vec::new())
    }

    pub fn with_args(bundle: ProgramBundle, args: Vec<String>) -> Self {
        Self {
            session: RuntimeSession::start_with_args(bundle, args),
            theme: WolfTheme::from_mode(ThemeMode::ForgeLight),
            applied_theme: false,
        }
    }
}

impl eframe::App for StandaloneRuntimeApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if !self.applied_theme {
            self.theme = apply_theme(ui.ctx(), ThemeMode::ForgeLight);
            self.applied_theme = true;
        }
        if ui.ctx().input(|i| i.viewport().close_requested()) {
            let primary = self.session.vm.active_form.clone().or_else(|| {
                self.session
                    .vm
                    .forms
                    .iter()
                    .find(|f| f.loaded && f.visible)
                    .map(|f| f.name.clone())
            });
            if let Some(fname) = primary {
                match self
                    .session
                    .vm
                    .unload_form_with_mode(&fname, 0, &mut self.session.host)
                {
                    Ok(false) => {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::CancelClose);
                    }
                    Err(e) => {
                        self.session.error_banner = Some(e.to_string());
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::CancelClose);
                    }
                    Ok(true) => {}
                }
            }
        }
        self.session.render_standalone(ui, &self.theme);
        if self.session.vm.ended {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

pub fn run_bundle_native(bundle: ProgramBundle) -> eframe::Result<()> {
    run_bundle_native_with_args(bundle, Vec::new())
}

pub fn run_bundle_native_with_args(bundle: ProgramBundle, args: Vec<String>) -> eframe::Result<()> {
    let title = if bundle.project_title.is_empty() {
        bundle.project_name.clone()
    } else {
        bundle.project_title.clone()
    };
    let (w, h) = bundle
        .forms
        .first()
        .map(|f| {
            let cw = twips_to_px(
                f.form
                    .properties
                    .get("ClientWidth")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(7200),
            );
            let ch = twips_to_px(
                f.form
                    .properties
                    .get("ClientHeight")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(4800),
            );
            (cw.max(320.0) + 24.0, ch.max(240.0) + 48.0)
        })
        .unwrap_or((640.0, 480.0));

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size([w, h]),
        ..Default::default()
    };
    eframe::run_native(
        "Wolf Basic Runtime",
        options,
        Box::new(move |_cc| Ok(Box::new(StandaloneRuntimeApp::with_args(bundle, args)))),
    )
}

pub fn paint_form_design_chrome(
    painter: &egui::Painter,
    outer_rect: Rect,
    caption: &str,
    theme: &WolfTheme,
) -> Rect {
    let title_h = 26.0;
    painter.rect_filled(outer_rect, CornerRadius::same(4), theme.form_surface);
    let title_rect = Rect::from_min_size(outer_rect.left_top(), Vec2::new(outer_rect.width(), title_h));
    painter.rect_filled(title_rect, CornerRadius::same(4), theme.form_titlebar);
    painter.text(
        Pos2::new(title_rect.left() + 10.0, title_rect.center().y),
        Align2::LEFT_CENTER,
        caption,
        FontId::proportional(13.0),
        theme.form_titlebar_text,
    );
    painter.rect_stroke(
        outer_rect,
        CornerRadius::same(4),
        Stroke::new(1.2, theme.border),
        StrokeKind::Inside,
    );
    Rect::from_min_max(
        Pos2::new(outer_rect.left(), outer_rect.top() + title_h),
        outer_rect.right_bottom(),
    )
}
