use crate::project::{
    IdeProject, ensure_event_handler_for_type, events_for_control, find_withevents_vars,
    list_procs,
};
use egui::{Color32, FontId, TextFormat, Ui, text::LayoutJob};
use wb_ui::{ThemeMode, WolfTheme};

pub struct CodeEditorState {
    pub selected_object: String,
    pub selected_event: String,
    pub scroll_to_line: Option<usize>,
}

impl Default for CodeEditorState {
    fn default() -> Self {
        Self {
            selected_object: "(General)".to_string(),
            selected_event: "(Declarations)".to_string(),
            scroll_to_line: None,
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

        ui.horizontal(|ui| {
            ui.label("Object:");
            egui::ComboBox::from_id_salt("code_obj_combo")
                .selected_text(&self.selected_object)
                .width(180.0)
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
                .width(180.0)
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

        if let Some(entry_mut) = project.forms.get_mut(form_idx)
            && show_highlighted_editor(ui, &mut entry_mut.form.code, theme, self.scroll_to_line.take())
        {
            entry_mut.dirty = true;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn show_module_code(
        &mut self,
        ui: &mut Ui,
        code: &mut String,
        dirty: &mut bool,
        name: &str,
        is_class: bool,
        we_events: &[(String, Vec<(String, String)>)],
        theme: &WolfTheme,
    ) {
        let procs = list_procs(code);
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!(
                "{name} ({})",
                if is_class { "Class Module" } else { "Standard Module" }
            ));
            ui.separator();

            if !procs.is_empty() {
                egui::ComboBox::from_id_salt(("mod_procs", name))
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
                        code,
                        "Class",
                        "Class",
                        "Initialize",
                        false,
                        None,
                    );
                    *dirty = true;
                    self.scroll_to_line = Some(ln);
                }
                if ui.small_button("+ Terminate").clicked() {
                    let ln = ensure_event_handler_for_type(
                        code,
                        "Class",
                        "Class",
                        "Terminate",
                        false,
                        None,
                    );
                    *dirty = true;
                    self.scroll_to_line = Some(ln);
                }
                if ui.small_button("+ Property").clicked() {
                    let ln = append_code_snippet(
                        code,
                        "Private mValue As Variant\n\nPublic Property Get Value() As Variant\n    Value = mValue\nEnd Property\n\nPublic Property Let Value(ByVal vNewValue As Variant)\n    mValue = vNewValue\nEnd Property\n",
                    );
                    *dirty = true;
                    self.scroll_to_line = Some(ln);
                }
                if ui.small_button("+ Event").clicked() {
                    let ln = append_code_snippet(
                        code,
                        "Public Event Changed(ByVal NewValue As Variant, Cancel As Boolean)\n",
                    );
                    *dirty = true;
                    self.scroll_to_line = Some(ln);
                }
                if !we_events.is_empty() {
                    egui::ComboBox::from_id_salt(("cls_we", name))
                        .selected_text("WithEvents...")
                        .show_ui(ui, |ui| {
                            for (vname, evs) in we_events {
                                for (ename, eparams) in evs {
                                    if ui
                                        .selectable_label(false, format!("{vname}_{ename}"))
                                        .clicked()
                                    {
                                        let ln = ensure_event_handler_for_type(
                                            code,
                                            vname,
                                            "",
                                            ename,
                                            false,
                                            Some(eparams),
                                        );
                                        *dirty = true;
                                        self.scroll_to_line = Some(ln);
                                    }
                                }
                            }
                        });
                }
            } else {
                if ui.small_button("+ Sub").clicked() {
                    let n = next_proc_num(&procs, "HelperSub");
                    let ln =
                        append_code_snippet(code, &format!("Public Sub HelperSub{n}()\n    \nEnd Sub\n"));
                    *dirty = true;
                    self.scroll_to_line = Some(ln + 1);
                }
                if ui.small_button("+ Function").clicked() {
                    let n = next_proc_num(&procs, "HelperFunc");
                    let ln = append_code_snippet(
                        code,
                        &format!(
                            "Public Function HelperFunc{n}(ByVal x As Long) As Long\n    HelperFunc{n} = x\nEnd Function\n"
                        ),
                    );
                    *dirty = true;
                    self.scroll_to_line = Some(ln + 1);
                }
                if !procs.iter().any(|(p, _)| p.eq_ignore_ascii_case("Main"))
                    && ui.small_button("+ Sub Main").clicked()
                {
                    let ln = append_code_snippet(code, "Public Sub Main()\n    \nEnd Sub\n");
                    *dirty = true;
                    self.scroll_to_line = Some(ln + 1);
                }
            }
        });
        ui.separator();
        if show_highlighted_editor(ui, code, theme, self.scroll_to_line.take()) {
            *dirty = true;
        }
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

fn show_highlighted_editor(
    ui: &mut Ui,
    code: &mut String,
    theme: &WolfTheme,
    _scroll_to_line: Option<usize>,
) -> bool {
    let mut changed = false;
    let line_count = code.lines().count().max(1);
    let is_dark = theme.mode == ThemeMode::ForgeDark;
    let line_num_col = theme.text_secondary;

    egui::ScrollArea::vertical()
        .id_salt("code_editor_scroll")
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                // Line number gutter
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

                let resp = ui.add_sized(
                    ui.available_size(),
                    egui::TextEdit::multiline(code)
                        .font(FontId::monospace(13.5))
                        .code_editor()
                        .desired_width(f32::INFINITY)
                        .layouter(&mut layouter),
                );
                if resp.changed() {
                    changed = true;
                }
            });
        });

    changed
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

    for (line_idx, line) in src.split_inclusive('\n').enumerate() {
        let _ = line_idx;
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
            // Non-ASCII or punctuation: advance one UTF-8 char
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
