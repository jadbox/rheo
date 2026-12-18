//! The adapter's three neutral facts: header, dedented body, and docstring.
//! Shared code calls these instead of parsing Python syntax itself.

const SOURCE: &str = "class Parser:\n    def parse(self, text: str) -> int:\n        \"\"\"Parse text.\n\n        Raises:\n            ValueError: if empty.\n        \"\"\"\n        return len(text)\n";

#[test]
fn header_body_and_documented_contract_are_adapter_facts() {
    assert_eq!(
        rheo_py::function_header(SOURCE, "Parser.parse").as_deref(),
        Some("def parse(self, text: str) -> int")
    );
    assert_eq!(
        rheo_py::function_body(SOURCE, "Parser.parse").as_deref(),
        Ok("\"\"\"Parse text.\n\n        Raises:\n            ValueError: if empty.\n        \"\"\"\nreturn len(text)")
    );
    assert_eq!(
        rheo_py::documented_contract(SOURCE, "Parser.parse").as_deref(),
        Some("Parse text.\n\nRaises:\n    ValueError: if empty.")
    );
}

#[test]
fn an_async_header_keeps_its_keyword_without_the_colon() {
    let source = "async def load(path: str) -> str:\n    return path\n";
    assert_eq!(
        rheo_py::function_header(source, "load").as_deref(),
        Some("async def load(path: str) -> str")
    );
}
