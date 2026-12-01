//! `rheo ask "check <dir>"` on semicolon-free JavaScript: the source's
//! statement terminators and its `var` declaration word are spellings, not
//! differences. A regex literal must not hide a terminator from the scanner.

use std::fs;
use std::process::Command;

#[test]
fn a_semicolon_free_body_is_exact() {
    let dir = std::env::temp_dir().join(format!("rheo-asi-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("windows.js"),
        "function checkPathExt (path, options) {
    var pathext = options.pathExt !== undefined ? options.pathExt : process.env.PATHEXT
    if (!pathext) { return true }
    pathext = pathext.split(';')
    for (var i = 0; i < pathext.length; i++) {
        var p = pathext[i].toLowerCase()
        if (p && path.substr(-p.length).toLowerCase() === p) { return true }
    }
    return false
}
",
    )
    .unwrap();
    // A regex literal before the body's last statements: the shared code mask
    // reads `/.` as an unterminated string and keeps every later `;`.
    fs::write(
        dir.join("which.js"),
        "function getPathInfo (cmd, opt) {
    const colon = opt.colon || ':'
    const pathEnv = cmd.match(/\\./) ? [''] : opt.path.split(colon)
    return { pathEnv, colon, }
}
",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("check {}", dir.display()))
        .output()
        .expect("run");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.status.success(), "{text}");
    assert!(
        !text
            .lines()
            .any(|line| line.contains("not exact: the body")),
        "{text}"
    );
    let _ = fs::remove_dir_all(&dir);
}
