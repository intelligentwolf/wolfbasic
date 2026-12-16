use std::path::{Path, PathBuf};
use wb_compiler::ProjectSources;
use wb_syntax::events::{find_event_sig, format_event_params};
use wb_syntax::{
    CodeModuleFile, ControlDef, FormDef, NamedModuleRef, ProjectType, PropValue, VbProject,
    parse_code_file, parse_frm, parse_vbp, px_to_twips, serialize_frm, serialize_vbp,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActiveItem {
    Form(usize),
    Module(usize),
    Class(usize),
}

#[derive(Debug, Clone)]
pub struct IdeFormEntry {
    pub rel_path: String,
    pub form: FormDef,
    pub dirty: bool,
}

#[derive(Debug, Clone)]
pub struct IdeCodeEntry {
    pub rel_path: String,
    pub module: CodeModuleFile,
    pub dirty: bool,
}

#[derive(Debug, Clone)]
pub struct IdeProject {
    pub root_dir: Option<PathBuf>,
    pub vbp_path: Option<PathBuf>,
    pub project: VbProject,
    pub forms: Vec<IdeFormEntry>,
    pub modules: Vec<IdeCodeEntry>,
    pub classes: Vec<IdeCodeEntry>,
    pub active: Option<ActiveItem>,
    pub undo_stack: Vec<Vec<IdeFormEntry>>,
    pub redo_stack: Vec<Vec<IdeFormEntry>>,
    pub project_dirty: bool,
}

impl IdeProject {
    pub fn new_starter() -> Self {
        Self::new_starter_named("WolfApp1")
    }

    pub fn new_starter_named(raw_name: &str) -> Self {
        let proj_name = if raw_name.trim().is_empty() {
            "WolfApp1".to_string()
        } else {
            raw_name.trim().to_string()
        };
        let mut form = FormDef {
            name: "Form1".to_string(),
            ..Default::default()
        };
        form.properties
            .insert("Caption".to_string(), PropValue::String(proj_name.clone()));
        let mut btn = ControlDef::new("VB.CommandButton", "cmdHello");
        btn.properties
            .insert("Caption".to_string(), PropValue::String("Say Hello".to_string()));
        btn.properties
            .insert("Left".to_string(), PropValue::Int(px_to_twips(40.0)));
        btn.properties
            .insert("Top".to_string(), PropValue::Int(px_to_twips(40.0)));
        btn.properties
            .insert("Width".to_string(), PropValue::Int(px_to_twips(128.0)));
        btn.properties
            .insert("Height".to_string(), PropValue::Int(px_to_twips(36.0)));
        form.controls.push(btn);

        let mut lbl = ControlDef::new("VB.Label", "lblStatus");
        lbl.properties
            .insert("Caption".to_string(), PropValue::String("Ready.".to_string()));
        lbl.properties
            .insert("Left".to_string(), PropValue::Int(px_to_twips(40.0)));
        lbl.properties
            .insert("Top".to_string(), PropValue::Int(px_to_twips(96.0)));
        lbl.properties
            .insert("Width".to_string(), PropValue::Int(px_to_twips(240.0)));
        lbl.properties
            .insert("Height".to_string(), PropValue::Int(px_to_twips(28.0)));
        form.controls.push(lbl);

        form.code = "\
Option Explicit

Private Sub cmdHello_Click()
    lblStatus.Caption = \"Hello from Wolf Basic!\"
    Debug.Print \"Button clicked!\"
End Sub
"
        .to_string();

        let project = VbProject {
            name: proj_name.clone(),
            title: proj_name,
            startup: "Form1".to_string(),
            forms: vec!["Form1.frm".to_string()],
            ..Default::default()
        };

        Self {
            root_dir: None,
            vbp_path: None,
            project,
            forms: vec![IdeFormEntry {
                rel_path: "Form1.frm".to_string(),
                form,
                dirty: false,
            }],
            modules: Vec::new(),
            classes: Vec::new(),
            active: Some(ActiveItem::Form(0)),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            project_dirty: false,
        }
    }

    pub fn new_console_starter_named(raw_name: &str) -> Self {
        let proj_name = if raw_name.trim().is_empty() {
            "WolfConsole1".to_string()
        } else {
            raw_name.trim().to_string()
        };

        // Hidden Form hosting background Timer / Data / Inet / Winsock components (never shown as a window)
        let mut frm_console = FormDef {
            name: "frmConsole".to_string(),
            ..Default::default()
        };
        frm_console.properties.insert(
            "Caption".to_string(),
            PropValue::String("Console Components (Hidden)".to_string()),
        );
        frm_console
            .properties
            .insert("Visible".to_string(), PropValue::Bool(false));
        frm_console
            .properties
            .insert("ClientWidth".to_string(), PropValue::Int(6000));
        frm_console
            .properties
            .insert("ClientHeight".to_string(), PropValue::Int(3600));

        let mut tmr = ControlDef::new("VB.Timer", "tmrMain");
        tmr.properties.insert("Enabled".to_string(), PropValue::Bool(false));
        tmr.properties.insert("Interval".to_string(), PropValue::Int(1000));
        tmr.properties
            .insert("Left".to_string(), PropValue::Int(px_to_twips(32.0)));
        tmr.properties
            .insert("Top".to_string(), PropValue::Int(px_to_twips(32.0)));
        frm_console.controls.push(tmr);

        let mut dat = ControlDef::new("VB.Data", "datMain");
        dat.properties
            .insert("Caption".to_string(), PropValue::String("datMain".to_string()));
        dat.properties
            .insert("Connect".to_string(), PropValue::String("SQLite;".to_string()));
        dat.properties
            .insert("DatabaseName".to_string(), PropValue::String(":memory:".to_string()));
        dat.properties
            .insert("Left".to_string(), PropValue::Int(px_to_twips(112.0)));
        dat.properties
            .insert("Top".to_string(), PropValue::Int(px_to_twips(32.0)));
        dat.properties
            .insert("Width".to_string(), PropValue::Int(px_to_twips(180.0)));
        dat.properties
            .insert("Height".to_string(), PropValue::Int(px_to_twips(30.0)));
        frm_console.controls.push(dat);

        frm_console.code = "\
Option Explicit

Private mTicks As Long

Private Sub Form_Load()
    mTicks = 0
End Sub

Private Sub tmrMain_Timer()
    mTicks = mTicks + 1
    Console.WriteLine \"[tmrMain tick #\" & CStr(mTicks) & \"] \" & Format$(Now, \"hh:nn:ss\")
    If mTicks >= 3 Then
        Console.WriteLine \"Timer completed 3 ticks — stopping console event loop.\"
        tmrMain.Enabled = False
    End If
End Sub
"
        .to_string();

        let code = format!(
            "\
Option Explicit

' =============================================================================
' Console Application Start Routine (Sub Main)
' -----------------------------------------------------------------------------
' How to run:
'   - In Wolf Basic Studio: press F5 (output + stdin appear in the Console tab)
'   - Command line: ./wolfbasic run {proj_name}.vbp -- --name=Alice --timer
'   - Built binary: File -> Make Executable, then: ./{proj_name} --name=Alice --timer
'
' Hidden Component Host (`frmConsole`):
'   frmConsole is invisible at runtime (Visible = False) and lets you drop
'   VB.Timer, VB.Data, Inet, and Winsock controls in the Form Designer without
'   opening any window.
' =============================================================================

Private Function HasFlag(ByVal flagName As String) As Boolean
    Dim i As Long
    For i = 1 To Console.ArgCount
        If LCase$(Console.Arg(i)) = LCase$(flagName) Then
            HasFlag = True
            Exit Function
        End If
    Next i
End Function

Private Function GetOption(ByVal keyName As String, ByVal defaultVal As String) As String
    Dim i As Long
    Dim a As String
    Dim prefix As String
    prefix = LCase$(keyName) & \"=\"
    For i = 1 To Console.ArgCount
        a = Console.Arg(i)
        If LCase$(Left$(a, Len(prefix))) = prefix Then
            GetOption = Mid$(a, Len(prefix) + 1)
            Exit Function
        End If
        If LCase$(a) = LCase$(keyName) And i < Console.ArgCount Then
            GetOption = Console.Arg(i + 1)
            Exit Function
        End If
    Next i
    GetOption = defaultVal
End Function

Public Sub Main()
    Dim envUser As String
    Dim envInterval As String
    Dim userName As String
    Dim intervalMs As Long

    ' 1. System environment variables (Environ$ / Console.Env)
    envUser = Environ$(\"USER\")
    If envUser = \"\" Then envUser = Console.Env(\"USERNAME\")
    If envUser = \"\" Then envUser = \"Developer\"
    envInterval = Console.Env(\"WOLF_INTERVAL\")

    ' 2. Command-line variables (Command$, Console.ArgCount, Console.Arg, GetOption)
    userName = GetOption(\"--name\", envUser)
    intervalMs = CLng(Val(GetOption(\"--interval\", IIf(envInterval <> \"\", envInterval, \"500\"))))
    If intervalMs < 10 Then intervalMs = 500

    Console.WriteLine \"=== {proj_name} (Console Application) ===\"
    Console.WriteLine \"User: \" & userName & \" | Dir: \" & CurDir$
    Console.WriteLine \"Args (\" & CStr(Console.ArgCount) & \"): \" & IIf(Command$ = \"\", \"(none)\", Command$)

    ' 3. Load hidden component form (zero windows shown) and optionally start Timer
    Load frmConsole
    If HasFlag(\"--timer\") Or Console.Env(\"WOLF_TIMER\") = \"1\" Then
        Console.WriteLine \"Starting hidden frmConsole.tmrMain (interval=\" & CStr(intervalMs) & \"ms)...\"
        frmConsole.tmrMain.Interval = intervalMs
        frmConsole.tmrMain.Enabled = True
    Else
        Console.WriteLine \"Tip: pass --timer (or set WOLF_TIMER=1) to run the hidden VB.Timer control.\"
    End If

    Console.ExitCode = 0
End Sub
"
        );

        let module = CodeModuleFile {
            name: "modMain".to_string(),
            is_class: false,
            attributes: vec![("VB_Name".to_string(), "\"modMain\"".to_string())],
            code,
            code_start_line: 1,
        };

        let project = VbProject {
            project_type: ProjectType::Console,
            name: proj_name.clone(),
            title: proj_name,
            startup: "Sub Main".to_string(),
            forms: vec!["frmConsole.frm".to_string()],
            modules: vec![NamedModuleRef {
                name: "modMain".to_string(),
                path: "modMain.bas".to_string(),
            }],
            ..Default::default()
        };

        Self {
            root_dir: None,
            vbp_path: None,
            project,
            forms: vec![IdeFormEntry {
                rel_path: "frmConsole.frm".to_string(),
                form: frm_console,
                dirty: false,
            }],
            modules: vec![IdeCodeEntry {
                rel_path: "modMain.bas".to_string(),
                module,
                dirty: false,
            }],
            classes: Vec::new(),
            active: Some(ActiveItem::Module(0)),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            project_dirty: false,
        }
    }

    pub fn is_console(&self) -> bool {
        self.project.project_type.is_console()
    }

    pub fn fallback_active(&self) -> Option<ActiveItem> {
        if !self.forms.is_empty() {
            Some(ActiveItem::Form(0))
        } else if !self.modules.is_empty() {
            Some(ActiveItem::Module(0))
        } else if !self.classes.is_empty() {
            Some(ActiveItem::Class(0))
        } else {
            None
        }
    }

    /// Returns true if the project file itself or any form, module, or class has unsaved changes.
    pub fn is_dirty(&self) -> bool {
        self.project_dirty
            || self.forms.iter().any(|f| f.dirty)
            || self.modules.iter().any(|m| m.dirty)
            || self.classes.iter().any(|c| c.dirty)
    }

    pub fn open_vbp(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
        let fname = path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "project.vbp".to_string());
        let project = parse_vbp(&bytes, &fname).map_err(|e| e.to_string())?;
        let base_dir = path.parent().unwrap_or_else(|| Path::new(".")).to_path_buf();

        let mut forms = Vec::new();
        for rel in &project.forms {
            let fp = base_dir.join(rel);
            let b = std::fs::read(&fp).map_err(|e| format!("Cannot read {}: {e}", fp.display()))?;
            let f = parse_frm(&b, rel).map_err(|e| e.to_string())?;
            forms.push(IdeFormEntry {
                rel_path: rel.clone(),
                form: f,
                dirty: false,
            });
        }

        let mut modules = Vec::new();
        for m in &project.modules {
            let mp = base_dir.join(&m.path);
            let b = std::fs::read(&mp).map_err(|e| format!("Cannot read {}: {e}", mp.display()))?;
            let mut cm = parse_code_file(&b, &m.path, false).map_err(|e| e.to_string())?;
            if !m.name.is_empty() {
                cm.name = m.name.clone();
            }
            modules.push(IdeCodeEntry {
                rel_path: m.path.clone(),
                module: cm,
                dirty: false,
            });
        }

        let mut classes = Vec::new();
        for c in &project.classes {
            let cp = base_dir.join(&c.path);
            let b = std::fs::read(&cp).map_err(|e| format!("Cannot read {}: {e}", cp.display()))?;
            let mut cm = parse_code_file(&b, &c.path, true).map_err(|e| e.to_string())?;
            if !c.name.is_empty() {
                cm.name = c.name.clone();
            }
            classes.push(IdeCodeEntry {
                rel_path: c.path.clone(),
                module: cm,
                dirty: false,
            });
        }

        let active = if project.project_type.is_console() && !modules.is_empty() {
            Some(ActiveItem::Module(0))
        } else if !forms.is_empty() {
            Some(ActiveItem::Form(0))
        } else if !modules.is_empty() {
            Some(ActiveItem::Module(0))
        } else if !classes.is_empty() {
            Some(ActiveItem::Class(0))
        } else {
            None
        };

        Ok(Self {
            root_dir: Some(base_dir),
            vbp_path: Some(path.to_path_buf()),
            project,
            forms,
            modules,
            classes,
            active,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            project_dirty: false,
        })
    }

    pub fn save_to_dir(&mut self, dir: &Path) -> Result<(), String> {
        std::fs::create_dir_all(dir).map_err(|e| format!("Cannot create dir: {e}"))?;
        self.project.forms = self.forms.iter().map(|f| f.rel_path.clone()).collect();
        self.project.modules = self
            .modules
            .iter()
            .map(|m| NamedModuleRef {
                name: m.module.name.clone(),
                path: m.rel_path.clone(),
            })
            .collect();
        self.project.classes = self
            .classes
            .iter()
            .map(|c| NamedModuleRef {
                name: c.module.name.clone(),
                path: c.rel_path.clone(),
            })
            .collect();

        for f in &mut self.forms {
            let target = dir.join(&f.rel_path);
            if let Some(p) = target.parent() {
                std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
            }
            std::fs::write(&target, serialize_frm(&f.form)).map_err(|e| e.to_string())?;
            f.dirty = false;
        }
        for m in &mut self.modules {
            let target = dir.join(&m.rel_path);
            if let Some(p) = target.parent() {
                std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
            }
            let content = format!("Attribute VB_Name = \"{}\"\n{}", m.module.name, m.module.code);
            std::fs::write(&target, content).map_err(|e| e.to_string())?;
            m.dirty = false;
        }
        for c in &mut self.classes {
            let target = dir.join(&c.rel_path);
            if let Some(p) = target.parent() {
                std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
            }
            let content = format!(
                "VERSION 1.0 CLASS\nAttribute VB_Name = \"{}\"\n{}",
                c.module.name, c.module.code
            );
            std::fs::write(&target, content).map_err(|e| e.to_string())?;
            c.dirty = false;
        }

        let vbp_file = self
            .vbp_path
            .clone()
            .unwrap_or_else(|| dir.join(format!("{}.vbp", self.project.name)));
        std::fs::write(&vbp_file, serialize_vbp(&self.project)).map_err(|e| e.to_string())?;
        self.root_dir = Some(dir.to_path_buf());
        self.vbp_path = Some(vbp_file);
        self.project_dirty = false;
        Ok(())
    }

    pub fn to_sources(&self) -> ProjectSources {
        ProjectSources {
            project: self.project.clone(),
            forms: self
                .forms
                .iter()
                .map(|f| (f.rel_path.clone(), f.form.clone()))
                .collect(),
            modules: self
                .modules
                .iter()
                .map(|m| (m.rel_path.clone(), m.module.clone()))
                .collect(),
            classes: self
                .classes
                .iter()
                .map(|c| (c.rel_path.clone(), c.module.clone()))
                .collect(),
        }
    }

    pub fn push_undo(&mut self) {
        self.undo_stack.push(self.forms.clone());
        if self.undo_stack.len() > 50 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) -> bool {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.forms.clone());
            self.forms = prev;
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.forms.clone());
            self.forms = next;
            true
        } else {
            false
        }
    }

    pub fn add_form(&mut self) {
        let mut n = self.forms.len() + 1;
        while self
            .forms
            .iter()
            .any(|f| f.form.name.eq_ignore_ascii_case(&format!("Form{n}")))
        {
            n += 1;
        }
        let name = format!("Form{n}");
        let mut form = FormDef {
            name: name.clone(),
            ..Default::default()
        };
        form.properties
            .insert("Caption".to_string(), PropValue::String(name.clone()));
        if self.is_console() {
            form.properties
                .insert("Visible".to_string(), PropValue::Bool(false));
        }
        form.code = "Option Explicit\n".to_string();
        let idx = self.forms.len();
        self.forms.push(IdeFormEntry {
            rel_path: format!("{name}.frm"),
            form,
            dirty: true,
        });
        if self.project.startup.is_empty() {
            self.project.startup = name;
        }
        self.active = Some(ActiveItem::Form(idx));
        self.project_dirty = true;
    }

    pub fn add_module(&mut self) {
        let mut n = self.modules.len() + 1;
        while self
            .modules
            .iter()
            .any(|m| m.module.name.eq_ignore_ascii_case(&format!("Module{n}")))
        {
            n += 1;
        }
        let name = format!("Module{n}");
        let idx = self.modules.len();
        self.modules.push(IdeCodeEntry {
            rel_path: format!("{name}.bas"),
            module: CodeModuleFile {
                name: name.clone(),
                is_class: false,
                attributes: vec![("VB_Name".to_string(), format!("\"{name}\""))],
                code: "Option Explicit\n\n".to_string(),
                code_start_line: 1,
            },
            dirty: true,
        });
        self.active = Some(ActiveItem::Module(idx));
        self.project_dirty = true;
    }

    pub fn add_class(&mut self) {
        let mut n = self.classes.len() + 1;
        while self
            .classes
            .iter()
            .any(|c| c.module.name.eq_ignore_ascii_case(&format!("Class{n}")))
        {
            n += 1;
        }
        let name = format!("Class{n}");
        let idx = self.classes.len();
        self.classes.push(IdeCodeEntry {
            rel_path: format!("{name}.cls"),
            module: CodeModuleFile {
                name: name.clone(),
                is_class: true,
                attributes: vec![("VB_Name".to_string(), format!("\"{name}\""))],
                code: "Option Explicit\n\nPrivate Sub Class_Initialize()\n    \nEnd Sub\n"
                    .to_string(),
                code_start_line: 1,
            },
            dirty: true,
        });
        self.active = Some(ActiveItem::Class(idx));
        self.project_dirty = true;
    }

    pub fn add_existing_file(&mut self, path: &Path) -> Result<ActiveItem, String> {
        let bytes = std::fs::read(path)
            .map_err(|e| format!("Failed to read `{}`: {e}", path.display()))?;
        let rel_path = if let Some(ref root) = self.root_dir {
            path.strip_prefix(root)
                .map(|p| p.display().to_string())
                .unwrap_or_else(|_| {
                    path.file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| path.display().to_string())
                })
        } else {
            path.file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| path.display().to_string())
        };
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        match ext.as_str() {
            "frm" => {
                let form = parse_frm(&bytes, &rel_path).map_err(|e| e.to_string())?;
                if self
                    .forms
                    .iter()
                    .any(|f| f.form.name.eq_ignore_ascii_case(&form.name))
                {
                    return Err(format!("Form `{}` is already in this project.", form.name));
                }
                let idx = self.forms.len();
                self.forms.push(IdeFormEntry {
                    rel_path,
                    form,
                    dirty: true,
                });
                self.active = Some(ActiveItem::Form(idx));
                self.project_dirty = true;
                Ok(ActiveItem::Form(idx))
            }
            "bas" => {
                let module = parse_code_file(&bytes, &rel_path, false).map_err(|e| e.to_string())?;
                if self
                    .modules
                    .iter()
                    .any(|m| m.module.name.eq_ignore_ascii_case(&module.name))
                {
                    return Err(format!(
                        "Module `{}` is already in this project.",
                        module.name
                    ));
                }
                let idx = self.modules.len();
                self.modules.push(IdeCodeEntry {
                    rel_path,
                    module,
                    dirty: true,
                });
                self.active = Some(ActiveItem::Module(idx));
                self.project_dirty = true;
                Ok(ActiveItem::Module(idx))
            }
            "cls" => {
                let module = parse_code_file(&bytes, &rel_path, true).map_err(|e| e.to_string())?;
                if self
                    .classes
                    .iter()
                    .any(|c| c.module.name.eq_ignore_ascii_case(&module.name))
                {
                    return Err(format!("Class `{}` is already in this project.", module.name));
                }
                let idx = self.classes.len();
                self.classes.push(IdeCodeEntry {
                    rel_path,
                    module,
                    dirty: true,
                });
                self.active = Some(ActiveItem::Class(idx));
                self.project_dirty = true;
                Ok(ActiveItem::Class(idx))
            }
            _ => Err(format!(
                "Unsupported file `{}`: expected .frm, .bas, or .cls",
                path.display()
            )),
        }
    }

    pub fn class_events_for(&self, type_name: &str) -> Vec<(String, String)> {
        let mut out = Vec::new();
        let Some(cls) = self
            .classes
            .iter()
            .find(|c| c.module.name.eq_ignore_ascii_case(type_name))
        else {
            return out;
        };
        for line in cls.module.code.lines() {
            let trimmed = line.trim();
            let low = trimmed.to_ascii_lowercase();
            let rest = if let Some(r) = low.strip_prefix("public event ") {
                &trimmed[trimmed.len() - r.len()..]
            } else if let Some(r) = low.strip_prefix("event ") {
                &trimmed[trimmed.len() - r.len()..]
            } else {
                continue;
            };
            if let Some(open) = rest.find('(') {
                let name = rest[..open].trim().to_string();
                let close = rest.rfind(')').unwrap_or(rest.len());
                let params = rest[open + 1..close].trim().to_string();
                out.push((name, params));
            } else if !rest.trim().is_empty() {
                out.push((rest.trim().to_string(), String::new()));
            }
        }
        out
    }
}

/// Scans code for `WithEvents <varName> As <TypeName>` declarations.
pub fn find_withevents_vars(code: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in code.lines() {
        let trimmed = line.trim();
        let words: Vec<&str> = trimmed.split_whitespace().collect();
        if words.len() >= 5
            && matches!(words[0].to_ascii_lowercase().as_str(), "dim" | "private" | "public")
            && words[1].eq_ignore_ascii_case("withevents")
            && words[3].eq_ignore_ascii_case("as")
        {
            out.push((words[2].to_string(), words[4].to_string()));
        }
    }
    out
}

/// Lists procedure `(name, 1based_body_line)` defined in module/class source.
pub fn list_procs(code: &str) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    for (idx, line) in code.lines().enumerate() {
        let trimmed = line.trim();
        let low = trimmed.to_ascii_lowercase();
        let after_vis = low
            .strip_prefix("private ")
            .or_else(|| low.strip_prefix("public "))
            .or_else(|| low.strip_prefix("friend "))
            .unwrap_or(&low);
        let offset = low.len() - after_vis.len();
        let orig_after = &trimmed[offset..];
        let name_part = ["sub ", "function ", "property get ", "property let ", "property set "]
            .iter()
            .find_map(|kw| after_vis.strip_prefix(kw))
            .map(|s| &orig_after[orig_after.len() - s.len()..]);
        if let Some(rest) = name_part {
            let name = rest
                .split('(')
                .next()
                .unwrap_or("")
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_string();
            if !name.is_empty() {
                out.push((name, idx + 2));
            }
        }
    }
    out
}

/// Ensures an event handler `Private Sub <object>_<event>(...)` exists in `code` and returns its 1-based line.
pub fn ensure_event_handler(
    code: &mut String,
    object_name: &str,
    event_name: &str,
    is_control_array: bool,
) -> usize {
    ensure_event_handler_for_type(code, object_name, "", event_name, is_control_array, None)
}

pub fn ensure_event_handler_for_type(
    code: &mut String,
    object_name: &str,
    control_type: &str,
    event_name: &str,
    is_control_array: bool,
    custom_params: Option<&str>,
) -> usize {
    let target_sub = format!("{object_name}_{event_name}");
    for (idx, line) in code.lines().enumerate() {
        let low = line.trim().to_ascii_lowercase();
        if (low.starts_with("private sub ") || low.starts_with("public sub ") || low.starts_with("sub "))
            && low.contains(&format!("{}(", target_sub.to_ascii_lowercase()))
        {
            return idx + 2;
        }
    }

    if !code.is_empty() && !code.ends_with('\n') {
        code.push('\n');
    }
    if !code.is_empty() {
        code.push('\n');
    }
    let params = if let Some(custom) = custom_params {
        if is_control_array && !custom.is_empty() {
            format!("Index As Integer, {custom}")
        } else if is_control_array {
            "Index As Integer".to_string()
        } else {
            custom.to_string()
        }
    } else if let Some(sig) = find_event_sig(control_type, event_name) {
        format_event_params(sig.params, is_control_array)
    } else if is_control_array {
        "Index As Integer".to_string()
    } else {
        String::new()
    };
    let start_line = code.lines().count() + 2;
    code.push_str(&format!(
        "Private Sub {target_sub}({params})\n    \nEnd Sub\n"
    ));
    start_line
}

pub fn default_event_for_control(control_type: &str) -> &'static str {
    wb_syntax::events::default_event_for_control(control_type)
}

