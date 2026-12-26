//! Heidenhain DIN/ISO (D7.4): the reader and the commands on the code file of the dialect and
//! the profile of `tests/fixtures/heidenhain-iso/reader-profile.json`, which the TypeScript
//! tests read too. Every program is synthetic.
//!
//! Page numbers in the comments are those of `docs/planning/syntax/syntax-heidenhain-iso.md`:
//! `640` is the TNC 640 DIN/ISO user's manual, `426` the one of the TNC 426 and TNC 430.

use std::path::PathBuf;

use gedit_nc::json::Json;
use gedit_nc::lex::{self, Kind, LineState, Token};

fn load(path: &str) -> Json {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let text = std::fs::read_to_string(root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    Json::parse(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn reader_profile() -> Json {
    load("tests/fixtures/heidenhain-iso/reader-profile.json")
        .get("profile")
        .clone()
}

/// `kind:text`, and for a word its address and value, as the shared golden writes a token.
fn written(token: &Token) -> String {
    let mut out = format!("{}:{}", token.kind.as_str(), token.text);
    if token.kind == Kind::Word {
        out.push_str(&format!(
            "|{}|{}{}",
            token.address.as_deref().unwrap_or(""),
            token.value_text.as_deref().unwrap_or(""),
            if token.incremental { "|+I" } else { "" }
        ));
    }
    out
}

#[test]
fn every_line_reads_as_the_golden_typescript_reads_too() {
    let cp = lex::compile_profile(&reader_profile()).expect("the profile compiles");
    let golden = load("tests/fixtures/heidenhain-iso/reader-tokens.json");
    assert!(golden.get("lines").items().len() >= 45);
    for entry in golden.get("lines").items() {
        let line = entry.get("line").as_str().expect("line");
        let (tokens, _) = lex::tokenize_line(line, &cp, None::<LineState>);
        let got: Vec<String> = tokens
            .iter()
            .filter(|token| token.kind != Kind::Whitespace)
            .map(written)
            .collect();
        let want: Vec<&str> = entry
            .get("tokens")
            .items()
            .iter()
            .filter_map(Json::as_str)
            .collect();
        assert_eq!(got, want, "{line}");
    }
}
