use crate::console_runner::IdeConsoleRunner;
use egui::{Key, Ui};
use wb_compiler::{compile_immediate_expr, compile_project};
use wb_runtime::{HeadlessHost, Vm};
use wb_ui::{RuntimeSession, WolfTheme};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BottomTab {
    #[default]
    Immediate,
    Console,
    Errors,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleLineKind {
    Stdout,
    Stderr,
    StdinEcho,
    System,
}

#[derive(Debug, Clone)]
pub struct ConsoleLine {
    pub text: String,
    pub kind: ConsoleLineKind,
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
    pub console_lines: Vec<ConsoleLine>,
    pub console_line_open: bool,
    pub console_input: String,
    pub diagnostics: Vec<IdeDiagnostic>,
}

impl BottomDockState {
    pub fn clear_console(&mut self) {
        self.console_lines.clear();
        self.console_line_open = false;
    }

    fn append_stdout(&mut self, text: &str, keep_open: bool) {
        if self.console_line_open
            && let Some(last) = self.console_lines.last_mut()
            && last.kind == ConsoleLineKind::Stdout
        {
            last.text.push_str(text);
        } else {
            self.console_lines.push(ConsoleLine {
                text: text.to_string(),
                kind: ConsoleLineKind::Stdout,
            });
        }
        self.console_line_open = keep_open;
    }

    pub fn push_console_write(&mut self, text: &str) {
        self.append_stdout(text, true);
    }

    pub fn push_console_line(&mut self, text: &str) {
        self.append_stdout(text, false);
    }

    pub fn push_console_error(&mut self, text: &str) {
        self.console_line_open = false;
        self.console_lines.push(ConsoleLine {
            text: text.to_string(),
            kind: ConsoleLineKind::Stderr,
        });
    }

    pub fn push_console_system(&mut self, text: &str) {
        self.console_line_open = false;
        self.console_lines.push(ConsoleLine {
            text: text.to_string(),
            kind: ConsoleLineKind::System,
        });
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        theme: &WolfTheme,
        session: &mut Option<RuntimeSession>,
        console_runner: Option<&IdeConsoleRunner>,
        sources: &wb_compiler::ProjectSources,
    ) -> Option<IdeDiagnostic> {
        ui.set_min_height(ui.available_height());
        let mut jump_to = None;
        let console_running = console_runner.is_some();
        let awaiting_input = console_runner.is_some_and(IdeConsoleRunner::is_awaiting_input);

        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.tab, BottomTab::Immediate, "Immediate Window");
            let console_lbl = if console_running {
                "Console ●"
            } else {
                "Console"
            };
            ui.selectable_value(&mut self.tab, BottomTab::Console, console_lbl);
            let err_label = if self.diagnostics.is_empty() {
                "Errors (0)".to_string()
            } else {
                format!("Errors ({})", self.diagnostics.len())
            };
            ui.selectable_value(&mut self.tab, BottomTab::Errors, err_label);

            if self.tab == BottomTab::Immediate && ui.small_button("Clear").clicked() {
                self.immediate_log.clear();
            }
            if self.tab == BottomTab::Console {
                if ui.small_button("Clear").clicked() {
                    self.clear_console();
                }
                ui.separator();
                if awaiting_input {
                    ui.colored_label(theme.brand_accent, "Waiting for input...");
                } else if console_running {
                    ui.colored_label(theme.success, "Running");
                } else {
                    ui.colored_label(theme.text_secondary, "Idle");
                }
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
            BottomTab::Console => {
                let scroll_h = (ui.available_height() - 30.0).max(40.0);
                egui::ScrollArea::vertical()
                    .id_salt("console_scroll")
                    .max_height(scroll_h)
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        if self.console_lines.is_empty() {
                            ui.colored_label(
                                theme.text_secondary,
                                "Console application output (Console.WriteLine / Console.ReadLine) appears here when running (F5).",
                            );
                        } else {
                            for line in &self.console_lines {
                                let text = egui::RichText::new(&line.text).monospace();
                                let colored = match line.kind {
                                    ConsoleLineKind::Stdout => text,
                                    ConsoleLineKind::Stderr => text.color(theme.danger),
                                    ConsoleLineKind::StdinEcho => text.color(theme.brand_accent),
                                    ConsoleLineKind::System => text.color(theme.text_secondary),
                                };
                                ui.label(colored);
                            }
                        }
                    });

                ui.horizontal(|ui| {
                    ui.monospace("stdin >");
                    let resp = ui.add_enabled(
                        console_running,
                        egui::TextEdit::singleline(&mut self.console_input)
                            .hint_text(if awaiting_input {
                                "Program is waiting for Console.ReadLine() — type input and press Enter"
                            } else if console_running {
                                "Send a line to Console.ReadLine()..."
                            } else {
                                "Run a Console application (F5) to interact"
                            })
                            .desired_width(ui.available_width() - 68.0),
                    );
                    let send_clicked = ui.add_enabled(console_running, egui::Button::new("Send")).clicked();
                    let enter_pressed = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    if (enter_pressed || send_clicked) && let Some(runner) = console_runner {
                        let line = std::mem::take(&mut self.console_input);
                        if self.console_line_open {
                            self.push_console_write(&line);
                            self.console_line_open = false;
                        } else {
                            self.console_lines.push(ConsoleLine {
                                text: line.clone(),
                                kind: ConsoleLineKind::StdinEcho,
                            });
                        }
                        runner.send_input(line);
                        if enter_pressed {
                            resp.request_focus();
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