pub fn events_for_control(control_type: &str) -> Vec<&'static str> {
    wb_syntax::events::events_for_control(control_type)
        .iter()
        .map(|e| e.name)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_dirty_tracking_and_save_clears_dirty() {
        let mut proj = IdeProject::new_starter();
        assert!(!proj.is_dirty(), "new starter project should start clean");

        proj.add_module();
        assert!(proj.is_dirty(), "adding a module must mark project dirty");

        let dir = std::env::temp_dir().join(format!("wb_proj_dirty_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        proj.save_to_dir(&dir).expect("save_to_dir");
        assert!(!proj.is_dirty(), "saving project must clear all dirty flags");

        proj.forms[0].dirty = true;
        assert!(proj.is_dirty(), "editing a form must mark project dirty");

        proj.save_to_dir(&dir).expect("re-save_to_dir");
        assert!(!proj.is_dirty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn console_starter_save_and_reopen_round_trip() {
        let mut proj = IdeProject::new_console_starter_named("WolfConsole1");
        assert!(proj.is_console());
        assert_eq!(proj.forms.len(), 1);
        assert_eq!(
            proj.forms[0].form.properties.get("Visible"),
            Some(&PropValue::Bool(false))
        );
        assert_eq!(proj.forms[0].form.controls.len(), 2);
        assert_eq!(proj.modules.len(), 1);
        assert_eq!(proj.project.startup, "Sub Main");
        wb_compiler::compile_project(&proj.to_sources()).expect("console starter must compile");

        let dir = std::env::temp_dir().join(format!("wb_proj_console_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        proj.save_to_dir(&dir).expect("save console starter");
        let vbp_path = proj.vbp_path.clone().expect("vbp_path");
        let reopened = IdeProject::open_vbp(&vbp_path).expect("reopen console starter");
        assert!(reopened.is_console());
        assert_eq!(reopened.forms.len(), 1);
        assert_eq!(reopened.forms[0].form.controls.len(), 2);
        assert_eq!(reopened.modules.len(), 1);
        assert_eq!(reopened.project.startup, "Sub Main");
        assert_eq!(reopened.active, Some(ActiveItem::Module(0)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
