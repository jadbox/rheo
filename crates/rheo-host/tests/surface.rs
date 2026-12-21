//! The Go CLI surface: a documented `--flag` resolves to its declaration.

#[test]
fn a_go_flag_is_an_implementation() {
    let dir = std::env::temp_dir().join(format!("rheo-go-surface-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::write(
        dir.join("README.md"),
        "Run `--images`, `--image-max-rows`, or `--help`.\n",
    )
    .expect("guide");
    std::fs::write(dir.join("go.mod"), "module fixture\n\ngo 1.22\n").expect("mod");
    std::fs::write(
        dir.join("main.go"),
        "package main\n\nimport \"github.com/spf13/cobra\"\n\nvar rootCmd = &cobra.Command{}\n\nfunc main() {\n\trootCmd.Flags().BoolVarP(&images, \"images\", \"\", true, \"\")\n\trootCmd.Flags().IntVar(&imageMaxRows, \"image-max-rows\", 20, \"\")\n\trootCmd.Flags().BoolVarP(&debug, \"debug\", \"\", false, \"\")\n}\n",
    )
    .expect("go");
    let surface = rheo_host::surface::surface(&dir);
    assert_eq!(surface.flags_documented, 3);
    assert_eq!(surface.flags_implemented, 3);
    assert!(
        surface.flags_missing.is_empty(),
        "{:?}",
        surface.flags_missing
    );
    assert_eq!(surface.flags_hidden, vec!["--debug".to_string()]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_guide_route_is_a_two_citation_promise_and_an_unpromised_route_is_hidden() {
    let dir = std::env::temp_dir().join(format!("rheo-route-surface-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("src");
    std::fs::write(
        dir.join("README.md"),
        "Connect `/api/mcp`; the backend serves `/api`, but `/api/gone` is not wired.\n\
         Deployment lives in `/etc/nginx.conf`.\n",
    )
    .expect("guide");
    std::fs::write(
        dir.join("src/main.ts"),
        r#"
const app = new Hono();
const mcp = new Hono();
mcp.post("/", (c) => c.json({}));
mcp.get("/tools", (c) => c.json([]));
app.route("/api/mcp", mcp);
app.get("/api/hidden", (c) => c.json({}));
"#,
    )
    .expect("ts");
    let surface = rheo_host::surface::routes(&dir);
    assert_eq!(surface.routes.len(), 3, "{:?}", surface.routes);
    assert_eq!(surface.promised.len(), 1, "{:?}", surface.promised);
    assert_eq!(surface.promised[0].0.path, "/api/mcp");
    assert_eq!(surface.mounts.len(), 1, "{:?}", surface.mounts);
    assert_eq!(surface.mounts[0].path, "/api");
    assert_eq!(surface.hidden.len(), 2, "{:?}", surface.hidden);
    assert_eq!(surface.missing.len(), 1, "{:?}", surface.missing);
    assert_eq!(surface.missing[0].path, "/api/gone");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_test_request_witnesses_a_mounted_route() {
    let dir = std::env::temp_dir().join(format!("rheo-route-witness-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("src");
    std::fs::write(dir.join("README.md"), "Connect `/api/mcp`.\n").expect("guide");
    std::fs::write(
        dir.join("src/main.ts"),
        r#"
const app = new Hono();
const mcp = new Hono();
mcp.get("/tools", (c) => c.json([]));
app.route("/api/mcp", mcp);
"#,
    )
    .expect("ts");
    std::fs::write(
        dir.join("src/api.test.ts"),
        r#"test("tools", () => app.request("/api/mcp/tools"));"#,
    )
    .expect("test");
    let surface = rheo_host::surface::routes(&dir);
    assert_eq!(surface.routes.len(), 1, "{:?}", surface.routes);
    assert_eq!(surface.witnessed, 1, "{:?}", surface.gaps);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_clap_derive_long_flag_is_an_implementation() {
    let dir = std::env::temp_dir().join(format!("rheo-clap-surface-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("src");
    std::fs::write(
        dir.join("README.md"),
        "Run `demo --json`, `demo --max-rows`, `demo --no-quarantine`.\n",
    )
    .expect("guide");
    std::fs::write(
        dir.join("src/main.rs"),
        r#"
#[derive(Parser)]
struct Cli {
    #[arg(long, global = true)]
    json: bool,
    #[arg(long = "max-rows")]
    max_rows: Option<usize>,
}
"#,
    )
    .expect("rust");
    let surface = rheo_host::surface::surface(&dir);
    assert_eq!(surface.flags_documented, 3);
    assert_eq!(surface.flags_implemented, 2, "{surface:?}");
    assert_eq!(surface.flags_missing, vec!["--no-quarantine".to_string()]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_installers_flag_is_foreign_not_missing() {
    let dir = std::env::temp_dir().join(format!("rheo-foreign-surface-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("src");
    std::fs::write(
        dir.join("README.md"),
        "Install the app:\n\n```bash\nbrew install --cask demo\n```\n\n\
         Normal installs need no `--no-quarantine`; the app accepts `--json`.\n",
    )
    .expect("guide");
    std::fs::write(
        dir.join("src/main.rs"),
        "#[derive(Parser)]\nstruct Cli {\n    #[arg(long)]\n    json: bool,\n}\n",
    )
    .expect("rust");
    let surface = rheo_host::surface::surface(&dir);
    assert_eq!(surface.flags_documented, 2, "{surface:?}");
    assert_eq!(surface.flags_implemented, 1, "{surface:?}");
    assert_eq!(surface.flags_foreign, vec!["--no-quarantine".to_string()]);
    assert!(surface.flags_missing.is_empty(), "{surface:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_documented_short_flag_promises_its_long_form() {
    let dir = std::env::temp_dir().join(format!("rheo-short-surface-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::write(
        dir.join("README.md"),
        "Use `demo -p` for a pager and `demo --tui` for the TUI.\n",
    )
    .expect("guide");
    std::fs::write(dir.join("go.mod"), "module fixture\n\ngo 1.22\n").expect("mod");
    std::fs::write(
        dir.join("main.go"),
        "package main\n\nimport \"github.com/spf13/cobra\"\n\nvar rootCmd = &cobra.Command{}\n\nfunc main() {\n\trootCmd.Flags().BoolVarP(&pager, \"pager\", \"p\", false, \"\")\n\trootCmd.Flags().BoolVarP(&tui, \"tui\", \"t\", false, \"\")\n\trootCmd.Flags().BoolVarP(&mouse, \"mouse\", \"m\", false, \"\")\n\t_ = rootCmd.Flags().MarkHidden(\"mouse\")\n}\n",
    )
    .expect("go");
    let surface = rheo_host::surface::surface(&dir);
    assert_eq!(surface.flags_documented, 2, "{surface:?}");
    assert_eq!(surface.flags_implemented, 2, "{surface:?}");
    assert!(
        surface.flags_hidden.is_empty(),
        "a short promise resolves the long, and MarkHidden is not a leak: {surface:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
