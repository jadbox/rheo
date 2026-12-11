//! Atom frequencies over a crate's derived contracts.
//! `cargo run -p rheo-read --example atom_census -- <dir>`

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".to_string());
    let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut derived = 0usize;
    for path in rheo_read::contracts::rust_files(std::path::Path::new(&dir)) {
        let Ok(source) = std::fs::read_to_string(&path) else {
            continue;
        };
        for one in rheo_read::contracts::located_in(&path, &source) {
            let Some(contract) = rheo_reason::contract::derived_contract(&source, &one.name) else {
                continue;
            };
            derived += 1;
            for atom in rheo_reason::contract::split_conjuncts(&contract.condition) {
                let core = atom.trim_start_matches(['!', '(', ' ']);
                let key: String = core
                    .chars()
                    .take_while(|ch| ch.is_alphanumeric() || *ch == '_' || *ch == '.' || *ch == '(')
                    .collect();
                *counts.entry(key).or_default() += 1;
            }
        }
    }
    let mut ranked: Vec<_> = counts.into_iter().collect();
    ranked.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    println!("derived {derived}");
    for (atom, count) in ranked.iter().take(15) {
        println!("  {count:4} {atom}");
    }
}
