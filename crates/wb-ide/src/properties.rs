use crate::designer::DesignerSelection;
use crate::project::{
    ActiveItem, IdeProject, ensure_event_handler_for_type, events_for_control, find_withevents_vars,
    list_procs,
};
use egui::Ui;
use std::collections::BTreeMap;
use wb_syntax::PropValue;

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

#[derive(Default)]
pub struct PropertiesPanelState {
    pub sort_mode: PropSortMode,
    pub tab: InspectorTab,
}

impl PropertiesPanelState {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        project: &mut IdeProject,
        selection: &DesignerSelection,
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
                                ui.label("Name");
                                if ui.text_edit_singleline(&mut name_buf).changed() && !name_buf.is_empty() {
                                    entry.form.name = name_buf;
                                    entry.dirty = true;
                                }
                                ui.end_row();
                            });
                        if edit_prop_map(
                            ui,
                            "prop_grid_form_vals",
                            &mut entry.form.properties,
                            &[
                                "Caption",
                                "ClientWidth",
                                "ClientHeight",
                                "BackColor",
                                "ForeColor",
                                "KeyPreview",
                            ],
                            self.sort_mode,
                        ) {
                            entry.dirty = true;
                        }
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
                                ui.label("(Name)");
                                if ui.text_edit_singleline(&mut name_buf).changed() && !name_buf.is_empty() {
                                    ctrl.name = name_buf;
                                    entry.dirty = true;
                                }
                                ui.end_row();
                            });
                        let keys: &[&str] = match ctrl.control_type.to_ascii_lowercase().as_str() {
                            "vb.textbox" => &[
                                "Text", "DataSource", "DataField", "Left", "Top", "Width", "Height",
                                "Enabled", "Visible", "CausesValidation", "MultiLine",
                                "PasswordChar", "BackColor", "ForeColor", "Index", "Tag",
                            ],
                            "vb.timer" => &["Enabled", "Interval", "Index", "Tag"],
                            "vb.checkbox" | "vb.optionbutton" => &[
                                "Caption", "Value", "DataSource", "DataField", "Left", "Top",
                                "Width", "Height", "Enabled", "Visible", "CausesValidation",
                                "BackColor", "ForeColor", "Index", "Tag",
                            ],
                            "vb.shape" => &[
                                "Shape", "BackStyle", "Left", "Top", "Width", "Height", "BackColor",
                                "ForeColor", "Visible", "Tag",
                            ],
                            "msflexgridlib.msflexgrid" | "msflexgrid" => &[
                                "DataSource", "Rows", "Cols", "FixedRows", "FixedCols", "Left",
                                "Top", "Width", "Height", "Enabled", "Visible", "Tag",
                            ],
                            "msdatagridlib.datagrid" | "datagrid" => &[
                                "Caption", "DataSource", "Rows", "Cols", "AllowAddNew",
                                "AllowDelete", "AllowUpdate", "Left", "Top", "Width", "Height",
                                "Enabled", "Visible", "Tag",
                            ],
                            "mscomctllib.listview" | "listview" => &[
                                "View", "GridLines", "FullRowSelect", "Left", "Top", "Width", "Height",
                                "Enabled", "Visible", "Tag",
                            ],
                            "mscomctllib.treeview" | "treeview" => &[
                                "Left", "Top", "Width", "Height", "Enabled", "Visible", "Tag",
                            ],
                            "mscomctllib.progressbar" | "progressbar"
                            | "mscomctllib.slider" | "slider" => &[
                                "Min", "Max", "Value", "DataSource", "DataField", "Orientation",
                                "Left", "Top", "Width", "Height", "Enabled", "Visible", "Tag",
                            ],
                            "mscomctllib.statusbar" | "statusbar" => &[
                                "Style", "SimpleText", "Left", "Top", "Width", "Height", "Enabled",
                                "Visible", "Tag",
                            ],
                            "vb.data" | "data" | "msadodclib.adodc" | "adodc" => &[
                                "Caption", "Connect", "ConnectionString", "DatabaseName",
                                "RecordSource", "Headers", "Method", "UserName", "Password",
                                "ReadOnly", "BOFAction", "EOFAction", "Left", "Top", "Width",
                                "Height", "Enabled", "Visible", "Tag",
                            ],
                            "inetctlsobjects.inet" | "inet" => &[
                                "URL", "Protocol", "RemoteHost", "RemotePort", "RequestTimeout",
                                "UserName", "Index", "Tag",
                            ],
                            "mswinsocklib.winsock" | "winsock" => &[
                                "Protocol", "RemoteHost", "RemotePort", "LocalPort", "Index", "Tag",
                            ],
                            "mscomdlg.commondialog" | "commondialog" => &[
                                "DialogTitle", "Filter", "FileName", "DefaultExt", "InitDir",
                                "CancelError", "Tag",
                            ],
                            _ => &[
                                "Caption", "DataSource", "DataField", "Left", "Top", "Width",
                                "Height", "Enabled", "Visible", "CausesValidation", "Alignment",
                                "BackColor", "ForeColor", "Index", "Tag",
                            ],
                        };
                        if keys.contains(&"DataSource") && !ds_names.is_empty() {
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
                        if edit_prop_map(ui, "prop_grid_ctrl_vals", &mut ctrl.properties, keys, self.sort_mode) {
                            entry.dirty = true;
                        }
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
}

