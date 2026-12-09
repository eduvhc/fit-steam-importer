#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(target) = std::env::var_os(fit::deck_ssh::ASKPASS_ENV) {
        std::process::exit(fit::deck_ssh::askpass(&target.to_string_lossy(), args.first().map_or("", String::as_str)));
    }
    if args.first().is_some_and(|arg| arg == "--cli") {
        std::process::exit(fit::cli::main(&args[1..]));
    }
    fit::run();
}
