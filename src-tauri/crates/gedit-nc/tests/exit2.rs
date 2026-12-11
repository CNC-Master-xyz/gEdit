//! The goldens of `tests/fixtures/exit2/expected/` that a built-in command makes, run again
//! and compared with the files, without the app.
//!
//! The runtime suite (`exit2-x1` .. `exit2-x12`, on a macOS runner) reads these files too.
//! This test finds a changed message, finding or number on every push instead.
//!
//! How a file is checked:
//!
//! - **The context is the app's.** The effective profile, code database and machine of a run
//!   are the ones `tests/unit/resolved.test.ts` records in `resolved/effective/exit2.json`,
//!   under `<program>|<machine>` (`none` for no machine).
//! - **The parameters are the form's:** the defaults of the command's header, with the
//!   parameters the golden names laid over them.
//! - **A text golden** (`*.nc`, `*.MIN`, `*.MPF`) is the document after the run, in the
//!   program's own line ending (`fanuc-lathe-a.nc` is CRLF), compared as bytes.
//! - **A JSON golden** holds members that a command makes (`message`, `findings`, `report`,
//!   `toolList`, `scaleFeed`). Each of these members must equal what the command makes. The
//!   order of an object's keys does not count. The other members are the golden's own.
//!
//! A file that this test does not check is in `NOT_CHECKED` with the reason. A new file in
//! `expected/` that is neither checked nor listed fails
//! `every_golden_of_exit2_is_accounted_for`.
//!
//! If a change of a command's output is wanted, change the golden in the same commit, and
//! read the diff against its criterion in `tests/fixtures/exit2/README.md`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use gedit_nc::commands;
use gedit_nc::json::{Json, Obj};

fn exit2() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/exit2")
}

fn resolved() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/resolved")
}

fn load(path: &Path) -> Json {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    Json::parse(&text).unwrap_or_else(|e| panic!("{}: {}", path.display(), e))
}

