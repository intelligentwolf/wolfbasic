use crate::code_editor::{CodeEditorState, EditorCommand};
use crate::console_runner::{ConsoleEvent, IdeConsoleRunner, split_command_args};
use crate::designer::{DesignerAction, DesignerSelection, FormDesignerState};
use crate::help::{COPYRIGHT_HOLDER, HelpWindowState};
use crate::immediate::{BottomDockState, BottomTab, IdeDiagnostic};
use crate::project::{ActiveItem, IdeProject, find_withevents_vars};
use crate::properties::PropertiesPanelState;
use crate::recent::{IdeSettings, RecentProjects};
use egui::{Color32, CornerRadius, Key, Stroke, Vec2};
use std::path::{Path, PathBuf};
use wb_compiler::compile_project;
use wb_runtime::bundle_io::pack_executable;
use wb_syntax::ProjectType;
use wb_ui::{RuntimeSession, ThemeMode, ToolKind, WolfTheme, apply_theme, paint_tool_icon};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CenterMode {
    Designer,
    Code,
}

#[derive(Debug, Clone)]
enum PendingDelete {
    Form(usize, String),
    Module(usize, String),
    Class(usize, String),
}

pub struct WolfBasicIdeApp {
    project: IdeProject,
    center_mode: CenterMode,
    designer: FormDesignerState,
    code_editor: CodeEditorState,
    properties: PropertiesPanelState,
    bottom_dock: BottomDockState,
    running: Option<RuntimeSession>,
    console_runner: Option<IdeConsoleRunner>,
    theme_mode: ThemeMode,
    theme: WolfTheme,
    applied_theme: bool,
    status_message: String,
    persistent_error: Option<String>,
    pending_delete: Option<PendingDelete>,
    help: HelpWindowState,
    recent: RecentProjects,
    settings: IdeSettings,
    show_project_props: bool,
    show_components_gallery: bool,
    gallery_category: usize,
    gallery_filter: String,
    toolbox_filter: String,
    show_new_project: bool,
    new_proj_type: ProjectType,
    new_proj_name: String,
    new_proj_name_custom: bool,
    show_exit_prompt: bool,
    allow_close: bool,
    splash: crate::splash::SplashState,
    brand_icon: Option<egui::TextureHandle>,
    splash_logo: Option<egui::TextureHandle>,
}

impl WolfBasicIdeApp {
    pub fn new(initial_vbp: Option<PathBuf>) -> Self {
        let mut status_message = "Ready — Wolf Basic Studio".to_string();
        let mut persistent_error = None;
        let mut recent = RecentProjects::load();
        let settings = IdeSettings::load();
        let theme_mode = settings.theme;
        let project = if let Some(path) = initial_vbp {
            match IdeProject::open_vbp(&path) {
                Ok(p) => {
                    recent.record(&path);
                    status_message = format!("Opened {}", path.display());
                    p
                }
                Err(e) => {
                    persistent_error = Some(e);
                    IdeProject::new_starter()
                }
            }
        } else {
            IdeProject::new_starter()
        };

        let center_mode = match project.active {
            Some(ActiveItem::Form(_)) => CenterMode::Designer,
            _ => CenterMode::Code,
        };

        Self {
            project,
            center_mode,
            designer: FormDesignerState::default(),
            code_editor: CodeEditorState::default(),
            properties: PropertiesPanelState::default(),
            bottom_dock: BottomDockState::default(),
            running: None,
            console_runner: None,
            theme_mode,
            theme: WolfTheme::from_mode(theme_mode),
            applied_theme: false,
            status_message,
            persistent_error,
            pending_delete: None,
            help: HelpWindowState::default(),
            recent,
            settings,
            show_project_props: false,
            show_components_gallery: false,
            gallery_category: 0,
            gallery_filter: String::new(),
            toolbox_filter: String::new(),
            show_new_project: false,
            new_proj_type: ProjectType::Exe,
            new_proj_name: "WolfApp1".to_string(),
            new_proj_name_custom: false,
            show_exit_prompt: false,
            allow_close: false,
            splash: crate::splash::SplashState::new(),
            brand_icon: None,
            splash_logo: None,
        }
    }

    fn open_new_project_dialog(&mut self) {
        self.new_proj_type = ProjectType::Exe;
        self.new_proj_name = "WolfApp1".to_string();
        self.new_proj_name_custom = false;
        self.show_new_project = true;
    }

    fn create_new_project(&mut self) {
        self.stop_project();
        let name = self.new_proj_name.trim().to_string();
        match self.new_proj_type {
            ProjectType::Console => {
                self.project = IdeProject::new_console_starter_named(&name);
                self.center_mode = CenterMode::Code;
                self.status_message = format!(
                    "Created Console project `{}` (hidden component form frmConsole ready)",
                    self.project.project.name
                );
            }
            _ => {
                self.project = IdeProject::new_starter_named(&name);
                self.center_mode = CenterMode::Designer;
                self.status_message =
                    format!("Created Windowed project `{}`", self.project.project.name);
            }
        }
        self.designer.selection = DesignerSelection::Form;
        self.persistent_error = None;
        self.show_new_project = false;
    }

    fn set_theme_mode(&mut self, ctx: &egui::Context, mode: ThemeMode) {
        self.theme_mode = mode;
        self.theme = apply_theme(ctx, mode);
        self.settings.set_theme(mode);
    }

