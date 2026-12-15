use crate::autocomplete::{
    CompletionItem, CompletionTrigger, EditorCompletionContext, apply_completion,
    compute_completions,
};
use crate::project::{
    IdeProject, ensure_event_handler_for_type, events_for_control, find_withevents_vars,
    list_procs,
};
use egui::{
    Color32, CornerRadius, FontId, Key, Modifiers, Order, Pos2, Rect, Stroke, TextFormat, Ui,
    Vec2, text::{CCursor, CCursorRange, LayoutJob},
};
use wb_ui::{ThemeMode, WolfTheme};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorCommand {
    Cut,
    Copy,
    Paste,
    SelectAll,
    TriggerAutocomplete,
}

pub struct CodeEditorState {
    pub selected_object: String,
    pub selected_event: String,
    pub scroll_to_line: Option<usize>,
    pub pending_command: Option<EditorCommand>,
    active_doc_key: String,
    last_cursor_range: Option<CCursorRange>,
    internal_clipboard: String,
    ac_open: bool,
    ac_items: Vec<CompletionItem>,
    ac_trigger: Option<CompletionTrigger>,
    ac_selected: usize,
    ac_last_cursor: Option<usize>,
}

impl Default for CodeEditorState {
    fn default() -> Self {
        Self {
            selected_object: "(General)".to_string(),
            selected_event: "(Declarations)".to_string(),
            scroll_to_line: None,
            pending_command: None,
            active_doc_key: String::new(),
            last_cursor_range: None,
            internal_clipboard: String::new(),
            ac_open: false,
            ac_items: Vec::new(),
            ac_trigger: None,
            ac_selected: 0,
            ac_last_cursor: None,
        }
    }
}

