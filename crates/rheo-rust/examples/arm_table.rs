//! Print the arm-inversion rewrite of one function to stdout.
//!
//! Usage: `cargo run -q -p rheo-rust --example arm_table -- FILE FUNCTION`
//!
//! A read-only projection: it prints, it does not write. The caller reviews the
//! diff and applies it; the function's own tests are the oracle.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let path = args.next().ok_or("usage: arm_table FILE FUNCTION")?;
    let function = args.next().ok_or("usage: arm_table FILE FUNCTION")?;
    let source = std::fs::read_to_string(&path)?;
    let groups = rheo_rust::arm_table::find(&source, &function);
    if groups.is_empty() {
        return Err("no value-flag group".into());
    }
    for group in &groups {
        let table = group.table().ok_or("heterogeneous group")?;
        eprintln!(
            "{} arms, delta_r_dist {} bps",
            table.arms(),
            table.delta_r_dist_bps()
        );
    }
    print!(
        "{}",
        rheo_rust::arm_table::emit(&source, &function, &groups)
    );
    Ok(())
}
