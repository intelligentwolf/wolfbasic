use egui::{Key, Ui};
use wb_compiler::{compile_immediate_expr, compile_project};
use wb_runtime::{HeadlessHost, Vm};
use wb_ui::{RuntimeSession, WolfTheme};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BottomTab {
    #[default]
    Immediate,
    Errors,
}

#[derive(Debug, Clone)]
pub struct IdeDiagnostic {
    pub file: String,
    pub line: usize,
    pub message: String,
}

#[derive(Default)]
pub struct BottomDockState {
    pub tab: BottomTab,
    pub immediate_input: String,
    pub immediate_log: Vec<String>,
    pub diagnostics: Vec<IdeDiagnostic>,
}

impl BottomDockState {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        theme: &WolfTheme,
        session: &mut Option<RuntimeSession>,
        sources: &wb_compiler::ProjectSources,
    ) -> Option<IdeDiagnostic> {
        ui.set_min_height(ui.available_height());
        let mut jump_to = None;
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.tab, BottomTab::Immediate, "Immediate Window");
            let err_label = if self.diagnostics.is_empty() {
                "Errors (0)".to_string()
            } else {
                format!("Errors ({})", self.diagnostics.len())
            };
            ui.selectable_value(&mut self.tab, BottomTab::Errors, err_label);
            if self.tab == BottomTab::Immediate && ui.small_button("Clear").clicked() {
                self.immediate_log.clear();
            }
        });
        ui.separator();

        match self.tab {
            BottomTab::Immediate => {
                ui.horizontal(|ui| {
                    ui.label("?");
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.immediate_input)
                            .hint_text("Type a VB6 expression, e.g. Left$(\"WolfBasic\", 4) & 42")
                            .desired_width(ui.available_width() - 80.0),
                    );
                    let eval_clicked = ui.button("Evaluate").clicked();
                    if (resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))) || eval_clicked
                    {
                        let expr_raw = self
                            .immediate_input
                            .trim()
                            .trim_start_matches('?')
                            .trim()
                            .to_string();
                        if !expr_raw.is_empty() {
                            self.immediate_log.push(format!("> ? {expr_raw}"));
                            match compile_immediate_expr(&expr_raw) {
                                Ok(proc_def) => {
                                    let res = if let Some(sess) = session.as_mut() {
                                        sess.vm.eval_immediate(&proc_def, &mut sess.host)
                                    } else {
                                        match compile_project(sources) {
                                            Ok(bundle) => {
                                                let mut vm = Vm::new(bundle);
                                                let mut h = HeadlessHost::new();
                                                vm.eval_immediate(&proc_def, &mut h)
                                            }
                                            Err(e) => {
                                                self.immediate_log.push(format!("Compile error: {e}"));
                                                return;
                                            }
                                        }
                                    };
                                    match res {
                                        Ok(v) => self.immediate_log.push(v.to_vb_string()),
                                        Err(e) => self.immediate_log.push(format!("Error: {e}")),
                                    }
                                }
                                Err(e) => self.immediate_log.push(format!("Syntax error: {e}")),
                            }
                        }
                    }
                });

                egui::ScrollArea::vertical()
                    .id_salt("imm_scroll")
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        if self.immediate_log.is_empty() {
                            ui.colored_label(
                                theme.text_secondary,
                                "Debug.Print output and Immediate expressions appear here.",
                            );
                        } else {
                            for line in &self.immediate_log {
                                ui.monospace(line);
                            }
                        }
                    });
            }
            BottomTab::Errors => {
                egui::ScrollArea::vertical()
                    .id_salt("err_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if self.diagnostics.is_empty() {
                            ui.colored_label(theme.success, "No errors.");
                        } else {
                            for d in &self.diagnostics {
                                let label = format!("{}:{}: {}", d.file, d.line, d.message);
                                if ui
                                    .selectable_label(
                                        false,
                                        egui::RichText::new(label).color(theme.danger),
                                    )
                                    .clicked()
                                {
                                    jump_to = Some(d.clone());
                                }
                            }
                        }
                    });
            }
        }
        jump_to
    }
}