impl CodeEditorState {
    pub fn show_form_code(
        &mut self,
        ui: &mut Ui,
        project: &mut IdeProject,
        form_idx: usize,
        theme: &WolfTheme,
    ) {
        let Some(entry) = project.forms.get(form_idx) else {
            return;
        };

        // Object dropdown: (General), Form, controls, and WithEvents vars
        let mut objects: Vec<(String, String, bool, Option<String>)> = vec![
            ("(General)".to_string(), "".to_string(), false, None),
            ("Form".to_string(), "VB.Form".to_string(), false, None),
        ];
        let mut seen = std::collections::HashSet::new();
        for c in &entry.form.controls {
            let low = c.name.to_ascii_lowercase();
            if seen.insert(low) {
                let is_arr = entry
                    .form
                    .controls
                    .iter()
                    .filter(|x| x.name.eq_ignore_ascii_case(&c.name))
                    .count()
                    > 1
                    || c.get_prop("Index").is_some();
                objects.push((c.name.clone(), c.control_type.clone(), is_arr, None));
            }
        }
        for (vname, vty) in find_withevents_vars(&entry.form.code) {
            if seen.insert(vname.to_ascii_lowercase()) {
                objects.push((vname, "WithEvents".to_string(), false, Some(vty)));
            }
        }

        let we_map: std::collections::HashMap<String, Vec<(String, String)>> = objects
            .iter()
            .filter_map(|(n, _, _, we_ty)| {
                we_ty
                    .as_deref()
                    .map(|ty| (n.to_ascii_lowercase(), project.class_events_for(ty)))
            })
            .collect();

        let code_procs = list_procs(&entry.form.code);

        let cur_obj = objects
            .iter()
            .find(|(n, _, _, _)| n.eq_ignore_ascii_case(&self.selected_object))
            .cloned();

        let ev_choices: Vec<(String, Option<String>, Option<usize>)> = match &cur_obj {
            Some((n, _, _, Some(_))) => we_map
                .get(&n.to_ascii_lowercase())
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .map(|(en, ep)| (en, Some(ep), None))
                .collect(),
            Some((n, ty, _, None)) if n != "(General)" => events_for_control(ty)
                .into_iter()
                .map(|s| (s.to_string(), None, None))
                .collect(),
            _ => {
                let mut list = vec![("(Declarations)".to_string(), None, Some(1usize))];
                for (p, ln) in &code_procs {
                    list.push((p.clone(), None, Some(*ln)));
                }
                list
            }
        };

        let mut pending_jump: Option<(String, String, String, bool, Option<String>)> = None;

        ui.horizontal_wrapped(|ui| {
            ui.label("Object:");
            egui::ComboBox::from_id_salt("code_obj_combo")
                .selected_text(&self.selected_object)
                .width(160.0)
                .show_ui(ui, |ui| {
                    for (name, ty, is_arr, we_ty) in &objects {
                        if ui.selectable_label(&self.selected_object == name, name).clicked() {
                            self.selected_object = name.clone();
                            if name == "(General)" {
                                self.selected_event = "(Declarations)".to_string();
                            } else if let Some(wty) = we_ty {
                                if let Some((first_ev, first_p)) =
                                    we_map.get(&name.to_ascii_lowercase()).and_then(|v| v.first())
                                {
                                    self.selected_event = first_ev.clone();
                                    pending_jump = Some((
                                        name.clone(),
                                        wty.clone(),
                                        first_ev.clone(),
                                        false,
                                        Some(first_p.clone()),
                                    ));
                                }
                            } else if let Some(&first_ev) = events_for_control(ty).first() {
                                self.selected_event = first_ev.to_string();
                                pending_jump = Some((
                                    name.clone(),
                                    ty.clone(),
                                    first_ev.to_string(),
                                    *is_arr,
                                    None,
                                ));
                            }
                        }
                    }
                });

            ui.label(if self.selected_object == "(General)" { "Proc:" } else { "Event:" });
            egui::ComboBox::from_id_salt("code_ev_combo")
                .selected_text(&self.selected_event)
                .width(160.0)
                .show_ui(ui, |ui| {
                    for (ev, custom_p, direct_ln) in &ev_choices {
                        if ui.selectable_label(&self.selected_event == ev, ev).clicked() {
                            self.selected_event = ev.clone();
                            if let Some(ln) = direct_ln {
                                self.scroll_to_line = Some(*ln);
                            } else if let Some((obj_name, ty, is_arr, _)) = &cur_obj
                                && obj_name != "(General)"
                            {
                                pending_jump = Some((
                                    obj_name.clone(),
                                    ty.clone(),
                                    ev.clone(),
                                    *is_arr,
                                    custom_p.clone(),
                                ));
                            }
                        }
                    }
                });

            self.show_edit_buttons(ui);
        });
        ui.separator();

        if let Some((obj_name, ty, ev, is_arr, custom_p)) = pending_jump
            && let Some(entry_mut) = project.forms.get_mut(form_idx)
        {
            let ln = ensure_event_handler_for_type(
                &mut entry_mut.form.code,
                &obj_name,
                &ty,
                &ev,
                is_arr,
                custom_p.as_deref(),
            );
            entry_mut.dirty = true;
            self.scroll_to_line = Some(ln);
        }

        let Some(entry_ro) = project.forms.get(form_idx) else {
            return;
        };
        let doc_key = format!("form:{form_idx}:{}", entry_ro.form.name);
        let mut code_buf = entry_ro.form.code.clone();
        let mut dirty = false;
        {
            let ctx = EditorCompletionContext {
                project,
                active_form_idx: Some(form_idx),
            };
            if self.show_highlighted_editor(ui, &doc_key, &mut code_buf, &ctx, theme) {
                dirty = true;
            }
        }
        if dirty && let Some(entry_mut) = project.forms.get_mut(form_idx) {
            entry_mut.form.code = code_buf;
            entry_mut.dirty = true;
        }
    }

    pub fn show_module_code(
        &mut self,
        ui: &mut Ui,
        project: &mut IdeProject,
        entry_idx: usize,
        is_class: bool,
        we_events: &[(String, Vec<(String, String)>)],
        theme: &WolfTheme,
    ) {
        let Some((name, mut code_buf)) = (if is_class {
            project
                .classes
                .get(entry_idx)
                .map(|c| (c.module.name.clone(), c.module.code.clone()))
        } else {
            project
                .modules
                .get(entry_idx)
                .map(|m| (m.module.name.clone(), m.module.code.clone()))
        }) else {
            return;
        };

        let mut dirty = false;
        let procs = list_procs(&code_buf);
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!(
                "{name} ({})",
                if is_class { "Class Module" } else { "Standard Module" }
            ));
            ui.separator();

