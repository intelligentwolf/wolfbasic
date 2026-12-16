use wb_runtime::bundle_io::read_embedded_bundle_from_current_exe;
use wb_runtime::{ConsoleHost, HeadlessHost, Vm};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let smoke_test = args.len() == 1 && args[0] == "--smoke-test";

    let bundle = match read_embedded_bundle_from_current_exe() {
        Ok(b) => b,
        Err(e) => {
            eprintln!("Wolf Basic Runtime Error: {e}");
            std::process::exit(1);
        }
    };

    if smoke_test {
        let mut vm = Vm::new(bundle);
        let mut host = HeadlessHost::new();
        if let Err(e) = vm.start(&mut host) {
            eprintln!("Startup error: {e}");
            std::process::exit(1);
        }
        for line in &host.console_output {
            println!("{line}");
        }
        for line in &host.debug_output {
            println!("{line}");
        }
        println!("OK");
        return;
    }

    if bundle.is_console || bundle.forms.is_empty() {
        let mut vm = Vm::new(bundle);
        vm.set_command_args(args);
        let mut host = ConsoleHost::new();
        if let Err(e) = vm.start(&mut host).and_then(|()| vm.run_console_loop(&mut host)) {
            eprintln!("Runtime error: {e}");
            std::process::exit(1);
        }
        std::process::exit(vm.exit_code);
    }

    if let Err(e) = wb_ui::run_bundle_native_with_args(bundle, args) {
        eprintln!("Wolf Basic GUI Error: {e}");
        std::process::exit(1);
    }
}
