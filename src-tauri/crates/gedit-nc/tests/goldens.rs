//! The lexer against the goldens the TypeScript core is held to as well.
//!
//! `tests/fixtures/tokens/<profileId>.json` and `tests/fixtures/numberformat.cases.json` are
//! read by `src/lib/core/nc/tokenizer.test.ts` and `numberFormat.test.ts` as well. When one
//! of the two has to change, the fixture changes with it and both are run again.

use std::path::PathBuf;

use gedit_nc::json::{Json, Obj};
use gedit_nc::lex::{self, Kind, LineState, NumericLiteral, Token};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures")
}

fn load(path: &PathBuf) -> Json {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    Json::parse(&text).unwrap_or_else(|e| panic!("{}: {}", path.display(), e))
}

/// Every built-in profile id, sorted: the resolved profiles, as the app uses them.
fn profile_ids() -> Vec<String> {
    let mut ids: Vec<String> = std::fs::read_dir(fixtures().join("resolved/profiles"))
        .expect("tests/fixtures/resolved/profiles")
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            if path.extension()? == "json" {
                Some(path.file_stem()?.to_string_lossy().into_owned())
            } else {
                None
            }
        })
        .collect();
    ids.sort();
    ids
}

fn field(token: &Token, key: &str) -> Json {
    let optional = |text: &Option<String>| {
        text.as_ref()
            .map_or(Json::Null, |text| Json::from(text.as_str()))
    };
    match key {
        "kind" => Json::from(token.kind.as_str()),
        "start" => Json::from(token.start),
        "end" => Json::from(token.end),
        "text" => Json::from(token.text.as_str()),
        "address" => optional(&token.address),
        "valueText" => optional(&token.value_text),
        "incremental" => Json::Bool(token.incremental),
        "index" => optional(&token.index),
        "mark" => optional(&token.mark),
        other => panic!("a golden field this test does not know: {}", other),
    }
}

#[test]
fn every_golden_line_tokenizes_the_way_typescript_does() {
    let ids = profile_ids();
    assert!(ids.len() >= 6, "{:?}", ids);
    for id in ids {
        let profile = load(&fixtures().join(format!("resolved/profiles/{}.json", id)));
        let cp = lex::compile_profile(&profile).unwrap_or_else(|e| panic!("{}: {}", id, e));
        let goldens = load(&fixtures().join(format!("tokens/{}.json", id)));
        assert!(goldens.items().len() >= 60, "{}", id);

        for (number, entry) in goldens.items().iter().enumerate() {
            let line = entry.get("line").as_str().expect("line");
            let previous = entry.get("prev").as_obj().map(|prev| LineState {
                continuation: prev.get("continuation").is_some_and(Json::is_true),
                comment: prev.get("comment").is_some_and(Json::is_true),
                in_brackets: prev.get("inBrackets").is_some_and(Json::is_true),
            });
            let (tokens, state) = lex::tokenize_line(line, &cp, previous);
            let at = format!("{} line {} {:?}: {:?}", id, number + 1, line, tokens);

            // The tokens cover the line without a gap.
            let chars: Vec<char> = line.chars().collect();
            let mut position = 0;
            for token in &tokens {
                assert_eq!(token.start, position, "{}", at);
                assert_eq!(
                    token.text,
                    chars[token.start..token.end].iter().collect::<String>(),
                    "{}",
                    at
                );
                position = token.end;
            }
            assert_eq!(position, chars.len(), "{}", at);

            let actual: Vec<&Token> = tokens
                .iter()
                .filter(|token| token.kind != Kind::Whitespace)
                .collect();
            let wanted = entry.get("tokens").items();
            assert_eq!(actual.len(), wanted.len(), "{}", at);
            for (got, want) in actual.iter().zip(wanted) {
                let want = want.as_obj().expect("a token object");
                for (key, value) in want.iter() {
                    assert_eq!(&field(got, key), value, "{}: {}", key, at);
                }
                // A golden spells out every one of these the token carries.
                for key in ["address", "valueText", "incremental", "index", "mark"] {
                    let value = field(got, key);
                    if !value.is_null() && !value.is_false() {
                        assert!(want.contains_key(key), "{} is not spelled out: {}", key, at);
                    }
                }
            }
            let wanted = entry.get("state");
            assert_eq!(
                (state.continuation, state.comment, state.in_brackets),
                (
                    wanted.get("continuation").is_true(),
                    wanted.get("comment").is_true(),
                    wanted.get("inBrackets").is_true()
                ),
                "{}",
                at
            );
        }
    }
}

/// `json` with `value` at `key`.
fn with(json: &Json, key: &str, value: Json) -> Json {
    let mut out = Obj::new();
    for (name, old) in json.as_obj().expect("an object").iter() {
        if name != key {
            out.insert(name, old.clone());
        }
    }
    out.insert(key, value);
    Json::Obj(out)
}

/// `syntax.extraAxisNames`, as `tokenizer.test.ts` holds it to the same file.
#[test]
fn every_line_with_extra_axes_tokenizes_the_way_typescript_does() {
    let golden = load(&fixtures().join("tokens/sinumerik-extra-axes.json"));
    assert!(golden.get("lines").items().len() >= 20);
    for id in golden.get("profiles").items() {
        let id = id.as_str().expect("a profile id");
        let shipped = load(&fixtures().join(format!("resolved/profiles/{}.json", id)));
        let names = golden.get("extraAxisNames").clone();
        let syntax = with(shipped.get("syntax"), "extraAxisNames", names);
        let extended = with(&shipped, "syntax", syntax);
        for (profile, member) in [(&extended, "tokens"), (&shipped, "plain")] {
            let cp = lex::compile_profile(profile).expect(id);
            for entry in golden.get("lines").items() {
                let line = entry.get("line").as_str().expect("line");
                let (tokens, _) = lex::tokenize_line(line, &cp, None);
                let actual: Vec<&Token> = tokens
                    .iter()
                    .filter(|token| token.kind != Kind::Whitespace)
                    .collect();
                let wanted = entry.get(member).items();
                let at = format!("{} {} {:?}: {:?}", id, member, line, actual);
                assert_eq!(actual.len(), wanted.len(), "{}", at);
                for (got, want) in actual.iter().zip(wanted) {
                    for (key, value) in want.as_obj().expect("a token object").iter() {
                        assert_eq!(&field(got, key), value, "{}: {}", key, at);
                    }
                }
            }
        }
    }
}