            if !procs.is_empty() {
                egui::ComboBox::from_id_salt(("mod_procs", &name))
                    .selected_text("Procedures...")
                    .show_ui(ui, |ui| {
                        for (pname, ln) in &procs {
                            if ui.selectable_label(false, pname).clicked() {
                                self.scroll_to_line = Some(*ln);
                            }
                        }
                    });
            }

            if is_class {
                if ui.small_button("+ Initialize").clicked() {
                    let ln = ensure_event_handler_for_type(
                        &mut code_buf,
                        "Class",
                        "Class",
                        "Initialize",
                        false,
                        None,
                    );
                    dirty = true;
                    self.scroll_to_line = Some(ln);
                }
                if ui.small_button("+ Terminate").clicked() {
                    let ln = ensure_event_handler_for_type(
                        &mut code_buf,
                        "Class",
                        "Class",
                        "Terminate",
                        false,
                        None,
                    );
                    dirty = true;
                    self.scroll_to_line = Some(ln);
                }
                if ui.small_button("+ Property").clicked() {
                    let ln = append_code_snippet(
                        &mut code_buf,
                        "Private mValue As Variant\n\nPublic Property Get Value() As Variant\n    Value = mValue\nEnd Property\n\nPublic Property Let Value(ByVal vNewValue As Variant)\n    mValue = vNewValue\nEnd Property\n",
                    );
                    dirty = true;
                    self.scroll_to_line = Some(ln);
                }
                if ui.small_button("+ Event").clicked() {
                    let ln = append_code_snippet(
                        &mut code_buf,
                        "Public Event Changed(ByVal NewValue As Variant, Cancel As Boolean)\n",
                    );
                    dirty = true;
                    self.scroll_to_line = Some(ln);
                }
                if !we_events.is_empty() {
                    egui::ComboBox::from_id_salt(("cls_we", &name))
                        .selected_text("WithEvents...")
                        .show_ui(ui, |ui| {
                            for (vname, evs) in we_events {
                                for (ename, eparams) in evs {
                                    if ui
                                        .selectable_label(false, format!("{vname}_{ename}"))
                                        .clicked()
                                    {
                                        let ln = ensure_event_handler_for_type(
                                            &mut code_buf,
                                            vname,
                                            "",
                                            ename,
                                            false,
                                            Some(eparams),
                                        );
                                        dirty = true;
                                        self.scroll_to_line = Some(ln);
                                    }
                                }
                            }
                        });
                }
            } else {
                if ui.small_button("+ Sub").clicked() {
                    let n = next_proc_num(&procs, "HelperSub");
                    let ln = append_code_snippet(
                        &mut code_buf,
                        &format!("Public Sub HelperSub{n}()\n    \nEnd Sub\n"),
                    );
                    dirty = true;
                    self.scroll_to_line = Some(ln + 1);
                }
                if ui.small_button("+ Function").clicked() {
                    let n = next_proc_num(&procs, "HelperFunc");
                    let ln = append_code_snippet(
                        &mut code_buf,
                        &format!(
                            "Public Function HelperFunc{n}(ByVal x As Long) As Long\n    HelperFunc{n} = x\nEnd Function\n"
                        ),
                    );
                    dirty = true;
                    self.scroll_to_line = Some(ln + 1);
                }
                if !procs.iter().any(|(p, _)| p.eq_ignore_ascii_case("Main"))
                    && ui.small_button("+ Sub Main").clicked()
                {
                    let ln = append_code_snippet(&mut code_buf, "Public Sub Main()\n    \nEnd Sub\n");
                    dirty = true;
                    self.scroll_to_line = Some(ln + 1);
                }
            }

