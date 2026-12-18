//! The Rust adapter: the clause-to-Rust emitter and its derived tests.
//!
//! The projector is the engine's; this crate spells the body it is handed.

pub mod arm_table;
pub mod boundaries;
pub mod census;
pub mod code_prose;
pub mod core_ast;
pub mod core_emit;
pub mod dispatch;
pub mod join_apply;
pub mod lexicon;
pub mod oracle;
pub mod reader_seq;
pub mod rescan;
pub mod spec_rust;
pub mod subblock;
pub use lexicon::*;
pub use spec_rust::*;

/// The Rust adapter's syntax surface for the shared engine.
pub struct RustAdapter;

pub static ADAPTER: RustAdapter = RustAdapter;

impl rheo_reason::adapter::CodeAdapter for RustAdapter {
    fn name(&self) -> &'static str {
        "Rust"
    }

    fn optimize_kind(&self) -> rheo_reason::adapter::OptimizeKind {
        rheo_reason::adapter::OptimizeKind::Rust
    }

    fn formatter(&self) -> Option<(&'static str, &'static [&'static str])> {
        Some(("rustfmt", &["--edition", "2024"]))
    }

    fn function_names(&self, source: &str) -> Vec<String> {
        rheo_reason::adapter::library_function_names(source)
    }

    fn function_range(&self, source: &str, name: &str) -> Option<(usize, usize)> {
        let slice = rheo_reason::adapter::function_slice(source, name)?;
        let start = source.find(slice)?;
        Some((start, start + slice.len()))
    }

    fn explain(&self, source: &str, name: &str) -> Result<String, String> {
        let slice = rheo_reason::adapter::function_slice(source, name)
            .ok_or_else(|| format!("`{name}` is not a function"))?;
        code_prose::explain_function(slice)
    }

    fn entry_point(&self, source: &str, name: &str) -> bool {
        code_prose::entry_point(source, name)
    }

    fn cfg_gated(&self, source: &str, name: &str) -> bool {
        code_prose::cfg_gated(source, name)
    }

    fn documented_contract(&self, source: &str, name: &str) -> Option<String> {
        rheo_reason::adapter::documented_contract(source, name)
    }

    fn contract_verdict(
        &self,
        source: &str,
        name: &str,
        path: &std::path::Path,
    ) -> Option<rheo_reason::adapter::ContractVerdict> {
        let bare = name.rsplit('.').next().unwrap_or(name);
        let doc = rheo_reason::adapter::documented_contract(source, bare)?;
        Some(rheo_reason::adapter::rust_contract_check(
            &doc,
            source,
            bare,
            &path.display().to_string(),
        ))
    }

    fn production_source(&self, source: &str) -> String {
        rheo_reason::adapter::without_tests(source)
    }

    fn is_test_path(&self, path: &std::path::Path) -> bool {
        path.components()
            .any(|part| part.as_os_str() == "tests" || part.as_os_str() == "test")
    }

    fn changed_tests(&self, before: &str, after: &str) -> Vec<String> {
        let before_slices = rheo_reason::adapter::test_function_slices(before);
        let mut changed = Vec::new();
        for (name, start, end) in rheo_reason::adapter::test_function_slices(after) {
            let after_slice = &after[start..end];
            let before_slice = before_slices
                .iter()
                .find(|(known, _, _)| known == &name)
                .map(|(_, before_start, before_end)| &before[*before_start..*before_end]);
            if Some(after_slice) != before_slice {
                let bare = name.rsplit('.').next().unwrap_or(&name).to_string();
                if !changed.contains(&bare) {
                    changed.push(bare);
                }
            }
        }
        changed
    }

    fn declaration_contract(&self, source: &str, name: &str) -> Result<String, String> {
        let slice = rheo_reason::adapter::function_slice(source, name)
            .ok_or_else(|| format!("no source declaration for `{name}`"))?;
        let open = slice
            .find('{')
            .ok_or_else(|| format!("`{name}` has no body"))?;
        let found = rheo_reason::adapter::declared(name, &slice[..open], true, true)
            .map_err(|reason| reason.label())?;
        let arguments = match found.arity {
            0 => "no arguments".to_string(),
            1 => "1 argument".to_string(),
            count => format!("{count} arguments"),
        };
        let value = if found.ret_text.is_empty() || found.ret_text.trim() == "()" {
            "returns nothing".to_string()
        } else {
            format!(
                "returns `{}`",
                found
                    .ret_text
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            )
        };
        Ok(format!("takes {arguments}; {value}"))
    }

    fn declaration_signature(
        &self,
        source: &str,
        name: &str,
    ) -> Result<(rheo_reason::adapter::Signature, usize), String> {
        rheo_reason::adapter::from_source(source, name).map_err(|reason| reason.label())
    }
}