/// A fixture's `original`, comma or point.
fn parse_original(text: &str) -> Option<NumericLiteral> {
    lex::lenient_number(text)
}

#[test]
fn every_number_case_formats_the_way_typescript_does() {
    let cases = load(&fixtures().join("numberformat.cases.json"));
    assert!(cases.items().len() >= 40);
    for (number, case) in cases.items().iter().enumerate() {
        let original = case.get("original").as_str().map(|text| {
            parse_original(text).unwrap_or_else(|| {
                panic!("case {}: original {:?} does not parse", number + 1, text)
            })
        });
        let decimal = case.get("decimal").as_str().expect("decimal");
        let formatted = lex::format_number(
            decimal,
            original.as_ref(),
            case.get("fmt"),
            case.get("significant").is_true(),
        );
        assert_eq!(
            formatted.as_deref().ok(),
            case.get("expected").as_str(),
            "case {}: {}",
            number + 1,
            case.get("note").as_str().unwrap_or("")
        );
    }
}

#[test]
fn a_literal_nothing_changed_comes_back_exactly_as_it_was_written() {
    let keep = Json::parse("{\"decimals\":\"keep\",\"trailingZeros\":\"keep\",\"keepPoint\":true,\"plusSign\":\"keep\"}").unwrap();
    for raw in [
        "10",
        "10.",
        ".15",
        "-0.5",
        "+3",
        "1234.5678",
        "0.000",
        "10.500",
        "+0",
    ] {
        let original = lex::parse_number(raw).expect(raw);
        assert_eq!(
            lex::format_number(raw, Some(&original), &keep, true).unwrap(),
            raw
        );
    }
}

#[test]
fn a_pattern_that_does_not_compile_names_its_field() {
    let mut profile = load(&fixtures().join("resolved/profiles/fanuc-gcode.json"));
    if let Json::Obj(obj) = &mut profile {
        let mut tool_call = obj
            .get("toolCall")
            .and_then(Json::as_obj)
            .cloned()
            .expect("toolCall");
        tool_call.insert("trigger", Json::from("T(\\d+"));
        obj.insert("toolCall", Json::Obj(tool_call));
    }
    let error = lex::compile_profile(&profile).expect_err("an unclosed group");
    assert!(error.starts_with("toolCall.trigger: "), "{}", error);
}

/// The syntax fields that switch on a token rule of their own (M8, M9). A profile that
/// declares one must have a golden line that tokenizes differently without it, or the
/// goldens do not hold the rule.
const TURNING_FIELDS: [&str; 9] = [
    "header",
    "sequenceNames",
    "labels",
    "systemVariables",
    "assignment",
    "calls",
    "names",
    "assignmentIndex",
    "exponentMarker",
];

#[test]
fn every_turning_field_a_profile_declares_changes_one_of_its_golden_lines() {
    let mut checked = 0;
    for id in profile_ids() {
        let profile = load(&fixtures().join(format!("resolved/profiles/{}.json", id)));
        let cp = lex::compile_profile(&profile).unwrap();
        let goldens = load(&fixtures().join(format!("tokens/{}.json", id)));
        let lines: Vec<&str> = goldens
            .items()
            .iter()
            .filter_map(|entry| entry.get("line").as_str())
            .collect();
        let full: Vec<Vec<Token>> = lines
            .iter()
            .map(|line| lex::tokenize_line(line, &cp, None).0)
            .collect();
        for field in TURNING_FIELDS {
            let Some(syntax) = profile.get("syntax").as_obj() else {
                continue;
            };
            if !syntax.contains_key(field) {
                continue;
            }
            let mut reduced = Obj::new();
            for (key, value) in syntax.iter().filter(|(key, _)| *key != field) {
                reduced.insert(key, value.clone());
            }
            let mut without = profile.as_obj().unwrap().clone();
            without.insert("syntax", Json::Obj(reduced));
            let without = lex::compile_profile(&Json::Obj(without)).unwrap();
            let changed = lines
                .iter()
                .zip(&full)
                .any(|(line, tokens)| lex::tokenize_line(line, &without, None).0 != *tokens);
            assert!(
                changed,
                "no golden line of {} depends on syntax.{}",
                id, field
            );
            checked += 1;
        }
    }
    assert!(checked >= 10, "only {} fields checked", checked);
}

#[test]
fn every_built_in_and_effective_profile_compiles() {
    fn walk(dir: &std::path::Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "json") {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    walk(&fixtures().join("resolved/profiles"), &mut files);
    walk(&fixtures().join("resolved/effective"), &mut files);
    let mut compiled = 0;
    for file in files {
        let value = load(&file);
        // An effective file holds the profile as a member; an index file holds names only.
        let profile = match value.get("profile") {
            Json::Obj(_) => value.get("profile").clone(),
            _ if value.get("syntax").as_obj().is_some() => value.clone(),
            _ => continue,
        };
        lex::compile_profile(&profile).unwrap_or_else(|e| panic!("{}: {}", file.display(), e));
        compiled += 1;
    }
    assert!(compiled > 50, "only {} profiles compiled", compiled);
}