            self.show_edit_buttons(ui);
        });
        ui.separator();

        let doc_key = format!(
            "{}:{entry_idx}:{name}",
            if is_class { "cls" } else { "mod" }
        );
        {
            let ctx = EditorCompletionContext {
                project,
                active_form_idx: None,
            };
            if self.show_highlighted_editor(ui, &doc_key, &mut code_buf, &ctx, theme) {
                dirty = true;
            }
        }
        if dirty {
            if is_class {
                if let Some(c) = project.classes.get_mut(entry_idx) {
                    c.module.code = code_buf;
                    c.dirty = true;
                }
            } else if let Some(m) = project.modules.get_mut(entry_idx) {
                m.module.code = code_buf;
                m.dirty = true;
            }
        }
    }

    fn show_edit_buttons(&mut self, ui: &mut Ui) {
        ui.separator();
        if ui
            .small_button("Cut")
            .on_hover_text("Cut selection (Ctrl+X)")
            .clicked()
        {
            self.pending_command = Some(EditorCommand::Cut);
        }
        if ui
            .small_button("Copy")
            .on_hover_text("Copy selection (Ctrl+C)")
            .clicked()
        {
            self.pending_command = Some(EditorCommand::Copy);
        }
        if ui
            .small_button("Paste")
            .on_hover_text("Paste clipboard at cursor (Ctrl+V)")
            .clicked()
        {
            self.pending_command = Some(EditorCommand::Paste);
        }
        if ui
            .small_button("All")
            .on_hover_text("Select all text (Ctrl+A)")
            .clicked()
        {
            self.pending_command = Some(EditorCommand::SelectAll);
        }
        if ui
            .small_button("Complete")
            .on_hover_text("Show autocomplete (Ctrl+Space)")
            .clicked()
        {
            self.pending_command = Some(EditorCommand::TriggerAutocomplete);
        }
    }

    fn show_highlighted_editor(
        &mut self,
        ui: &mut Ui,
        doc_key: &str,
        code: &mut String,
        ctx: &EditorCompletionContext<'_>,
        theme: &WolfTheme,
    ) -> bool {
        if self.active_doc_key != doc_key {
            self.active_doc_key = doc_key.to_string();
            self.last_cursor_range = None;
            self.ac_open = false;
            self.ac_items.clear();
            self.ac_trigger = None;
            self.ac_selected = 0;
            self.ac_last_cursor = None;
        }

        let editor_id = ui.make_persistent_id(("wb_code_editor", doc_key));
        let mut changed = false;
        let mut force_ac = false;
        let mut pending_cursor_override: Option<CCursorRange> = None;
        let mut scroll_caret_into_view = false;

        if ui.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::Space)) {
            force_ac = true;
        }

        // Intercept navigation/acceptance keys while autocomplete popup is active
        if self.ac_open && !self.ac_items.is_empty() {
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) {
                self.ac_selected = (self.ac_selected + 1) % self.ac_items.len();
            }
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp)) {
                self.ac_selected = if self.ac_selected == 0 {
                    self.ac_items.len() - 1
                } else {
                    self.ac_selected - 1
                };
            }
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                self.ac_open = false;
                self.ac_items.clear();
                self.ac_trigger = None;
            }
            let accept_tab = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab));
            let accept_enter = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
            if (accept_tab || accept_enter)
                && let Some(item) = self.ac_items.get(self.ac_selected).cloned()
                && let Some(trig) = self.ac_trigger.clone()
            {
                let new_cur = apply_completion(code, &trig, &item);
                changed = true;
                pending_cursor_override = Some(CCursorRange::one(CCursor::new(new_cur)));
                self.ac_open = false;
                self.ac_items.clear();
                self.ac_trigger = None;
                force_ac = false;
            }
        }

        // Handle scroll_to_line request (e.g. from double-click on designer or Proc combo)
        if let Some(target_line) = self.scroll_to_line.take() {
            let char_idx = line_to_char_offset(code, target_line);
            pending_cursor_override = Some(CCursorRange::one(CCursor::new(char_idx)));
            scroll_caret_into_view = true;
            ui.ctx().memory_mut(|m| m.request_focus(editor_id));
        }

        // Execute queued clipboard / selection / trigger commands from menu, toolbar, or right-click
        if let Some(cmd) = self.pending_command.take() {
            let range = egui::TextEdit::load_state(ui.ctx(), editor_id)
                .and_then(|s| s.cursor.char_range())
                .or(self.last_cursor_range)
                .unwrap_or_else(|| CCursorRange::one(CCursor::new(code.chars().count())));
            match cmd {
                EditorCommand::Copy => {
                    let text = slice_char_range(code, range);
                    if !text.is_empty() {
                        set_system_clipboard(ui.ctx(), &text, &mut self.internal_clipboard);
                    }
                    pending_cursor_override = Some(range);
                    ui.ctx().memory_mut(|m| m.request_focus(editor_id));
                }
                EditorCommand::Cut => {
                    let text = slice_char_range(code, range);
                    if !text.is_empty() {
                        set_system_clipboard(ui.ctx(), &text, &mut self.internal_clipboard);
                        let new_pos = replace_char_range(code, range, "");
                        changed = true;
                        pending_cursor_override = Some(CCursorRange::one(CCursor::new(new_pos)));
                    }
                    ui.ctx().memory_mut(|m| m.request_focus(editor_id));
                }
                EditorCommand::Paste => {
                    if let Some(paste_txt) = get_system_clipboard(&self.internal_clipboard)
                        && !paste_txt.is_empty()
                    {
                        self.internal_clipboard = paste_txt.clone();
                        let new_pos = replace_char_range(code, range, &paste_txt);
                        changed = true;
                        pending_cursor_override = Some(CCursorRange::one(CCursor::new(new_pos)));
                    }
                    ui.ctx().memory_mut(|m| m.request_focus(editor_id));
                }
                EditorCommand::SelectAll => {
                    let end = code.chars().count();
                    pending_cursor_override =
                        Some(CCursorRange::two(CCursor::new(0), CCursor::new(end)));
                    ui.ctx().memory_mut(|m| m.request_focus(editor_id));
                }
                EditorCommand::TriggerAutocomplete => {
                    force_ac = true;
                    ui.ctx().memory_mut(|m| m.request_focus(editor_id));
                }
            }
        }

        if let Some(range) = pending_cursor_override {
            let mut state = egui::TextEdit::load_state(ui.ctx(), editor_id).unwrap_or_default();
            state.cursor.set_char_range(Some(range));
            egui::TextEdit::store_state(ui.ctx(), editor_id, state);
            self.last_cursor_range = Some(range);
        }

        let line_count = code.lines().count().max(1);
        let is_dark = theme.mode == ThemeMode::ForgeDark;
        let line_num_col = theme.text_secondary;
        let mut ac_popup_info: Option<(Pos2, bool)> = None;

        egui::ScrollArea::vertical()
            .id_salt("code_editor_scroll")
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    let mut gutter = String::new();
                    for n in 1..=line_count {
                        gutter.push_str(&format!("{n:>4}\n"));
                    }
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(gutter)
                                .monospace()
                                .size(13.5)
                                .color(line_num_col),
                        )
                        .selectable(false),
                    );

                    let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
                        let mut job = highlight_vb6(buf.as_str(), is_dark);
                        job.wrap.max_width = wrap_width;
                        ui.fonts_mut(|f| f.layout_job(job))
                    };

                    let mut output = egui::TextEdit::multiline(code)
                        .id(editor_id)
                        .font(FontId::monospace(13.5))
                        .code_editor()
                        .desired_width(f32::INFINITY)
                        .min_size(ui.available_size())
                        .layouter(&mut layouter)
                        .show(ui);

                    if output.response.changed() {
                        changed = true;
                    }

                    // Keep internal clipboard synced when user triggers Ctrl+C/X inside widget
                    if output.response.has_focus()
                        && let Some(r) = output.cursor_range
                        && ui.input(|i| i.modifiers.ctrl && (i.key_pressed(Key::C) || i.key_pressed(Key::X)))
                    {
                        let sel = slice_char_range(code, r);
                        if !sel.is_empty() {
                            self.internal_clipboard = sel;
                        }
                    }

                    if let Some(r) = output.cursor_range {
                        self.last_cursor_range = Some(r);
                    }

                    if scroll_caret_into_view
                        && let Some(r) = pending_cursor_override.or(output.cursor_range)
                    {
                        let local = output.galley.pos_from_cursor(r.primary);
                        let world = Rect::from_min_size(
                            output.galley_pos + local.min.to_vec2(),
                            Vec2::new(4.0, local.height().max(16.0)),
                        );
                        ui.scroll_to_rect(world, Some(egui::Align::Center));
                    }

                    output.response.context_menu(|ui| {
                        if ui.button("Cut (Ctrl+X)").clicked() {
                            self.pending_command = Some(EditorCommand::Cut);
                            ui.close();
                        }
                        if ui.button("Copy (Ctrl+C)").clicked() {
                            self.pending_command = Some(EditorCommand::Copy);
                            ui.close();
                        }
                        if ui.button("Paste (Ctrl+V)").clicked() {
                            self.pending_command = Some(EditorCommand::Paste);
                            ui.close();
                        }
                        ui.separator();
                        if ui.button("Select All (Ctrl+A)").clicked() {
                            self.pending_command = Some(EditorCommand::SelectAll);
                            ui.close();
                        }
                        if ui.button("Autocomplete (Ctrl+Space)").clicked() {
                            self.pending_command = Some(EditorCommand::TriggerAutocomplete);
                            ui.close();
                        }
                    });

                    // Refresh autocomplete candidates when typing or forced
                    let caret_range = pending_cursor_override
                        .or(output.cursor_range)
                        .or(self.last_cursor_range);
                    let caret_char: Option<usize> = caret_range.map(|r| r.primary.index.into());

                    if (output.response.has_focus() || force_ac)
                        && let Some(cidx) = caret_char
                    {
                        let should_recompute = force_ac
                            || output.response.changed()
                            || (self.ac_open && self.ac_last_cursor != Some(cidx));
                        if should_recompute {
                            self.ac_last_cursor = Some(cidx);
                            if let Some((trig, items)) =
                                compute_completions(code, cidx, ctx, force_ac)
                            {
                                self.ac_open = !items.is_empty();
                                self.ac_trigger = Some(trig);
                                self.ac_items = items;
                                self.ac_selected = self
                                    .ac_selected
                                    .min(self.ac_items.len().saturating_sub(1));
                            } else {
                                self.ac_open = false;
                                self.ac_items.clear();
                                self.ac_trigger = None;
                            }
                        }
                    }

                    if self.ac_open
                        && !self.ac_items.is_empty()
                        && let Some(r) = caret_range
                    {
                        let local = output.galley.pos_from_cursor(r.primary);
                        let anchor = output.galley_pos
                            + local.left_bottom().to_vec2()
                            + Vec2::new(0.0, 4.0);
                        ac_popup_info = Some((anchor, output.response.has_focus()));
                    }

                    let _ = &mut output.state;
                });
            });

        // Floating Autocomplete popup anchored below caret
        if let Some((anchor, has_focus)) = ac_popup_info
            && self.ac_open
            && !self.ac_items.is_empty()
        {
            let popup_w = 340.0;
            let popup_h = (self.ac_items.len().min(8) as f32 * 24.0 + 16.0).min(220.0);
            let screen = ui.ctx().content_rect();
            let pos = Pos2::new(
                anchor.x.clamp(screen.left() + 8.0, (screen.right() - popup_w - 8.0).max(8.0)),
                anchor.y.clamp(screen.top() + 8.0, (screen.bottom() - popup_h - 8.0).max(8.0)),
            );

            let mut clicked_item: Option<CompletionItem> = None;
            let area_resp = egui::Area::new(ui.make_persistent_id(("wb_ac_popup", doc_key)))
                .fixed_pos(pos)
                .order(Order::Foreground)
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style())
                        .fill(theme.elevated_bg)
                        .stroke(Stroke::new(1.0, theme.border))
                        .show(ui, |ui| {
                            ui.set_min_width(popup_w);
                            ui.set_max_width(popup_w);
                            egui::ScrollArea::vertical()
                                .id_salt("wb_ac_scroll")
                                .max_height(200.0)
                                .show(ui, |ui| {
                                    for (idx, item) in self.ac_items.iter().enumerate() {
                                        let is_sel = idx == self.ac_selected;
                                        let bg = if is_sel {
                                            theme.selection_accent
                                        } else {
                                            Color32::TRANSPARENT
                                        };
                                        let fg = if is_sel {
                                            Color32::WHITE
                                        } else {
                                            theme.text_primary
                                        };
                                        let detail_col = if is_sel {
                                            Color32::from_rgb(0xE2, 0xEC, 0xF5)
                                        } else {
                                            theme.text_secondary
                                        };
                                        let row = egui::Frame::new()
                                            .fill(bg)
                                            .corner_radius(CornerRadius::same(2))
                                            .inner_margin(egui::Margin::symmetric(6, 2))
                                            .show(ui, |ui| {
                                                ui.set_min_width(popup_w - 16.0);
                                                ui.horizontal(|ui| {
                                                    ui.colored_label(
                                                        if is_sel { Color32::WHITE } else { theme.brand_accent },
                                                        egui::RichText::new(item.kind.badge())
                                                            .monospace()
                                                            .size(11.0),
                                                    );
                                                    ui.colored_label(
                                                        fg,
                                                        egui::RichText::new(&item.label)
                                                            .monospace()
                                                            .strong()
                                                            .size(12.5),
                                                    );
                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(egui::Align::Center),
                                                        |ui| {
                                                            let short_detail = truncate_detail(&item.detail, 26);
                                                            ui.colored_label(
                                                                detail_col,
                                                                egui::RichText::new(short_detail).size(11.0),
                                                            );
                                                        },
                                                    );
                                                });
                                            });
                                        if row.response.interact(egui::Sense::click()).clicked() {
                                            clicked_item = Some(item.clone());
                                        }
                                    }
                                });
                        });
                });

            if let Some(item) = clicked_item
                && let Some(trig) = self.ac_trigger.clone()
            {
                let new_cur = apply_completion(code, &trig, &item);
                changed = true;
                let mut state = egui::TextEdit::load_state(ui.ctx(), editor_id).unwrap_or_default();
                let new_range = CCursorRange::one(CCursor::new(new_cur));
                state.cursor.set_char_range(Some(new_range));
                egui::TextEdit::store_state(ui.ctx(), editor_id, state);
                self.last_cursor_range = Some(new_range);
                self.ac_open = false;
                self.ac_items.clear();
                self.ac_trigger = None;
                ui.ctx().memory_mut(|m| m.request_focus(editor_id));
            } else if !has_focus && !area_resp.response.hovered() && ui.input(|i| i.pointer.any_pressed()) {
                self.ac_open = false;
            }
        }

        changed
    }
}

