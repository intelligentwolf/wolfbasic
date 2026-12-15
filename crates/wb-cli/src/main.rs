use std::path::{Path, PathBuf};
use wb_compiler::{ProgramBundle, compile_single_bas_file, compile_vbp_file};
use wb_runtime::bundle_io::pack_executable;
use wb_runtime::{HeadlessHost, Vm};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        print_usage();
        std::process::exit(2);
    }

    let code = match args[0].as_str() {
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
         \twb check <project.vbp|module.bas>\n\
         \twb run <project.vbp|module.bas> [--headless]\n\
         \twb build <project.vbp|module.bas> [-o <output_binary>]\n\
         \twb --version\n\
         \twb --help",
        env!("CARGO_PKG_VERSION")
    );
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
            println!(
                "OK: `{}` ({} forms, {} modules, {} classes, {} procedures)",
                bundle.project_name,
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
    let headless = args.iter().any(|a| a == "--headless");
    let bundle = match compile_target(Path::new(path)) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("Compile error: {e}");
            return 1;
        }
    };

    if headless || bundle.forms.is_empty() {
        let mut vm = Vm::new(bundle);
        let mut host = HeadlessHost::new();
        if let Err(e) = vm.start(&mut host) {
            eprintln!("Runtime error: {e}");
            return 1;
        }
        for line in &host.debug_output {
            println!("{line}");
        }
        0
    } else {
        if let Err(e) = wb_ui::run_bundle_native(bundle) {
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
