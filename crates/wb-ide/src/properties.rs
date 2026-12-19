use crate::designer::DesignerSelection;
use crate::project::{
    ActiveItem, IdeProject, ensure_event_handler_for_type, events_for_control, find_withevents_vars,
    list_procs,
};
use egui::{Color32, CornerRadius, Stroke, Ui};
use std::collections::BTreeMap;
use wb_syntax::PropValue;
use wb_ui::{WolfTheme, ole_color_to_color32};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PropSortMode {
    #[default]
    Alphabetical,
    Categorized,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InspectorTab {
    #[default]
    Properties,
    Events,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PropCategory {
    Appearance,
    Font,
    Position,
    Behavior,
    Data,
    Misc,
}

impl PropCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::Appearance => "Appearance",
            Self::Font => "Font",
            Self::Position => "Position",
            Self::Behavior => "Behavior",
            Self::Data => "Data",
            Self::Misc => "Misc",
        }
    }

    const ALL: [Self; 6] = [
        Self::Appearance,
        Self::Font,
        Self::Position,
        Self::Behavior,
        Self::Data,
        Self::Misc,
    ];
}

#[derive(Debug, Clone, Copy)]
enum PropKind {
    Text,
    Bool { default: bool },
    Int { default: i64, speed: f64 },
    OptionalInt,
    Color { default_ole: u32 },
    Enum {
        default: i64,
        options: &'static [(i64, &'static str)],
    },
    StrEnum {
        default: &'static str,
        options: &'static [&'static str],
    },
    FontName,
    FontSize,
    FontBold,
    FontSubBool {
        sub_key: &'static str,
    },
}

#[derive(Debug, Clone, Copy)]
pub struct PropSpec {
    pub key: &'static str,
    pub category: PropCategory,
    kind: PropKind,
    pub description: &'static str,
}

#[derive(Default)]
pub struct PropertiesPanelState {
    pub sort_mode: PropSortMode,
    pub tab: InspectorTab,
    pub filter_text: String,
    pub selected_prop: Option<String>,
}