    fn add_existing_file_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Wolf Basic Files", &["frm", "bas", "cls"])
            .pick_file()
        {
            match self.project.add_existing_file(&path) {
                Ok(active) => {
                    self.persistent_error = None;
                    self.center_mode = match active {
                        ActiveItem::Form(_) => CenterMode::Designer,
                        ActiveItem::Module(_) | ActiveItem::Class(_) => CenterMode::Code,
                    };
                    self.status_message = format!("Added {}", path.display());
                }
                Err(e) => self.persistent_error = Some(e),
            }
        }
    }

    fn run_project(&mut self) {
        self.stop_project();
        self.bottom_dock.diagnostics.clear();
        self.persistent_error = None;
        let sources = self.project.to_sources();
        let args = split_command_args(&self.project.project.command_args);
        match compile_project(&sources) {
            Ok(bundle) => {
                if bundle.is_console {
                    self.bottom_dock.clear_console();
                    self.bottom_dock.push_console_system(&format!(
                        "--- Running {} (Console Mode) ---",
                        bundle.project_name
                    ));
                    self.bottom_dock.tab = BottomTab::Console;
                    self.console_runner = Some(IdeConsoleRunner::start(bundle, args));
                    self.status_message = "Running console project (F5)".to_string();
                } else {
                    let session = RuntimeSession::start_with_args(bundle, args);
                    if let Some(ref err) = session.error_banner {
                        self.persistent_error = Some(err.clone());
                    }
                    self.running = Some(session);
                    self.status_message = "Running project (F5)".to_string();
                }
            }
            Err(e) => {
                self.bottom_dock.diagnostics.push(IdeDiagnostic {
                    file: e.span.file.clone(),
                    line: e.span.line,
                    message: e.message.clone(),
                });
                self.bottom_dock.tab = BottomTab::Errors;
                self.persistent_error = Some(format!("Compile error: {e}"));
                self.status_message = "Build failed".to_string();
            }
        }
    }

    fn stop_project(&mut self) {
        if let Some(sess) = self.running.take() {
            for line in sess.host.debug_log {
                self.bottom_dock.immediate_log.push(line);
            }
            self.status_message = "Execution stopped".to_string();
        }
        if let Some(mut runner) = self.console_runner.take() {
            runner.stop();
            self.bottom_dock.push_console_system("--- Stopped by user ---");
            self.status_message = "Console execution stopped".to_string();
        }
    }

    fn open_vbp_path(&mut self, path: &Path) {
        match IdeProject::open_vbp(path) {
            Ok(p) => {
                self.center_mode = match p.active {
                    Some(ActiveItem::Form(_)) => CenterMode::Designer,
                    _ => CenterMode::Code,
                };
                self.project = p;
                self.running = None;
                self.console_runner = None;
                self.designer.selection = DesignerSelection::Form;
                self.persistent_error = None;
                self.recent.record(path);
                self.status_message = format!("Opened {}", path.display());
            }
            Err(e) => {
                if !path.exists() {
                    self.recent.remove(path);
                }
                self.persistent_error = Some(e);
            }
        }
    }

    fn show_recent_menu_items(&mut self, ui: &mut egui::Ui) {
        let entries = self.recent.entries.clone();
        if entries.is_empty() {
            ui.add_enabled(false, egui::Button::new("No recent projects"));
            return;
        }
        for path in entries {
            let label = RecentProjects::display_label(&path);
            let exists = path.exists();
            let text = if exists {
                label
            } else {
                format!("{label} (missing)")
            };
            if ui
                .button(text)
                .on_hover_text(path.display().to_string())
                .clicked()
            {
                self.open_vbp_path(&path);
                ui.close();
            }
        }
        ui.separator();
        if ui.button("Clear Recent Projects").clicked() {
            self.recent.clear();
            ui.close();
        }
    }

    fn open_project_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("VB6 / Wolf Basic Project", &["vbp"])
            .pick_file()
        {
            self.open_vbp_path(&path);
        }
    }

    fn save_project_dialog(&mut self) -> bool {
        let dir = if let Some(existing) = self.project.root_dir.clone() {
            Some(existing)
        } else {
            rfd::FileDialog::new().pick_folder()
        };
        if let Some(d) = dir {
            match self.project.save_to_dir(&d) {
                Ok(()) => {
                    if let Some(ref vbp) = self.project.vbp_path {
                        self.recent.record(vbp);
                    }
                    self.persistent_error = None;
                    self.status_message = format!("Saved project to {}", d.display());
                    return true;
                }
                Err(e) => self.persistent_error = Some(e),
            }
        }
        false
    }

    fn save_project_as_dialog(&mut self) -> bool {
        if let Some(d) = rfd::FileDialog::new().pick_folder() {
            self.project.vbp_path = None;
            match self.project.save_to_dir(&d) {
                Ok(()) => {
                    if let Some(ref vbp) = self.project.vbp_path {
                        self.recent.record(vbp);
                    }
                    self.persistent_error = None;
                    self.status_message = format!("Saved project to {}", d.display());
                    return true;
                }
                Err(e) => self.persistent_error = Some(e),
            }
        }
        false
    }

    fn request_exit(&mut self, ctx: &egui::Context) {
        if self.project.is_dirty() {
            self.show_exit_prompt = true;
        } else {
            self.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn make_executable_dialog(&mut self) {
        let sources = self.project.to_sources();
        let bundle = match compile_project(&sources) {
            Ok(b) => b,
            Err(e) => {
                self.bottom_dock.diagnostics.push(IdeDiagnostic {
                    file: e.span.file.clone(),
                    line: e.span.line,
                    message: e.message.clone(),
                });
                self.bottom_dock.tab = BottomTab::Errors;
                self.persistent_error = Some(format!("Compile error: {e}"));
                return;
            }
        };

        let default_name = if cfg!(windows) {
            format!("{}.exe", self.project.project.name)
        } else {
            self.project.project.name.clone()
        };
        let Some(dest) = rfd::FileDialog::new()
            .set_file_name(&default_name)
            .save_file()
        else {
            return;
        };

        let exe_name = if cfg!(windows) { "wb-stub.exe" } else { "wb-stub" };
        let stub = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join(exe_name)))
            .filter(|p| p.exists())
            .unwrap_or_else(|| PathBuf::from("target/debug").join(exe_name));

        if !stub.exists() {
            self.persistent_error = Some(format!(
                "Could not locate `{}` runtime stub. Run `cargo build -p wb-stub` first.",
                stub.display()
            ));
            return;
        }

        match pack_executable(&stub, &bundle, &dest) {
            Ok(()) => {
                self.persistent_error = None;
                self.status_message = format!("Built executable: {}", dest.display());
            }
            Err(e) => {
                self.persistent_error = Some(format!("Failed to build executable: {e}"));
            }
        }
    }
}

