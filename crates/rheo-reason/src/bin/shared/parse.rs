/// Parse the integer value that follows `flag`.
pub fn parse_usize(value: Option<&String>, flag: &str) -> Result<usize, String> {
    value
        .ok_or_else(|| format!("`{flag}` requires a number"))?
        .parse()
        .map_err(|_| format!("`{flag}` requires a number"))
}