impl PropertiesPanelState {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        project: &mut IdeProject,
        selection: &DesignerSelection,
        theme: &WolfTheme,
    ) -> Option<usize> {
        let mut jump_line: Option<usize> = None;

        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.tab, InspectorTab::Properties, "Properties");
            ui.selectable_value(&mut self.tab, InspectorTab::Events, "Events");
        });

        match project.active.clone() {
            Some(ActiveItem::Form(form_idx)) => {
                if self.tab == InspectorTab::Properties {
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.sort_mode, PropSortMode::Alphabetical, "A-Z");
                        ui.selectable_value(&mut self.sort_mode, PropSortMode::Categorized, "Categorized");
                    });
                    ui.horizontal(|ui| {
                        ui.label("Filter:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.filter_text)
                                .hint_text("Search properties...")
                                .desired_width(ui.available_width() - 28.0),
                        );
                        if !self.filter_text.is_empty() && ui.small_button("x").clicked() {
                            self.filter_text.clear();
                        }
                    });
                }
                ui.separator();

                let entry = project.forms.get(form_idx)?;

                if self.tab == InspectorTab::Events {
                    let (obj_name, obj_type, is_arr) = match selection {
                        DesignerSelection::Form => (entry.form.name.clone(), "VB.Form".to_string(), false),
                        DesignerSelection::Control(cidx) => {
                            let Some(ctrl) = entry.form.controls.get(*cidx) else {
                                ui.label("No control selected.");
                                return None;
                            };
                            (
                                ctrl.name.clone(),
                                ctrl.control_type.clone(),
                                ctrl.get_prop("Index").is_some(),
                            )
                        }
                    };
                    let target_prefix = if obj_type.eq_ignore_ascii_case("VB.Form") {
                        "Form".to_string()
                    } else {
                        obj_name.clone()
                    };
                    ui.strong(format!("{obj_name} Events"));
                    ui.separator();
                    let evs = events_for_control(&obj_type);
                    let code_snap = entry.form.code.clone();
                    egui::ScrollArea::vertical().id_salt("insp_ev_scroll").show(ui, |ui| {
                        for ev_name in evs {
                            let sig_sub = format!("{target_prefix}_{ev_name}(").to_ascii_lowercase();
                            let defined = code_snap.to_ascii_lowercase().contains(&sig_sub);
                            let label = if defined {
                                format!("✓ {ev_name}")
                            } else {
                                format!("   {ev_name}")
                            };
                            if ui.selectable_label(defined, label).clicked()
                                && let Some(fentry) = project.forms.get_mut(form_idx)
                            {
                                let ln = ensure_event_handler_for_type(
                                    &mut fentry.form.code,
                                    &target_prefix,
                                    &obj_type,
                                    ev_name,
                                    is_arr,
                                    None,
                                );
                                fentry.dirty = true;
                                jump_line = Some(ln);
                            }
                        }

                        // WithEvents sources declared in this form
                        let we_vars = find_withevents_vars(&code_snap);
                        if !we_vars.is_empty() {
                            ui.add_space(6.0);
                            ui.separator();
                            ui.strong("WithEvents Variables");
                            for (vname, vty) in we_vars {
                                let cevs = project.class_events_for(&vty);
                                for (cname, cparams) in cevs {
                                    let sig_sub = format!("{vname}_{cname}(").to_ascii_lowercase();
                                    let defined = code_snap.to_ascii_lowercase().contains(&sig_sub);
                                    if ui
                                        .selectable_label(defined, format!("{vname}.{cname}"))
                                        .clicked()
                                        && let Some(fentry) = project.forms.get_mut(form_idx)
                                    {
                                        let ln = ensure_event_handler_for_type(
                                            &mut fentry.form.code,
                                            &vname,
                                            "",
                                            &cname,
                                            false,
                                            Some(&cparams),
                                        );
                                        fentry.dirty = true;
                                        jump_line = Some(ln);
                                    }
                                }
                            }
                        }
                    });
                    return jump_line;
                }

                let entry = project.forms.get_mut(form_idx)?;
                match selection {
                    DesignerSelection::Form => {
                        ui.strong(format!("{} (Form)", entry.form.name));
                        ui.separator();
                        let mut name_buf = entry.form.name.clone();
                        egui::Grid::new("prop_grid_form")
                            .num_columns(2)
                            .striped(true)
                            .show(ui, |ui| {
                                if ui.selectable_label(
                                    self.selected_prop.as_deref() == Some("(Name)"),
                                    "(Name)",
                                ).clicked() {
                                    self.selected_prop = Some("(Name)".to_string());
                                }
                                let r = ui.text_edit_singleline(&mut name_buf);
                                if r.has_focus() || r.clicked() {
                                    self.selected_prop = Some("(Name)".to_string());
                                }
                                if r.changed() && !name_buf.is_empty() {
                                    entry.form.name = name_buf;
                                    entry.dirty = true;
                                }
                                ui.end_row();
                            });
                        let specs = specs_for_type("VB.Form");
                        if self.edit_specs_panel(
                            ui,
                            "prop_grid_form_vals",
                            &mut entry.form.properties,
                            &specs,
                            theme,
                        ) {
                            entry.dirty = true;
                        }
                        self.show_description_footer(ui, &specs, theme);
                    }
                    DesignerSelection::Control(cidx) => {
                        let ds_names: Vec<String> = entry
                            .form
                            .controls
                            .iter()
                            .filter(|c| {
                                matches!(
                                    c.control_type.to_ascii_lowercase().as_str(),
                                    "vb.data" | "data" | "msadodclib.adodc" | "adodc"
                                )
                            })
                            .map(|c| c.name.clone())
                            .collect();
                        let Some(ctrl) = entry.form.controls.get_mut(*cidx) else {
                            ui.label("No control selected.");
                            return None;
                        };
                        ui.strong(format!("{} ({})", ctrl.name, ctrl.control_type));
                        ui.separator();
                        let mut name_buf = ctrl.name.clone();
                        egui::Grid::new("prop_grid_ctrl_head")
                            .num_columns(2)
                            .striped(true)
                            .show(ui, |ui| {
                                if ui.selectable_label(
                                    self.selected_prop.as_deref() == Some("(Name)"),
                                    "(Name)",
                                ).clicked() {
                                    self.selected_prop = Some("(Name)".to_string());
                                }
                                let r = ui.text_edit_singleline(&mut name_buf);
                                if r.has_focus() || r.clicked() {
                                    self.selected_prop = Some("(Name)".to_string());
                                }
                                if r.changed() && !name_buf.is_empty() {
                                    ctrl.name = name_buf;
                                    entry.dirty = true;
                                }
                                ui.end_row();
                            });

                        let specs = specs_for_type(&ctrl.control_type);
                        if specs.iter().any(|s| s.key == "DataSource") && !ds_names.is_empty() {
                            let cur_ds = ctrl
                                .properties
                                .get("DataSource")
                                .map(|v| match v {
                                    PropValue::String(s) => s.clone(),
                                    _ => String::new(),
                                })
                                .unwrap_or_default();
                            ui.horizontal(|ui| {
                                ui.label("Bind DataSource:");
                                egui::ComboBox::from_id_salt("prop_bind_ds_pick")
                                    .selected_text(if cur_ds.is_empty() { "(None)" } else { &cur_ds })
                                    .show_ui(ui, |ui| {
                                        if ui.selectable_label(cur_ds.is_empty(), "(None)").clicked() {
                                            ctrl.properties.insert(
                                                "DataSource".to_string(),
                                                PropValue::String(String::new()),
                                            );
                                            entry.dirty = true;
                                        }
                                        for dsn in &ds_names {
                                            if ui.selectable_label(cur_ds.eq_ignore_ascii_case(dsn), dsn).clicked() {
                                                ctrl.properties.insert(
                                                    "DataSource".to_string(),
                                                    PropValue::String(dsn.clone()),
                                                );
                                                entry.dirty = true;
                                            }
                                        }
                                    });
                            });
                        }

                        if self.edit_specs_panel(
                            ui,
                            "prop_grid_ctrl_vals",
                            &mut ctrl.properties,
                            &specs,
                            theme,
                        ) {
                            entry.dirty = true;
                        }
                        self.show_description_footer(ui, &specs, theme);
                    }
                }
            }
            Some(ActiveItem::Module(midx)) => {
                ui.separator();
                let entry = project.modules.get_mut(midx)?;
                ui.strong(format!("{} (Module)", entry.module.name));
                ui.separator();
                let mut name_buf = entry.module.name.clone();
                egui::Grid::new("prop_grid_mod")
                    .num_columns(2)
                    .striped(true)
                    .show(ui, |ui| {
                        ui.label("(Name)");
                        if ui.text_edit_singleline(&mut name_buf).changed() && !name_buf.is_empty() {
                            entry.module.name = name_buf;
                            entry.dirty = true;
                        }
                        ui.end_row();
                    });
                ui.add_space(6.0);
                ui.strong("Procedures");
                for (pname, ln) in list_procs(&entry.module.code) {
                    if ui.selectable_label(false, pname).clicked() {
                        jump_line = Some(ln);
                    }
                }
            }
            Some(ActiveItem::Class(cidx)) => {
                ui.separator();
                let entry = project.classes.get_mut(cidx)?;
                ui.strong(format!("{} (Class)", entry.module.name));
                ui.separator();
                if self.tab == InspectorTab::Properties {
                    let mut name_buf = entry.module.name.clone();
                    egui::Grid::new("prop_grid_cls")
                        .num_columns(2)
                        .striped(true)
                        .show(ui, |ui| {
                            ui.label("(Name)");
                            if ui.text_edit_singleline(&mut name_buf).changed() && !name_buf.is_empty() {
                                entry.module.name = name_buf;
                                entry.dirty = true;
                            }
                            ui.end_row();
                        });
                    ui.add_space(6.0);
                    ui.strong("Members");
                    for (pname, ln) in list_procs(&entry.module.code) {
                        if ui.selectable_label(false, pname).clicked() {
                            jump_line = Some(ln);
                        }
                    }
                } else {
                    ui.strong("Class Events");
                    for ev in ["Initialize", "Terminate"] {
                        let sub = format!("Class_{ev}");
                        let defined = entry
                            .module
                            .code
                            .to_ascii_lowercase()
                            .contains(&format!("{}(", sub.to_ascii_lowercase()));
                        if ui.selectable_label(defined, sub).clicked() {
                            let ln = ensure_event_handler_for_type(
                                &mut entry.module.code,
                                "Class",
                                "Class",
                                ev,
                                false,
                                None,
                            );
                            entry.dirty = true;
                            jump_line = Some(ln);
                        }
                    }
                    let cls_name = entry.module.name.clone();
                    let cevs = project.class_events_for(&cls_name);
                    if !cevs.is_empty() {
                        ui.add_space(6.0);
                        ui.strong("Declared Events");
                        for (cname, cparams) in cevs {
                            ui.label(format!("Event {cname}({cparams})"));
                        }
                    }
                }
            }
            None => {
                ui.separator();
                ui.label("No active item.");
            }
        }
        jump_line
    }

    fn edit_specs_panel(
        &mut self,
        ui: &mut Ui,
        grid_id: &str,
        props: &mut BTreeMap<String, PropValue>,
        specs: &[PropSpec],
        theme: &WolfTheme,
    ) -> bool {
        let mut dirty = false;
        let filter_low = self.filter_text.trim().to_ascii_lowercase();
        let filtered: Vec<&PropSpec> = specs
            .iter()
            .filter(|s| {
                filter_low.is_empty() || s.key.to_ascii_lowercase().contains(&filter_low)
            })
            .collect();

        let scroll_max_h = (ui.available_height() - 68.0).max(120.0);
        egui::ScrollArea::vertical()
            .id_salt("prop_scroll")
            .max_height(scroll_max_h)
            .show(ui, |ui| match self.sort_mode {
                PropSortMode::Alphabetical => {
                    let mut alpha = filtered.clone();
                    alpha.sort_by_key(|s| s.key);
                    egui::Grid::new(grid_id)
                        .num_columns(2)
                        .striped(true)
                        .show(ui, |ui| {
                            for spec in alpha {
                                if self.render_prop_row(ui, grid_id, props, spec, theme) {
                                    dirty = true;
                                }
                            }
                        });
                }
                PropSortMode::Categorized => {
                    for cat in PropCategory::ALL {
                        let cat_items: Vec<&PropSpec> = filtered
                            .iter()
                            .copied()
                            .filter(|s| s.category == cat)
                            .collect();
                        if cat_items.is_empty() {
                            continue;
                        }
                        egui::CollapsingHeader::new(cat.label())
                            .id_salt((grid_id, cat.label()))
                            .default_open(true)
                            .show(ui, |ui| {
                                egui::Grid::new((grid_id, cat.label(), "grid"))
                                    .num_columns(2)
                                    .striped(true)
                                    .show(ui, |ui| {
                                        for spec in cat_items {
                                            if self.render_prop_row(ui, grid_id, props, spec, theme)
                                            {
                                                dirty = true;
                                            }
                                        }
                                    });
                            });
                    }
                }
            });

        dirty
    }

    fn render_prop_row(
        &mut self,
        ui: &mut Ui,
        grid_id: &str,
        props: &mut BTreeMap<String, PropValue>,
        spec: &PropSpec,
        theme: &WolfTheme,
    ) -> bool {
        let mut dirty = false;
        let is_sel = self.selected_prop.as_deref() == Some(spec.key);
        let lbl_resp = ui.selectable_label(is_sel, spec.key);
        if lbl_resp.clicked() || lbl_resp.hovered() {
            self.selected_prop = Some(spec.key.to_string());
        }

        match spec.kind {
            PropKind::Bool { default } => {
                let mut b = props
                    .get(spec.key)
                    .and_then(PropValue::as_bool)
                    .unwrap_or(default);
                let resp = ui.checkbox(&mut b, "");
                if resp.clicked() || resp.has_focus() {
                    self.selected_prop = Some(spec.key.to_string());
                }
                if resp.changed() {
                    props.insert(spec.key.to_string(), PropValue::Bool(b));
                    dirty = true;
                }
            }
            PropKind::Int { default, speed } => {
                let mut n = props
                    .get(spec.key)
                    .and_then(PropValue::as_i64)
                    .unwrap_or(default);
                let resp = ui.add(egui::DragValue::new(&mut n).speed(speed));
                if resp.clicked() || resp.has_focus() {
                    self.selected_prop = Some(spec.key.to_string());
                }
                if resp.changed() {
                    props.insert(spec.key.to_string(), PropValue::Int(n));
                    dirty = true;
                }
            }
            PropKind::OptionalInt => {
                let mut buf = props
                    .get(spec.key)
                    .and_then(PropValue::as_i64)
                    .map(|n| n.to_string())
                    .unwrap_or_default();
                let resp = ui.text_edit_singleline(&mut buf);
                if resp.clicked() || resp.has_focus() {
                    self.selected_prop = Some(spec.key.to_string());
                }
                if resp.changed() {
                    if buf.trim().is_empty() {
                        props.remove(spec.key);
                        dirty = true;
                    } else if let Ok(n) = buf.trim().parse::<i64>() {
                        props.insert(spec.key.to_string(), PropValue::Int(n));
                        dirty = true;
                    }
                }
            }
            PropKind::Color { default_ole } => {
                let c = props
                    .get(spec.key)
                    .and_then(PropValue::as_color)
                    .unwrap_or(default_ole);
                let mut srgba = ole_color_to_color32(c, theme);
                let mut hex = format!("&H{c:08X}&");
                ui.horizontal(|ui| {
                    if ui.color_edit_button_srgba(&mut srgba).changed() {
                        let encoded = srgba_to_ole_color(srgba);
                        props.insert(spec.key.to_string(), PropValue::HexColor(encoded));
                        self.selected_prop = Some(spec.key.to_string());
                        dirty = true;
                    }
                    ui.menu_button("Sys", |ui| {
                        for &(ole, label) in VB_SYSTEM_COLORS {
                            if ui.button(label).clicked() {
                                props.insert(spec.key.to_string(), PropValue::HexColor(ole));
                                self.selected_prop = Some(spec.key.to_string());
                                dirty = true;
                                ui.close();
                            }
                        }
                    });
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut hex).desired_width(86.0),
                    );
                    if r.has_focus() || r.clicked() {
                        self.selected_prop = Some(spec.key.to_string());
                    }
                    if r.changed() {
                        let trimmed = hex
                            .trim()
                            .trim_start_matches("&H")
                            .trim_start_matches("&h")
                            .trim_end_matches('&');
                        if let Ok(parsed) = u32::from_str_radix(trimmed, 16) {
                            props.insert(spec.key.to_string(), PropValue::HexColor(parsed));
                            dirty = true;
                        }
                    }
                });
            }
            PropKind::Enum { default, options } => {
                let cur = props
                    .get(spec.key)
                    .and_then(PropValue::as_i64)
                    .unwrap_or(default);
                let cur_label = options
                    .iter()
                    .find(|(v, _)| *v == cur)
                    .map(|(v, lbl)| format!("{v} - {lbl}"))
                    .unwrap_or_else(|| cur.to_string());
                egui::ComboBox::from_id_salt((grid_id, spec.key))
                    .selected_text(cur_label)
                    .width(145.0)
                    .show_ui(ui, |ui| {
                        for &(val, label) in options {
                            if ui
                                .selectable_label(cur == val, format!("{val} - {label}"))
                                .clicked()
                            {
                                props.insert(spec.key.to_string(), PropValue::Int(val));
                                self.selected_prop = Some(spec.key.to_string());
                                dirty = true;
                            }
                        }
                    });
            }
            PropKind::StrEnum { default, options } => {
                let cur = props
                    .get(spec.key)
                    .and_then(PropValue::as_str)
                    .unwrap_or(default)
                    .to_string();
                let shown = if cur.is_empty() { "(None)" } else { &cur };
                egui::ComboBox::from_id_salt((grid_id, spec.key))
                    .selected_text(shown)
                    .width(145.0)
                    .show_ui(ui, |ui| {
                        for &opt in options {
                            if ui
                                .selectable_label(cur.eq_ignore_ascii_case(opt), opt)
                                .clicked()
                            {
                                props.insert(
                                    spec.key.to_string(),
                                    PropValue::String(opt.to_string()),
                                );
                                self.selected_prop = Some(spec.key.to_string());
                                dirty = true;
                            }
                        }
                    });
            }
            PropKind::FontName => {
                let mut cur = get_font_prop_str(props, "Name", "Sans");
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt((grid_id, "font_name_pick"))
                        .selected_text(&cur)
                        .width(120.0)
                        .show_ui(ui, |ui| {
                            for fname in [
                                "Sans",
                                "MS Sans Serif",
                                "Segoe UI",
                                "Arial",
                                "Tahoma",
                                "Verdana",
                                "Courier New",
                                "Consolas",
                                "Monospace",
                            ] {
                                if ui
                                    .selectable_label(cur.eq_ignore_ascii_case(fname), fname)
                                    .clicked()
                                {
                                    set_font_prop(
                                        props,
                                        "Name",
                                        PropValue::String(fname.to_string()),
                                    );
                                    cur = fname.to_string();
                                    self.selected_prop = Some(spec.key.to_string());
                                    dirty = true;
                                }
                            }
                        });
                });
            }
            PropKind::FontSize => {
                let mut sz = get_font_prop_f64(props, "Size", 9.0);
                let resp = ui.add(
                    egui::DragValue::new(&mut sz)
                        .speed(0.5)
                        .range(6.0..=72.0),
                );
                if resp.clicked() || resp.has_focus() {
                    self.selected_prop = Some(spec.key.to_string());
                }
                if resp.changed() {
                    set_font_prop(props, "Size", PropValue::Float(sz));
                    dirty = true;
                }
            }
            PropKind::FontBold => {
                let mut bold = get_font_prop_i64(props, "Weight", 400) >= 700;
                let resp = ui.checkbox(&mut bold, "");
                if resp.clicked() || resp.has_focus() {
                    self.selected_prop = Some(spec.key.to_string());
                }
                if resp.changed() {
                    set_font_prop(
                        props,
                        "Weight",
                        PropValue::Int(if bold { 700 } else { 400 }),
                    );
                    dirty = true;
                }
            }
            PropKind::FontSubBool { sub_key } => {
                let mut b = get_font_prop_bool(props, sub_key, false);
                let resp = ui.checkbox(&mut b, "");
                if resp.clicked() || resp.has_focus() {
                    self.selected_prop = Some(spec.key.to_string());
                }
                if resp.changed() {
                    set_font_prop(props, sub_key, PropValue::Bool(b));
                    dirty = true;
                }
            }
            PropKind::Text => {
                let mut s = props
                    .get(spec.key)
                    .and_then(PropValue::as_str)
                    .unwrap_or("")
                    .to_string();
                let resp = ui.text_edit_singleline(&mut s);
                if resp.clicked() || resp.has_focus() {
                    self.selected_prop = Some(spec.key.to_string());
                }
                if resp.changed() {
                    props.insert(spec.key.to_string(), PropValue::String(s));
                    dirty = true;
                }
            }
        }
        ui.end_row();
        dirty
    }

    fn show_description_footer(&self, ui: &mut Ui, specs: &[PropSpec], theme: &WolfTheme) {
        ui.separator();
        let (title, desc) = match self.selected_prop.as_deref() {
            Some("(Name)") => (
                "(Name)",
                "Identifier used in code to reference this object or event handlers.",
            ),
            Some(sel) => specs
                .iter()
                .find(|s| s.key == sel)
                .map(|s| (s.key, s.description))
                .unwrap_or((sel, "Property of the selected object.")),
            None => (
                "Properties",
                "Select any property to edit its value or read its VB6 description.",
            ),
        };
        egui::Frame::new()
            .fill(theme.recessed_bg)
            .stroke(Stroke::new(1.0, theme.border))
            .corner_radius(CornerRadius::same(3))
            .inner_margin(6.0)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.strong(title);
                ui.colored_label(theme.text_secondary, desc);
            });
    }
}

