//! Exit criterion X13 on the committed owner-public programs (plan §2.2, §6 M9 WP9.6), the
//! Rust half. The TypeScript half is `tests/unit/ownerPublic.test.ts`.
//!
//! The only real programs in the repository are the ones the owner published
//! (`tests/fixtures/nc/owner-public/<profile>/`). This half proves:
//!
//! - the crate's lexer finds exactly the unknown tokens that
//!   `tests/fixtures/expected/owner-public/known-gaps.json` lists, as the TypeScript one
//!   does: the file is the shared golden;
//! - scale feed and scale speed at 100 % give back every byte of every program;
//! - `tool_list` gives one row per station of the program map, with the line of its first
//!   call and the number of tool segments: the map as its outline golden records it.
//!
//! Each program is read with its folder's profile and the profile's defaults (the resolved
//! `effective/<profile>/defaults.json`): no machine, and no variant detected away from its
//! default, which the TypeScript half checks.

use std::path::{Path, PathBuf};

use gedit_nc::commands;
use gedit_nc::json::{Json, Obj};
use gedit_nc::lex::{self, LineState};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures")
}

fn load(path: &Path) -> Json {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    Json::parse(&text).unwrap_or_else(|e| panic!("{}: {}", path.display(), e))
}

/// `(rel, profile, text)` of every owner-public program; `rel` as the golden files key it
/// (`nc/owner-public/<profile>/<name>`), the text with LF line ends.
fn programs() -> Vec<(String, String, String)> {
    let root = fixtures().join("nc/owner-public");
    let mut out = Vec::new();
    for folder in std::fs::read_dir(&root).unwrap() {
        let folder = folder.unwrap().path();
        let profile = folder.file_name().unwrap().to_string_lossy().into_owned();
        for file in std::fs::read_dir(&folder).unwrap() {
            let path = file.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            // The TypeScript half checks that every program is UTF-8 or Windows-1252; all
            // of them are UTF-8 without a byte-order mark today.
            let text = String::from_utf8(std::fs::read(&path).unwrap())
                .unwrap_or_else(|_| panic!("{} is not UTF-8", name))
                .replace("\r\n", "\n")
                .replace('\r', "\n");
            out.push((
                format!("nc/owner-public/{}/{}", profile, name),
                profile.clone(),
                text,
            ));
        }
    }
    out.sort();
    out
}

/// The context the app hands a command over a whole program: the profile's defaults.
fn context(profile_id: &str, lines: usize, params: Obj) -> Json {
    let resolved = fixtures().join("resolved");
    let effective = load(&resolved.join(format!("effective/{}/defaults.json", profile_id)));
    let codes = load(&resolved.join(format!(
        "codes/{}.json",
        effective.get("codes").as_str().unwrap()
    )));
    let mut document = Obj::new();
    document.insert("path", Json::Null);
    document.insert("name", Json::from("Untitled-1"));
    document.insert("profile", Json::from(profile_id));
    document.insert("encoding", Json::from("utf-8"));
    document.insert("hasBom", Json::Bool(false));
    document.insert("lineEnding", Json::from("lf"));
    document.insert("modified", Json::Bool(false));
    let mut input = Obj::new();
    input.insert("scope", Json::from("document"));
    input.insert("startLine", Json::Int(1));
    input.insert("endLine", Json::Int(lines as i64));
    let mut cursor = Obj::new();
    cursor.insert("line", Json::Int(1));
    cursor.insert("column", Json::Int(1));
    let mut context = Obj::new();
    context.insert("contract", Json::Int(2));
    context.insert("document", Json::Obj(document));
    context.insert("input", Json::Obj(input));
    context.insert("cursor", Json::Obj(cursor));
    context.insert("params", Json::Obj(params));
    context.insert("profile", effective.get("profile").clone());
    context.insert("codes", Json::Arr(codes.get("codes").items().to_vec()));
    context.insert("machine", effective.get("machine").clone());
    Json::Obj(context)
}

/// One built-in command over the whole program; its payload.
fn run(command: &str, profile_id: &str, text: &str, params: Obj) -> Json {
    let lines = gedit_nc::script::split_input(text);
    let context = context(profile_id, lines.len(), params);
    let outcome = commands::run(command, &context, &lines).unwrap();
    assert_eq!(outcome.code, 0, "{}: {}", command, outcome.stderr);
    Json::parse(&outcome.stdout).expect("stdout is JSON")
}

/// Runs `check` on every program, a few programs at a time; answers the failures.
fn each_program(check: fn(&str, &str, &str) -> Vec<String>) -> Vec<String> {
    let programs = programs();
    assert_eq!(programs.len(), 20, "the twenty published programs");
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(4);
    let failures = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for part in 0..threads {
            let (programs, failures) = (&programs, &failures);
            scope.spawn(move || {
                for (rel, profile, text) in programs.iter().skip(part).step_by(threads) {
                    let found = check(rel, profile, text);
                    failures.lock().unwrap().extend(found);
                }
            });
        }
    });
    let mut failures = failures.into_inner().unwrap();
    failures.sort();
    failures
}

