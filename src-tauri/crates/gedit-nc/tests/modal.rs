//! The modal interpreter against `tests/fixtures/modal/**`, the goldens the TypeScript
//! interpreter (`core/nc/modal.ts`) passes as well.
//!
//! Each golden runs with the effective profile `tests/fixtures/resolved/effective/index.json`
//! names for it, and with that entry's code database. Only the keys a golden lists are
//! compared (plan §7.4), in the goldens' own notation (`render` below).

use std::path::{Path, PathBuf};

use gedit_nc::json::{Json, Obj};
use gedit_nc::lex;
use gedit_nc::modal::{FeedModeTracker, ModalInterpreter};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures")
}

fn load(path: &Path) -> Json {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    Json::parse(&text).unwrap_or_else(|e| panic!("{}: {}", path.display(), e))
}

/// A fixture split the way a script's stdin is: UTF-8, LF.
fn read_lines(path: &Path) -> Vec<String> {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .split('\n')
        .map(str::to_string)
        .collect()
}

/// Every modal golden as `(name relative to tests/fixtures, path)`, sorted.
fn golden_files() -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    for folder in std::fs::read_dir(fixtures().join("modal")).expect("tests/fixtures/modal") {
        let folder = folder.expect("an entry").path();
        if !folder.is_dir() {
            continue;
        }
        for file in std::fs::read_dir(&folder).expect("a profile folder") {
            let path = file.expect("an entry").path();
            if path.extension().is_some_and(|ext| ext == "json") {
                let name = format!(
                    "modal/{}/{}",
                    folder.file_name().unwrap().to_string_lossy(),
                    path.file_name().unwrap().to_string_lossy()
                );
                out.push((name, path));
            }
        }
    }
    out.sort();
    out
}

/// One value in the goldens' notation: `G95`, `=G95`, `=G95@machine`.
fn marked(value: &Json, record: &Json) -> Json {
    let value = match value.as_str() {
        Some(value) if record.as_obj().is_some() => value,
        _ => return Json::Null,
    };
    if !record.get("assumed").is_true() {
        return Json::from(value);
    }
    match record.get("from").as_str() {
        Some(source) if !source.is_empty() && source != "profile" => {
            Json::from(format!("={}@{}", value, source))
        }
        _ => Json::from(format!("={}", value)),
    }
}

/// The state as a golden writes it down.
fn render(state: &Json) -> Json {
    let code_of = |key: &str| state.get(key).get("code").clone();
    let mut groups = Obj::new();
    for (name, value) in state.get("groups").as_obj().expect("groups").iter() {
        groups.insert(name, marked(value.get("code"), value));
    }
    let mut out = Obj::new();
    out.insert("groups", Json::Obj(groups));
    for key in ["feedUnit", "speedUnit", "distance", "plane"] {
        out.insert(key, state.get(key).clone());
    }
    out.insert(
        "units",
        marked(state.get("units").get("value"), state.get("units")),
    );
    // Only where a code switched the units of the positions alone (Sinumerik `G70`).
    out.insert(
        "feedUnits",
        marked(state.get("feedUnits").get("value"), state.get("feedUnits")),
    );
    out.insert(
        "diameter",
        marked(state.get("diameter").get("mode"), state.get("diameter")),
    );
    out.insert("tool", state.get("tool").get("station").clone());
    for key in ["activeCycle", "definedCycle", "modalCall", "frame", "tcp"] {
        out.insert(key, code_of(key));
    }
    for key in ["pitchFeedAmbiguous", "block", "feed", "speed", "speedLimit"] {
        out.insert(key, state.get(key).clone());
    }
    // Only on a database with a code that makes the spindle word a position (Okuma `G297`).
    if let Some(angle) = state.as_obj().and_then(|obj| obj.get("spindleAngle")) {
        out.insert("spindleAngle", angle.clone());
    }
    // Only on a line of a data entry (Fanuc `G10 L52` … `G11`).
    if let Some(code) = state.as_obj().and_then(|obj| obj.get("dataEntry")) {
        out.insert("dataEntry", code.clone());
    }
    Json::Obj(out)
}

/// The state after each line: `walk(...)[n - 1]` is the state after line n.
fn walk(profile: &Json, codes: &[Json], lines: &[String]) -> Vec<Json> {
    let cp = lex::compile_profile(profile).expect("the profile compiles");
    let mut interp = ModalInterpreter::new(Some(&cp), codes);
    let mut state = None;
    let mut out = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let commented = state.is_some_and(|state: lex::LineState| state.comment);
        let (tokens, next) = lex::tokenize_line(line, &cp, state);
        state = Some(next);
        let masked = lex::mask_comments_in(line, &cp, commented);
        interp.update(&tokens, at as i64 + 1, &masked, None);
        out.push(interp.state());
    }
    out
}