pub fn srgba_to_ole_color(c: Color32) -> u32 {
    (c.r() as u32) | ((c.g() as u32) << 8) | ((c.b() as u32) << 16)
}

fn ensure_font_map(props: &mut BTreeMap<String, PropValue>) -> &mut BTreeMap<String, PropValue> {
    if !matches!(props.get("Font"), Some(PropValue::SubProps(_))) {
        let mut sub = BTreeMap::new();
        sub.insert("Name".to_string(), PropValue::String("Sans".to_string()));
        sub.insert("Size".to_string(), PropValue::Float(9.0));
        sub.insert("Weight".to_string(), PropValue::Int(400));
        sub.insert("Underline".to_string(), PropValue::Int(0));
        sub.insert("Italic".to_string(), PropValue::Int(0));
        sub.insert("Strikethrough".to_string(), PropValue::Int(0));
        props.insert("Font".to_string(), PropValue::SubProps(sub));
    }
    match props.get_mut("Font") {
        Some(PropValue::SubProps(m)) => m,
        _ => unreachable!(),
    }
}

pub fn set_font_prop(props: &mut BTreeMap<String, PropValue>, sub_key: &str, val: PropValue) {
    ensure_font_map(props).insert(sub_key.to_string(), val);
}

pub fn get_font_prop_str(
    props: &BTreeMap<String, PropValue>,
    sub_key: &str,
    default: &str,
) -> String {
    if let Some(PropValue::SubProps(m)) = props.get("Font")
        && let Some(s) = m.get(sub_key).and_then(PropValue::as_str)
    {
        return s.to_string();
    }
    default.to_string()
}

pub fn get_font_prop_f64(props: &BTreeMap<String, PropValue>, sub_key: &str, default: f64) -> f64 {
    if let Some(PropValue::SubProps(m)) = props.get("Font")
        && let Some(v) = m.get(sub_key)
    {
        return match v {
            PropValue::Float(f) => *f,
            PropValue::Int(n) => *n as f64,
            _ => default,
        };
    }
    default
}

pub fn get_font_prop_i64(props: &BTreeMap<String, PropValue>, sub_key: &str, default: i64) -> i64 {
    if let Some(PropValue::SubProps(m)) = props.get("Font")
        && let Some(v) = m.get(sub_key).and_then(PropValue::as_i64)
    {
        return v;
    }
    default
}

pub fn get_font_prop_bool(
    props: &BTreeMap<String, PropValue>,
    sub_key: &str,
    default: bool,
) -> bool {
    if let Some(PropValue::SubProps(m)) = props.get("Font")
        && let Some(v) = m.get(sub_key).and_then(PropValue::as_bool)
    {
        return v;
    }
    default
}

const VB_SYSTEM_COLORS: &[(u32, &str)] = &[
    (0x8000_000F, "ButtonFace (&H8000000F&)"),
    (0x8000_0005, "WindowBackground (&H80000005&)"),
    (0x8000_0008, "WindowText (&H80000008&)"),
    (0x8000_0012, "ButtonText (&H80000012&)"),
    (0x8000_000D, "Highlight (&H8000000D&)"),
    (0x8000_0002, "ActiveTitleBar (&H80000002&)"),
    (0x0000_0000, "Black (&H00000000&)"),
    (0x00FF_FFFF, "White (&H00FFFFFF&)"),
];

const FORM_BORDER_STYLES: &[(i64, &str)] = &[
    (0, "None"),
    (1, "Fixed Single"),
    (2, "Sizable"),
    (3, "Fixed Dialog"),
    (4, "Fixed ToolWindow"),
    (5, "Sizable ToolWindow"),
];

