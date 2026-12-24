// Консольный клиент DeskPilot: работает без GUI/WebView2.
// Консоль нужна всегда (и в release), поэтому windows_subsystem здесь не ставим.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = deskpilot_lib::cli::run_cli(&args);
    std::process::exit(code);
}