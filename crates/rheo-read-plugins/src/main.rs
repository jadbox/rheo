//! `rheo-read`: the reader CLI with application plugins installed.

fn main() -> std::process::ExitCode {
    rheo_read_plugins::cli_main_entry()
}