const SIMPLE_BORDER_STYLES: &[(i64, &str)] = &[(0, "None"), (1, "Fixed Single")];
const APPEARANCE_OPTS: &[(i64, &str)] = &[(0, "Flat"), (1, "3D")];
const ALIGNMENT_OPTS: &[(i64, &str)] = &[(0, "Left Justify"), (1, "Right Justify"), (2, "Center")];
const STARTUP_POS_OPTS: &[(i64, &str)] = &[
    (0, "Manual"),
    (1, "CenterOwner"),
    (2, "CenterScreen"),
    (3, "WindowsDefault"),
];
const WINDOW_STATE_OPTS: &[(i64, &str)] = &[(0, "Normal"), (1, "Minimized"), (2, "Maximized")];
const SCALE_MODE_OPTS: &[(i64, &str)] = &[
    (0, "User"),
    (1, "Twip"),
    (2, "Point"),
    (3, "Pixel"),
    (4, "Character"),
    (5, "Inch"),
    (6, "Millimeter"),
    (7, "Centimeter"),
];
const SCROLLBARS_OPTS: &[(i64, &str)] = &[
    (0, "None"),
    (1, "Horizontal"),
    (2, "Vertical"),
    (3, "Both"),
];
const BACKSTYLE_OPTS: &[(i64, &str)] = &[(0, "Transparent"), (1, "Opaque")];
const SHAPE_OPTS: &[(i64, &str)] = &[
    (0, "Rectangle"),
    (1, "Square"),
    (2, "Oval"),
    (3, "Circle"),
    (4, "Rounded Rectangle"),
    (5, "Rounded Square"),
];
const FILLSTYLE_OPTS: &[(i64, &str)] = &[(0, "Solid"), (1, "Transparent")];
const BTN_STYLE_OPTS: &[(i64, &str)] = &[(0, "Standard"), (1, "Graphical")];
const COMBO_STYLE_OPTS: &[(i64, &str)] = &[
    (0, "Dropdown Combo"),
    (1, "Simple Combo"),
    (2, "Dropdown List"),
];
const CHECK_VAL_OPTS: &[(i64, &str)] = &[(0, "Unchecked"), (1, "Checked"), (2, "Grayed")];
const MULTISELECT_OPTS: &[(i64, &str)] = &[(0, "None"), (1, "Simple"), (2, "Extended")];
const ALIGN_EDGE_OPTS: &[(i64, &str)] = &[
    (0, "None"),
    (1, "Top"),
    (2, "Bottom"),
    (3, "Left"),
    (4, "Right"),
];
const MOUSE_POINTER_OPTS: &[(i64, &str)] = &[
    (0, "Default"),
    (1, "Arrow"),
    (2, "Crosshair"),
    (3, "I-Beam"),
    (11, "Hourglass"),
    (99, "Custom"),
];
const VIEW_OPTS: &[(i64, &str)] = &[
    (0, "Icon"),
    (1, "SmallIcon"),
    (2, "List"),
    (3, "Report"),
];
const ORIENTATION_OPTS: &[(i64, &str)] = &[(0, "Horizontal"), (1, "Vertical")];
const SCROLLING_OPTS: &[(i64, &str)] = &[(0, "Standard"), (1, "Smooth")];
const TICKSTYLE_OPTS: &[(i64, &str)] = &[
    (0, "Bottom/Right"),
    (1, "Top/Left"),
    (2, "Both"),
    (3, "None"),
];
const PLACEMENT_OPTS: &[(i64, &str)] = &[(0, "Top"), (1, "Bottom"), (2, "Left"), (3, "Right")];
const LINESTYLE_OPTS: &[(i64, &str)] = &[(0, "TreeLines"), (1, "RootLines")];
const LABELEDIT_OPTS: &[(i64, &str)] = &[(0, "Automatic"), (1, "Manual")];
const STATUS_STYLE_OPTS: &[(i64, &str)] = &[(0, "Normal (Panels)"), (1, "Simple")];
const RESIZING_OPTS: &[(i64, &str)] = &[(0, "None"), (1, "Columns"), (2, "Rows"), (3, "Both")];
const SEL_MODE_OPTS: &[(i64, &str)] = &[(0, "Free"), (1, "By Row"), (2, "By Column")];
const BOF_ACTION_OPTS: &[(i64, &str)] = &[(0, "MoveFirst"), (1, "BOF")];
const EOF_ACTION_OPTS: &[(i64, &str)] = &[(0, "MoveLast"), (1, "EOF"), (2, "AddNew")];
const INET_PROTOCOL_OPTS: &[(i64, &str)] = &[(1, "Default"), (2, "FTP"), (4, "HTTP"), (5, "HTTPS")];
const INET_ACCESS_OPTS: &[(i64, &str)] = &[(0, "UseDefault"), (1, "Direct"), (2, "NamedProxy")];
const WINSOCK_PROTOCOL_OPTS: &[(i64, &str)] = &[(0, "TCP"), (1, "UDP")];
const HTTP_METHODS: &[&str] = &["GET", "POST", "PUT", "DELETE", "PATCH"];

const SPEC_CAPTION: PropSpec = PropSpec { key: "Caption", category: PropCategory::Appearance, kind: PropKind::Text, description: "Text displayed on the object's title bar or label." };
const SPEC_TEXT: PropSpec = PropSpec { key: "Text", category: PropCategory::Appearance, kind: PropKind::Text, description: "Text contained in the edit or selection area." };
const SPEC_VALUE_INT: PropSpec = PropSpec { key: "Value", category: PropCategory::Behavior, kind: PropKind::Int { default: 0, speed: 1.0 }, description: "Current numeric state or position value." };
const SPEC_CHECK_VAL: PropSpec = PropSpec { key: "Value", category: PropCategory::Behavior, kind: PropKind::Enum { default: 0, options: CHECK_VAL_OPTS }, description: "Check state: 0 Unchecked, 1 Checked, 2 Grayed." };
const SPEC_OPT_VAL: PropSpec = PropSpec { key: "Value", category: PropCategory::Behavior, kind: PropKind::Bool { default: false }, description: "Indicates whether this OptionButton is currently selected." };

const SPEC_LEFT: PropSpec = PropSpec { key: "Left", category: PropCategory::Position, kind: PropKind::Int { default: 0, speed: 15.0 }, description: "Horizontal offset from the left edge of the container (twips)." };
const SPEC_TOP: PropSpec = PropSpec { key: "Top", category: PropCategory::Position, kind: PropKind::Int { default: 0, speed: 15.0 }, description: "Vertical offset from the top edge of the container (twips)." };
const SPEC_WIDTH: PropSpec = PropSpec { key: "Width", category: PropCategory::Position, kind: PropKind::Int { default: 1215, speed: 15.0 }, description: "Width of the control in twips (15 twips = 1 pixel)." };
const SPEC_HEIGHT: PropSpec = PropSpec { key: "Height", category: PropCategory::Position, kind: PropKind::Int { default: 375, speed: 15.0 }, description: "Height of the control in twips (15 twips = 1 pixel)." };
const SPEC_CLIENT_W: PropSpec = PropSpec { key: "ClientWidth", category: PropCategory::Position, kind: PropKind::Int { default: 7200, speed: 15.0 }, description: "Internal client area width of the form in twips." };
const SPEC_CLIENT_H: PropSpec = PropSpec { key: "ClientHeight", category: PropCategory::Position, kind: PropKind::Int { default: 4800, speed: 15.0 }, description: "Internal client area height of the form in twips." };

const SPEC_BACKCOLOR: PropSpec = PropSpec { key: "BackColor", category: PropCategory::Appearance, kind: PropKind::Color { default_ole: 0x8000_000F }, description: "Background OLE color (&H00BBGGRR& or system &H800000xx&)." };
const SPEC_BACKCOLOR_WIN: PropSpec = PropSpec { key: "BackColor", category: PropCategory::Appearance, kind: PropKind::Color { default_ole: 0x8000_0005 }, description: "Background OLE color (&H00BBGGRR& or system &H800000xx&)." };
const SPEC_FORECOLOR: PropSpec = PropSpec { key: "ForeColor", category: PropCategory::Appearance, kind: PropKind::Color { default_ole: 0x8000_0012 }, description: "Foreground text or drawing OLE color." };
const SPEC_BORDERCOLOR: PropSpec = PropSpec { key: "BorderColor", category: PropCategory::Appearance, kind: PropKind::Color { default_ole: 0x8000_0008 }, description: "Border or line stroke OLE color." };
const SPEC_FILLCOLOR: PropSpec = PropSpec { key: "FillColor", category: PropCategory::Appearance, kind: PropKind::Color { default_ole: 0x0000_0000 }, description: "Interior fill color when FillStyle is Solid." };
const SPEC_BORDERWIDTH: PropSpec = PropSpec { key: "BorderWidth", category: PropCategory::Appearance, kind: PropKind::Int { default: 1, speed: 1.0 }, description: "Stroke thickness in pixels." };
const SPEC_FILLSTYLE: PropSpec = PropSpec { key: "FillStyle", category: PropCategory::Appearance, kind: PropKind::Enum { default: 1, options: FILLSTYLE_OPTS }, description: "Interior fill style (0 Solid, 1 Transparent)." };
const SPEC_APPEARANCE: PropSpec = PropSpec { key: "Appearance", category: PropCategory::Appearance, kind: PropKind::Enum { default: 1, options: APPEARANCE_OPTS }, description: "Renders flat (0) or 3D beveled (1)." };
const SPEC_ALIGNMENT: PropSpec = PropSpec { key: "Alignment", category: PropCategory::Appearance, kind: PropKind::Enum { default: 0, options: ALIGNMENT_OPTS }, description: "Horizontal text alignment (0 Left, 1 Right, 2 Center)." };
const SPEC_BACKSTYLE: PropSpec = PropSpec { key: "BackStyle", category: PropCategory::Appearance, kind: PropKind::Enum { default: 1, options: BACKSTYLE_OPTS }, description: "Transparent (0) or Opaque (1) background." };
const SPEC_SIMPLE_BORDER: PropSpec = PropSpec { key: "BorderStyle", category: PropCategory::Appearance, kind: PropKind::Enum { default: 1, options: SIMPLE_BORDER_STYLES }, description: "0 None or 1 Fixed Single border." };
const SPEC_LABEL_BORDER: PropSpec = PropSpec { key: "BorderStyle", category: PropCategory::Appearance, kind: PropKind::Enum { default: 0, options: SIMPLE_BORDER_STYLES }, description: "0 None or 1 Fixed Single border." };

const SPEC_FONT_NAME: PropSpec = PropSpec { key: "FontName", category: PropCategory::Font, kind: PropKind::FontName, description: "Typeface used for caption/text (written to BeginProperty Font)." };
const SPEC_FONT_SIZE: PropSpec = PropSpec { key: "FontSize", category: PropCategory::Font, kind: PropKind::FontSize, description: "Font point size (written to BeginProperty Font)." };
const SPEC_FONT_BOLD: PropSpec = PropSpec { key: "FontBold", category: PropCategory::Font, kind: PropKind::FontBold, description: "Bold weight (Weight = 700 vs 400)." };
const SPEC_FONT_ITALIC: PropSpec = PropSpec { key: "FontItalic", category: PropCategory::Font, kind: PropKind::FontSubBool { sub_key: "Italic" }, description: "Italicize rendered text." };
const SPEC_FONT_UNDER: PropSpec = PropSpec { key: "FontUnderline", category: PropCategory::Font, kind: PropKind::FontSubBool { sub_key: "Underline" }, description: "Underline rendered text." };
const SPEC_FONT_STRIKE: PropSpec = PropSpec { key: "FontStrikethru", category: PropCategory::Font, kind: PropKind::FontSubBool { sub_key: "Strikethrough" }, description: "Strike through rendered text." };

