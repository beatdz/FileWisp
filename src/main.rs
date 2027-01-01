#![windows_subsystem = "windows"]

use filewisp::{setup, svc, ui};

fn main() {
    setup::settle();
    let arg = |i| std::env::args().nth(i).unwrap_or_default();
    // The exit code is the Windows error code, so the caller can say what went wrong.
    let done = |f: &dyn Fn() -> std::io::Result<()>| {
        setup::harden();
        std::process::exit(f().map_or_else(|e| e.raw_os_error().unwrap_or(1), |_| 0))
    };
    match &arg(1)[..] {
        "--service" => {
            setup::harden();
            svc::run_service()
        }
        "--helper" => done(&|| svc::run_helper(&arg(2))),
        "--install" => done(&|| setup::install(&arg(2))),
        "--uninstall-admin" => done(&setup::uninstall_admin),
        "--uninstall" => ui::uninstall(),
        "--after" => {
            setup::wait_pid(arg(2).parse().unwrap_or(0));
            ui::run(false)
        }
        a => ui::run(a == "--hidden"),
    }
}
