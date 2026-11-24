//! Diagnostic: how many ordinary sentences does the construction grammar
//! accept? This is a measurement, not a gate. Run with:
//!
//! ```text
//! cargo run -p rheo-build --example phrasing
//! ```

const PROMPTS: &[&str] = &[
    // The current grammar, for a baseline.
    "make an html list with items cat, dog, fish",
    "create a markdown list with items a, b",
    "make a markdown file from pages 1-2 of doc.txt",
    "make an html list from the section titles of doc.txt",
    "make a rust function named f that returns a string that contains an html list with items a, b",
    "make a markdown table with headers Name, Age and rows Alice, 30 | Bob, 25",
    "develop a markdown numbered list with items one, two",
    "make an html list with items 'rock and roll', jazz",
    // Ordinary phrasing, not yet designed for.
    "turn pages 3-5 of book.pdf into markdown",
    "put the chapter titles in a bulleted list",
    "build an ordered list of one, two, three in steps.html",
    "write the section headings to outline.md",
    "make a numbered html list with items x, y",
    "list the items a, b, c as html",
    "save pages 14-26 as markdown in notes.md",
    "make a list of the chapters in book.pdf",
    "produce an html page with a list of cat, dog",
    "make an html bullet list with items a, b",
    "generate a markdown list from pages 1-2 of doc.txt",
    "turn the section titles into an html list",
    "make a rust function called area that returns a string containing a markdown list with items a, b",
    "make an html list with items cat in 'my notes.html'",
    "develop a markdown heading called Contents",
    "make an unordered list in html with items a, b",
    "write a markdown list of a, b, c to list.md",
    "make a markdown list from the chapter titles of book.pdf",
    "make a table in markdown with headers A, B and rows 1, 2",
    "create a markdown file from the chapters of book.pdf",
    "turn the first page of doc.txt into html",
    "make an html list with items cat, dog in notes.html",
];

fn main() {
    let mut resolved = 0usize;
    let mut scoped = 0usize;
    for prompt in PROMPTS {
        match rheo_build::parse_request(prompt) {
            Ok(Some(request)) if request.source.needs_scope() => {
                scoped += 1;
                println!("SCOPE   {prompt}\n        needs one document in scope");
            }
            Ok(Some(_)) => {
                resolved += 1;
                println!("RESOLVED {prompt}");
            }
            Ok(None) => println!("REFUSE  {prompt}\n        not a construction request"),
            Err(error) => println!("REFUSE  {prompt}\n        {error}"),
        }
    }
    let total = PROMPTS.len();
    println!(
        "\nresolved {resolved}/{total}, scope {scoped}/{total}, refused {}/{total}",
        total - resolved - scoped
    );
}
