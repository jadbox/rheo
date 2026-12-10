fn main() {}

fn print_help() {
    println!(
        r#"
Usage:
  rheo ask <question>
  rheo help

Other:
  rheo --version
"#
    );
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("ask") => return Ok(()),
        Some("help") => {
            print_help();
            return Ok(());
        }
        Some("version") => return Ok(()),
        Some("doctor") => return Ok(()),
        Some("update") => return Ok(()),
        Some("clarify") => return Ok(()),
        _ => {}
    }
    Ok(())
}
