//! Shared command-line argument helpers.

/// The value that follows `flag` in `rest`, if both are present.
pub(crate) fn flag_value<'a>(rest: &'a [String], flag: &str) -> Option<&'a str> {
    rest.windows(2)
        .find(|pair| pair[0] == flag)
        .map(|pair| pair[1].as_str())
}