const SPEC_ENABLED: PropSpec = PropSpec { key: "Enabled", category: PropCategory::Behavior, kind: PropKind::Bool { default: true }, description: "Determines whether the object responds to user input." };
const SPEC_VISIBLE: PropSpec = PropSpec { key: "Visible", category: PropCategory::Behavior, kind: PropKind::Bool { default: true }, description: "Determines whether the control is visible at runtime." };
const SPEC_TABINDEX: PropSpec = PropSpec { key: "TabIndex", category: PropCategory::Misc, kind: PropKind::Int { default: 0, speed: 1.0 }, description: "Order in which controls receive focus via Tab." };
const SPEC_TABSTOP: PropSpec = PropSpec { key: "TabStop", category: PropCategory::Behavior, kind: PropKind::Bool { default: true }, description: "Allows Tab key navigation to stop on this control." };
const SPEC_CAUSES_VAL: PropSpec = PropSpec { key: "CausesValidation", category: PropCategory::Behavior, kind: PropKind::Bool { default: true }, description: "Fires Validate event on the previously focused control." };
const SPEC_TOOLTIP: PropSpec = PropSpec { key: "ToolTipText", category: PropCategory::Misc, kind: PropKind::Text, description: "Hover tooltip shown when the pointer rests over the control." };
const SPEC_HELPCTX: PropSpec = PropSpec { key: "HelpContextID", category: PropCategory::Misc, kind: PropKind::Int { default: 0, speed: 1.0 }, description: "Context-sensitive help ID." };
const SPEC_MOUSE_PTR: PropSpec = PropSpec { key: "MousePointer", category: PropCategory::Appearance, kind: PropKind::Enum { default: 0, options: MOUSE_POINTER_OPTS }, description: "Cursor shape shown over this object." };
const SPEC_INDEX: PropSpec = PropSpec { key: "Index", category: PropCategory::Misc, kind: PropKind::OptionalInt, description: "Control array element index (leave blank for a standalone control)." };
const SPEC_TAG: PropSpec = PropSpec { key: "Tag", category: PropCategory::Misc, kind: PropKind::Text, description: "Custom string metadata attached to the control." };

const SPEC_DATASOURCE: PropSpec = PropSpec { key: "DataSource", category: PropCategory::Data, kind: PropKind::Text, description: "Name of the VB.Data or Adodc control bound to this control." };
const SPEC_DATAFIELD: PropSpec = PropSpec { key: "DataField", category: PropCategory::Data, kind: PropKind::Text, description: "Column name in the bound Recordset synced with this control." };

fn push_common_visual(out: &mut Vec<PropSpec>) {
    out.extend_from_slice(&[
        SPEC_LEFT,
        SPEC_TOP,
        SPEC_WIDTH,
        SPEC_HEIGHT,
        SPEC_ENABLED,
        SPEC_VISIBLE,
        SPEC_TABINDEX,
        SPEC_TABSTOP,
        SPEC_CAUSES_VAL,
        SPEC_TOOLTIP,
        SPEC_HELPCTX,
        SPEC_MOUSE_PTR,
        SPEC_INDEX,
        SPEC_TAG,
    ]);
}

fn push_font_specs(out: &mut Vec<PropSpec>) {
    out.extend_from_slice(&[
        SPEC_FONT_NAME,
        SPEC_FONT_SIZE,
        SPEC_FONT_BOLD,
        SPEC_FONT_ITALIC,
        SPEC_FONT_UNDER,
        SPEC_FONT_STRIKE,
    ]);
}

