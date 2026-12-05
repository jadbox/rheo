//! One TSV escaping pair for the read-side ledgers. A tab or newline is a
//! field separator, so clean flattens it; escape is the JSON rendering.
//! Three modules carried byte-identical copies (graph, index, review); this is
//! the one definition.

/// Flatten tabs and newlines so a value stays one TSV field.
pub(crate) fn clean(text: &str) -> String {
    text.replace(['\t', '\n'], " ")
}

/// Escape a value for a quoted JSON/TSV cell.
pub(crate) fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}
