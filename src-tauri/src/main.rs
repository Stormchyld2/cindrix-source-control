#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Git invokes this executable as GIT_ASKPASS with the prompt as the only argument. The secret comes from the
    // environment of the Git child process, never from arguments.
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|s| s.as_str()) == Some("--askpass") || (args.len() == 2 && (args[1].starts_with("Username") || args[1].starts_with("Password"))) {
        let prompt = args.last().cloned().unwrap_or_default();
        if let Some(r) = cindrix_core::askpass_response(&prompt) { println!("{r}"); }
        return;
    }
    cindrix_source_control_lib::run();
}