pub fn specs_for_type(control_type: &str) -> Vec<PropSpec> {
    let mut out = Vec::new();
    match control_type.to_ascii_lowercase().as_str() {
        "vb.form" => {
            out.extend_from_slice(&[
                SPEC_CAPTION,
                SPEC_CLIENT_W,
                SPEC_CLIENT_H,
                SPEC_BACKCOLOR,
                SPEC_FORECOLOR,
                SPEC_APPEARANCE,
                PropSpec { key: "BorderStyle", category: PropCategory::Appearance, kind: PropKind::Enum { default: 2, options: FORM_BORDER_STYLES }, description: "Window frame and resize behavior." },
                PropSpec { key: "ControlBox", category: PropCategory::Appearance, kind: PropKind::Bool { default: true }, description: "Displays the window menu/close control box." },
                PropSpec { key: "MinButton", category: PropCategory::Appearance, kind: PropKind::Bool { default: true }, description: "Shows minimize button on title bar." },
                PropSpec { key: "MaxButton", category: PropCategory::Appearance, kind: PropKind::Bool { default: true }, description: "Shows maximize button on title bar." },
                PropSpec { key: "ShowInTaskbar", category: PropCategory::Behavior, kind: PropKind::Bool { default: true }, description: "Displays the form in the OS taskbar." },
                PropSpec { key: "Moveable", category: PropCategory::Behavior, kind: PropKind::Bool { default: true }, description: "Allows user to drag the form window." },
                PropSpec { key: "ClipControls", category: PropCategory::Behavior, kind: PropKind::Bool { default: true }, description: "Excludes child controls from form repaint region." },
                PropSpec { key: "AutoRedraw", category: PropCategory::Behavior, kind: PropKind::Bool { default: false }, description: "Enables persistent graphics buffer for Line/Circle/Print." },
                PropSpec { key: "DrawWidth", category: PropCategory::Appearance, kind: PropKind::Int { default: 1, speed: 1.0 }, description: "Line thickness for Form graphics methods." },
                PropSpec { key: "ScaleMode", category: PropCategory::Position, kind: PropKind::Enum { default: 1, options: SCALE_MODE_OPTS }, description: "Coordinate unit used by Form graphics and sizing." },
                PropSpec { key: "StartUpPosition", category: PropCategory::Position, kind: PropKind::Enum { default: 3, options: STARTUP_POS_OPTS }, description: "Initial screen placement when the form loads." },
                PropSpec { key: "WindowState", category: PropCategory::Behavior, kind: PropKind::Enum { default: 0, options: WINDOW_STATE_OPTS }, description: "Normal (0), Minimized (1), or Maximized (2)." },
                PropSpec { key: "KeyPreview", category: PropCategory::Behavior, kind: PropKind::Bool { default: false }, description: "Form receives KeyDown/KeyPress/KeyUp before the active control." },
                PropSpec { key: "Icon", category: PropCategory::Appearance, kind: PropKind::Text, description: "Optional window icon asset path." },
                SPEC_ENABLED,
                SPEC_VISIBLE,
                SPEC_MOUSE_PTR,
                SPEC_HELPCTX,
                SPEC_TAG,
            ]);
            push_font_specs(&mut out);
        }
        "vb.textbox" => {
            out.extend_from_slice(&[
                SPEC_TEXT,
                SPEC_DATASOURCE,
                SPEC_DATAFIELD,
                SPEC_BACKCOLOR_WIN,
                SPEC_FORECOLOR,
                SPEC_APPEARANCE,
                SPEC_SIMPLE_BORDER,
                SPEC_ALIGNMENT,
                PropSpec { key: "MultiLine", category: PropCategory::Behavior, kind: PropKind::Bool { default: false }, description: "Allows multiple lines of text." },
                PropSpec { key: "ScrollBars", category: PropCategory::Behavior, kind: PropKind::Enum { default: 0, options: SCROLLBARS_OPTS }, description: "Horizontal/vertical scrollbars for MultiLine text." },
                PropSpec { key: "Locked", category: PropCategory::Behavior, kind: PropKind::Bool { default: false }, description: "Prevents editing while keeping text selectable." },
                PropSpec { key: "MaxLength", category: PropCategory::Behavior, kind: PropKind::Int { default: 0, speed: 1.0 }, description: "Maximum allowed characters (0 = unlimited)." },
                PropSpec { key: "PasswordChar", category: PropCategory::Behavior, kind: PropKind::Text, description: "Mask character for password inputs (e.g. *)." },
                PropSpec { key: "HideSelection", category: PropCategory::Behavior, kind: PropKind::Bool { default: true }, description: "Hides selection highlight when focus leaves." },
            ]);
            push_font_specs(&mut out);
            push_common_visual(&mut out);
        }
        "vb.label" => {
            out.extend_from_slice(&[
                SPEC_CAPTION,
                SPEC_DATASOURCE,
                SPEC_DATAFIELD,
                SPEC_BACKCOLOR,
                SPEC_FORECOLOR,
                SPEC_BACKSTYLE,
                SPEC_LABEL_BORDER,
                SPEC_APPEARANCE,
                SPEC_ALIGNMENT,
                PropSpec { key: "AutoSize", category: PropCategory::Behavior, kind: PropKind::Bool { default: false }, description: "Automatically resizes to fit Caption." },
                PropSpec { key: "WordWrap", category: PropCategory::Behavior, kind: PropKind::Bool { default: false }, description: "Wraps caption text onto multiple lines." },
                PropSpec { key: "UseMnemonic", category: PropCategory::Behavior, kind: PropKind::Bool { default: true }, description: "Treats & as an access key underline." },
            ]);
            push_font_specs(&mut out);
            push_common_visual(&mut out);
        }
        "vb.commandbutton" => {
            out.extend_from_slice(&[
                SPEC_CAPTION,
                SPEC_BACKCOLOR,
                SPEC_FORECOLOR,
                SPEC_APPEARANCE,
                PropSpec { key: "Style", category: PropCategory::Appearance, kind: PropKind::Enum { default: 0, options: BTN_STYLE_OPTS }, description: "0 Standard or 1 Graphical (enables custom BackColor)." },
                PropSpec { key: "Default", category: PropCategory::Behavior, kind: PropKind::Bool { default: false }, description: "Triggers Click when Enter is pressed." },
                PropSpec { key: "Cancel", category: PropCategory::Behavior, kind: PropKind::Bool { default: false }, description: "Triggers Click when Escape is pressed." },
            ]);
            push_font_specs(&mut out);
            push_common_visual(&mut out);
        }
        "vb.checkbox" => {
            out.extend_from_slice(&[
                SPEC_CAPTION,
                SPEC_CHECK_VAL,
                SPEC_DATASOURCE,
                SPEC_DATAFIELD,
                SPEC_BACKCOLOR,
                SPEC_FORECOLOR,
                SPEC_APPEARANCE,
                SPEC_ALIGNMENT,
                PropSpec { key: "Style", category: PropCategory::Appearance, kind: PropKind::Enum { default: 0, options: BTN_STYLE_OPTS }, description: "0 Standard checkbox or 1 Graphical toggle button." },
            ]);
            push_font_specs(&mut out);
            push_common_visual(&mut out);
        }
        "vb.optionbutton" => {
            out.extend_from_slice(&[
                SPEC_CAPTION,
                SPEC_OPT_VAL,
                SPEC_DATASOURCE,
                SPEC_DATAFIELD,
                SPEC_BACKCOLOR,
                SPEC_FORECOLOR,
                SPEC_APPEARANCE,
                SPEC_ALIGNMENT,
                PropSpec { key: "Style", category: PropCategory::Appearance, kind: PropKind::Enum { default: 0, options: BTN_STYLE_OPTS }, description: "0 Standard radio or 1 Graphical toggle." },
            ]);
            push_font_specs(&mut out);
            push_common_visual(&mut out);
        }
        "vb.frame" => {
            out.extend_from_slice(&[
                SPEC_CAPTION,
                SPEC_BACKCOLOR,
                SPEC_FORECOLOR,
                SPEC_APPEARANCE,
                SPEC_SIMPLE_BORDER,
                PropSpec { key: "ClipControls", category: PropCategory::Behavior, kind: PropKind::Bool { default: true }, description: "Clips contained child controls cleanly." },
            ]);
            push_font_specs(&mut out);
            push_common_visual(&mut out);
        }
        "vb.listbox" => {
            out.extend_from_slice(&[
                SPEC_BACKCOLOR_WIN,
                SPEC_FORECOLOR,
                SPEC_APPEARANCE,
                PropSpec { key: "Sorted", category: PropCategory::Behavior, kind: PropKind::Bool { default: false }, description: "Automatically sorts items alphabetically." },
                PropSpec { key: "MultiSelect", category: PropCategory::Behavior, kind: PropKind::Enum { default: 0, options: MULTISELECT_OPTS }, description: "0 None, 1 Simple, or 2 Extended multi-selection." },
                PropSpec { key: "Style", category: PropCategory::Appearance, kind: PropKind::Enum { default: 0, options: &[(0, "Standard"), (1, "Checkbox")] }, description: "0 Standard list or 1 Checkbox list items." },
                PropSpec { key: "Columns", category: PropCategory::Appearance, kind: PropKind::Int { default: 0, speed: 1.0 }, description: "Number of snaking columns (0 = single vertical list)." },
                PropSpec { key: "IntegralHeight", category: PropCategory::Behavior, kind: PropKind::Bool { default: true }, description: "Adjusts height to avoid partial rows." },
                SPEC_DATASOURCE,
                SPEC_DATAFIELD,
            ]);
            push_font_specs(&mut out);
            push_common_visual(&mut out);
        }
        "vb.combobox" => {
            out.extend_from_slice(&[
                SPEC_TEXT,
                SPEC_DATASOURCE,
                SPEC_DATAFIELD,
                SPEC_BACKCOLOR_WIN,
                SPEC_FORECOLOR,
                SPEC_APPEARANCE,
                PropSpec { key: "Style", category: PropCategory::Appearance, kind: PropKind::Enum { default: 0, options: COMBO_STYLE_OPTS }, description: "0 Dropdown Combo, 1 Simple Combo, 2 Dropdown List." },
                PropSpec { key: "Sorted", category: PropCategory::Behavior, kind: PropKind::Bool { default: false }, description: "Automatically sorts dropdown items." },
                PropSpec { key: "Locked", category: PropCategory::Behavior, kind: PropKind::Bool { default: false }, description: "Prevents typing in the edit area." },
                PropSpec { key: "IntegralHeight", category: PropCategory::Behavior, kind: PropKind::Bool { default: true }, description: "Avoids partial dropdown items." },
            ]);
            push_font_specs(&mut out);
            push_common_visual(&mut out);
        }
        "vb.picturebox" => {
            out.extend_from_slice(&[
                SPEC_BACKCOLOR,
                SPEC_FORECOLOR,
                SPEC_APPEARANCE,
                SPEC_SIMPLE_BORDER,
                PropSpec { key: "AutoRedraw", category: PropCategory::Behavior, kind: PropKind::Bool { default: false }, description: "Persistent drawing canvas for PSet/Line/Circle/Print." },
                PropSpec { key: "AutoSize", category: PropCategory::Behavior, kind: PropKind::Bool { default: false }, description: "Resizes to fit assigned picture." },
                PropSpec { key: "ScaleMode", category: PropCategory::Position, kind: PropKind::Enum { default: 1, options: SCALE_MODE_OPTS }, description: "Coordinate unit for graphics." },
                PropSpec { key: "Align", category: PropCategory::Position, kind: PropKind::Enum { default: 0, options: ALIGN_EDGE_OPTS }, description: "Docks the PictureBox along a form edge." },
                PropSpec { key: "ClipControls", category: PropCategory::Behavior, kind: PropKind::Bool { default: true }, description: "Clips child controls inside container." },
                SPEC_DATASOURCE,
                SPEC_DATAFIELD,
            ]);
            push_font_specs(&mut out);
            push_common_visual(&mut out);
        }
        "vb.shape" => {
            out.extend_from_slice(&[
                PropSpec { key: "Shape", category: PropCategory::Appearance, kind: PropKind::Enum { default: 0, options: SHAPE_OPTS }, description: "Geometric figure (Rectangle, Square, Oval, Circle, Rounded)." },
                SPEC_BACKSTYLE,
                SPEC_BACKCOLOR,
                SPEC_BORDERCOLOR,
                SPEC_BORDERWIDTH,
                SPEC_FILLCOLOR,
                SPEC_FILLSTYLE,
                SPEC_LEFT,
                SPEC_TOP,
                SPEC_WIDTH,
                SPEC_HEIGHT,
                SPEC_VISIBLE,
                SPEC_INDEX,
                SPEC_TAG,
            ]);
        }
        "vb.line" => {
            out.extend_from_slice(&[
                PropSpec { key: "X1", category: PropCategory::Position, kind: PropKind::Int { default: 0, speed: 15.0 }, description: "Starting X coordinate in twips." },
                PropSpec { key: "Y1", category: PropCategory::Position, kind: PropKind::Int { default: 0, speed: 15.0 }, description: "Starting Y coordinate in twips." },
                PropSpec { key: "X2", category: PropCategory::Position, kind: PropKind::Int { default: 1000, speed: 15.0 }, description: "Ending X coordinate in twips." },
                PropSpec { key: "Y2", category: PropCategory::Position, kind: PropKind::Int { default: 0, speed: 15.0 }, description: "Ending Y coordinate in twips." },
                SPEC_BORDERCOLOR,
                SPEC_BORDERWIDTH,
                SPEC_VISIBLE,
                SPEC_INDEX,
                SPEC_TAG,
            ]);
        }
        "vb.hscrollbar" | "vb.vscrollbar" => {
            out.extend_from_slice(&[
                SPEC_VALUE_INT,
                PropSpec { key: "Min", category: PropCategory::Behavior, kind: PropKind::Int { default: 0, speed: 1.0 }, description: "Minimum scrollbar value." },
                PropSpec { key: "Max", category: PropCategory::Behavior, kind: PropKind::Int { default: 100, speed: 1.0 }, description: "Maximum scrollbar value." },
                PropSpec { key: "SmallChange", category: PropCategory::Behavior, kind: PropKind::Int { default: 1, speed: 1.0 }, description: "Delta applied when clicking end arrows." },
                PropSpec { key: "LargeChange", category: PropCategory::Behavior, kind: PropKind::Int { default: 10, speed: 1.0 }, description: "Delta applied when clicking the track." },
            ]);
            push_common_visual(&mut out);
        }
        "vb.timer" => {
            out.extend_from_slice(&[
                SPEC_ENABLED,
                PropSpec { key: "Interval", category: PropCategory::Behavior, kind: PropKind::Int { default: 1000, speed: 10.0 }, description: "Tick interval in milliseconds (0 disables Timer event)." },
                SPEC_INDEX,
                SPEC_TAG,
            ]);
        }
        "msflexgridlib.msflexgrid" | "msflexgrid" => {
            out.extend_from_slice(&[
                SPEC_DATASOURCE,
                PropSpec { key: "Rows", category: PropCategory::Behavior, kind: PropKind::Int { default: 4, speed: 1.0 }, description: "Total number of grid rows." },
                PropSpec { key: "Cols", category: PropCategory::Behavior, kind: PropKind::Int { default: 4, speed: 1.0 }, description: "Total number of grid columns." },
                PropSpec { key: "FixedRows", category: PropCategory::Appearance, kind: PropKind::Int { default: 1, speed: 1.0 }, description: "Non-scrollable header rows." },
                PropSpec { key: "FixedCols", category: PropCategory::Appearance, kind: PropKind::Int { default: 0, speed: 1.0 }, description: "Non-scrollable header columns." },
                PropSpec { key: "AllowUserResizing", category: PropCategory::Behavior, kind: PropKind::Enum { default: 0, options: RESIZING_OPTS }, description: "Allows runtime column/row resizing." },
                PropSpec { key: "SelectionMode", category: PropCategory::Behavior, kind: PropKind::Enum { default: 0, options: SEL_MODE_OPTS }, description: "0 Free cells, 1 By Row, 2 By Column." },
                SPEC_GRIDLINES,
                SPEC_BACKCOLOR_WIN,
                PropSpec { key: "BackColorFixed", category: PropCategory::Appearance, kind: PropKind::Color { default_ole: 0x8000_000F }, description: "Background color of fixed header cells." },
                SPEC_FORECOLOR,
                SPEC_APPEARANCE,
            ]);
            push_font_specs(&mut out);
            push_common_visual(&mut out);
        }
        "msdatagridlib.datagrid" | "datagrid" => {
            out.extend_from_slice(&[
                SPEC_CAPTION,
                SPEC_DATASOURCE,
                PropSpec { key: "Rows", category: PropCategory::Behavior, kind: PropKind::Int { default: 4, speed: 1.0 }, description: "Number of grid rows." },
                PropSpec { key: "Cols", category: PropCategory::Behavior, kind: PropKind::Int { default: 4, speed: 1.0 }, description: "Number of grid columns." },
                PropSpec { key: "AllowAddNew", category: PropCategory::Behavior, kind: PropKind::Bool { default: false }, description: "Allows adding rows through the grid." },
                PropSpec { key: "AllowDelete", category: PropCategory::Behavior, kind: PropKind::Bool { default: false }, description: "Allows deleting rows from the grid." },
                PropSpec { key: "AllowUpdate", category: PropCategory::Behavior, kind: PropKind::Bool { default: true }, description: "Allows inline cell editing (two-way synced to DataSource)." },
                PropSpec { key: "ColumnHeaders", category: PropCategory::Appearance, kind: PropKind::Bool { default: true }, description: "Shows column header row." },
                PropSpec { key: "RecordSelectors", category: PropCategory::Appearance, kind: PropKind::Bool { default: true }, description: "Shows record selector column." },
                SPEC_BACKCOLOR_WIN,
                SPEC_FORECOLOR,
                SPEC_APPEARANCE,
            ]);
            push_font_specs(&mut out);
            push_common_visual(&mut out);
        }
        "mscomctllib.listview" | "listview" => {
            out.extend_from_slice(&[
                PropSpec { key: "View", category: PropCategory::Appearance, kind: PropKind::Enum { default: 3, options: VIEW_OPTS }, description: "Display style (0 Icon, 1 SmallIcon, 2 List, 3 Report)." },
                SPEC_GRIDLINES,
                PropSpec { key: "FullRowSelect", category: PropCategory::Behavior, kind: PropKind::Bool { default: true }, description: "Highlights the full row in Report view." },
                PropSpec { key: "Checkboxes", category: PropCategory::Appearance, kind: PropKind::Bool { default: false }, description: "Displays a checkbox next to each item." },
                PropSpec { key: "LabelEdit", category: PropCategory::Behavior, kind: PropKind::Enum { default: 0, options: LABELEDIT_OPTS }, description: "0 Automatic or 1 Manual item label editing." },
                PropSpec { key: "HideColumnHeaders", category: PropCategory::Appearance, kind: PropKind::Bool { default: false }, description: "Hides column headers in Report view." },
                PropSpec { key: "Sorted", category: PropCategory::Behavior, kind: PropKind::Bool { default: false }, description: "Sorts list items by label." },
                SPEC_BACKCOLOR_WIN,
                SPEC_FORECOLOR,
                SPEC_APPEARANCE,
            ]);
            push_font_specs(&mut out);
            push_common_visual(&mut out);
        }
        "mscomctllib.treeview" | "treeview" => {
            out.extend_from_slice(&[
                PropSpec { key: "LineStyle", category: PropCategory::Appearance, kind: PropKind::Enum { default: 1, options: LINESTYLE_OPTS }, description: "0 TreeLines or 1 RootLines." },
                PropSpec { key: "Indentation", category: PropCategory::Appearance, kind: PropKind::Int { default: 28, speed: 1.0 }, description: "Child node indentation width." },
                PropSpec { key: "PathSeparator", category: PropCategory::Misc, kind: PropKind::Text, description: "Delimiter returned by Node.FullPath (default \\)." },
                PropSpec { key: "Checkboxes", category: PropCategory::Appearance, kind: PropKind::Bool { default: false }, description: "Shows checkboxes on tree nodes." },
                PropSpec { key: "LabelEdit", category: PropCategory::Behavior, kind: PropKind::Enum { default: 0, options: LABELEDIT_OPTS }, description: "0 Automatic or 1 Manual node label editing." },
                PropSpec { key: "HideSelection", category: PropCategory::Behavior, kind: PropKind::Bool { default: true }, description: "Hides highlight when unfocused." },
                PropSpec { key: "Sorted", category: PropCategory::Behavior, kind: PropKind::Bool { default: false }, description: "Sorts sibling nodes alphabetically." },
                SPEC_BACKCOLOR_WIN,
                SPEC_FORECOLOR,
                SPEC_APPEARANCE,
            ]);
            push_font_specs(&mut out);
            push_common_visual(&mut out);
        }
        "mscomctllib.tabstrip" | "tabstrip" => {
            out.extend_from_slice(&[
                PropSpec { key: "MultiRow", category: PropCategory::Behavior, kind: PropKind::Bool { default: false }, description: "Allows tabs to wrap across multiple rows." },
                PropSpec { key: "Placement", category: PropCategory::Position, kind: PropKind::Enum { default: 0, options: PLACEMENT_OPTS }, description: "Tab strip edge (Top, Bottom, Left, Right)." },
                PropSpec { key: "Style", category: PropCategory::Appearance, kind: PropKind::Enum { default: 0, options: &[(0, "Tabs"), (1, "Buttons"), (2, "FlatButtons")] }, description: "Visual tab appearance." },
                PropSpec { key: "TabFixedWidth", category: PropCategory::Position, kind: PropKind::Int { default: 0, speed: 15.0 }, description: "Fixed tab width when non-zero." },
                PropSpec { key: "TabFixedHeight", category: PropCategory::Position, kind: PropKind::Int { default: 0, speed: 15.0 }, description: "Fixed tab height when non-zero." },
            ]);
            push_font_specs(&mut out);
            push_common_visual(&mut out);
        }
        "mscomctllib.progressbar" | "progressbar" => {
            out.extend_from_slice(&[
                PropSpec { key: "Min", category: PropCategory::Behavior, kind: PropKind::Int { default: 0, speed: 1.0 }, description: "Minimum progress value." },
                PropSpec { key: "Max", category: PropCategory::Behavior, kind: PropKind::Int { default: 100, speed: 1.0 }, description: "Maximum progress value." },
                SPEC_VALUE_INT,
                SPEC_DATASOURCE,
                SPEC_DATAFIELD,
                PropSpec { key: "Orientation", category: PropCategory::Appearance, kind: PropKind::Enum { default: 0, options: ORIENTATION_OPTS }, description: "0 Horizontal or 1 Vertical bar." },
                PropSpec { key: "Scrolling", category: PropCategory::Appearance, kind: PropKind::Enum { default: 1, options: SCROLLING_OPTS }, description: "0 Standard blocks or 1 Smooth bar." },
                SPEC_APPEARANCE,
                SPEC_SIMPLE_BORDER,
            ]);
            push_common_visual(&mut out);
        }
        "mscomctllib.slider" | "slider" => {
            out.extend_from_slice(&[
                PropSpec { key: "Min", category: PropCategory::Behavior, kind: PropKind::Int { default: 0, speed: 1.0 }, description: "Minimum slider value." },
                PropSpec { key: "Max", category: PropCategory::Behavior, kind: PropKind::Int { default: 10, speed: 1.0 }, description: "Maximum slider value." },
                SPEC_VALUE_INT,
                SPEC_DATASOURCE,
                SPEC_DATAFIELD,
                PropSpec { key: "Orientation", category: PropCategory::Appearance, kind: PropKind::Enum { default: 0, options: ORIENTATION_OPTS }, description: "0 Horizontal or 1 Vertical track." },
                PropSpec { key: "TickStyle", category: PropCategory::Appearance, kind: PropKind::Enum { default: 0, options: TICKSTYLE_OPTS }, description: "Tick mark placement along track." },
                PropSpec { key: "TickFrequency", category: PropCategory::Appearance, kind: PropKind::Int { default: 1, speed: 1.0 }, description: "Interval between drawn tick marks." },
                PropSpec { key: "SmallChange", category: PropCategory::Behavior, kind: PropKind::Int { default: 1, speed: 1.0 }, description: "Arrow key step size." },
                PropSpec { key: "LargeChange", category: PropCategory::Behavior, kind: PropKind::Int { default: 2, speed: 1.0 }, description: "PageUp/track click step size." },
            ]);
            push_common_visual(&mut out);
        }
        "mscomctllib.statusbar" | "statusbar" => {
            out.extend_from_slice(&[
                PropSpec { key: "Style", category: PropCategory::Appearance, kind: PropKind::Enum { default: 0, options: STATUS_STYLE_OPTS }, description: "0 Normal Panels or 1 SimpleText." },
                PropSpec { key: "SimpleText", category: PropCategory::Appearance, kind: PropKind::Text, description: "Text displayed when Style = 1 (Simple)." },
                PropSpec { key: "Align", category: PropCategory::Position, kind: PropKind::Enum { default: 2, options: ALIGN_EDGE_OPTS }, description: "Dock edge on the form (default Bottom)." },
            ]);
            push_font_specs(&mut out);
            push_common_visual(&mut out);
        }
        "vb.data" | "data" | "msadodclib.adodc" | "adodc" => {
            out.extend_from_slice(&[
                SPEC_CAPTION,
                PropSpec { key: "Connect", category: PropCategory::Data, kind: PropKind::Text, description: "Provider hint (SQLite, MariaDB, REST, JSON, CSV) or direct URL/DSN." },
                PropSpec { key: "ConnectionString", category: PropCategory::Data, kind: PropKind::Text, description: "Full connection string (mariadb://..., Server=..., https://..., file path)." },
                PropSpec { key: "DatabaseName", category: PropCategory::Data, kind: PropKind::Text, description: "SQLite/JSON/CSV path (:memory:, app.db, items.json) or database URL." },
                PropSpec { key: "RecordSource", category: PropCategory::Data, kind: PropKind::Text, description: "Table name, SQL SELECT statement, or JSON dot-path (e.g. data.items)." },
                PropSpec { key: "Headers", category: PropCategory::Data, kind: PropKind::Text, description: "HTTP headers for REST API sources (one 'Key: Value' per line)." },
                PropSpec { key: "Method", category: PropCategory::Data, kind: PropKind::StrEnum { default: "GET", options: HTTP_METHODS }, description: "HTTP verb for REST API Refresh." },
                PropSpec { key: "UserName", category: PropCategory::Data, kind: PropKind::Text, description: "Database or HTTP basic auth username fallback." },
                PropSpec { key: "Password", category: PropCategory::Data, kind: PropKind::Text, description: "Database or HTTP basic auth password fallback." },
                PropSpec { key: "ReadOnly", category: PropCategory::Data, kind: PropKind::Bool { default: false }, description: "Prevents AddNew, Edit, Update, and Delete commits." },
                PropSpec { key: "BOFAction", category: PropCategory::Data, kind: PropKind::Enum { default: 0, options: BOF_ACTION_OPTS }, description: "Navigator behavior at beginning of file." },
                PropSpec { key: "EOFAction", category: PropCategory::Data, kind: PropKind::Enum { default: 0, options: EOF_ACTION_OPTS }, description: "Navigator behavior at end of file (2 = AddNew)." },
                SPEC_BACKCOLOR,
                SPEC_FORECOLOR,
                SPEC_APPEARANCE,
            ]);
            push_font_specs(&mut out);
            push_common_visual(&mut out);
        }
        "shdocvwctl.webbrowser" | "shdocvw.webbrowser" | "vb.webbrowser" | "webbrowser" => {
            out.extend_from_slice(&[
                PropSpec { key: "URL", category: PropCategory::Data, kind: PropKind::Text, description: "Initial HTTP/HTTPS, file://, data:, or about: URL loaded on Form_Load." },
                PropSpec { key: "HomeURL", category: PropCategory::Data, kind: PropKind::Text, description: "Home URL navigated when GoHome or the Home button is triggered." },
                PropSpec { key: "AddressBar", category: PropCategory::Appearance, kind: PropKind::Bool { default: true }, description: "Displays the interactive URL address bar at the top of the browser." },
                PropSpec { key: "ToolBar", category: PropCategory::Appearance, kind: PropKind::Bool { default: true }, description: "Displays Back, Forward, Refresh/Stop, and Home navigation buttons." },
                PropSpec { key: "StatusBar", category: PropCategory::Appearance, kind: PropKind::Bool { default: true }, description: "Displays the bottom status text and HTTP status code bar." },
                PropSpec { key: "Silent", category: PropCategory::Behavior, kind: PropKind::Bool { default: false }, description: "Suppresses built-in error banners when navigation fails." },
                PropSpec { key: "Offline", category: PropCategory::Behavior, kind: PropKind::Bool { default: false }, description: "Restricts WebBrowser to local/offline content (blocks remote HTTP/HTTPS)." },
            ]);
            push_common_visual(&mut out);
        }
        "inetctlsobjects.inet" | "inet" => {
            out.extend_from_slice(&[
                PropSpec { key: "URL", category: PropCategory::Data, kind: PropKind::Text, description: "Target HTTP/HTTPS endpoint URL." },
                PropSpec { key: "Protocol", category: PropCategory::Behavior, kind: PropKind::Enum { default: 4, options: INET_PROTOCOL_OPTS }, description: "Transfer protocol (4 HTTP, 5 HTTPS)." },
                PropSpec { key: "AccessType", category: PropCategory::Behavior, kind: PropKind::Enum { default: 0, options: INET_ACCESS_OPTS }, description: "Direct vs proxy connection mode." },
                PropSpec { key: "Proxy", category: PropCategory::Data, kind: PropKind::Text, description: "Proxy host:port when AccessType = NamedProxy." },
                PropSpec { key: "RemoteHost", category: PropCategory::Data, kind: PropKind::Text, description: "Server hostname." },
                PropSpec { key: "RemotePort", category: PropCategory::Data, kind: PropKind::Int { default: 80, speed: 1.0 }, description: "TCP port on remote server." },
                PropSpec { key: "RequestTimeout", category: PropCategory::Behavior, kind: PropKind::Int { default: 30, speed: 1.0 }, description: "Request timeout in seconds." },
                PropSpec { key: "UserName", category: PropCategory::Data, kind: PropKind::Text, description: "Optional HTTP authentication user." },
                PropSpec { key: "Password", category: PropCategory::Data, kind: PropKind::Text, description: "Optional HTTP authentication password." },
                SPEC_LEFT,
                SPEC_TOP,
                SPEC_INDEX,
                SPEC_TAG,
            ]);
        }
        "mswinsocklib.winsock" | "winsock" => {
            out.extend_from_slice(&[
                PropSpec { key: "Protocol", category: PropCategory::Behavior, kind: PropKind::Enum { default: 0, options: WINSOCK_PROTOCOL_OPTS }, description: "0 sckTCPProtocol or 1 sckUDPProtocol." },
                PropSpec { key: "RemoteHost", category: PropCategory::Data, kind: PropKind::Text, description: "Remote IP address or hostname." },
                PropSpec { key: "RemotePort", category: PropCategory::Data, kind: PropKind::Int { default: 0, speed: 1.0 }, description: "Destination TCP/UDP port." },
                PropSpec { key: "LocalPort", category: PropCategory::Data, kind: PropKind::Int { default: 0, speed: 1.0 }, description: "Local port bound by Bind or Listen (0 = ephemeral)." },
                SPEC_LEFT,
                SPEC_TOP,
                SPEC_INDEX,
                SPEC_TAG,
            ]);
        }
        "mscomdlg.commondialog" | "commondialog" => {
            out.extend_from_slice(&[
                PropSpec { key: "DialogTitle", category: PropCategory::Appearance, kind: PropKind::Text, description: "Title shown in file/color/font dialog." },
                PropSpec { key: "Filter", category: PropCategory::Data, kind: PropKind::Text, description: "VB6 pipe-delimited file filter (e.g. Text (*.txt)|*.txt)." },
                PropSpec { key: "FilterIndex", category: PropCategory::Data, kind: PropKind::Int { default: 1, speed: 1.0 }, description: "1-based default selected filter." },
                PropSpec { key: "FileName", category: PropCategory::Data, kind: PropKind::Text, description: "Initial or chosen file path." },
                PropSpec { key: "DefaultExt", category: PropCategory::Data, kind: PropKind::Text, description: "Default file extension appended automatically." },
                PropSpec { key: "InitDir", category: PropCategory::Data, kind: PropKind::Text, description: "Initial folder opened by ShowOpen/ShowSave." },
                PropSpec { key: "Flags", category: PropCategory::Behavior, kind: PropKind::Int { default: 0, speed: 1.0 }, description: "Bitmask of dialog flags." },
                PropSpec { key: "MaxFileSize", category: PropCategory::Behavior, kind: PropKind::Int { default: 256, speed: 1.0 }, description: "Filename buffer capacity." },
                PropSpec { key: "CancelError", category: PropCategory::Behavior, kind: PropKind::Bool { default: false }, description: "Raises runtime error 32755 when user cancels." },
                SPEC_LEFT,
                SPEC_TOP,
                SPEC_INDEX,
                SPEC_TAG,
            ]);
        }
        _ => {
            out.extend_from_slice(&[
                SPEC_CAPTION,
                SPEC_DATASOURCE,
                SPEC_DATAFIELD,
                SPEC_BACKCOLOR,
                SPEC_FORECOLOR,
                SPEC_ALIGNMENT,
            ]);
            push_font_specs(&mut out);
            push_common_visual(&mut out);
        }
    }
    out
}