fn truncate_detail(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

fn char_to_byte(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(s.len())
}

fn slice_char_range(s: &str, range: CCursorRange) -> String {
    let [a, b] = range.sorted_cursors();
    let a_idx: usize = a.index.into();
    let b_idx: usize = b.index.into();
    let start = char_to_byte(s, a_idx);
    let end = char_to_byte(s, b_idx).max(start);
    s[start..end].to_string()
}

fn replace_char_range(s: &mut String, range: CCursorRange, insert: &str) -> usize {
    let [a, b] = range.sorted_cursors();
    let a_idx: usize = a.index.into();
    let b_idx: usize = b.index.into();
    let start_b = char_to_byte(s, a_idx);
    let end_b = char_to_byte(s, b_idx).max(start_b);
    s.replace_range(start_b..end_b, insert);
    a_idx + insert.chars().count()
}

fn line_to_char_offset(s: &str, line_1based: usize) -> usize {
    if line_1based <= 1 {
        return 0;
    }
    let mut cur_line = 1usize;
    let mut char_pos = 0usize;
    for ch in s.chars() {
        if cur_line >= line_1based {
            break;
        }
        char_pos += 1;
        if ch == '\n' {
            cur_line += 1;
        }
    }
    char_pos
}

fn set_system_clipboard(ctx: &egui::Context, text: &str, fallback: &mut String) {
    *fallback = text.to_string();
    ctx.copy_text(text.to_string());
    if let Ok(mut cb) = arboard::Clipboard::new() {
        let _ = cb.set_text(text.to_string());
    }
}

fn get_system_clipboard(fallback: &str) -> Option<String> {
    if let Ok(mut cb) = arboard::Clipboard::new()
        && let Ok(txt) = cb.get_text()
        && !txt.is_empty()
    {
        return Some(txt);
    }
    #[cfg(target_os = "linux")]
    if let Ok(out) = std::process::Command::new("wl-paste")
        .args(["--no-newline"])
        .output()
        && out.status.success()
    {
        let s = String::from_utf8_lossy(&out.stdout).to_string();
        if !s.is_empty() {
            return Some(s);
        }
    }
    if !fallback.is_empty() {
        Some(fallback.to_string())
    } else {
        None
    }
}

fn append_code_snippet(code: &mut String, snippet: &str) -> usize {
    if !code.is_empty() && !code.ends_with('\n') {
        code.push('\n');
    }
    if !code.is_empty() {
        code.push('\n');
    }
    let start_line = code.lines().count() + 1;
    code.push_str(snippet);
    start_line
}

fn next_proc_num(procs: &[(String, usize)], prefix: &str) -> usize {
    let mut n = 1usize;
    while procs
        .iter()
        .any(|(p, _)| p.eq_ignore_ascii_case(&format!("{prefix}{n}")))
    {
        n += 1;
    }
    n
}

fn highlight_vb6(src: &str, is_dark: bool) -> LayoutJob {
    let mut job = LayoutJob::default();
    let font = FontId::monospace(13.5);
    let c_text = if is_dark {
        Color32::from_rgb(0xED, 0xF0, 0xF4)
    } else {
        Color32::from_rgb(0x1E, 0x24, 0x2B)
    };
    let c_kw = if is_dark {
        Color32::from_rgb(0x6E, 0xB5, 0xFF)
    } else {
        Color32::from_rgb(0x15, 0x4E, 0x94)
    };
    let c_str = if is_dark {
        Color32::from_rgb(0xF0, 0xA8, 0x6E)
    } else {
        Color32::from_rgb(0x9E, 0x42, 0x0A)
    };
    let c_cmt = if is_dark {
        Color32::from_rgb(0x74, 0xB8, 0x7A)
    } else {
        Color32::from_rgb(0x1E, 0x7A, 0x45)
    };
    let c_num = if is_dark {
        Color32::from_rgb(0xC9, 0xA0, 0xF5)
    } else {
        Color32::from_rgb(0x6D, 0x35, 0x9C)
    };

    for line in src.split_inclusive('\n') {
        let bytes = line.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            let b = bytes[i];
            if b == b'\'' {
                job.append(&line[i..], 0.0, TextFormat::simple(font.clone(), c_cmt));
                break;
            }
            if b == b'"' {
                let start = i;
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == b'"' {
                        i += 1;
                        if i < bytes.len() && bytes[i] == b'"' {
                            i += 1;
                            continue;
                        }
                        break;
                    }
                    i += 1;
                }
                job.append(&line[start..i], 0.0, TextFormat::simple(font.clone(), c_str));
                continue;
            }
            if b.is_ascii_digit() {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.') {
                    i += 1;
                }
                job.append(&line[start..i], 0.0, TextFormat::simple(font.clone(), c_num));
                continue;
            }
            if b.is_ascii_alphabetic() || b == b'_' {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let word = &line[start..i];
                let col = if is_vb_keyword(word) { c_kw } else { c_text };
                job.append(word, 0.0, TextFormat::simple(font.clone(), col));
                continue;
            }
            let ch = line[i..].chars().next().unwrap();
            let next = i + ch.len_utf8();
            job.append(&line[i..next], 0.0, TextFormat::simple(font.clone(), c_text));
            i = next;
        }
    }
    if src.is_empty() {
        job.append("", 0.0, TextFormat::simple(font, c_text));
    }
    job
}

