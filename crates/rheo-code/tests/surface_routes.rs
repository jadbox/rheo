//! The route surface's mount graph: a router mounted by another router carries
//! the parent prefix, in the same file and across an import.

use rheo_code::surface::{ts_project_routes, ts_routes};

#[test]
fn a_within_file_mount_chain_resolves_to_the_full_prefix() {
    // The nested mounts come before their parent's mount, the real shape in
    // the held-out backend: the fixpoint, not one pass.
    let source = r#"
const admin = new Hono();
admin.get("/audit", (c) => c.json({}));
const api = new Hono();
const app = new Hono();
api.route("/admin", admin);
app.route("/api", api);
"#;
    let routes = ts_routes("src/main.ts", source);
    let paths: Vec<String> = routes.iter().map(|route| route.full_path()).collect();
    assert!(
        paths.contains(&"/api/admin/audit".to_string()),
        "{paths:?}"
    );
}

#[test]
fn a_cross_file_mount_carries_the_parent_prefix() {
    let files = vec![
        (
            "src/main.ts".to_string(),
            r#"
import { entriesAdmin } from "./admin-entries.ts";
const app = new Hono();
const api = new Hono();
const admin = new Hono();
admin.route("/entries", entriesAdmin);
api.route("/admin", admin);
app.route("/api", api);
"#
            .to_string(),
        ),
        (
            "src/admin-entries.ts".to_string(),
            r#"
export const entriesAdmin = new Hono();
entriesAdmin.get("/", (c) => c.json([]));
"#
            .to_string(),
        ),
    ];
    let routes = ts_project_routes(&files);
    let paths: Vec<String> = routes.iter().map(|route| route.full_path()).collect();
    assert!(
        paths.contains(&"/api/admin/entries".to_string()),
        "{paths:?}"
    );
}

#[test]
fn every_hono_router_in_a_file_is_a_surface() {
    // `tokensAdmin` is mounted from another file, so the file itself has no
    // mount edge for it; the `new Hono` binding is the surface.
    let source = r#"
export const mcp = new Hono();
export const tokensAdmin = new Hono();
tokensAdmin.get("/", (c) => c.json([]));
mcp.get("/tools", (c) => c.json([]));
"#;
    let routes = ts_routes("src/mcp.ts", source);
    let paths: Vec<String> = routes.iter().map(|route| route.full_path()).collect();
    assert!(paths.contains(&"/".to_string()), "{paths:?}");
    assert!(paths.contains(&"/tools".to_string()), "{paths:?}");
}
