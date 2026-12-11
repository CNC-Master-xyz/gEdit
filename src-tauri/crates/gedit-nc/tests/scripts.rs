//! The commands against the golden cases of `tests/fixtures/scripts/<script>/`.
//!
//! A case is a folder: `input.nc`, the optional `params.json`, the optional `case.json` that
//! says which dialect and machine it runs with, the optional `preceding.nc` (the lines above
//! a selection), and what the run must produce: `expected.json` (a report, whole), or
//! `expected.nc` with `envelope.json` (the new text, and the message and findings beside
//! it), `refused.json` alone (a geometry command that changes nothing: the input comes back
//! and the file is the message and findings), or `expected.csv` with `envelope.json` (the
//! statistics, whose folder is `statistics` and whose command is `time_estimate`). The context
//! has the **effective** profile, its code database and its machine. They come from
//! `tests/fixtures/resolved/effective`, which TypeScript wrote.

use std::path::{Path, PathBuf};

use gedit_nc::commands;
use gedit_nc::json::{Json, Obj};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures")
}

/// A fixture as text: always UTF-8 and always LF, like a command's input.
fn read_text(path: &Path) -> String {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    String::from_utf8(bytes)
        .unwrap_or_else(|e| panic!("{}: {}", path.display(), e))
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

fn load(path: &Path) -> Json {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    Json::parse(&text).unwrap_or_else(|e| panic!("{}: {}", path.display(), e))
}

fn load_or_empty(path: &Path) -> Json {
    if path.is_file() {
        load(path)
    } else {
        Json::Obj(Obj::new())
    }
}

fn lines_of(text: &str) -> Vec<String> {
    text.split('\n').map(str::to_string).collect()
}

/// Two JSON values that are equal when the order of an object's keys does not count.
fn same(a: &Json, b: &Json) -> bool {
    match (a, b) {
        (Json::Obj(a), Json::Obj(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, value)| b.get(key).is_some_and(|other| same(value, other)))
        }
        (Json::Arr(a), Json::Arr(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        _ => a == b,
    }
}

/// The `ScriptContextV2` one case runs with.
fn context_of(script: &str, folder: &str, case: &Path, input: &[String]) -> Json {
    let params = load_or_empty(&case.join("params.json"));
    let options = load_or_empty(&case.join("case.json"));
    let profile_id = options
        .get("profile")
        .as_str()
        .filter(|id| !id.is_empty())
        .unwrap_or("fanuc-gcode");
    let name = case.file_name().unwrap().to_string_lossy();

    // The effective view of the document: the profile's own defaults, or the entry the
    // case's machine was resolved to.
    let resolved = fixtures().join("resolved");
    let effective = if options.get("machine").as_obj().is_some() {
        let index = load(&resolved.join("effective/index.json"));
        let key = format!("scripts/{}/{}/case.json", folder, name);
        let file = index
            .get(&key)
            .as_str()
            .unwrap_or_else(|| panic!("no effective profile for golden {}", key));
        load(&resolved.join(file))
    } else {
        load(&resolved.join(format!("effective/{}/defaults.json", profile_id)))
    };
    let codes_name = effective.get("codes").as_str().expect("codes");
    let codes = load(&resolved.join(format!("codes/{}.json", codes_name)));

    let mut document = Obj::new();
    document.insert("path", Json::Null);
    document.insert("name", Json::from("input.nc"));
    document.insert("profile", Json::from(profile_id));
    document.insert("encoding", Json::from("utf-8"));
    document.insert("hasBom", Json::Bool(false));
    document.insert("lineEnding", Json::from("lf"));
    document.insert("modified", Json::Bool(false));

    let mut scope = Obj::new();
    scope.insert("scope", Json::from("document"));
    scope.insert("startLine", Json::Int(1));
    scope.insert("endLine", Json::Int(input.len() as i64));
    // A `preceding.nc` makes the case a selection that starts right below it.
    let preceding = case.join("preceding.nc");
    if preceding.is_file() {
        let mut above = lines_of(&read_text(&preceding));
        if above.last().is_some_and(String::is_empty) {
            above.pop();
        }
        if !above.is_empty() {
            let start = above.len() as i64 + 1;
            scope = Obj::new();
            scope.insert("scope", Json::from("selection"));
            scope.insert("startLine", Json::Int(start));
            scope.insert("endLine", Json::Int(start + input.len() as i64 - 1));
            scope.insert(
                "precedingLines",
                Json::Arr(above.iter().map(|line| Json::from(line.as_str())).collect()),
            );
        }
    }

    let mut cursor = Obj::new();
    cursor.insert("line", Json::Int(1));
    cursor.insert("column", Json::Int(1));

    let mut context = Obj::new();
    context.insert("contract", Json::Int(2));
    context.insert("document", Json::Obj(document));
    context.insert("input", Json::Obj(scope));
    context.insert("cursor", Json::Obj(cursor));
    context.insert("params", params);
    // Every other key of `case.json` replaces that member of the context. `limits` is
    // the machine's limits block and goes into the machine below.
    if let Some(options) = options.as_obj() {
        for (key, value) in options.iter() {
            if !["profile", "machineName", "limits", "machine_params"].contains(&key) {
                context.insert(key, value.clone());
            }
        }
    }
    context.insert("profile", effective.get("profile").clone());
    context.insert("codes", Json::Arr(codes.get("codes").items().to_vec()));
    let mut machine = effective
        .get("machine")
        .as_obj()
        .cloned()
        .unwrap_or_default();
    if let Some(name) = options
        .get("machineName")
        .as_str()
        .filter(|n| !n.is_empty())
    {
        machine.insert("id", Json::from(name.to_lowercase().replace(' ', "-")));
        machine.insert("name", Json::from(name));
    }
    if ["program_checks", "time_estimate"].contains(&script)
        && options.get("limits").as_obj().is_some()
    {
        machine.insert("limits", options.get("limits").clone());
    }
    context.insert("machine", Json::Obj(machine));
    if script == "address_arithmetic" || script == "translate" {
        // A selection case runs to the end of its document: the app sends the lines
        // below a selection, here none.
        let scope = context.get("input").and_then(Json::as_obj).cloned();
        if let Some(mut scope) = scope {
            if scope.get("scope").and_then(Json::as_str) == Some("selection")
                && scope.get("followingLines").is_none()
            {
                scope.insert("followingLines", Json::Arr(Vec::new()));
                context.insert("input", Json::Obj(scope));
            }
        }
    }
    Json::Obj(context)
}

/// Runs every case of `script` and compares what it writes with the case's golden. Answers
/// how many cases there were.
fn check(script: &str) -> usize {
    check_in(script, script)
}

/// [`check`] for a command whose cases live in the folder `folder`.
fn check_in(script: &str, folder: &str) -> usize {
    let root = fixtures().join("scripts").join(folder);
    let mut cases: Vec<PathBuf> = std::fs::read_dir(&root)
        .unwrap_or_else(|e| panic!("{}: {}", root.display(), e))
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.is_dir())
        .collect();
    cases.sort();
    let mut failures: Vec<String> = Vec::new();
    for case in &cases {
        let name = case.file_name().unwrap().to_string_lossy().into_owned();
        let text = read_text(&case.join("input.nc"));
        let input = lines_of(&text);
        let context = context_of(script, folder, case, &input);
        let outcome = commands::run(script, &context, &input)
            .unwrap_or_else(|| panic!("no command {}", script));
        if outcome.code != 0 || !outcome.stderr.is_empty() {
            failures.push(format!(
                "{}: exit {}, stderr {:?}",
                name, outcome.code, outcome.stderr
            ));
            continue;
        }
        assert!(outcome.stdout.ends_with('\n'), "{}", name);
        let payload = match Json::parse(&outcome.stdout) {
            Ok(payload) => payload,
            Err(error) => {
                failures.push(format!("{}: stdout is not JSON ({})", name, error));
                continue;
            }
        };
        let report = case.join("expected.json");
        if report.is_file() {
            if !same(&payload, &load(&report)) {
                failures.push(format!("{}: the report differs: {}", name, payload.dump()));
            }
            continue;
        }
        // A command with an envelope: the text, and the message and findings. A refused
        // geometry run hands the input back and has `refused.json` for the rest.
        let refused = case.join("refused.json");
        if refused.is_file() || case.join("expected.csv").is_file() {
            let (expected, beside) = if refused.is_file() {
                (text.clone(), load(&refused))
            } else {
                (
                    read_text(&case.join("expected.csv")),
                    load(&case.join("envelope.json")),
                )
            };
            if payload.get("text").as_str() != Some(expected.as_str()) {
                failures.push(format!(
                    "{}: the text differs: {}",
                    name,
                    payload.get("text").dump()
                ));
            }
            let findings = match payload.get("findings") {
                Json::Null => Json::Arr(Vec::new()),
                found => found.clone(),
            };
            if !same(payload.get("message"), beside.get("message"))
                || !same(&findings, beside.get("findings"))
            {
                failures.push(format!(
                    "{}: the envelope differs: message {} findings {}",
                    name,
                    payload.get("message").dump(),
                    findings.dump()
                ));
            }
            continue;
        }
        let expected = read_text(&case.join("expected.nc"));
        if payload.get("text").as_str() != Some(expected.as_str()) {
            failures.push(format!(
                "{}: the text differs: {}",
                name,
                payload.get("text").dump()
            ));
        }
        let mut beside = Obj::new();
        beside.insert("message", payload.get("message").clone());
        beside.insert("findings", payload.get("findings").clone());
        let beside = Json::Obj(beside);
        if payload.as_obj().map_or(0, Obj::len) != 3
            || !same(&beside, &load(&case.join("envelope.json")))
        {
            failures.push(format!("{}: the envelope differs: {}", name, beside.dump()));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} {} cases fail:\n{}",
        failures.len(),
        cases.len(),
        script,
        failures.join("\n")
    );
    cases.len()
}

#[test]
fn the_tool_list_writes_every_golden_report() {
    assert!(check("tool_list") >= 40);
}

#[test]
fn scale_feed_writes_every_golden_text_and_envelope() {
    assert!(check("scale_feed") >= 70);
}

#[test]
fn scale_speed_writes_every_golden_text_and_envelope() {
    assert!(check("scale_speed") >= 45);
}

#[test]
fn address_arithmetic_writes_every_golden_text_and_envelope() {
    assert!(check("address_arithmetic") >= 30);
}

#[test]
fn check_program_writes_every_golden_report() {
    assert!(check("program_checks") >= 50);
}

#[test]
fn translate_writes_every_golden_text_and_envelope() {
    assert!(check("translate") >= 40);
}

#[test]
fn rotate_writes_every_golden_text_and_envelope() {
    assert!(check("rotate") >= 25);
}

#[test]
fn mirror_writes_every_golden_text_and_envelope() {
    assert!(check("mirror") >= 25);
}

#[test]
fn extents_writes_every_golden_report() {
    assert!(check("extents") >= 25);
}

#[test]
fn expand_cycles_writes_every_golden_text_and_envelope() {
    assert!(check("expand_cycles") >= 45);
}

#[test]
fn the_time_estimate_writes_every_golden_table_and_envelope() {
    assert!(check_in("time_estimate", "statistics") >= 7);
}

#[test]
fn expand_cycles_has_cases_of_every_dialect() {
    let root = fixtures().join("scripts").join("expand_cycles");
    let names: Vec<String> = std::fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    for prefix in ["fanuc-", "klartext-", "sinumerik-", "lathe-"] {
        assert!(
            names.iter().any(|name| name.starts_with(prefix)),
            "no expand_cycles case starts with {}",
            prefix
        );
    }
}

#[test]
fn every_refusal_of_expand_cycles_a_program_can_show_has_a_golden() {
    let root = fixtures().join("scripts").join("expand_cycles");
    let mut shown = std::collections::BTreeSet::new();
    for entry in std::fs::read_dir(&root).unwrap() {
        let refused = entry.unwrap().path().join("refused.json");
        if !refused.is_file() {
            continue;
        }
        for finding in load(&refused).get("findings").items() {
            if finding.get("severity").as_str() == Some("error") {
                shown.insert(finding.get("reason").as_str().unwrap_or("").to_string());
            }
        }
    }
    // `no-code` and `resolution` need a database or a number that no built-in profile has.
    // The recorded runs (`tests/fixtures/recorded/commands/expand_cycles.json`) hold them.
    let missing: Vec<&str> = gedit_nc::cycles::REASONS
        .iter()
        .map(|(id, _)| *id)
        .filter(|id| !["no-code", "resolution"].contains(id) && !shown.contains(*id))
        .collect();
    assert!(
        missing.is_empty(),
        "refusals with no golden in tests/fixtures/scripts/expand_cycles: {:?}",
        missing
    );
}
