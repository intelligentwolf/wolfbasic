use egui::{CornerRadius, Key, Stroke, TextureHandle, Vec2};
use wb_ui::WolfTheme;

pub const COPYRIGHT_HOLDER: &str = "IntelligentWolf Ltd";
pub const COPYRIGHT_ADDRESS: &str = "Oak House, Reeds Crescent, Watford WD24 4QP";
pub const COPYRIGHT_LINE: &str =
    "Copyright © 2026 IntelligentWolf Ltd, Oak House, Reeds Crescent, Watford WD24 4QP";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HelpTab {
    #[default]
    GettingStarted,
    ModulesAndClasses,
    EventsAndWithEvents,
    ControlsAndNetwork,
    CliAndShortcuts,
}

#[derive(Default)]
pub struct HelpWindowState {
    pub show_help: bool,
    pub show_about: bool,
    pub active_tab: HelpTab,
}

impl HelpWindowState {
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        theme: &WolfTheme,
        brand_icon: Option<&TextureHandle>,
    ) {
        if self.show_help {
            let mut open = self.show_help;
            egui::Window::new("Wolf Basic Studio Help")
                .open(&mut open)
                .default_size(Vec2::new(680.0, 480.0))
                .resizable(true)
                .show(ctx, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(&mut self.active_tab, HelpTab::GettingStarted, "Getting Started");
                        ui.selectable_value(
                            &mut self.active_tab,
                            HelpTab::ModulesAndClasses,
                            "Modules & Classes",
                        );
                        ui.selectable_value(
                            &mut self.active_tab,
                            HelpTab::EventsAndWithEvents,
                            "Events & WithEvents",
                        );
                        ui.selectable_value(
                            &mut self.active_tab,
                            HelpTab::ControlsAndNetwork,
                            "Controls & Network",
                        );
                        ui.selectable_value(&mut self.active_tab, HelpTab::CliAndShortcuts, "CLI & Shortcuts");
                    });
                    ui.separator();

                    egui::ScrollArea::vertical()
                        .max_height(355.0)
                        .show(ui, |ui| match self.active_tab {
                            HelpTab::GettingStarted => {
                                ui.heading("Welcome to Wolf Basic Studio");
                                ui.add_space(4.0);
                                ui.label("Wolf Basic compiles and runs VB6-compatible projects (.vbp, .frm, .bas, .cls) on a pure-Rust bytecode VM, native UI runtime, and standalone executable packer.");
                                ui.add_space(8.0);
                                ui.strong("Quick Workflow");
                                ui.label("1. Pick a control from the Toolbox on the left and click or drag on the Form canvas.");
                                ui.label("2. Double-click any control (or use the Properties | Events inspector) to generate its event handler.");
                                ui.label("3. Press F5 to run live inside the IDE, or Make Exe to pack a standalone binary.");
                                ui.label("4. Inspect variables or test expressions in the bottom Immediate window (prefix with ? to print).");
                            }
                            HelpTab::ModulesAndClasses => {
                                ui.heading("Standard Modules (.bas) & Class Modules (.cls)");
                                ui.add_space(4.0);
                                ui.strong("Standard Modules (.bas) & Console Applications");
                                ui.label("• Hold shared Public Sub / Function procedures and Public variables.");
                                ui.label("• Call directly or qualified as ModuleName.ProcName.");
                                ui.label("• Create a Console Application (File -> New Project... -> Console Application) to get Sub Main() + a hidden component Form (frmConsole, Visible = False) with zero GUI windows.");
                                ui.label("• Drop Timer, Data, Inet, and Winsock controls on frmConsole; active timers & sockets run automatically in the headless event loop after Sub Main().");
                                ui.label("• Use Console.WriteLine, Console.Write, Console.WriteError, Console.ReadLine, Console.ArgCount, Console.Arg(i), Console.Env(name), Environ$, Console.ExitCode, Console.Quit, and Command$.");
                                ui.label("• Pressing F5 on a Console app runs inside the bottom Console tab with live stdin/stdout streaming.");
                                ui.add_space(8.0);
                                ui.strong("Class Modules (.cls)");
                                ui.label("• Instantiate with Dim obj As New MyClass or Set obj = New MyClass.");
                                ui.label("• Supports Property Get / Let / Set, Private/Public methods, Class_Initialize, and deterministic Class_Terminate.");
                            }
                            HelpTab::EventsAndWithEvents => {
                                ui.heading("Event Model & WithEvents");
                                ui.add_space(4.0);
                                ui.label("• Declare custom events inside a Class or Form: Public Event Progress(ByVal Pct As Integer, Cancel As Boolean)");
                                ui.label("• Fire synchronously in subscription order: RaiseEvent Progress(50, bCancel)");
                                ui.label("• Subscribe from a Form or Class: Private WithEvents mWorker As clsWorker");
                                ui.label("• Built-in Form & control events: Load, QueryUnload(Cancel, UnloadMode), Unload, Resize, Click, DblClick, Change, GotFocus, LostFocus, Validate(Cancel), KeyPress, KeyDown, KeyUp, MouseDown, MouseMove, MouseUp.");
                                ui.label("• Form.KeyPreview = True intercepts keyboard events on the Form before dispatching to the focused control.");
                            }
                            HelpTab::ControlsAndNetwork => {
                                ui.heading("WebBrowser, Wolf.* Enterprise Components, Data & Grids");
                                ui.add_space(4.0);
                                ui.label("• WebBrowser (SHDocVwCtl.WebBrowser): Pure-Rust internet browser with HTTPS/TLS 1.3, HTML5 layout, inline images, tables & forms. Supports Navigate, Navigate2, GoBack, GoForward, GoHome, Refresh, Stop, LoadHTML, LocationURL, LocationName, Busy, ReadyState, Document (Title, Body, Links, Images, GetElementById, Open/Write/Close), BeforeNavigate2 (Cancel), DocumentComplete, ProgressChange, TitleChange, StatusTextChange, CommandStateChange, and NavigateError.");
                                ui.label("• Wolf.* Native Enterprise Components (Dim x As New WolfHttp or CreateObject(\"Wolf.Http\")): WolfHttp / WolfHttpRequest / WolfHttpResponse, WolfJsonObject / WolfJsonArray (nested paths), WolfCrypt (AES-128/192/256, SHA-256/384/512, HMAC, Base64/Hex), WolfJwt (HS256/384/512), WolfZip / WolfGzip (PKZIP & Gzip), WolfFtp (FTP & FTPS TLS), WolfMailMan / WolfEmail (SMTP/STARTTLS/SMTPS + MIME attachments), WolfXml, WolfCsv, WolfStringBuilder, and WolfBinData.");
                                ui.label("• Data / Adodc Control: Bind TextBox, Label, CheckBox, OptionButton, ComboBox, Slider, ProgressBar, or DataGrid via DataSource and DataField for live two-way binding.");
                                ui.label("• Supported Backends: SQLite (:memory: or .db/.sqlite), MariaDB / MySQL (mariadb://user:pass@host:3306/db or Server=...;Database=...;Uid=...;Pwd=...), HTTP/JSON REST APIs (https://...), and local .json / .csv files.");
                                ui.label("• Recordset API: Refresh, Execute, UpdateRecord, UpdateControls, MoveFirst/Previous/Next/Last, AddNew, Edit, Update, Delete, FindFirst, Fields, BOF, EOF, RecordCount.");
                                ui.label("• MSFlexGrid & DataGrid: Rows, Cols, Row, Col, Text, TextMatrix(r, c), AddItem, RemoveItem, ColWidth(c), RowColChange, HeadClick, AfterColUpdate.");
                                ui.label("• ListView, TreeView, TabStrip, StatusBar (Panels), ProgressBar, Slider.");
                                ui.label("• Inet (HTTP/HTTPS) & Winsock (TCP/UDP) & CommonDialog (ShowOpen/ShowSave).");
                            }
                            HelpTab::CliAndShortcuts => {
                                ui.heading("Command Line (`wolfbasic`) & Keyboard Shortcuts");
                                ui.add_space(4.0);
                                ui.strong("IDE Shortcuts");
                                ui.label("• F1: Open Help   |   Ctrl+S: Save Project   |   File -> Exit prompts to save");
                                ui.label("• F5: Run project   |   Shift+F5: Stop running project");
                                ui.label("• Ctrl+Z / Ctrl+Y: Undo / Redo form designer edits");
                                ui.label("• Ctrl+Space: Trigger Code Editor autocomplete (or type ., !, or 2+ chars)");
                                ui.label("• Ctrl+X / Ctrl+C / Ctrl+V / Ctrl+A: Cut, Copy, Paste, and Select All in editor");
                                ui.label("• Delete: Remove selected control on form");
                                ui.add_space(8.0);
                                ui.strong("Launcher & CLI (`wolfbasic`)");
                                ui.monospace("wolfbasic [project.vbp]         Launch Wolf Basic Studio IDE");
                                ui.monospace("wolfbasic new Name [--console]  Scaffold new Console or Windowed project");
                                ui.monospace("wolfbasic check <file.vbp|.bas> Validate syntax & compile");
                                ui.monospace("wolfbasic run <file> [--headless] [-- args...]");
                                ui.monospace("wolfbasic build <file> [-o out] Pack standalone native binary");
                            }
                        });

                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.colored_label(theme.text_secondary, COPYRIGHT_LINE);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Close").clicked() {
                                self.show_help = false;
                            }
                        });
                    });
                });
            if !open || ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.show_help = false;
            }
        }

        if self.show_about {
            let mut open = self.show_about;
            egui::Window::new("About Wolf Basic Studio")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.set_min_width(420.0);
                    ui.horizontal(|ui| {
                        if let Some(tex) = brand_icon {
                            ui.add(
                                egui::Image::from_texture((tex.id(), Vec2::splat(56.0)))
                                    .corner_radius(CornerRadius::same(10)),
                            );
                            ui.add_space(10.0);
                        }
                        ui.vertical(|ui| {
                            ui.heading("Wolf Basic Studio");
                            ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
                        });
                    });
                    ui.add_space(6.0);
                    ui.label("Pure-Rust VB6-compatible compiler, bytecode VM, standalone binary packer, and visual form designer.");
                    ui.add_space(10.0);
                    egui::Frame::new()
                        .fill(theme.recessed_bg)
                        .stroke(Stroke::new(1.0, theme.border))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(10.0)
                        .show(ui, |ui| {
                            ui.strong(format!("Copyright © 2026 {COPYRIGHT_HOLDER}"));
                            ui.label(COPYRIGHT_ADDRESS);
                            ui.label("IDE & CLI: GPL-3.0-or-later | Runtime & Stub: MIT OR Apache-2.0");
                        });
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Close").clicked() {
                                self.show_about = false;
                            }
                        });
                    });
                });
            if !open || ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.show_about = false;
            }
        }
    }
}
