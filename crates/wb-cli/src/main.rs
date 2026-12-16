use std::path::{Path, PathBuf};
use wb_compiler::{ProgramBundle, compile_single_bas_file, compile_vbp_file};
use wb_runtime::bundle_io::pack_executable;
use wb_runtime::{ConsoleHost, HeadlessHost, Vm};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        print_usage();
        std::process::exit(2);
    }

    let code = match args[0].as_str() {
        "new" => cmd_new(&args[1..]),
        "check" => cmd_check(&args[1..]),
        "run" => cmd_run(&args[1..]),
        "build" => cmd_build(&args[1..]),
        "-v" | "--version" | "version" => {
            print_version();
            0
        }
        "-h" | "--help" | "help" => {
            print_usage();
            0
        }
        other => {
            eprintln!("Unknown command `{other}`");
            print_usage();
            2
        }
    };
    std::process::exit(code);
}

fn print_version() {
    println!(
        "Wolf Basic CLI (wb) {}\nCopyright (c) 2026 IntelligentWolf Ltd\nOak House, Reeds Crescent, Watford WD24 4QP\nAll rights reserved.",
        env!("CARGO_PKG_VERSION")
    );
}

fn print_usage() {
    println!(
        "Wolf Basic CLI (wb) {}\n\
         Copyright (c) 2026 IntelligentWolf Ltd, Oak House, Reeds Crescent, Watford WD24 4QP\n\n\
         Usage:\n\
         \twb new <Name> [--console|--gui] [-o <dir>]\n\
         \twb check <project.vbp|module.bas>\n\
         \twb run <project.vbp|module.bas> [--headless] [-- <args...>]\n\
         \twb build <project.vbp|module.bas> [-o <output_binary>]\n\
         \twb --version\n\
         \twb --help",
        env!("CARGO_PKG_VERSION")
    );
}

