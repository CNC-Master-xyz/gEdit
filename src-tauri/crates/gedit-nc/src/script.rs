//! What a command reads and writes (script contract v2, plan §7.5). The Rust twin of the
//! helpers of `gedit_nc.py` itself: the context, the input lines, the lines above a
//! selection, the name of a tool, and the `report` and `envelope` results.
//!
//! A command gets the document's text (LF-joined) and a context (`ScriptContextV2`: profile,
//! codes, machine, channels, input, params), and answers new text, a report or an envelope as
//! one line of compact JSON, exactly what `json.dump(payload, ensure_ascii=False)` writes.

use crate::json::{Json, Obj};
use crate::lex::{self, Kind, Token};
use crate::unicode_names::{DASHES, NAMES};

/// The environment variable that names the context JSON file.
pub const CONTEXT_ENV: &str = "GEDIT_CONTEXT";

/// The contract version the app writes and this module understands.
pub const CONTRACT: i64 = 2;

// ---------------------------------------------------------------------------
// Input
// ---------------------------------------------------------------------------

/// The context a JSON text holds, or an error that says why it cannot be read. Anything but
/// an object is an empty context.
pub fn parse_context(text: &str) -> Result<Json, String> {
    let data = Json::parse(text)?;
    Ok(if data.as_obj().is_some() {
        data
    } else {
        Json::Obj(Obj::new())
    })
}

/// The `ScriptContextV2` (plan §7.5) out of the file `GEDIT_CONTEXT` names, or an empty
/// object: no variable is a v1 run, and a file that cannot be read is reported on stderr and
/// treated the same way.
pub fn load_context() -> Json {
    let empty = || Json::Obj(Obj::new());
    let path = match std::env::var(CONTEXT_ENV) {
        Ok(path) if !path.is_empty() => path,
        _ => return empty(),
    };
    let read = std::fs::read_to_string(&path)
        .map_err(|e| e.to_string())
        .and_then(|text| parse_context(&text));
    match read {
        Ok(context) => context,
        Err(error) => {
            eprintln!("gedit_nc: cannot read {} ({})", CONTEXT_ENV, error);
            empty()
        }
    }
}

/// The input text as lines, split on `\n`, without the line endings. A trailing newline
/// shows up as a final empty element, and it has to be preserved on the way out.
pub fn split_input(text: &str) -> Vec<String> {
    text.split('\n').map(str::to_string).collect()
}

/// stdin as a list of lines ([`split_input`]); an error for input that is not UTF-8.
pub fn read_input() -> Result<Vec<String>, String> {
    use std::io::Read;
    let mut raw = Vec::new();
    std::io::stdin()
        .read_to_end(&mut raw)
        .map_err(|e| e.to_string())?;
    let text = String::from_utf8(raw).map_err(|e| e.to_string())?;
    Ok(split_input(&text))
}

/// The document lines above `input.startLine`, or none when they cannot be used.
///
/// `input.precedingLines` is used only when the scope is `selection`, the field is a list
/// of strings, and `len(precedingLines) == input.startLine - 1`, so that the lines really
/// are all the lines above the first editable one: a tracker primed with half the program is
/// a confident wrong answer. Feed the answer to `modal::prime_tracker`.
pub fn preceding_lines(context: &Json) -> Vec<String> {
    let scope = context.get("input");
    if scope.get("scope").as_str() != Some("selection") {
        return Vec::new();
    }
    let lines = match scope.get("precedingLines") {
        Json::Arr(lines) if !lines.is_empty() => lines,
        _ => return Vec::new(),
    };
    let texts: Vec<String> = lines
        .iter()
        .filter_map(|line| line.as_str().map(str::to_string))
        .collect();
    let start = match scope.get("startLine") {
        Json::Int(start) => *start,
        _ => return Vec::new(),
    };
    if texts.len() != lines.len() || texts.len() as i64 != start - 1 {
        return Vec::new();
    }
    texts
}

// ---------------------------------------------------------------------------
// Tools and words (M13 review)
// ---------------------------------------------------------------------------