fn expected(name: &str) -> Json {
    load(&exit2().join("expected").join(name))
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

/// An object without one of its keys.
fn without(value: &Json, key: &str) -> Json {
    let mut out = Obj::new();
    for (k, v) in value.as_obj().expect("an object").iter() {
        if k != key {
            out.insert(k, v.clone());
        }
    }
    Json::Obj(out)
}

/// The text of a program of the folder with LF, and its line ending.
fn program_of(name: &str) -> (String, &'static str) {
    let path = exit2().join(name);
    let raw = String::from_utf8(std::fs::read(&path).unwrap())
        .unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    let eol = if raw.contains("\r\n") { "\r\n" } else { "\n" };
    (raw.replace("\r\n", "\n"), eol)
}

/// The text of a golden as it is on disk.
fn golden_text(name: &str) -> String {
    String::from_utf8(std::fs::read(exit2().join("expected").join(name)).unwrap()).unwrap()
}

/// The form's starting values: the `default` of every `[[params]]` of the command's header.
/// A default is written the way JSON writes it.
fn form_defaults(command: &str) -> Obj {
    let header = commands::command(command)
        .unwrap_or_else(|| panic!("no command {}", command))
        .header;
    let mut params = Obj::new();
    let mut current: Option<String> = None;
    for line in header.lines() {
        let line = line.trim_start_matches('#').trim();
        if line == "[[params]]" {
            current = None;
        } else if let Some(id) = line.strip_prefix("id = ") {
            current = Json::parse(id)
                .ok()
                .and_then(|id| id.as_str().map(str::to_string));
        } else if let Some(value) = line.strip_prefix("default = ") {
            if let Some(id) = &current {
                params.insert(id.as_str(), Json::parse(value).expect("a JSON default"));
            }
        }
    }
    params
}

/// A golden's machine as a name: `None` for "none" (the member is `null` or missing).
fn machine_name(golden: &Json) -> Option<String> {
    match golden.get("machine") {
        Json::Str(name) => Some(name.clone()),
        Json::Obj(machine) => machine
            .get("name")
            .and_then(Json::as_str)
            .map(str::to_string),
        _ => None,
    }
}

/// What `command` makes on `program` under `machine`, with `params` over the form's defaults.
fn run(command: &str, program: &str, machine: Option<&str>, params: &Json) -> Json {
    let key = format!("{}|{}", program, machine.unwrap_or("none"));
    let index = load(&resolved().join("effective/exit2.json"));
    let file = index.get(&key).as_str().unwrap_or_else(|| {
        panic!(
            "no effective view for {} in resolved/effective/exit2.json",
            key
        )
    });
    let entry = load(&resolved().join(file));
    let codes = load(&resolved().join(format!(
        "codes/{}.json",
        entry.get("codes").as_str().expect("codes")
    )));

    let (text, _) = program_of(program);
    let lines = gedit_nc::script::split_input(&text);
    let mut count = lines.len();
    if lines.last().is_some_and(String::is_empty) {
        count -= 1;
    }

    let mut merged = form_defaults(command);
    if let Some(given) = params.as_obj() {
        for (key, value) in given.iter() {
            merged.insert(key, value.clone());
        }
    }
    let profile = entry.get("profile").clone();
    let mut document = Obj::new();
    document.insert("path", Json::Null);
    document.insert("name", Json::from(program));
    document.insert("profile", profile.get("id").clone());
    document.insert("encoding", Json::from("utf-8"));
    document.insert("hasBom", Json::Bool(false));
    document.insert("lineEnding", Json::from("lf"));
    document.insert("modified", Json::Bool(false));
    let mut input = Obj::new();
    input.insert("scope", Json::from("document"));
    input.insert("startLine", Json::Int(1));
    input.insert("endLine", Json::Int(count as i64));
    let mut cursor = Obj::new();
    cursor.insert("line", Json::Int(1));
    cursor.insert("column", Json::Int(1));
    let mut context = Obj::new();
    context.insert("contract", Json::Int(2));
    context.insert("document", Json::Obj(document));
    context.insert("input", Json::Obj(input));
    context.insert("cursor", Json::Obj(cursor));
    context.insert("params", Json::Obj(merged));
    context.insert("profile", profile);
    context.insert("codes", Json::Arr(codes.get("codes").items().to_vec()));
    context.insert("machine", entry.get("machine").clone());

    let outcome = commands::run(command, &Json::Obj(context), &lines).unwrap();
    assert!(
        outcome.code == 0 && outcome.stderr.is_empty(),
        "{} on {} exited with {}: {}",
        command,
        program,
        outcome.code,
        outcome.stderr
    );
    Json::parse(&outcome.stdout).expect("stdout is JSON")
}

/// The failures of one check, as lines.
type Failures = Vec<String>;

fn member(failures: &mut Failures, file: &str, what: &str, made: &Json, golden: &Json) {
    if !same(made, golden) {
        failures.push(format!(
            "{} ({}): the command makes {}",
            file,
            what,
            made.dump()
        ));
    }
}

/// A replace command's pair: the saved document `<root><ext>` and `<root>.report.json`.
/// `runs` is for a report that holds several runs of one command, each under its machine;
/// then the document must be the same under all of them.
fn replace_case(
    checked: &mut BTreeSet<String>,
    failures: &mut Failures,
    root: &str,
    program: &str,
    command: &str,
    runs: &[(&str, Option<&str>)],
) {
    let ext = Path::new(program).extension().unwrap().to_string_lossy();
    let text_file = format!("{}.{}", root, ext);
    let report_file = format!("{}.report.json", root);
    checked.insert(text_file.clone());
    checked.insert(report_file.clone());
    let golden = expected(&report_file);
    let params = golden.get("params").clone();
    let (_, eol) = program_of(program);
    let made: Vec<(&str, Json)> = if runs.is_empty() {
        let machine = machine_name(&golden);
        vec![("", run(command, program, machine.as_deref(), &params))]
    } else {
        runs.iter()
            .map(|(key, machine)| (*key, run(command, program, *machine, &params)))
            .collect()
    };
    let want = golden_text(&text_file);
    for (key, envelope) in &made {
        let text = envelope
            .get("text")
            .as_str()
            .unwrap_or("")
            .replace('\n', eol);
        if text != want {
            failures.push(format!(
                "{} (run {:?}): the document after the run differs",
                text_file, key
            ));
        }
        let beside = if key.is_empty() {
            &golden
        } else {
            golden.get("runs").get(key)
        };
        for name in ["message", "findings"] {
            if envelope.as_obj().is_some_and(|e| e.contains_key(name)) {
                member(
                    failures,
                    &report_file,
                    name,
                    envelope.get(name),
                    beside.get(name),
                );
            }
        }
    }
}

/// A golden whose `member` is the report a command writes on the program its `input` names.
fn report_case(
    checked: &mut BTreeSet<String>,
    failures: &mut Failures,
    file: &str,
    command: &str,
    member_name: &str,
) {
    checked.insert(file.to_string());
    let golden = expected(file);
    let machine = machine_name(&golden);
    let program = golden.get("input").as_str().expect("input").to_string();
    let made = run(
        command,
        &program,
        machine.as_deref(),
        &Json::Obj(Obj::new()),
    );
    member(
        failures,
        file,
        member_name,
        &without(&made, "type"),
        golden.get(member_name),
    );
}

/// X11 (e): `toolList` and `scaleFeed` of a system B program under a machine that says
/// system A.
fn under_a_case(checked: &mut BTreeSet<String>, failures: &mut Failures) {
    let file = "fanuc-lathe-b.under-a.json";
    report_case(checked, failures, file, "tool_list", "toolList");
    let golden = expected(file);
    let program = golden.get("input").as_str().unwrap().to_string();
    let machine = machine_name(&golden);
    let scale = golden.get("scaleFeed");
    let feed = run(
        "scale_feed",
        &program,
        machine.as_deref(),
        scale.get("params"),
    );
    member(
        failures,
        file,
        "scaleFeed.message",
        feed.get("message"),
        scale.get("message"),
    );
    member(
        failures,
        file,
        "scaleFeed.findings",
        feed.get("findings"),
        scale.get("findings"),
    );
    let (before, _) = program_of(&program);
    let after = feed.get("text").as_str().unwrap_or("");
    let changed: Vec<Json> = before
        .split('\n')
        .zip(after.split('\n'))
        .enumerate()
        .filter(|(_, (was, now))| was != now)
        .map(|(i, (was, now))| {
            let mut row = Obj::new();
            row.insert("line", Json::Int(i as i64 + 1));
            row.insert("before", Json::from(was));
            row.insert("after", Json::from(now));
            Json::Obj(row)
        })
        .collect();
    member(
        failures,
        file,
        "scaleFeed.changedLines",
        &Json::Arr(changed),
        scale.get("changedLines"),
    );
}

/// Every file that the checks below read, after they ran; the failures.
fn check_all() -> (BTreeSet<String>, Failures) {
    let mut checked = BTreeSet::new();
    let mut failures = Vec::new();
    let (c, f) = (&mut checked, &mut failures);
    // X8: address arithmetic on the lathe program (no machine).
    replace_case(
        c,
        f,
        "checks-lathe.arith-z-0.5.none",
        "checks-lathe.nc",
        "address_arithmetic",
        &[],
    );
    // X11 (c): address arithmetic and scale feed on decimal-lathe.nc under three machine choices.
    for key in ["none", "is-b", "calc"] {
        let root = format!("decimal-lathe.arith-z-0.5.{}", key);
        replace_case(c, f, &root, "decimal-lathe.nc", "address_arithmetic", &[]);
    }
    let runs = [
        ("is-b", Some("Lathe IS-B")),
        ("calc", Some("Lathe calc")),
        ("none", None),
    ];
    replace_case(
        c,
        f,
        "decimal-lathe.feed90",
        "decimal-lathe.nc",
        "scale_feed",
        &runs,
    );
    // X1, X2: scale feed and scale speed on the lathe programs, no machine.
    replace_case(
        c,
        f,
        "fanuc-lathe-a.feed90",
        "fanuc-lathe-a.nc",
        "scale_feed",
        &[],
    );
    replace_case(
        c,
        f,
        "fanuc-lathe-a.speed110",
        "fanuc-lathe-a.nc",
        "scale_speed",
        &[],
    );
    replace_case(
        c,
        f,
        "fanuc-lathe-b.feed90",
        "fanuc-lathe-b.nc",
        "scale_feed",
        &[],
    );
    replace_case(
        c,
        f,
        "okuma-lathe.feed90",
        "okuma-lathe.MIN",
        "scale_feed",
        &[],
    );
    replace_case(
        c,
        f,
        "sinumerik-lathe.feed90",
        "sinumerik-lathe.MPF",
        "scale_feed",
        &[],
    );
    replace_case(
        c,
        f,
        "sinumerik-lathe.speed110",
        "sinumerik-lathe.MPF",
        "scale_speed",
        &[],
    );
    // X8 and X11 (c): the report commands on the check programs.
    for name in golden_names() {
        let findings = name.starts_with("checks-") && name.contains(".findings.");
        if !name.ends_with(".json") || name.contains('/') {
            continue;
        }
        if findings || name.starts_with("decimal-lathe.checks.") {
            report_case(c, f, &name, "program_checks", "report");
        } else if name.starts_with("checks-") && name.contains(".extents.") {
            report_case(c, f, &name, "extents", "report");
        }
    }
    // X1, X2: the tool list on each program's own golden.
    for name in [
        "fanuc-lathe-a.tools.json",
        "fanuc-lathe-b.tools.json",
        "okuma-lathe.tools.json",
        "sinumerik-lathe.tools.json",
    ] {
        report_case(c, f, name, "tool_list", "toolList");
    }
    under_a_case(c, f);
    (checked, failures)
}

/// Every file under `expected/`, as a path relative to it with `/`.
fn golden_names() -> Vec<String> {
    fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let name = format!("{}{}", prefix, path.file_name().unwrap().to_string_lossy());
            if path.is_dir() {
                walk(&path, &format!("{}/", name), out);
            } else {
                out.push(name);
            }
        }
    }
    let mut out = Vec::new();
    walk(&exit2().join("expected"), "", &mut out);
    out.sort();
    out
}

