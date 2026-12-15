use wb_runtime::bundle_io::read_embedded_bundle_from_current_exe;
use wb_runtime::{HeadlessHost, Vm};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let smoke_test = args.iter().any(|a| a == "--smoke-test");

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
        for line in &host.debug_output {
            println!("{line}");
        }
        println!("OK");
        return;
    }

    if let Err(e) = wb_ui::run_bundle_native(bundle) {
        eprintln!("Wolf Basic GUI Error: {e}");
        std::process::exit(1);
    }
}