#[test]
fn the_lexer_finds_exactly_the_listed_unknown_tokens() {
    let failures = each_program(|rel, profile_id, text| {
        let gaps = load(&fixtures().join("expected/owner-public/known-gaps.json"));
        let resolved = fixtures().join("resolved");
        let effective = load(&resolved.join(format!("effective/{}/defaults.json", profile_id)));
        let cp = lex::compile_profile(effective.get("profile")).unwrap();
        // Text -> (count, first line), in order of first appearance.
        let mut found: Vec<(String, i64, i64)> = Vec::new();
        let mut state: Option<LineState> = None;
        for (number, line) in text.split('\n').enumerate() {
            let (tokens, next) = lex::tokenize_line(line, &cp, state);
            state = Some(next);
            for token in tokens.iter().filter(|t| t.kind.as_str() == "unknown") {
                match found.iter_mut().find(|(t, _, _)| *t == token.text) {
                    Some(entry) => entry.1 += 1,
                    None => found.push((token.text.clone(), 1, number as i64 + 1)),
                }
            }
        }
        let listed: Vec<(String, i64, i64)> = gaps
            .get("files")
            .get(rel)
            .get("unknown")
            .items()
            .iter()
            .map(|e| {
                (
                    e.get("text").as_str().unwrap().to_string(),
                    e.get("count").as_int().unwrap(),
                    e.get("firstLine").as_int().unwrap(),
                )
            })
            .collect();
        if found == listed {
            Vec::new()
        } else {
            vec![format!("{}: found {:?}, listed {:?}", rel, found, listed)]
        }
    });
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn scale_feed_and_scale_speed_at_100_per_cent_give_back_every_byte() {
    let failures = each_program(|rel, profile_id, text| {
        let mut out = Vec::new();
        for command in ["scale_feed", "scale_speed"] {
            let mut params = Obj::new();
            params.insert("percent", Json::Int(100));
            let payload = run(command, profile_id, text, params);
            if payload.get("text").as_str() != Some(text) {
                out.push(format!("{}: {} at 100 % changed the text", rel, command));
            }
        }
        out
    });
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A station the way two readers write it the same (as `realPrograms.ts` does): no `T`, no
/// quotes or `=`, no leading zeros, upper case.
fn station(written: &str) -> String {
    let mut bare = written.trim();
    let mut chars = bare.chars();
    if let (Some(first), Some(second)) = (chars.next(), chars.next()) {
        if bare.len() > 1
            && (first == 'T' || first == 't')
            && (second.is_ascii_digit() || second == '"' || second == '=')
        {
            bare = &bare[1..];
        }
    }
    let bare = bare.strip_prefix('=').unwrap_or(bare);
    let bare = if bare.len() >= 2 && bare.starts_with('"') && bare.ends_with('"') {
        &bare[1..bare.len() - 1]
    } else {
        bare
    };
    let bare = if !bare.is_empty() && bare.chars().all(|c| c.is_ascii_digit()) {
        let trimmed = bare.trim_start_matches('0');
        if trimmed.is_empty() {
            "0"
        } else {
            trimmed
        }
    } else {
        bare
    };
    bare.to_uppercase()
}

/// One row per station in order of first use: `(station, first line, segments)`.
fn rows_of_map(tools: &[(i64, String)]) -> Vec<(String, i64, i64)> {
    let mut rows: Vec<(String, i64, i64)> = Vec::new();
    for (line, tool) in tools {
        let key = station(tool);
        match rows.iter_mut().find(|(s, _, _)| *s == key) {
            Some(row) => row.2 += 1,
            None => rows.push((key, *line, 1)),
        }
    }
    rows
}

#[test]
fn the_station_spellings_compare_alike() {
    assert_eq!(station("T01"), "1");
    assert_eq!(station("01"), "1");
    assert_eq!(station("T=\"DRILL_D8\""), "DRILL_D8");
    assert_eq!(station("T=5"), "5");
    assert_eq!(station("T0"), "0");
    let tools = [
        (5, "1".to_string()),
        (20, "2".to_string()),
        (40, "01".to_string()),
    ];
    assert_eq!(
        rows_of_map(&tools),
        vec![("1".to_string(), 5, 2), ("2".to_string(), 20, 1)]
    );
}

#[test]
fn the_tool_list_gives_one_row_per_station_of_the_map() {
    let failures = each_program(|rel, profile_id, text| {
        let payload = run("tool_list", profile_id, text, Obj::new());
        let outline = fixtures()
            .join("expected/outline")
            .join(format!("{}.json", &rel["nc/".len()..]));
        if !outline.is_file() {
            // A map gap has no golden: the map the program means is not there yet.
            let gaps = load(&fixtures().join("expected/owner-public/known-gaps.json"));
            return if gaps.get("files").get(rel).get("map").is_null() {
                vec![format!("{} has no outline golden and no map gap", rel)]
            } else {
                Vec::new()
            };
        }
        let mut tools: Vec<(i64, String)> = Vec::new();
        for item in load(&outline).get("items").items() {
            for entry in std::iter::once(item).chain(item.get("children").items()) {
                if entry.get("kind").as_str() == Some("tool") {
                    tools.push((
                        entry.get("line").as_int().unwrap(),
                        entry.get("tool").as_str().unwrap_or("").to_string(),
                    ));
                }
            }
        }
        let rows: Vec<(String, i64, i64)> = payload
            .get("rows")
            .items()
            .iter()
            .map(|row| {
                let tool = match row.get("tool") {
                    Json::Str(text) => text.clone(),
                    Json::Null => String::new(),
                    other => other.dump(),
                };
                (
                    station(&tool),
                    row.get("line").as_int().unwrap_or(-1),
                    row.get("calls").as_int().unwrap_or(-1),
                )
            })
            .collect();
        if rows == rows_of_map(&tools) {
            vec![format!("ok {}", rel)]
        } else {
            vec![format!(
                "{}: rows {:?}, map {:?}",
                rel,
                rows,
                rows_of_map(&tools)
            )]
        }
    });
    let checked = failures.iter().filter(|f| f.starts_with("ok ")).count();
    let failures: Vec<&String> = failures.iter().filter(|f| !f.starts_with("ok ")).collect();
    assert!(failures.is_empty(), "{:?}", failures);
    assert!(checked >= 17, "only {} programs checked", checked);
}