const BLOCKSKIP: &str = "the block-skip transform of the editor (TypeScript)";
const RENUMBER: &str = "the renumber transform of the editor (TypeScript)";
const SEARCH: &str = "NC-aware search and replace of the editor (TypeScript)";
const CHANNELS: &str =
    "the channel service of the app (TypeScript): sections, waits, split and partners";
const APP: &str =
    "what the app shows or stores (machines.json, the profiles page, hovers, the compare view)";
const USER_SCRIPT: &str =
    "a user script of `exit2/scripts/` (it imports `gedit_nc`); the runtime suite runs it";

/// File (relative to `expected/`), or a prefix that ends in `.`, and why this test does not
/// check it.
const NOT_CHECKED: &[(&str, &str)] = &[
    ("checks-mill.blockskip.json", BLOCKSKIP),
    ("checks-mill.blockskip.nc", BLOCKSKIP),
    (
        "fanuc-lathe-a.hover.json",
        "hover texts of the editor (TypeScript)",
    ),
    ("fanuc-lathe-a.renumber.nc", RENUMBER),
    ("fanuc-lathe-a.renumber.report.json", RENUMBER),
    ("machine-params.", USER_SCRIPT),
    ("machines.x11.json", APP),
    ("machines.x12.json", APP),
    ("replace-M8-M88.json", SEARCH),
    (
        "repost.review.diff",
        "the compare view of the editor (TypeScript)",
    ),
    (
        "repost.review.json",
        "the compare view of the editor (TypeScript)",
    ),
    ("search-M8.json", SEARCH),
    ("search-S-gt-2000.json", SEARCH),
    ("search-T1.json", SEARCH),
    ("search-a.replaced.nc", SEARCH),
    ("shop/part-17.renumber5.nc", RENUMBER),
    ("sinumerik-lathe.modal.json", USER_SCRIPT),
    ("twin-broken.json", CHANNELS),
    ("twin-multi.check.json", CHANNELS),
    ("twin-single.check.json", CHANNELS),
    ("twin-single.lines.check.json", CHANNELS),
    ("twin-single.map.json", CHANNELS),
    ("twin-single.nav.json", CHANNELS),
    ("twin-single.split-1.nc", CHANNELS),
    ("twin-single.split-2.nc", CHANNELS),
    (
        "twin-single.tools.json",
        "the tool list per channel needs the channel service's context, which only the app builds",
    ),
    ("user-profile.json", APP),
];