const SPEC_GRIDLINES: PropSpec = PropSpec {
    key: "GridLines",
    category: PropCategory::Appearance,
    kind: PropKind::Bool { default: true },
    description: "Draws separator grid lines between cells/items.",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_subprop_roundtrip_updates_frm_subprops() {
        let mut props = BTreeMap::new();
        set_font_prop(&mut props, "Name", PropValue::String("Courier New".to_string()));
        set_font_prop(&mut props, "Size", PropValue::Float(12.0));
        set_font_prop(&mut props, "Weight", PropValue::Int(700));
        set_font_prop(&mut props, "Italic", PropValue::Bool(true));

        assert_eq!(get_font_prop_str(&props, "Name", "Sans"), "Courier New");
        assert!((get_font_prop_f64(&props, "Size", 9.0) - 12.0).abs() < 1e-6);
        assert_eq!(get_font_prop_i64(&props, "Weight", 400), 700);
        assert!(get_font_prop_bool(&props, "Italic", false));
        assert!(!get_font_prop_bool(&props, "Underline", false));
    }

    #[test]
    fn ole_color_roundtrip_preserves_bgr_encoding() {
        let theme = WolfTheme::from_mode(wb_ui::ThemeMode::ForgeLight);
        let original = Color32::from_rgb(0x12, 0x7A, 0xE4);
        let ole = srgba_to_ole_color(original);
        assert_eq!(ole, 0x00E4_7A12);
        assert_eq!(ole_color_to_color32(ole, &theme), original);
    }

    #[test]
    fn all_control_types_have_valid_property_specs() {
        let types = [
            "VB.Form",
            "VB.CommandButton",
            "VB.Label",
            "VB.TextBox",
            "VB.CheckBox",
            "VB.OptionButton",
            "VB.Frame",
            "VB.ListBox",
            "VB.ComboBox",
            "VB.PictureBox",
            "VB.Shape",
            "VB.Line",
            "VB.HScrollBar",
            "VB.VScrollBar",
            "VB.Timer",
            "MSFlexGridLib.MSFlexGrid",
            "MSDataGridLib.DataGrid",
            "MSComctlLib.ListView",
            "MSComctlLib.TreeView",
            "MSComctlLib.TabStrip",
            "MSComctlLib.ProgressBar",
            "MSComctlLib.Slider",
            "MSComctlLib.StatusBar",
            "VB.Data",
            "MSAdodcLib.Adodc",
            "SHDocVwCtl.WebBrowser",
            "InetCtlsObjects.Inet",
            "MSWinsockLib.Winsock",
            "MSComDlg.CommonDialog",
        ];
        for ty in types {
            let specs = specs_for_type(ty);
            assert!(!specs.is_empty(), "{ty} must expose property specs");
            for s in &specs {
                assert!(!s.key.is_empty(), "{ty} has empty property key");
                assert!(!s.description.is_empty(), "{ty}.{} missing description", s.key);
            }
        }
    }
}