fn all_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// `T01` -> `T1`, `T0101` -> `T1` on a lathe profile, `"MILL_D10"` -> `MILL_D10`.
///
/// `tool` is the station as the profile's `toolCall.tool` reads it; the two switches are the
/// profile's `toolList.dropLeadingZeros` and `collapseOffsetDigits`. A name keeps every
/// character it was written with, and one made of digits only keeps its quotation marks too
/// (`"007"`), so it is never shown as the number it is not.
pub fn tool_label(tool: &str, drop_leading_zeros: bool, collapse_offset_digits: bool) -> String {
    let quoted = tool.chars().count() >= 2 && tool.starts_with('"') && tool.ends_with('"');
    if quoted {
        let value = &tool[1..tool.len() - 1];
        return if all_digits(value) || value.is_empty() {
            tool.to_string()
        } else {
            value.to_string()
        };
    }
    let mut value = tool;
    if collapse_offset_digits
        && all_digits(value)
        && value.len() >= 4
        && value.len().is_multiple_of(2)
    {
        value = &value[..value.len() / 2];
    }
    if !value.starts_with(|c: char| c.is_ascii_digit()) {
        return value.to_string();
    }
    if drop_leading_zeros {
        // `^0+(?=\d)`: the zeros in front of another digit.
        let zeros = value.bytes().take_while(|b| *b == b'0').count();
        let dropped = if value[zeros..].starts_with(|c: char| c.is_ascii_digit()) {
            zeros
        } else {
            zeros.saturating_sub(1)
        };
        value = &value[dropped..];
    }
    format!("T{}", value)
}

/// The Unicode name of a character, where the table has it (`unicode_names.rs`).
pub(crate) fn name_of(character: char) -> Option<&'static str> {
    let code = character as u32;
    NAMES
        .binary_search_by_key(&code, |(known, _)| *known)
        .ok()
        .map(|at| NAMES[at].1)
}

/// Why a word has no value, when a character no control reads stands right after it.
///
/// `Z–5.` (an en dash) is what a dash pasted from a document makes of a word: the address
/// `Z`, a character the tokenizer cannot read (an `unknown` token) and a bare `5.`. Answers
/// `(written, why)`: the three as they stand in the line and `no number can be read after Z
/// (the next character is U+2013 EN DASH, not the ASCII minus sign -)`. `None` for anything
/// else. `token` is one of `tokens`, the tokens of its line.
pub fn unreadable_value(token: &Token, tokens: &[Token]) -> Option<(String, String)> {
    if token.kind != Kind::Word
        || token.value_text.is_some()
        || token.address.as_deref().is_none_or(str::is_empty)
    {
        return None;
    }
    let after: Vec<&Token> = tokens.iter().filter(|t| t.start >= token.end).collect();
    let odd = match after.first() {
        Some(odd) if odd.kind == Kind::Unknown && odd.start == token.end => *odd,
        _ => return None,
    };
    let character = odd.text.chars().next()?;
    // The bare number behind it (`5.`).
    let number = after.get(1).filter(|next| {
        next.start == odd.end
            && next.kind == Kind::Word
            && next.address.is_none()
            && next.end != odd.end
    });
    let written = format!(
        "{}{}{}",
        token.text,
        odd.text,
        number.map_or("", |next| next.text.as_str())
    );
    let name = name_of(character).unwrap_or("");
    let mut shown = format!("U+{:04X}", character as u32);
    if !name.is_empty() {
        shown.push(' ');
        shown.push_str(name);
    }
    // A dash or a minus sign of another script is what was meant as a minus.
    if DASHES.binary_search(&(character as u32)).is_ok() || name.contains("MINUS") {
        shown.push_str(", not the ASCII minus sign -");
    }
    Some((
        lex::py_strip(&written).to_string(),
        format!(
            "no number can be read after {} (the next character is {})",
            lex::py_strip(&token.text),
            shown
        ),
    ))
}

/// What a command run produced: what Python writes to stdout and stderr, and its exit code.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Outcome {
    /// A run that wrote its result.
    pub fn ok(payload: &Json) -> Outcome {
        Outcome {
            code: 0,
            stdout: result_text(payload),
            stderr: String::new(),
        }
    }

    /// A run that refused, with one line on stderr (`print(message, file=sys.stderr)`).
    pub fn refused(message: &str) -> Outcome {
        Outcome {
            code: 1,
            stdout: String::new(),
            stderr: format!(
                "{}
",
                message
            ),
        }
    }
}

// ---------------------------------------------------------------------------
// Output
// ---------------------------------------------------------------------------

/// The result as one line of compact UTF-8 JSON, with its line ending (`_write_json`).
pub fn result_text(payload: &Json) -> String {
    let mut text = payload.dump();
    text.push('\n');
    text
}