fn cmd_new(args: &[String]) -> i32 {
    let Some(name) = args.first().filter(|s| !s.starts_with('-')) else {
        eprintln!("Missing project name for `wb new <Name> [--console|--gui] [-o <dir>]`");
        return 2;
    };
    let mut is_console = false;
    let mut out_dir: Option<PathBuf> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--console" | "-c" => {
                is_console = true;
                i += 1;
            }
            "--gui" | "--windowed" => {
                is_console = false;
                i += 1;
            }
            "-o" if i + 1 < args.len() => {
                out_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            other => {
                eprintln!("Unknown option `{other}` for `wb new`");
                return 2;
            }
        }
    }

    let dir = out_dir.unwrap_or_else(|| PathBuf::from(name));
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("Failed to create `{}`: {e}", dir.display());
        return 1;
    }

    let vbp_path = dir.join(format!("{name}.vbp"));
    if is_console {
        let vbp_src = format!(
            "Type=Console\nForm=frmConsole.frm\nModule=modMain; modMain.bas\nStartup=\"Sub Main\"\nName=\"{name}\"\nTitle=\"{name}\"\nMajorVer=1\nMinorVer=0\nRevisionVer=0\n"
        );
        let frm_src = "\
VERSION 5.00
Begin VB.Form frmConsole
   Caption         =   \"Console Components (Hidden)\"
   ClientHeight    =   3600
   ClientWidth     =   6000
   Visible         =   0   'False
   Begin VB.Timer tmrMain
      Enabled         =   0   'False
      Interval        =   1000
      Left            =   480
      Top             =   480
   End
   Begin VB.Data datMain
      Caption         =   \"datMain\"
      Connect         =   \"SQLite;\"
      DatabaseName    =   \":memory:\"
      Height          =   420
      Left            =   1680
      Top             =   480
      Width           =   2400
   End
End
Attribute VB_Name = \"frmConsole\"
Option Explicit

Private mTicks As Long

Private Sub Form_Load()
    mTicks = 0
End Sub

Private Sub tmrMain_Timer()
    mTicks = mTicks + 1
    Console.WriteLine \"[tmrMain tick #\" & CStr(mTicks) & \"] \" & Format$(Now, \"hh:nn:ss\")
    If mTicks >= 3 Then
        Console.WriteLine \"Timer finished 3 ticks — stopping console event loop.\"
        tmrMain.Enabled = False
    End If
End Sub
";
        let mod_src = format!(
            "\
Attribute VB_Name = \"modMain\"
Option Explicit

' Console Application Entry Point (Sub Main)
' How to run:
'   IDE:        Press F5 (output and stdin appear in the bottom Console tab)
'   Terminal:   ./wolfbasic run {name}.vbp -- --name=Alice --timer
'   Standalone: Build via Make Exe or `wb build`, then run: ./{name} --name=Alice --timer
' Hidden component host:
'   frmConsole stays invisible (Visible = False) and holds Timer / Data / Inet / Winsock controls.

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
    Dim userName As String
    Dim envUser As String
    Dim envInterval As String
    Dim intervalMs As Long

    ' 1. Pick up system environment variables (Environ$ / Console.Env)
    envUser = Environ$(\"USER\")
    If envUser = \"\" Then envUser = Console.Env(\"USERNAME\")
    If envUser = \"\" Then envUser = \"Developer\"
    envInterval = Console.Env(\"WOLF_INTERVAL\")

    ' 2. Pick up command-line variables (Command$, Console.Arg, GetOption, HasFlag)
    userName = GetOption(\"--name\", envUser)
    intervalMs = CLng(Val(GetOption(\"--interval\", IIf(envInterval <> \"\", envInterval, \"500\"))))
    If intervalMs < 10 Then intervalMs = 500

    Console.WriteLine \"=== {name} (Windowless Console App) ===\"
    Console.WriteLine \"User: \" & userName & \" | Working dir: \" & CurDir$
    Console.WriteLine \"Command$: \" & IIf(Command$ = \"\", \"(none)\", Command$)

    ' 3. Load hidden component form (no window is ever shown)
    Load frmConsole
    If HasFlag(\"--timer\") Or Console.Env(\"WOLF_TIMER\") = \"1\" Then
        Console.WriteLine \"Starting hidden frmConsole.tmrMain (interval=\" & CStr(intervalMs) & \"ms)...\"
        frmConsole.tmrMain.Interval = intervalMs
        frmConsole.tmrMain.Enabled = True
    Else
        Console.WriteLine \"Tip: pass --timer (or set WOLF_TIMER=1) to run the background Timer control.\"
    End If

    Console.ExitCode = 0
End Sub
"
        );
        if let Err(e) = std::fs::write(&vbp_path, vbp_src)
            .and_then(|_| std::fs::write(dir.join("frmConsole.frm"), frm_src))
            .and_then(|_| std::fs::write(dir.join("modMain.bas"), mod_src))
        {
            eprintln!("Failed to write console project files: {e}");
            return 1;
        }
        println!("Created console Wolf Basic project: {}", vbp_path.display());
    } else {
        let vbp_src = format!(
            "Type=Exe\nForm=Form1.frm\nStartup=\"Form1\"\nName=\"{name}\"\nTitle=\"{name}\"\nMajorVer=1\nMinorVer=0\nRevisionVer=0\n"
        );
        let frm_src = format!(
            "VERSION 5.00\nBegin VB.Form Form1\n   Caption         =   \"{name}\"\n   ClientHeight    =   3600\n   ClientWidth     =   5400\nEnd\nAttribute VB_Name = \"Form1\"\nOption Explicit\n\nPrivate Sub Form_Load()\n    Debug.Print \"Loaded {name}\"\nEnd Sub\n"
        );
        if let Err(e) = std::fs::write(&vbp_path, vbp_src)
            .and_then(|_| std::fs::write(dir.join("Form1.frm"), frm_src))
        {
            eprintln!("Failed to write windowed project files: {e}");
            return 1;
        }
        println!("Created windowed Wolf Basic project: {}", vbp_path.display());
    }
    0
}

fn compile_target(path: &Path) -> Result<ProgramBundle, String> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "vbp" => compile_vbp_file(path).map_err(|e| e.to_string()),
        "bas" => compile_single_bas_file(path).map_err(|e| e.to_string()),
        _ => Err(format!(
            "Unsupported input `{}`: expected .vbp or .bas",
            path.display()
        )),
    }
}

fn cmd_check(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        eprintln!("Missing input path for `wb check`");
        return 2;
    };
    match compile_target(Path::new(path)) {
        Ok(bundle) => {
            let mode = if bundle.is_console { "Console" } else { "Windowed" };
            println!(
                "OK: `{}` [{}] ({} forms, {} modules, {} classes, {} procedures)",
                bundle.project_name,
                mode,
                bundle.forms.len(),
                bundle.modules.len(),
                bundle.classes.len(),
                bundle.procs.len()
            );
            0
        }
        Err(e) => {
            eprintln!("Compile error: {e}");
            1
        }
    }
}

fn cmd_run(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        eprintln!("Missing input path for `wb run`");
        return 2;
    };
    let mut headless = false;
    let mut app_args = Vec::new();
    let mut passthrough = false;
    for a in &args[1..] {
        if passthrough {
            app_args.push(a.clone());
        } else if a == "--" {
            passthrough = true;
        } else if a == "--headless" {
            headless = true;
        } else {
            app_args.push(a.clone());
        }
    }

    let bundle = match compile_target(Path::new(path)) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("Compile error: {e}");
            return 1;
        }
    };

    if headless {
        let is_console = bundle.is_console || bundle.forms.is_empty();
        let mut vm = Vm::new(bundle);
        vm.set_command_args(app_args);
        let mut host = HeadlessHost::new();
        let res = if is_console {
            vm.start(&mut host).and_then(|()| vm.run_console_loop(&mut host))
        } else {
            vm.start(&mut host)
        };
        if let Err(e) = res {
            eprintln!("Runtime error: {e}");
            return 1;
        }
        for line in &host.console_output {
            println!("{line}");
        }
        for line in &host.console_errors {
            eprintln!("{line}");
        }
        for line in &host.debug_output {
            println!("{line}");
        }
        vm.exit_code
    } else if bundle.is_console || bundle.forms.is_empty() {
        let mut vm = Vm::new(bundle);
        vm.set_command_args(app_args);
        let mut host = ConsoleHost::new();
        if let Err(e) = vm.start(&mut host).and_then(|()| vm.run_console_loop(&mut host)) {
            eprintln!("Runtime error: {e}");
            return 1;
        }
        vm.exit_code
    } else {
        if let Err(e) = wb_ui::run_bundle_native_with_args(bundle, app_args) {
            eprintln!("GUI error: {e}");
            return 1;
        }
        0
    }
}

