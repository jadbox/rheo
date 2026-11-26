//! Plugin identity for `rheo-simplify`.

use plugin_api::Plugin;

/// Static plugin identity for the simplification/compaction router.
#[derive(Debug, Clone, Copy, Default)]
pub struct SimplifyPlugin;

impl Plugin for SimplifyPlugin {
    fn name(&self) -> &'static str {
        "simplify"
    }
}