fn with_notes(mut payload: Obj, message: Option<&str>, findings: Option<&[Json]>) -> Json {
    if let Some(message) = message {
        payload.insert("message", Json::from(message));
    }
    if let Some(findings) = findings {
        payload.insert("findings", Json::Arr(findings.to_vec()));
    }
    Json::Obj(payload)
}

/// A `report` result (`output = "report"`): `columns` are `{"key", "label"}` in display
/// order, `rows` objects keyed by those keys. A row or finding that carries `line` is
/// clickable in the results panel; `findings` are `{"line", "message", "severity"}`.
pub fn report(
    title: &str,
    columns: &[Json],
    rows: &[Json],
    message: Option<&str>,
    findings: Option<&[Json]>,
) -> Json {
    let mut payload = Obj::new();
    payload.insert("title", Json::from(title));
    payload.insert("columns", Json::Arr(columns.to_vec()));
    payload.insert("rows", Json::Arr(rows.to_vec()));
    with_notes(payload, message, findings)
}

/// An `envelope` result (`envelope = true` in the header): new text together with a summary
/// and warnings. `text` is used exactly as given.
pub fn envelope(text: &str, message: Option<&str>, findings: Option<&[Json]>) -> Json {
    let mut payload = Obj::new();
    payload.insert("text", Json::from(text));
    with_notes(payload, message, findings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_is_named_the_way_the_tool_list_names_it() {
        assert_eq!(tool_label("01", true, false), "T1");
        assert_eq!(tool_label("01", false, false), "T01");
        assert_eq!(tool_label("0101", true, true), "T1");
        assert_eq!(tool_label("0", true, false), "T0");
        assert_eq!(tool_label("000", true, false), "T0");
        assert_eq!(tool_label("\"MILL_D10\"", true, false), "MILL_D10");
        assert_eq!(tool_label("\"007\"", true, false), "\"007\"");
        assert_eq!(tool_label("\"\"", true, false), "\"\"");
        assert_eq!(tool_label("QS5", true, false), "QS5");
        assert_eq!(tool_label("", true, true), "");
    }

    #[test]
    fn the_lines_above_a_selection_are_used_whole_or_not_at_all() {
        let context = |text: &str| Json::parse(text).unwrap();
        let whole = context(
            r#"{"input": {"scope": "selection", "startLine": 3, "precedingLines": ["a", "b"]}}"#,
        );
        assert_eq!(preceding_lines(&whole), ["a", "b"]);
        for broken in [
            r#"{"input": {"scope": "document", "startLine": 3, "precedingLines": ["a", "b"]}}"#,
            r#"{"input": {"scope": "selection", "startLine": 4, "precedingLines": ["a", "b"]}}"#,
            r#"{"input": {"scope": "selection", "startLine": 3, "precedingLines": ["a", 5]}}"#,
            r#"{"input": {"scope": "selection", "startLine": true, "precedingLines": []}}"#,
            r#"{"input": {"scope": "selection", "startLine": 3.0, "precedingLines": ["a", "b"]}}"#,
            r#"{}"#,
        ] {
            assert!(preceding_lines(&context(broken)).is_empty(), "{}", broken);
        }
    }

    #[test]
    fn a_result_is_one_line_of_compact_json() {
        let column = Json::parse(r#"{"key": "tool", "label": "Tool"}"#).unwrap();
        let row = Json::parse(r#"{"tool": "T1", "line": 4}"#).unwrap();
        assert_eq!(
            result_text(&report("Tools", &[column], &[row], Some("1 tool"), None)),
            "{\"title\": \"Tools\", \"columns\": [{\"key\": \"tool\", \"label\": \"Tool\"}], \"rows\": [{\"tool\": \"T1\", \"line\": 4}], \"message\": \"1 tool\"}\n"
        );
        assert_eq!(
            result_text(&envelope("G1 X1\n", None, Some(&[]))),
            "{\"text\": \"G1 X1\\n\", \"findings\": []}\n"
        );
    }

    #[test]
    fn the_name_table_is_sorted() {
        assert!(NAMES.windows(2).all(|pair| pair[0].0 < pair[1].0));
        assert!(DASHES.windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!(name_of('\u{2013}'), Some("EN DASH"));
        assert_eq!(name_of('\u{1F600}'), None);
    }
}
