//! Text positions and edit application shared by planners and the host.
//!
//! LSP positions are zero-based lines and UTF-16 code units. Rust source may
//! contain non-ASCII identifiers and string literals, so a byte offset is
//! computed from the UTF-16 column rather than assuming bytes.

use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    pub line: u32,
    pub character: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub start: Position,
    pub end: Position,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextEdit {
    pub range: Range,
    pub new_text: String,
}

/// All edits for one file, with a preview of what each edit replaces.
#[derive(Debug, Clone)]
pub struct FileEdit {
    pub path: PathBuf,
    pub edits: Vec<TextEdit>,
    /// `(line, old, new)` for the approval report.
    pub previews: Vec<(u32, String, String)>,
}

/// Byte offset of an LSP position. Rejects a column beyond the line and a
/// column inside a surrogate pair.
pub fn offset_of(text: &str, position: Position) -> Result<usize, String> {
    let mut offset = 0usize;
    let mut line_index = 0u32;
    for line in text.split_inclusive('\n') {
        if line_index == position.line {
            let content = line.strip_suffix('\n').unwrap_or(line);
            let mut units = 0u32;
            for (index, ch) in content.char_indices() {
                if units == position.character {
                    return Ok(offset + index);
                }
                units += ch.len_utf16() as u32;
                if units > position.character {
                    return Err(format!(
                        "line {} column {} splits a surrogate pair",
                        position.line, position.character
                    ));
                }
            }
            if units == position.character {
                return Ok(offset + content.len());
            }
            return Err(format!(
                "line {} column {} is past the line end",
                position.line, position.character
            ));
        }
        offset += line.len();
        line_index += 1;
    }
    if line_index == position.line && position.character == 0 {
        return Ok(offset);
    }
    Err(format!("line {} does not exist", position.line))
}

pub fn text_at<'a>(text: &'a str, range: &Range) -> Result<&'a str, String> {
    let start = offset_of(text, range.start)?;
    let end = offset_of(text, range.end)?;
    if start > end {
        return Err("range start is after its end".to_string());
    }
    Ok(&text[start..end])
}

/// Apply non-overlapping edits. Edits are sorted by position and applied from
/// the end so earlier offsets stay valid.
pub fn apply_edits(text: &str, edits: &[TextEdit]) -> Result<String, String> {
    let mut spans = Vec::with_capacity(edits.len());
    for edit in edits {
        let start = offset_of(text, edit.range.start)?;
        let end = offset_of(text, edit.range.end)?;
        if start > end {
            return Err("edit range start is after its end".to_string());
        }
        spans.push((start, end, &edit.new_text));
    }
    spans.sort_by_key(|(start, end, _)| (*start, *end));
    for pair in spans.windows(2) {
        if pair[0].1 > pair[1].0 {
            return Err("overlapping edits".to_string());
        }
    }
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0usize;
    for (start, end, new_text) in spans {
        if start < cursor {
            return Err("edits are not ordered".to_string());
        }
        out.push_str(&text[cursor..start]);
        out.push_str(new_text);
        cursor = end;
    }
    out.push_str(&text[cursor..]);
    Ok(out)
}

/// LSP position for a byte offset (UTF-16 column).
pub fn position_of(text: &str, offset: usize) -> Position {
    let offset = offset.min(text.len());
    let mut line = 0u32;
    let mut line_start = 0usize;
    for (index, ch) in text.char_indices() {
        if index >= offset {
            break;
        }
        if ch == '\n' {
            line += 1;
            line_start = index + 1;
        }
    }
    let column = text[line_start..offset]
        .chars()
        .map(|ch| ch.len_utf16() as u32)
        .sum();
    Position {
        line,
        character: column,
    }
}

/// A question's lookup spelling: lowercase ASCII words, one space, an
/// apostrophe kept. The one normalizer for prompt plugins.
pub fn normalize_question(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() || ch == '\'' {
            out.push(ch.to_ascii_lowercase());
            space = false;
        } else if !space {
            out.push(' ');
            space = true;
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_utf16_units_not_bytes() {
        let text = "let x = \"héllo 😀\";\n";
        // The emoji is two UTF-16 units; the closing quote is column 17 and
        // the semicolon column 18.
        let position = Position {
            line: 0,
            character: 18,
        };
        let offset = offset_of(text, position).expect("offset");
        assert_eq!(&text[offset..offset + 1], ";");
        assert!(
            offset_of(
                text,
                Position {
                    line: 0,
                    character: 16
                }
            )
            .is_err()
        );
    }

    #[test]
    fn maps_byte_offsets_to_positions() {
        let text = "a\nbb\nccc";
        assert_eq!(
            position_of(text, 0),
            Position {
                line: 0,
                character: 0
            }
        );
        assert_eq!(
            position_of(text, 2),
            Position {
                line: 1,
                character: 0
            }
        );
        assert_eq!(
            position_of(text, 3),
            Position {
                line: 1,
                character: 1
            }
        );
        assert_eq!(
            position_of(text, 5),
            Position {
                line: 2,
                character: 0
            }
        );
    }

    #[test]
    fn applies_edits_from_the_end() {
        let text = "pub fn add(a: i32) -> i32 {\n    a\n}\n";
        let edits = vec![
            TextEdit {
                range: Range {
                    start: Position {
                        line: 0,
                        character: 7,
                    },
                    end: Position {
                        line: 0,
                        character: 10,
                    },
                },
                new_text: "sum".to_string(),
            },
            TextEdit {
                range: Range {
                    start: Position {
                        line: 2,
                        character: 0,
                    },
                    end: Position {
                        line: 2,
                        character: 1,
                    },
                },
                new_text: "}".to_string(),
            },
        ];
        let out = apply_edits(text, &edits).expect("apply");
        assert_eq!(out, "pub fn sum(a: i32) -> i32 {\n    a\n}\n");
    }

    #[test]
    fn rejects_overlapping_edits() {
        let text = "abcdef";
        let edit = |start, end| TextEdit {
            range: Range {
                start: Position {
                    line: 0,
                    character: start,
                },
                end: Position {
                    line: 0,
                    character: end,
                },
            },
            new_text: "x".to_string(),
        };
        assert!(apply_edits(text, &[edit(0, 3), edit(2, 4)]).is_err());
    }
}
