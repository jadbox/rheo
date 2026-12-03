#[test]
fn scratch() {
    for path in [
        "/tmp/opencode/fd.txt",
        "/tmp/opencode/ip.txt",
        "/tmp/opencode/ie.txt",
    ] {
        let Ok(s) = std::fs::read_to_string(path) else {
            eprintln!("skip: {path} not found");
            continue;
        };
        match rheo_reason::spec::project_prose("x", s.trim()) {
            Ok(spec) => {
                for e in &spec.effects {
                    eprintln!(
                        "{path}: kind={} subject={:?} relation={:?} object={:?}",
                        e.kind, e.subject, e.relation, e.object
                    );
                }
            }
            Err(r) => eprintln!("{path}: ERR {r}"),
        }
    }
}