fn cmd_build(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        eprintln!("Missing input path for `wb build`");
        return 2;
    };
    let mut out_path: Option<PathBuf> = None;
    let mut i = 1;
    while i < args.len() {
        if args[i] == "-o" && i + 1 < args.len() {
            out_path = Some(PathBuf::from(&args[i + 1]));
            i += 2;
        } else {
            i += 1;
        }
    }

    let in_path = Path::new(path);
    let bundle = match compile_target(in_path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("Compile error: {e}");
            return 1;
        }
    };

    let default_name = in_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| bundle.project_name.clone());
    let dest = out_path.unwrap_or_else(|| {
        if cfg!(windows) {
            PathBuf::from(format!("{default_name}.exe"))
        } else {
            PathBuf::from(default_name)
        }
    });

    let stub_path = match find_or_build_stub() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("Failed to locate wb-stub runtime binary: {e}");
            return 1;
        }
    };

    if let Err(e) = pack_executable(&stub_path, &bundle, &dest) {
        eprintln!("Failed to write executable `{}`: {e}", dest.display());
        return 1;
    }

    println!("Built standalone Wolf Basic executable: {}", dest.display());
    0
}

pub fn find_or_build_stub() -> Result<PathBuf, String> {
    let exe_name = if cfg!(windows) { "wb-stub.exe" } else { "wb-stub" };
    if let Ok(cur) = std::env::current_exe()
        && let Some(dir) = cur.parent()
    {
        let candidate = dir.join(exe_name);
        if candidate.exists() {
            return Ok(candidate);
        }
    }

    let status = std::process::Command::new("cargo")
        .args(["build", "-p", "wb-stub"])
        .status()
        .map_err(|e| format!("Could not invoke cargo: {e}"))?;
    if !status.success() {
        return Err("`cargo build -p wb-stub` failed".to_string());
    }

    if let Ok(cur) = std::env::current_exe()
        && let Some(dir) = cur.parent()
    {
        let candidate = dir.join(exe_name);
        if candidate.exists() {
            return Ok(candidate);
        }
    }

    let fallback = PathBuf::from("target/debug").join(exe_name);
    if fallback.exists() {
        return Ok(fallback);
    }

    Err(format!("Could not find {exe_name} after building"))
}