impl eframe::App for WolfBasicIdeApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if !self.applied_theme {
            self.theme = apply_theme(ui.ctx(), self.theme_mode);
            self.applied_theme = true;
        }
        crate::splash::ensure_brand_texture(ui.ctx(), &mut self.brand_icon);
        if self.splash.is_active() {
            crate::splash::ensure_splash_wordmark_texture(ui.ctx(), &mut self.splash_logo);
        }

        // Intercept window close button if unsaved changes exist
        if ui.ctx().input(|i| i.viewport().close_requested()) && !self.allow_close && self.project.is_dirty() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.show_exit_prompt = true;
        }

        // Keyboard shortcuts: F1 Help, F5 Run, Shift+F5 Stop, Ctrl+S Save, Ctrl+Z Undo, Ctrl+Y Redo
        if ui.input(|i| i.modifiers.ctrl && i.key_pressed(Key::S)) {
            self.save_project_dialog();
        }
        if ui.input(|i| i.key_pressed(Key::F1)) {
            self.help.show_help = !self.help.show_help;
        }
        if ui.input(|i| i.modifiers.ctrl && i.key_pressed(Key::T)) {
            self.show_components_gallery = !self.show_components_gallery;
        }
        if ui.input(|i| i.key_pressed(Key::F5) && i.modifiers.shift) {
            self.stop_project();
        } else if ui.input(|i| i.key_pressed(Key::F5)) {
            self.run_project();
        }
        if ui.input(|i| i.modifiers.ctrl && i.key_pressed(Key::Z)) && !ui.ctx().egui_wants_keyboard_input() {
            let _ = self.project.undo();
        }
        if ui.input(|i| i.modifiers.ctrl && i.key_pressed(Key::Y)) && !ui.ctx().egui_wants_keyboard_input() {
            let _ = self.project.redo();
        }

        // Top Menu Bar + Action Toolbar
        egui::Panel::top("ide_top_bar").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("New Project...").clicked() {
                        self.open_new_project_dialog();
                        ui.close();
                    }
                    if ui.button("Open Project (.vbp)...").clicked() {
                        self.open_project_dialog();
                        ui.close();
                    }
                    ui.menu_button("Recent Projects", |ui| {
                        self.show_recent_menu_items(ui);
                    });
                    if ui.button("Save Project (Ctrl+S)").clicked() {
                        self.save_project_dialog();
                        ui.close();
                    }
                    if ui.button("Save Project As...").clicked() {
                        self.save_project_as_dialog();
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Make Executable...").clicked() {
                        self.make_executable_dialog();
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Exit").clicked() {
                        self.request_exit(ui.ctx());
                        ui.close();
                    }
                });
                ui.menu_button("Edit", |ui| {
                    let in_code = match self.project.active {
                        Some(ActiveItem::Form(_)) => self.center_mode == CenterMode::Code,
                        Some(ActiveItem::Module(_)) | Some(ActiveItem::Class(_)) => true,
                        None => false,
                    };
                    if ui
                        .add_enabled(in_code, egui::Button::new("Cut (Ctrl+X)"))
                        .clicked()
                    {
                        self.code_editor.pending_command = Some(EditorCommand::Cut);
                        ui.close();
                    }
                    if ui
                        .add_enabled(in_code, egui::Button::new("Copy (Ctrl+C)"))
                        .clicked()
                    {
                        self.code_editor.pending_command = Some(EditorCommand::Copy);
                        ui.close();
                    }
                    if ui
                        .add_enabled(in_code, egui::Button::new("Paste (Ctrl+V)"))
                        .clicked()
                    {
                        self.code_editor.pending_command = Some(EditorCommand::Paste);
                        ui.close();
                    }
                    if ui
                        .add_enabled(in_code, egui::Button::new("Select All (Ctrl+A)"))
                        .clicked()
                    {
                        self.code_editor.pending_command = Some(EditorCommand::SelectAll);
                        ui.close();
                    }
                    if ui
                        .add_enabled(in_code, egui::Button::new("Autocomplete (Ctrl+Space)"))
                        .clicked()
                    {
                        self.code_editor.pending_command = Some(EditorCommand::TriggerAutocomplete);
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Undo Form Edit (Ctrl+Z)").clicked() {
                        let _ = self.project.undo();
                        ui.close();
                    }
                    if ui.button("Redo Form Edit (Ctrl+Y)").clicked() {
                        let _ = self.project.redo();
                        ui.close();
                    }
                });
                ui.menu_button("View", |ui| {
                    if ui
                        .add_enabled(!self.project.forms.is_empty(), egui::Button::new("Form Designer"))
                        .clicked()
                    {
                        self.center_mode = CenterMode::Designer;
                        ui.close();
                    }
                    if ui.button("Code Editor").clicked() {
                        self.center_mode = CenterMode::Code;
                        ui.close();
                    }
                    ui.separator();
                    if ui
                        .add_enabled(
                            !self.project.forms.is_empty(),
                            egui::Checkbox::new(&mut self.designer.snap_to_grid, "Snap to 8px Grid"),
                        )
                        .changed()
                    {
                        ui.close();
                    }
                    let next_mode = match self.theme_mode {
                        ThemeMode::ForgeLight => ("Switch to Forge Dark", ThemeMode::ForgeDark),
                        ThemeMode::ForgeDark => ("Switch to Forge Light", ThemeMode::ForgeLight),
                    };
                    if ui.button(next_mode.0).clicked() {
                        self.set_theme_mode(ui.ctx(), next_mode.1);
                        ui.close();
                    }
                });
                ui.menu_button("Project", |ui| {
                    if ui.button("Add Form").clicked() {
                        self.project.add_form();
                        self.center_mode = CenterMode::Designer;
                        ui.close();
                    }
                    if ui.button("Add Module").clicked() {
                        self.project.add_module();
                        self.center_mode = CenterMode::Code;
                        ui.close();
                    }
                    if ui.button("Add Class Module").clicked() {
                        self.project.add_class();
                        self.center_mode = CenterMode::Code;
                        ui.close();
                    }
                    if ui.button("Add Existing File...").clicked() {
                        self.add_existing_file_dialog();
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Components Gallery... (Ctrl+T)").clicked() {
                        self.show_components_gallery = true;
                        ui.close();
                    }
                    if ui.button("Project Properties...").clicked() {
                        self.show_project_props = true;
                        ui.close();
                    }
                });
                ui.menu_button("Run", |ui| {
                    if ui.button("Start (F5)").clicked() {
                        self.run_project();
                        ui.close();
                    }
                    if ui.button("Stop (Shift+F5)").clicked() {
                        self.stop_project();
                        ui.close();
                    }
                });
                ui.menu_button("Help", |ui| {
                    if ui.button("Wolf Basic Help (F1)").clicked() {
                        self.help.show_help = true;
                        ui.close();
                    }
                    if ui.button("About Wolf Basic Studio...").clicked() {
                        self.help.show_about = true;
                        ui.close();
                    }
                });
            });

            ui.separator();
            ui.horizontal(|ui| {
                ui.strong("Wolf Basic Studio");
                ui.separator();
                if ui.button("New").clicked() {
                    self.open_new_project_dialog();
                }
                if ui.button("Open").clicked() {
                    self.open_project_dialog();
                }
                ui.menu_button("Recent", |ui| {
                    self.show_recent_menu_items(ui);
                });
                if ui.button("Save").clicked() {
                    self.save_project_dialog();
                }
                ui.separator();
                let run_btn = egui::Button::new(
                    egui::RichText::new("Run (F5)").color(Color32::WHITE).strong(),
                )
                .fill(self.theme.brand_accent);
                if ui.add(run_btn).clicked() {
                    self.run_project();
                }
                if ui
                    .add_enabled(
                        self.running.is_some() || self.console_runner.is_some(),
                        egui::Button::new("Stop"),
                    )
                    .clicked()
                {
                    self.stop_project();
                }
                if ui.button("Make Exe").clicked() {
                    self.make_executable_dialog();
                }
                ui.separator();
                let has_forms = !self.project.forms.is_empty();
                ui.add_enabled_ui(has_forms, |ui| {
                    ui.selectable_value(&mut self.center_mode, CenterMode::Designer, "Form");
                });
                ui.selectable_value(&mut self.center_mode, CenterMode::Code, "Code");
                ui.separator();
                ui.add_enabled(has_forms, egui::Checkbox::new(&mut self.designer.snap_to_grid, "Grid Snap"));
                let theme_lbl = match self.theme_mode {
                    ThemeMode::ForgeLight => "Dark",
                    ThemeMode::ForgeDark => "Light",
                };
                if ui.button(theme_lbl).clicked() {
                    let next = match self.theme_mode {
                        ThemeMode::ForgeLight => ThemeMode::ForgeDark,
                        ThemeMode::ForgeDark => ThemeMode::ForgeLight,
                    };
                    self.set_theme_mode(ui.ctx(), next);
                }
            });
        });

        // Persistent, non-auto-dismissing error banner (accessibility & UX rule)
        if let Some(err_text) = self.persistent_error.clone() {
            egui::Panel::top("ide_error_banner").show(ui, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgb(0x45, 0x16, 0x16))
                    .stroke(Stroke::new(1.0, self.theme.danger))
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.colored_label(Color32::WHITE, err_text);
                            if ui.button("Dismiss").clicked() {
                                self.persistent_error = None;
                            }
                        });
                    });
            });
        }

        // Bottom Status Bar
        egui::Panel::bottom("ide_status_bar").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status_message);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.colored_label(
                        self.theme.text_secondary,
                        format!("© 2026 {COPYRIGHT_HOLDER}"),
                    );
                    ui.separator();
                    if ui.small_button("Help (F1)").clicked() {
                        self.help.show_help = true;
                    }
                    ui.separator();
                    ui.colored_label(
                        self.theme.text_secondary,
                        format!(
                            "Project: {} ({})",
                            self.project.project.name,
                            if self.project.is_console() { "Console" } else { "Windowed" }
                        ),
                    );
                });
            });
        });

        // Left Toolbox (Console apps show non-visual component controls for hidden component forms)
        egui::Panel::left("ide_toolbox")
            .default_size(172.0)
            .resizable(true)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.strong("Toolbox");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button("All...")
                            .on_hover_text("Open Components Gallery (Ctrl+T)")
                            .clicked()
                        {
                            self.show_components_gallery = true;
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.toolbox_filter)
                            .hint_text("Filter tools...")
                            .desired_width((ui.available_width() - 24.0).max(60.0)),
                    );
                    if !self.toolbox_filter.is_empty() && ui.small_button("x").clicked() {
                        self.toolbox_filter.clear();
                    }
                });
                if self.project.is_console() {
                    ui.colored_label(
                        self.theme.text_secondary,
                        "Non-visual components run on hidden form without opening a window.",
                    );
                }
                ui.separator();
                let filter_low = self.toolbox_filter.trim().to_ascii_lowercase();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let console_sections: &[(&str, bool, &[ToolKind])] = &[
                        (
                            "Console Components",
                            true,
                            &[
                                ToolKind::Pointer,
                                ToolKind::Timer,
                                ToolKind::DataControl,
                                ToolKind::WebBrowser,
                                ToolKind::Inet,
                                ToolKind::Winsock,
                            ],
                        ),
                        (
                            "Wolf.* Net & Mail",
                            true,
                            &[
                                ToolKind::WolfHttp,
                                ToolKind::WolfHttpRequest,
                                ToolKind::WolfFtp,
                                ToolKind::WolfMailMan,
                                ToolKind::WolfEmail,
                            ],
                        ),
                        (
                            "Wolf.* Data & Formats",
                            true,
                            &[
                                ToolKind::WolfJsonObject,
                                ToolKind::WolfJsonArray,
                                ToolKind::WolfXml,
                                ToolKind::WolfCsv,
                                ToolKind::WolfStringBuilder,
                                ToolKind::WolfBinData,
                                ToolKind::WolfGlobal,
                            ],
                        ),
                        (
                            "Wolf.* Crypto & Zip",
                            true,
                            &[
                                ToolKind::WolfCrypt,
                                ToolKind::WolfJwt,
                                ToolKind::WolfZip,
                                ToolKind::WolfGzip,
                            ],
                        ),
                    ];
                    let windowed_sections: &[(&str, bool, &[ToolKind])] = &[
                        (
                            "Standard",
                            true,
                            &[
                                ToolKind::Pointer,
                                ToolKind::CommandButton,
                                ToolKind::Label,
                                ToolKind::TextBox,
                                ToolKind::CheckBox,
                                ToolKind::OptionButton,
                                ToolKind::ListBox,
                                ToolKind::ComboBox,
                                ToolKind::Frame,
                                ToolKind::PictureBox,
                                ToolKind::Timer,
                                ToolKind::Shape,
                                ToolKind::Line,
                                ToolKind::HScrollBar,
                                ToolKind::VScrollBar,
                            ],
                        ),
                        (
                            "Data & Views",
                            true,
                            &[
                                ToolKind::DataControl,
                                ToolKind::FlexGrid,
                                ToolKind::DataGrid,
                                ToolKind::ListView,
                                ToolKind::TreeView,
                                ToolKind::ProgressBar,
                                ToolKind::Slider,
                                ToolKind::TabStrip,
                                ToolKind::StatusBar,
                            ],
                        ),
                        (
                            "Internet & System",
                            true,
                            &[
                                ToolKind::WebBrowser,
                                ToolKind::Inet,
                                ToolKind::Winsock,
                                ToolKind::CommonDialog,
                            ],
                        ),
                        (
                            "Wolf.* Net & Mail",
                            true,
                            &[
                                ToolKind::WolfHttp,
                                ToolKind::WolfHttpRequest,
                                ToolKind::WolfFtp,
                                ToolKind::WolfMailMan,
                                ToolKind::WolfEmail,
                            ],
                        ),
                        (
                            "Wolf.* Data & Formats",
                            true,
                            &[
                                ToolKind::WolfJsonObject,
                                ToolKind::WolfJsonArray,
                                ToolKind::WolfXml,
                                ToolKind::WolfCsv,
                                ToolKind::WolfStringBuilder,
                                ToolKind::WolfBinData,
                                ToolKind::WolfGlobal,
                            ],
                        ),
                        (
                            "Wolf.* Crypto & Zip",
                            true,
                            &[
                                ToolKind::WolfCrypt,
                                ToolKind::WolfJwt,
                                ToolKind::WolfZip,
                                ToolKind::WolfGzip,
                            ],
                        ),
                    ];
                    let sections = if self.project.is_console() {
                        console_sections
                    } else {
                        windowed_sections
                    };
                    let mut any_shown = false;
                    for (heading, default_open, tools) in sections {
                        let visible_tools: Vec<ToolKind> = tools
                            .iter()
                            .copied()
                            .filter(|t| {
                                filter_low.is_empty()
                                    || t.label().to_ascii_lowercase().contains(&filter_low)
                                    || t.vb_type().to_ascii_lowercase().contains(&filter_low)
                                    || t.summary().to_ascii_lowercase().contains(&filter_low)
                            })
                            .collect();
                        if visible_tools.is_empty() {
                            continue;
                        }
                        any_shown = true;
                        egui::CollapsingHeader::new(*heading)
                            .default_open(*default_open)
                            .open(if filter_low.is_empty() { None } else { Some(true) })
                            .show(ui, |ui| {
                                for tool in visible_tools {
                                    let selected = self.designer.active_tool == tool;
                                    let (rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 24.0),
                                        egui::Sense::click(),
                                    );
                                    let bg = if selected {
                                        self.theme.selection_accent
                                    } else if resp.hovered() {
                                        self.theme.recessed_bg
                                    } else {
                                        Color32::TRANSPARENT
                                    };
                                    if bg != Color32::TRANSPARENT {
                                        ui.painter().rect_filled(rect, CornerRadius::same(3), bg);
                                    }
                                    let icon_rect = egui::Rect::from_min_size(
                                        rect.left_top() + Vec2::new(4.0, 2.0),
                                        Vec2::splat(20.0),
                                    );
                                    let ink = if selected {
                                        Color32::WHITE
                                    } else {
                                        self.theme.text_primary
                                    };
                                    let acc = if selected {
                                        Color32::WHITE
                                    } else {
                                        self.theme.brand_accent
                                    };
                                    paint_tool_icon(ui.painter(), icon_rect, tool, ink, acc);
                                    ui.painter().text(
                                        egui::Pos2::new(icon_rect.right() + 6.0, rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        tool.label(),
                                        egui::FontId::proportional(12.5),
                                        ink,
                                    );
                                    let tip = if tool.vb_type().is_empty() {
                                        tool.summary().to_string()
                                    } else {
                                        format!("{} — {}", tool.vb_type(), tool.summary())
                                    };
                                    if resp.on_hover_text(tip).clicked() {
                                        self.designer.active_tool = tool;
                                        self.center_mode = CenterMode::Designer;
                                    }
                                }
                            });
                        ui.add_space(2.0);
                    }
                    if !any_shown {
                        ui.colored_label(self.theme.text_secondary, "No matching tools.");
                        if ui.small_button("Clear filter").clicked() {
                            self.toolbox_filter.clear();
                        }
                    }
                });
            });

        // Right Dock: Project Explorer + Properties/Events Window
        egui::Panel::right("ide_right_dock")
            .default_size(276.0)
            .resizable(true)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.strong("Project Explorer");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Props").clicked() {
                            self.show_project_props = true;
                        }
                    });
                });
                let is_console = self.project.is_console();
                if is_console {
                    ui.colored_label(self.theme.brand_accent, "Console App (Sub Main)");
                }
                ui.horizontal(|ui| {
                    if ui.small_button("+ Form").clicked() {
                        self.project.add_form();
                        self.center_mode = CenterMode::Designer;
                    }
                    if ui.small_button("+ Module").clicked() {
                        self.project.add_module();
                        self.center_mode = CenterMode::Code;
                    }
                    if ui.small_button("+ Class").clicked() {
                        self.project.add_class();
                        self.center_mode = CenterMode::Code;
                    }
                });
                ui.separator();

                egui::ScrollArea::vertical()
                    .id_salt("proj_tree_scroll")
                    .max_height(195.0)
                    .show(ui, |ui| {
                        egui::CollapsingHeader::new(format!("Forms ({})", self.project.forms.len()))
                            .default_open(true)
                            .show(ui, |ui| {
                                for idx in 0..self.project.forms.len() {
                                    let name = self.project.forms[idx].form.name.clone();
                                    let dirty = if self.project.forms[idx].dirty { "*" } else { "" };
                                    let hidden_tag = if is_console { " (hidden)" } else { "" };
                                    let is_sel = self.project.active == Some(ActiveItem::Form(idx));
                                    ui.horizontal(|ui| {
                                        if ui
                                            .selectable_label(is_sel, format!("{name}{hidden_tag}{dirty}"))
                                            .clicked()
                                        {
                                            self.project.active = Some(ActiveItem::Form(idx));
                                            self.designer.selection = DesignerSelection::Form;
                                        }
                                        if (self.project.forms.len() > 1 || is_console)
                                            && ui.small_button("x").clicked()
                                        {
                                            self.pending_delete = Some(PendingDelete::Form(idx, name));
                                        }
                                    });
                                }
                            });

                        egui::CollapsingHeader::new(format!("Modules ({})", self.project.modules.len()))
                            .default_open(true)
                            .show(ui, |ui| {
                                for idx in 0..self.project.modules.len() {
                                    let name = self.project.modules[idx].module.name.clone();
                                    let dirty = if self.project.modules[idx].dirty { "*" } else { "" };
                                    let is_sel = self.project.active == Some(ActiveItem::Module(idx));
                                    ui.horizontal(|ui| {
                                        if ui
                                            .selectable_label(is_sel, format!("{name}{dirty}"))
                                            .clicked()
                                        {
                                            self.project.active = Some(ActiveItem::Module(idx));
                                            self.center_mode = CenterMode::Code;
                                        }
                                        if ui.small_button("x").clicked() {
                                            self.pending_delete = Some(PendingDelete::Module(idx, name));
                                        }
                                    });
                                }
                            });

                        egui::CollapsingHeader::new(format!("Class Modules ({})", self.project.classes.len()))
                            .default_open(true)
                            .show(ui, |ui| {
                                for idx in 0..self.project.classes.len() {
                                    let name = self.project.classes[idx].module.name.clone();
                                    let dirty = if self.project.classes[idx].dirty { "*" } else { "" };
                                    let is_sel = self.project.active == Some(ActiveItem::Class(idx));
                                    ui.horizontal(|ui| {
                                        if ui
                                            .selectable_label(is_sel, format!("{name}{dirty}"))
                                            .clicked()
                                        {
                                            self.project.active = Some(ActiveItem::Class(idx));
                                            self.center_mode = CenterMode::Code;
                                        }
                                        if ui.small_button("x").clicked() {
                                            self.pending_delete = Some(PendingDelete::Class(idx, name));
                                        }
                                    });
                                }
                            });
                    });

                ui.separator();
                ui.strong("Inspector");
                if let Some(jump_line) = self.properties.show(
                    ui,
                    &mut self.project,
                    &mut self.designer.selection,
                    &self.theme,
                ) {
                    self.center_mode = CenterMode::Code;
                    self.code_editor.scroll_to_line = Some(jump_line);
                }
            });

        // Bottom Dock: Immediate Window & Errors
        egui::Panel::bottom("ide_bottom_dock")
            .default_size(150.0)
            .min_size(80.0)
            .max_size(520.0)
            .resizable(true)
            .show(ui, |ui| {
                let sources = self.project.to_sources();
                if let Some(diag) = self.bottom_dock.show(
                    ui,
                    &self.theme,
                    &mut self.running,
                    self.console_runner.as_ref(),
                    &sources,
                ) {
                    // Jump to file from diagnostic click
                    if let Some(fidx) = self
                        .project
                        .forms
                        .iter()
                        .position(|f| f.rel_path.eq_ignore_ascii_case(&diag.file))
                    {
                        self.project.active = Some(ActiveItem::Form(fidx));
                        self.center_mode = CenterMode::Code;
                        self.code_editor.scroll_to_line = Some(diag.line);
                    } else if let Some(midx) = self
                        .project
                        .modules
                        .iter()
                        .position(|m| m.rel_path.eq_ignore_ascii_case(&diag.file))
                    {
                        self.project.active = Some(ActiveItem::Module(midx));
                        self.center_mode = CenterMode::Code;
                        self.code_editor.scroll_to_line = Some(diag.line);
                    } else if let Some(cidx) = self
                        .project
                        .classes
                        .iter()
                        .position(|c| c.rel_path.eq_ignore_ascii_case(&diag.file))
                    {
                        self.project.active = Some(ActiveItem::Class(cidx));
                        self.center_mode = CenterMode::Code;
                        self.code_editor.scroll_to_line = Some(diag.line);
                    }
                }
            });

        // Center Workspace: Form Designer or Code Editor
        egui::CentralPanel::default().show(ui, |ui| {
            match self.project.active.clone() {
                Some(ActiveItem::Form(fidx)) => match self.center_mode {
                    CenterMode::Designer => {
                        if let DesignerAction::JumpToCode { line } =
                            self.designer.show(ui, &mut self.project, fidx, &self.theme)
                        {
                            self.center_mode = CenterMode::Code;
                            self.code_editor.scroll_to_line = Some(line);
                        }
                    }
                    CenterMode::Code => {
                        self.code_editor
                            .show_form_code(ui, &mut self.project, fidx, &self.theme);
                    }
                },
                Some(ActiveItem::Module(midx)) => {
                    self.code_editor.show_module_code(
                        ui,
                        &mut self.project,
                        midx,
                        false,
                        &[],
                        &self.theme,
                    );
                }
                Some(ActiveItem::Class(cidx)) => {
                    let we_vars = self
                        .project
                        .classes
                        .get(cidx)
                        .map(|e| find_withevents_vars(&e.module.code))
                        .unwrap_or_default();
                    let we_events: Vec<(String, Vec<(String, String)>)> = we_vars
                        .into_iter()
                        .map(|(v, ty)| {
                            let evs = self.project.class_events_for(&ty);
                            (v, evs)
                        })
                        .collect();
                    self.code_editor.show_module_code(
                        ui,
                        &mut self.project,
                        cidx,
                        true,
                        &we_events,
                        &self.theme,
                    );
                }
                None => {
                    let is_console = self.project.is_console();
                    ui.centered_and_justified(|ui| {
                        ui.vertical_centered(|ui| {
                            if is_console {
                                ui.heading("No Modules Open");
                                ui.label("Create a Standard Module (.bas) with Sub Main() to build your console app.");
                                if ui.button("Add Module").clicked() {
                                    self.project.add_module();
                                    self.center_mode = CenterMode::Code;
                                }
                            } else {
                                ui.heading("No Forms or Modules Open");
                                ui.label("Create a new Form or Module to start designing your Wolf Basic app.");
                                ui.horizontal(|ui| {
                                    if ui.button("Add Form").clicked() {
                                        self.project.add_form();
                                        self.center_mode = CenterMode::Designer;
                                    }
                                    if ui.button("Add Module").clicked() {
                                        self.project.add_module();
                                        self.center_mode = CenterMode::Code;
                                    }
                                });
                            }
                        });
                    });
                }
            }
        });

        // Live F5 Runner Window (embedded inside Wolf Basic Studio)
        let mut stop_requested = false;
        if let Some(sess) = self.running.as_mut() {
            sess.render_embedded(ui, &self.theme);
            if !sess.host.debug_log.is_empty() {
                let drained = std::mem::take(&mut sess.host.debug_log);
                self.bottom_dock.immediate_log.extend(drained);
            }
            if sess.vm.ended {
                stop_requested = true;
            }
        }
        if stop_requested {
            self.stop_project();
        }

        // Poll background Console Application runner
        let mut console_finished = false;
        if let Some(runner) = self.console_runner.as_mut() {
            for ev in runner.drain_events() {
                match ev {
                    ConsoleEvent::StdoutWrite(s) => self.bottom_dock.push_console_write(&s),
                    ConsoleEvent::StdoutLine(s) => self.bottom_dock.push_console_line(&s),
                    ConsoleEvent::StderrLine(s) => self.bottom_dock.push_console_error(&s),
                    ConsoleEvent::DebugLine(s) => self.bottom_dock.immediate_log.push(s),
                    ConsoleEvent::Clear => self.bottom_dock.clear_console(),
                    ConsoleEvent::Finished { exit_code, error } => {
                        if let Some(err) = error {
                            self.bottom_dock
                                .push_console_error(&format!("Runtime error: {err}"));
                            self.persistent_error = Some(format!("Runtime error: {err}"));
                            self.status_message = "Console app exited with error".to_string();
                        } else {
                            self.bottom_dock
                                .push_console_system(&format!("--- Exited with code {exit_code} ---"));
                            self.status_message =
                                format!("Console app finished (exit code {exit_code})");
                        }
                        console_finished = true;
                    }
                }
            }
            if !console_finished {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(40));
            }
        }
        if console_finished {
            self.console_runner = None;
        }

        // Destructive Remove Confirmation Dialog (Cancel left, Remove right with gap)
        if let Some(pending) = self.pending_delete.clone() {
            let item_label = match &pending {
                PendingDelete::Form(_, n) => format!("form `{n}`"),
                PendingDelete::Module(_, n) => format!("module `{n}`"),
                PendingDelete::Class(_, n) => format!("class `{n}`"),
            };
            let mut close = false;
            egui::Window::new("Confirm Remove")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ui.ctx(), |ui| {
                    ui.label(format!("Remove {item_label} from this project?"));
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                        ui.add_space(32.0);
                        let del_btn = egui::Button::new(
                            egui::RichText::new("Remove").color(Color32::WHITE),
                        )
                        .fill(self.theme.danger);
                        if ui.add(del_btn).clicked() {
                            match pending {
                                PendingDelete::Form(i, _) if i < self.project.forms.len() => {
                                    self.project.forms.remove(i);
                                    self.project.project_dirty = true;
                                    self.project.active = self.project.fallback_active();
                                }
                                PendingDelete::Module(i, _) if i < self.project.modules.len() => {
                                    self.project.modules.remove(i);
                                    self.project.project_dirty = true;
                                    self.project.active = self.project.fallback_active();
                                }
                                PendingDelete::Class(i, _) if i < self.project.classes.len() => {
                                    self.project.classes.remove(i);
                                    self.project.project_dirty = true;
                                    self.project.active = self.project.fallback_active();
                                }
                                _ => {}
                            }
                            self.center_mode = match self.project.active {
                                Some(ActiveItem::Form(_)) => CenterMode::Designer,
                                _ => CenterMode::Code,
                            };
                            close = true;
                        }
                    });
                });
            if ui.input(|i| i.key_pressed(Key::Escape)) || close {
                self.pending_delete = None;
            }
        }

        // Project Properties Modal
        if self.show_project_props {
            let mut open = self.show_project_props;
            egui::Window::new("Project Properties")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ui.ctx(), |ui| {
                    ui.set_min_width(380.0);
                    egui::Grid::new("proj_props_modal_grid")
                        .num_columns(2)
                        .spacing([12.0, 8.0])
                        .show(ui, |ui| {
                            ui.label("Project Type:");
                            egui::ComboBox::from_id_salt("proj_type_combo")
                                .selected_text(self.project.project.project_type.display_label())
                                .show_ui(ui, |ui| {
                                    if ui
                                        .selectable_label(
                                            self.project.project.project_type == ProjectType::Exe,
                                            ProjectType::Exe.display_label(),
                                        )
                                        .clicked()
                                    {
                                        self.project.project.project_type = ProjectType::Exe;
                                        self.project.project_dirty = true;
                                    }
                                    if ui
                                        .selectable_label(
                                            self.project.project.project_type == ProjectType::Console,
                                            ProjectType::Console.display_label(),
                                        )
                                        .clicked()
                                    {
                                        self.project.project.project_type = ProjectType::Console;
                                        self.project.project.startup = "Sub Main".to_string();
                                        self.project.project_dirty = true;
                                        if self.project.modules.is_empty() {
                                            self.project.add_module();
                                        } else if matches!(self.project.active, Some(ActiveItem::Form(_)) | None) {
                                            self.project.active = Some(ActiveItem::Module(0));
                                        }
                                        self.center_mode = CenterMode::Code;
                                    }
                                });
                            ui.end_row();

                            ui.label("Project Name:");
                            if ui.text_edit_singleline(&mut self.project.project.name).changed() {
                                self.project.project_dirty = true;
                            }
                            ui.end_row();

                            ui.label("Title:");
                            if ui.text_edit_singleline(&mut self.project.project.title).changed() {
                                self.project.project_dirty = true;
                            }
                            ui.end_row();

                            ui.label("Startup Object:");
                            egui::ComboBox::from_id_salt("proj_startup_combo")
                                .selected_text(&self.project.project.startup)
                                .show_ui(ui, |ui| {
                                    if !self.project.is_console() {
                                        for f in &self.project.forms {
                                            let fnm = &f.form.name;
                                            if ui
                                                .selectable_value(
                                                    &mut self.project.project.startup,
                                                    fnm.clone(),
                                                    fnm,
                                                )
                                                .changed()
                                            {
                                                self.project.project_dirty = true;
                                            }
                                        }
                                    }
                                    if ui
                                        .selectable_value(
                                            &mut self.project.project.startup,
                                            "Sub Main".to_string(),
                                            "Sub Main",
                                        )
                                        .changed()
                                    {
                                        self.project.project_dirty = true;
                                    }
                                });
                            ui.end_row();

                            ui.label("Command Line Args:");
                            if ui
                                .add(
                                    egui::TextEdit::singleline(
                                        &mut self.project.project.command_args,
                                    )
                                    .hint_text("e.g. --verbose \"input.log\""),
                                )
                                .changed()
                            {
                                self.project.project_dirty = true;
                            }
                            ui.end_row();
                        });
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("OK").clicked() {
                                self.show_project_props = false;
                            }
                        });
                    });
                });
            if !open || ui.input(|i| i.key_pressed(Key::Escape)) {
                self.show_project_props = false;
            }
        }

        // Save Changes Before Exiting Modal
        if self.show_exit_prompt {
            let mut close_prompt = false;
            egui::Window::new("Save Changes Before Exiting?")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ui.ctx(), |ui| {
                    ui.label(format!(
                        "Project `{}` has unsaved changes. Save project before exiting?",
                        self.project.project.name
                    ));
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            close_prompt = true;
                        }
                        ui.add_space(16.0);
                        if ui.button("Discard & Exit").clicked() {
                            self.allow_close = true;
                            close_prompt = true;
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        ui.add_space(8.0);
                        let save_btn = egui::Button::new(
                            egui::RichText::new("Save & Exit").color(Color32::WHITE).strong(),
                        )
                        .fill(self.theme.brand_accent);
                        if ui.add(save_btn).clicked() && self.save_project_dialog() {
                            self.allow_close = true;
                            close_prompt = true;
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                });
            if ui.input(|i| i.key_pressed(Key::Escape)) || close_prompt {
                self.show_exit_prompt = false;
            }
        }

        // New Project Modal Dialog
        if self.show_new_project {
            let mut open = self.show_new_project;
            let mut create_now = false;
            egui::Window::new("New Project")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ui.ctx(), |ui| {
                    ui.set_min_width(480.0);
                    ui.label("Choose the type of Wolf Basic project to create:");
                    ui.add_space(8.0);

                    ui.columns(2, |cols| {
                        let choices = [
                            (
                                ProjectType::Exe,
                                "Standard Exe (Windowed)",
                                "Desktop GUI application with visible Form Designer windows, buttons, grids, menus, and dialogs.",
                                "WolfApp1",
                            ),
                            (
                                ProjectType::Console,
                                "Console Application (No Windows)",
                                "Terminal / service application with Sub Main() start routine, args & env vars, plus a hidden Form for Timer, Data, Inet & Winsock.",
                                "WolfConsole1",
                            ),
                        ];

                        for (idx, (ptype, title, desc, def_name)) in choices.into_iter().enumerate() {
                            let selected = self.new_proj_type == ptype;
                            let stroke = if selected {
                                Stroke::new(2.0, self.theme.brand_accent)
                            } else {
                                Stroke::new(1.0, self.theme.border)
                            };
                            let fill = if selected {
                                self.theme.recessed_bg
                            } else {
                                Color32::TRANSPARENT
                            };
                            let resp = cols[idx]
                                .scope(|ui| {
                                    egui::Frame::new()
                                        .fill(fill)
                                        .stroke(stroke)
                                        .corner_radius(CornerRadius::same(6))
                                        .inner_margin(10.0)
                                        .show(ui, |ui| {
                                            ui.set_min_height(104.0);
                                            ui.strong(title);
                                            ui.add_space(4.0);
                                            ui.colored_label(self.theme.text_secondary, desc);
                                        })
                                        .response
                                })
                                .inner
                                .interact(egui::Sense::click());
                            if resp.clicked() {
                                self.new_proj_type = ptype;
                                if !self.new_proj_name_custom {
                                    self.new_proj_name = def_name.to_string();
                                }
                            }
                            if resp.double_clicked() {
                                self.new_proj_type = ptype;
                                if !self.new_proj_name_custom {
                                    self.new_proj_name = def_name.to_string();
                                }
                                create_now = true;
                            }
                        }
                    });

                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.label("Project Name:");
                        let name_resp = ui.add(
                            egui::TextEdit::singleline(&mut self.new_proj_name)
                                .desired_width(240.0),
                        );
                        if name_resp.changed() {
                            self.new_proj_name_custom = true;
                        }
                        if name_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            create_now = true;
                        }
                    });

                    if self.project.is_dirty() {
                        ui.add_space(6.0);
                        ui.colored_label(
                            self.theme.brand_accent,
                            "Note: Current project has unsaved changes that will be replaced.",
                        );
                    }

                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            self.show_new_project = false;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let create_btn = egui::Button::new(
                                egui::RichText::new("Create Project")
                                    .color(Color32::WHITE)
                                    .strong(),
                            )
                            .fill(self.theme.brand_accent);
                            if ui.add(create_btn).clicked() {
                                create_now = true;
                            }
                        });
                    });
                });
            if create_now {
                self.create_new_project();
            } else if !open || ui.input(|i| i.key_pressed(Key::Escape)) {
                self.show_new_project = false;
            }
        }

        // Components Gallery Modal (Ctrl+T)
        if self.show_components_gallery {
            let mut open = self.show_components_gallery;
            let mut add_to_form: Option<ToolKind> = None;
            let mut select_tool: Option<ToolKind> = None;
            const CATS: &[(&str, &[ToolKind])] = &[
                (
                    "All Components",
                    &[
                        ToolKind::CommandButton,
                        ToolKind::Label,
                        ToolKind::TextBox,
                        ToolKind::CheckBox,
                        ToolKind::OptionButton,
                        ToolKind::ListBox,
                        ToolKind::ComboBox,
                        ToolKind::Frame,
                        ToolKind::PictureBox,
                        ToolKind::Timer,
                        ToolKind::Shape,
                        ToolKind::Line,
                        ToolKind::HScrollBar,
                        ToolKind::VScrollBar,
                        ToolKind::DataControl,
                        ToolKind::FlexGrid,
                        ToolKind::DataGrid,
                        ToolKind::ListView,
                        ToolKind::TreeView,
                        ToolKind::ProgressBar,
                        ToolKind::Slider,
                        ToolKind::TabStrip,
                        ToolKind::StatusBar,
                        ToolKind::WebBrowser,
                        ToolKind::Inet,
                        ToolKind::Winsock,
                        ToolKind::CommonDialog,
                        ToolKind::WolfHttp,
                        ToolKind::WolfHttpRequest,
                        ToolKind::WolfFtp,
                        ToolKind::WolfMailMan,
                        ToolKind::WolfEmail,
                        ToolKind::WolfJsonObject,
                        ToolKind::WolfJsonArray,
                        ToolKind::WolfXml,
                        ToolKind::WolfCsv,
                        ToolKind::WolfStringBuilder,
                        ToolKind::WolfBinData,
                        ToolKind::WolfGlobal,
                        ToolKind::WolfCrypt,
                        ToolKind::WolfJwt,
                        ToolKind::WolfZip,
                        ToolKind::WolfGzip,
                    ],
                ),
                (
                    "Wolf.* Enterprise Suite",
                    &[
                        ToolKind::WolfHttp,
                        ToolKind::WolfHttpRequest,
                        ToolKind::WolfFtp,
                        ToolKind::WolfMailMan,
                        ToolKind::WolfEmail,
                        ToolKind::WolfJsonObject,
                        ToolKind::WolfJsonArray,
                        ToolKind::WolfXml,
                        ToolKind::WolfCsv,
                        ToolKind::WolfStringBuilder,
                        ToolKind::WolfBinData,
                        ToolKind::WolfGlobal,
                        ToolKind::WolfCrypt,
                        ToolKind::WolfJwt,
                        ToolKind::WolfZip,
                        ToolKind::WolfGzip,
                    ],
                ),
                (
                    "Standard Controls",
                    &[
                        ToolKind::CommandButton,
                        ToolKind::Label,
                        ToolKind::TextBox,
                        ToolKind::CheckBox,
                        ToolKind::OptionButton,
                        ToolKind::ListBox,
                        ToolKind::ComboBox,
                        ToolKind::Frame,
                        ToolKind::PictureBox,
                        ToolKind::Timer,
                        ToolKind::Shape,
                        ToolKind::Line,
                        ToolKind::HScrollBar,
                        ToolKind::VScrollBar,
                    ],
                ),
                (
                    "Data & Views",
                    &[
                        ToolKind::DataControl,
                        ToolKind::FlexGrid,
                        ToolKind::DataGrid,
                        ToolKind::ListView,
                        ToolKind::TreeView,
                        ToolKind::ProgressBar,
                        ToolKind::Slider,
                        ToolKind::TabStrip,
                        ToolKind::StatusBar,
                    ],
                ),
                (
                    "Internet & System",
                    &[
                        ToolKind::WebBrowser,
                        ToolKind::Inet,
                        ToolKind::Winsock,
                        ToolKind::CommonDialog,
                    ],
                ),
            ];
            let has_active_form = !self.project.forms.is_empty();
            egui::Window::new("Components Gallery")
                .open(&mut open)
                .collapsible(false)
                .resizable(true)
                .default_size([640.0, 440.0])
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ui.ctx(), |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Search:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.gallery_filter)
                                .hint_text("Filter by name, ProgID (e.g. Wolf.Http), or capability...")
                                .desired_width((ui.available_width() - 32.0).max(160.0)),
                        );
                        if !self.gallery_filter.is_empty() && ui.small_button("x").clicked() {
                            self.gallery_filter.clear();
                        }
                    });
                    ui.separator();
                    let q_low = self.gallery_filter.trim().to_ascii_lowercase();
                    ui.columns(2, |cols| {
                        cols[0].set_max_width(180.0);
                        cols[0].strong("Categories");
                        cols[0].add_space(4.0);
                        for (ci, (name, items)) in CATS.iter().enumerate() {
                            let label = format!("{name} ({})", items.len());
                            if cols[0]
                                .selectable_label(self.gallery_category == ci, label)
                                .clicked()
                            {
                                self.gallery_category = ci;
                            }
                        }

                        cols[1].strong(CATS[self.gallery_category.min(CATS.len() - 1)].0);
                        cols[1].add_space(4.0);
                        let list = CATS[self.gallery_category.min(CATS.len() - 1)].1;
                        egui::ScrollArea::vertical()
                            .id_salt("gallery_list_scroll")
                            .max_height(330.0)
                            .show(&mut cols[1], |ui| {
                                let mut found = false;
                                for &tool in list {
                                    if !q_low.is_empty()
                                        && !tool.label().to_ascii_lowercase().contains(&q_low)
                                        && !tool.vb_type().to_ascii_lowercase().contains(&q_low)
                                        && !tool.summary().to_ascii_lowercase().contains(&q_low)
                                    {
                                        continue;
                                    }
                                    found = true;
                                    egui::Frame::new()
                                        .fill(self.theme.recessed_bg)
                                        .stroke(Stroke::new(1.0, self.theme.border))
                                        .corner_radius(CornerRadius::same(4))
                                        .inner_margin(6.0)
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                let (ir, _) = ui.allocate_exact_size(
                                                    Vec2::splat(24.0),
                                                    egui::Sense::hover(),
                                                );
                                                paint_tool_icon(
                                                    ui.painter(),
                                                    ir,
                                                    tool,
                                                    self.theme.text_primary,
                                                    self.theme.brand_accent,
                                                );
                                                ui.vertical(|ui| {
                                                    ui.horizontal(|ui| {
                                                        ui.strong(tool.vb_type());
                                                        if tool.is_non_visual() {
                                                            ui.colored_label(
                                                                self.theme.text_secondary,
                                                                "(non-visual)",
                                                            );
                                                        }
                                                    });
                                                    ui.colored_label(
                                                        self.theme.text_secondary,
                                                        tool.summary(),
                                                    );
                                                });
                                            });
                                            ui.horizontal(|ui| {
                                                if ui.small_button("Select Tool").clicked() {
                                                    select_tool = Some(tool);
                                                }
                                                let add_btn = egui::Button::new(
                                                    egui::RichText::new("Add to Form")
                                                        .color(Color32::WHITE),
                                                )
                                                .fill(self.theme.brand_accent);
                                                if ui
                                                    .add_enabled(has_active_form, add_btn)
                                                    .clicked()
                                                {
                                                    add_to_form = Some(tool);
                                                }
                                            });
                                        });
                                    ui.add_space(4.0);
                                }
                                if !found {
                                    ui.colored_label(
                                        self.theme.text_secondary,
                                        "No components match your search.",
                                    );
                                }
                            });
                    });
                });
            if let Some(tool) = select_tool {
                self.designer.active_tool = tool;
                self.center_mode = CenterMode::Designer;
                self.show_components_gallery = false;
                self.status_message = format!(
                    "Selected {} — click on the Form Designer to place it",
                    tool.vb_type()
                );
            } else if let Some(tool) = add_to_form {
                let target_fidx = match self.project.active {
                    Some(ActiveItem::Form(i)) => i,
                    _ => {
                        self.project.active = Some(ActiveItem::Form(0));
                        0
                    }
                };
                if target_fidx < self.project.forms.len() {
                    self.project.push_undo();
                    let entry = &mut self.project.forms[target_fidx];
                    let non_vis_count = entry
                        .form
                        .flat_controls_meta()
                        .iter()
                        .filter(|(_, _, ty, _, _)| {
                            ToolKind::from_control_type(ty)
                                .is_some_and(ToolKind::is_non_visual)
                        })
                        .count();
                    let col = (non_vis_count % 6) as f32;
                    let row = (non_vis_count / 6) as f32;
                    let sz = tool.default_size_px();
                    let x = 16.0 + col * 48.0;
                    let y = 16.0 + row * 48.0;
                    let new_ctrl =
                        crate::designer::create_new_control(entry, tool, x, y, sz.x, sz.y);
                    let cname = new_ctrl.name.clone();
                    entry.form.controls.push(new_ctrl);
                    entry.dirty = true;
                    let new_idx = entry.form.flat_controls_meta().len().saturating_sub(1);
                    self.designer.selection = DesignerSelection::Control(new_idx);
                    self.designer.active_tool = ToolKind::Pointer;
                    self.center_mode = CenterMode::Designer;
                    self.status_message = format!("Added {cname} ({})", tool.vb_type());
                }
                self.show_components_gallery = false;
            } else if !open || ui.input(|i| i.key_pressed(Key::Escape)) {
                self.show_components_gallery = false;
            }
        }

        self.help
            .show(ui.ctx(), &self.theme, self.brand_icon.as_ref());
        self.splash.show(ui.ctx(), self.splash_logo.as_ref());
    }
}