/// A feed, speed or clamp: the value as written, or an object for its other fields.
fn check_word_seen(got: &Json, want: &Json, at: &str) {
    match want {
        Json::Null => assert!(got.is_null(), "{}: {:?}", at, got),
        Json::Str(text) => assert_eq!(got.get("valueText").as_str(), Some(text.as_str()), "{}", at),
        other => {
            assert!(got.as_obj().is_some(), "{}", at);
            for (key, value) in other.as_obj().expect("a word seen").iter() {
                assert_eq!(got.get(key), value, "{}.{}", at, key);
            }
        }
    }
}

/// Only the keys the golden lists are compared (plan §7.4).
fn check(state: &Json, after: &Json, at: &str) {
    let shown = render(state);
    for (key, want) in after.as_obj().expect("after").iter() {
        match key {
            "groups" | "block" => {
                for (inner, value) in want.as_obj().expect("an object").iter() {
                    assert_eq!(shown.get(key).get(inner), value, "{} {}.{}", at, key, inner);
                }
            }
            "feed" | "speed" | "speedLimit" => {
                check_word_seen(shown.get(key), want, &format!("{} {}", at, key))
            }
            _ => {
                assert!(
                    shown.as_obj().unwrap().contains_key(key),
                    "{}: a golden key this test does not know: {}",
                    at,
                    key
                );
                assert_eq!(shown.get(key), want, "{} {}", at, key);
            }
        }
    }
}

#[test]
fn the_states_are_the_ones_the_interpreter_reaches() {
    let resolved = fixtures().join("resolved");
    let index = load(&resolved.join("effective/index.json"));
    let files = golden_files();
    assert!(files.len() >= 30, "{} modal goldens", files.len());
    let mut claims = 0;
    for (name, path) in files {
        let golden = load(&path);
        let leaf = index
            .get(&name)
            .as_str()
            .unwrap_or_else(|| panic!("no effective profile for golden {}", name));
        let entry = load(&resolved.join(leaf));
        let dialect = entry.get("codes").as_str().expect("the code database");
        let codes = load(&resolved.join(format!("codes/{}.json", dialect)));
        let program = path
            .parent()
            .unwrap()
            .join(golden.get("input").as_str().expect("input"));
        let lines = read_lines(&program);
        let states = walk(entry.get("profile"), codes.get("codes").items(), &lines);
        assert!(!golden.get("states").items().is_empty(), "{}", name);
        for claim in golden.get("states").items() {
            let line = claim.get("line").as_int().expect("line");
            assert!(
                line >= 1 && line as usize <= states.len(),
                "{} line {}",
                name,
                line
            );
            check(
                &states[line as usize - 1],
                claim.get("after"),
                &format!("{} line {}", name, line),
            );
            claims += 1;
        }
    }
    assert!(claims >= 300, "{} claims", claims);
}

fn tokens_of(cp: &lex::CompiledProfile, line: &str) -> Vec<lex::Token> {
    lex::tokenize_line(line, cp, None).0
}

#[test]
fn the_tracker_reads_the_feed_mode_from_the_database_and_falls_back_without_one() {
    let resolved = fixtures().join("resolved");
    let profile = load(&resolved.join("profiles/fanuc-lathe.json"));
    let cp = lex::compile_profile(&profile).expect("the profile compiles");
    let codes = load(&resolved.join("codes/fanuc-lathe.json"));

    // With the lathe database (G-code system A), `G99` is feed per revolution.
    let mut tracker = FeedModeTracker::new(codes.get("codes").items());
    assert_eq!(tracker.feed_mode, "G94");
    tracker.update(&tokens_of(&cp, "G99 G1 X10. F0.2"), false);
    assert_eq!(tracker.feed_mode, "G95");
    tracker.update(&tokens_of(&cp, "G96 S180"), false);
    assert!(tracker.css);

    // Without a database the P1 names are still read.
    let mut bare = FeedModeTracker::new(&[]);
    bare.update(&tokens_of(&cp, "G95 F0.2"), false);
    assert_eq!(bare.feed_mode, "G95");
    bare.update(&tokens_of(&cp, "G96 S180"), false);
    assert!(bare.css);
    bare.update(&tokens_of(&cp, "G97 S1200"), false);
    assert!(!bare.css);
    bare.reset();
    assert_eq!(bare.feed_mode, "G94");
}
