mod run_worker;

fn main() -> std::process::ExitCode {
    run_worker::run(std::env::args_os().skip(1)).into()
}