fn edit_prop_map(
    ui: &mut Ui,
    grid_id: &str,
    props: &mut BTreeMap<String, PropValue>,
    keys: &[&str],
    mode: PropSortMode,
) -> bool {
    let mut dirty = false;
    let mut ordered: Vec<&str> = keys.to_vec();
    if mode == PropSortMode::Alphabetical {
        ordered.sort_unstable();
    }

    egui::ScrollArea::vertical()
        .id_salt("prop_scroll")
        .show(ui, |ui| {
            egui::Grid::new(grid_id)
                .num_columns(2)
                .striped(true)
                .show(ui, |ui| {
                    for key in ordered {
                        ui.label(key);
                        match key {
                            "Enabled" | "Visible" | "MultiLine" => {
                                let mut b = props
                                    .get(key)
                                    .and_then(PropValue::as_bool)
                                    .unwrap_or(key != "MultiLine");
                                if ui.checkbox(&mut b, "").changed() {
                                    props.insert(key.to_string(), PropValue::Bool(b));
                                    dirty = true;
                                }
                            }
                            "Left" | "Top" | "Width" | "Height" | "ClientWidth" | "ClientHeight"
                            | "Interval" | "Value" | "Alignment" | "Shape" | "BackStyle" => {
                                let mut n = props.get(key).and_then(PropValue::as_i64).unwrap_or(0);
                                if ui.add(egui::DragValue::new(&mut n).speed(15)).changed() {
                                    props.insert(key.to_string(), PropValue::Int(n));
                                    dirty = true;
                                }
                            }
                            "Index" => {
                                let mut buf = props
                                    .get(key)
                                    .and_then(PropValue::as_i64)
                                    .map(|n| n.to_string())
                                    .unwrap_or_default();
                                if ui.text_edit_singleline(&mut buf).changed() {
                                    if buf.trim().is_empty() {
                                        props.remove(key);
                                    } else if let Ok(n) = buf.trim().parse::<i64>() {
                                        props.insert(key.to_string(), PropValue::Int(n));
                                    }
                                    dirty = true;
                                }
                            }
                            "BackColor" | "ForeColor" => {
                                let c = props
                                    .get(key)
                                    .and_then(PropValue::as_color)
                                    .unwrap_or(0x8000_000F);
                                let mut hex = format!("&H{c:08X}&");
                                if ui.text_edit_singleline(&mut hex).changed() {
                                    let trimmed = hex.trim().trim_start_matches("&H").trim_start_matches("&h").trim_end_matches('&');
                                    if let Ok(parsed) = u32::from_str_radix(trimmed, 16) {
                                        props.insert(key.to_string(), PropValue::HexColor(parsed));
                                        dirty = true;
                                    }
                                }
                            }
                            _ => {
                                let mut s = props
                                    .get(key)
                                    .and_then(PropValue::as_str)
                                    .unwrap_or("")
                                    .to_string();
                                if ui.text_edit_singleline(&mut s).changed() {
                                    props.insert(key.to_string(), PropValue::String(s));
                                    dirty = true;
                                }
                            }
                        }
                        ui.end_row();
                    }
                });
        });

    dirty
}