fn is_vb_keyword(w: &str) -> bool {
    matches!(
        w.to_ascii_lowercase().as_str(),
        "option"
            | "explicit"
            | "base"
            | "compare"
            | "private"
            | "public"
            | "global"
            | "dim"
            | "static"
            | "const"
            | "redim"
            | "preserve"
            | "as"
            | "new"
            | "type"
            | "enum"
            | "sub"
            | "function"
            | "property"
            | "get"
            | "let"
            | "set"
            | "byval"
            | "byref"
            | "optional"
            | "end"
            | "exit"
            | "if"
            | "then"
            | "else"
            | "elseif"
            | "select"
            | "case"
            | "to"
            | "is"
            | "for"
            | "each"
            | "in"
            | "step"
            | "next"
            | "do"
            | "while"
            | "until"
            | "loop"
            | "wend"
            | "with"
            | "goto"
            | "gosub"
            | "return"
            | "on"
            | "error"
            | "resume"
            | "true"
            | "false"
            | "nothing"
            | "null"
            | "empty"
            | "me"
            | "and"
            | "or"
            | "not"
            | "xor"
            | "mod"
            | "like"
            | "boolean"
            | "integer"
            | "long"
            | "single"
            | "double"
            | "string"
            | "variant"
            | "object"
            | "date"
            | "currency"
            | "byte"
    )
}