fn not_checked(name: &str) -> bool {
    NOT_CHECKED.iter().any(|(listed, _)| {
        if listed.ends_with('.') {
            name.starts_with(listed)
        } else {
            name == *listed
        }
    })
}

#[test]
fn every_golden_of_exit2_is_accounted_for() {
    let (checked, _) = check_all();
    let files: BTreeSet<String> = golden_names().into_iter().collect();
    let both: Vec<&String> = checked.iter().filter(|name| not_checked(name)).collect();
    assert!(
        both.is_empty(),
        "checked and listed in NOT_CHECKED: {:?}",
        both
    );
    let loose: Vec<&String> = files
        .iter()
        .filter(|name| !checked.contains(*name) && !not_checked(name))
        .collect();
    assert!(
        loose.is_empty(),
        "new file(s) in tests/fixtures/exit2/expected/ that tests/exit2.rs neither checks nor lists in NOT_CHECKED with a reason: {:?}",
        loose
    );
    let gone: Vec<&String> = checked
        .iter()
        .filter(|name| !files.contains(*name))
        .collect();
    assert!(
        gone.is_empty(),
        "checked but not in tests/fixtures/exit2/expected/: {:?}",
        gone
    );
    for (listed, _) in NOT_CHECKED {
        assert!(
            files
                .iter()
                .any(|name| not_checked(name) && name.starts_with(listed)),
            "{} is in NOT_CHECKED but no file of expected/ matches it",
            listed
        );
    }
}

#[test]
fn the_form_defaults_are_read_from_the_header() {
    assert_eq!(
        form_defaults("scale_feed").get("percent"),
        Some(&Json::Int(100))
    );
    assert_eq!(
        form_defaults("scale_speed").get("decimals"),
        Some(&Json::from("0"))
    );
}

#[test]
fn every_golden_a_command_makes_is_what_the_command_makes() {
    let (checked, failures) = check_all();
    assert!(checked.len() >= 30, "only {} files checked", checked.len());
    assert!(
        failures.is_empty(),
        "{} golden member(s) of tests/fixtures/exit2/expected/ differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
