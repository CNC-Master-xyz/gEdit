//! The inner parts of the crate against the recorded answers in
//! `tests/fixtures/recorded/inner`. The recorder of the retired Python oracle wrote them
//! from the calls that the oracle's behaviour tests made themselves (AD-60).
//!
//! A test that called the lexer, a number or machine reader, the modal interpreter, the path
//! tracker, the drilling cycles or the geometry was recorded as a document for one of the
//! crate's dump commands, with the oracle's dump of it:
//!
//! | file              | dump command  | what a case is                                  |
//! |-------------------|---------------|-------------------------------------------------|
//! | `lex.json`        | `lex-dump`    | a profile and lines                             |
//! | `misc.json`       | `misc-dump`   | a test's requests (numbers, codes, channels, machine) |
//! | `geom-calls.json` | `geom-calls`  | a test's requests (geometry and cycle functions) |
//! | `modal.json`      | `modal-dump`  | a profile, a database, lines, primed places     |
//! | `path.json`       | `path-dump`   | a context and the lines of a walk               |
//! | `cycles.json`     | `cycles-dump` | the same walks                                  |
//! | `geom.json`       | `geom-dump`   | the same walks, under five operations           |
//!
//! Each runs here through the crate's own binary (`gedit-nc`), and every line it writes must
//! be the stored line, byte for byte (`Json::dump` is the twin of Python's `json.dumps`). A
//! long dump is stored as the MD5 of its text (`dumpMd5`): still byte for byte, but a
//! difference is not shown.
//!
//! A case the crate answers differently is a change of behaviour. If the change is not
//! wanted, fix the crate. If it is wanted, rewrite the case in the same commit:
//! `UPDATE_RECORDED=1 cargo test --test recorded_inner` writes the crate's answer into every
//! case that differs. Read the diff before the commit.

mod md5;
mod store;

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use gedit_nc::json::{Json, Obj};
use md5::md5_hex;
use store::{
    cases, compact, first_difference, recorded, rewrite, updating, with_answer, Store, DIGEST_FROM,
};

/// `(file, case place, why)` of every recorded case the crate answers differently today.
/// Empty: the crate answers every recorded case as it is stored.
const EXPECTED_DIFFERENCES: &[(&str, usize, &str)] = &[];

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_gedit-nc")
}

/// A file of its own in the temporary folder for one document.
fn temp_file(area: &str, at: usize, text: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "gedit-recorded-{}-{}-{}.json",
        std::process::id(),
        area,
        at
    ));
    std::fs::write(&path, text).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    path
}

/// The lines the binary writes for `args` with `stdin`.
fn run(args: &[&str], stdin: &str) -> Vec<String> {
    let mut child = Command::new(binary())
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("gedit-nc starts");
    let mut input = child.stdin.take().expect("stdin");
    let stdin = stdin.to_string();
    let writer = std::thread::spawn(move || input.write_all(stdin.as_bytes()));
    let output = child.wait_with_output().expect("gedit-nc ends");
    writer
        .join()
        .expect("stdin written")
        .expect("stdin written");
    assert!(
        output.status.success(),
        "gedit-nc {:?}: {}",
        args,
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).expect("UTF-8");
    text.lines().map(str::to_string).collect()
}

/// Compares the lines a dump wrote with the stored ones; answers what differs.
fn compare(want: &[Json], got: &[String]) -> Option<String> {
    if want.len() != got.len() {
        return Some(format!("{} lines for {}", got.len(), want.len()));
    }
    for (at, (want, got)) in want.iter().zip(got).enumerate() {
        let want = want.dump();
        if want != *got {
            return Some(format!("line {}: {}", at + 1, first_difference(&want, got)));
        }
    }
    None
}

/// Asserts that every failure is listed and every listed case fails; answers the count.
fn verdict(file: &str, total: usize, failed: Vec<(usize, String)>) -> usize {
    let listed: Vec<usize> = EXPECTED_DIFFERENCES
        .iter()
        .filter(|(f, _, _)| *f == file)
        .map(|(_, at, _)| *at)
        .collect();
    let mut problems: Vec<String> = failed
        .iter()
        .filter(|(at, _)| !listed.contains(at))
        .map(|(at, why)| format!("case {}: {}", at, why))
        .collect();
    for at in &listed {
        if !failed.iter().any(|(f, _)| f == at) {
            problems.push(format!(
                "case {}: listed as a difference, but it passes now",
                at
            ));
        }
    }
    assert!(
        problems.is_empty(),
        "{} of {} cases of {} fail:\n{}",
        problems.len(),
        total,
        file,
        problems.join("\n")
    );
    println!(
        "{}: {} cases replayed, {} listed differences",
        file,
        total,
        listed.len()
    );
    total
}

/// The requests of `misc.json` or `geom-calls.json` (one case per test, `calls` of
/// `[request, answer]`), sent in one run of `dump`. A case fails when one of its calls does;
/// answers the number of calls.
fn requests(file: &str, dump: &str) -> usize {
    let (head, cases) = cases(&recorded().join("inner").join(file));
    let store = Store::new();
    assert_eq!(head.get("dump").as_str(), Some(dump), "{}", file);
    let mut calls: Vec<(usize, &Json, &Json)> = Vec::new();
    for (at, case) in cases.iter().enumerate() {
        for call in case.get("calls").items() {
            calls.push((at, &call.items()[0], &call.items()[1]));
        }
    }
    let lines: Vec<String> = calls
        .iter()
        .map(|(_, request, _)| store.decode(request, None).dump())
        .collect();
    let answers = run(&[dump], &(lines.join("\n") + "\n"));
    assert_eq!(answers.len(), calls.len(), "{}", file);
    if updating() {
        // Every case of a call that differs gets the crate's answers to all its calls.
        let mut new: Vec<(usize, Json)> = Vec::new();
        for ((at, _, answer), got) in calls.iter().zip(&answers) {
            if store.decode(answer, None).dump() != *got && !new.iter().any(|(n, _)| n == at) {
                let answered: Vec<Json> = calls
                    .iter()
                    .zip(&answers)
                    .filter(|((other, _, _), _)| other == at)
                    .map(|((_, request, _), got)| {
                        let got = Json::parse(got).expect("an answer is JSON");
                        Json::Arr(vec![(*request).clone(), got])
                    })
                    .collect();
                let case = with_answer(
                    &cases[*at],
                    &["calls"],
                    vec![("calls", Json::Arr(answered))],
                );
                new.push((*at, case));
            }
        }
        new.sort_by_key(|(at, _)| *at);
        rewrite(&recorded().join("inner").join(file), &new);
    }
    let mut failed: Vec<(usize, String)> = Vec::new();
    for ((at, request, answer), got) in calls.iter().zip(&answers) {
        let want = store.decode(answer, None).dump();
        if want != *got && !updating() && !failed.iter().any(|(f, _)| f == at) {
            failed.push((
                *at,
                format!(
                    "{} ({}): {}",
                    request.dump(),
                    cases[*at].get("test").as_str().unwrap_or("?"),
                    first_difference(&want, got)
                ),
            ));
        }
    }
    verdict(file, cases.len(), failed);
    println!("{}: {} calls", file, calls.len());
    calls.len()
}

/// The documents of `file`, each run through `gedit-nc <dump> <document>`, with the work
/// shared out over a few threads (each document is a process of its own).
fn documents(file: &str, dump: &str, document: fn(&Store, &Json) -> Json) -> usize {
    let path = recorded().join("inner").join(file);
    let (_, cases) = cases(&path);
    let new = std::sync::Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(8);
    let failed = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for part in 0..threads {
            let cases = &cases;
            let failed = &failed;
            let new = &new;
            scope.spawn(move || {
                let store = Store::new();
                for (at, case) in cases.iter().enumerate().skip(part).step_by(threads) {
                    let mut want: Vec<Json> = Vec::new();
                    if !case.get("head").is_null() {
                        want.push(store.decode(case.get("head"), None));
                    }
                    want.extend(store.decode(case.get("dump"), None).items().iter().cloned());
                    let doc = document(&store, case);
                    let got = if dump == "lex-dump" {
                        let path = temp_file(file, at, &doc.get("profile").dump());
                        let lines: Vec<&str> = doc
                            .get("lines")
                            .items()
                            .iter()
                            .filter_map(Json::as_str)
                            .collect();
                        let got = run(&[dump, path.to_str().expect("a path")], &lines.join("\n"));
                        let _ = std::fs::remove_file(path);
                        got
                    } else {
                        let path = temp_file(file, at, &doc.dump());
                        let got = run(&[dump, path.to_str().expect("a path")], "");
                        let _ = std::fs::remove_file(path);
                        got
                    };
                    let why = match case.get("dumpMd5").as_str() {
                        // A long dump is kept as the MD5 of its text: the head (if any) apart.
                        Some(digest) => {
                            let (head, rest) = got.split_at(want.len().min(got.len()));
                            let text: String =
                                rest.iter().map(|line| format!("{}\n", line)).collect();
                            let lines = case.get("dumpLines").as_int().unwrap_or(-1);
                            compare(&want, head).or_else(|| {
                                (md5_hex(text.as_bytes()) != digest || rest.len() as i64 != lines)
                                    .then(|| {
                                        format!(
                                            "the dump of {} lines is not the recorded one of {} \
                                             lines (only its MD5 is kept)",
                                            rest.len(),
                                            lines
                                        )
                                    })
                            })
                        }
                        None => compare(&want, &got),
                    };
                    if why.is_some() && updating() {
                        new.lock().expect("lock").push((at, answered(case, &got)));
                        continue;
                    }
                    if let Some(why) = why {
                        let test = case.get("test").as_str().unwrap_or("?").to_string();
                        failed
                            .lock()
                            .expect("lock")
                            .push((at, format!("{} ({})", why, test)));
                    }
                }
            });
        }
    });
    let mut new = new.into_inner().expect("lock");
    new.sort_by_key(|(at, _)| *at);
    rewrite(&path, &new);
    let mut failed = failed.into_inner().expect("lock");
    failed.sort();
    verdict(file, cases.len(), failed)
}

/// A document case with the crate's dump `got` as its answer: the first line as `head` when
/// the case has one, the rest as `dump`, or as its MD5 and length when it is long.
fn answered(case: &Json, got: &[String]) -> Json {
    let parse = |line: &String| Json::parse(line).expect("a dump line is JSON");
    let has_head = !case.get("head").is_null();
    let (head, rest) = got.split_at(usize::from(has_head).min(got.len()));
    let mut answer: Vec<(&str, Json)> = Vec::new();
    if has_head {
        answer.push(("head", head.first().map_or(Json::Null, parse)));
    }
    let dump = Json::Arr(rest.iter().map(parse).collect());
    if compact(&dump).len() > DIGEST_FROM {
        let text: String = rest.iter().map(|line| format!("{}\n", line)).collect();
        answer.push(("dumpMd5", Json::from(md5_hex(text.as_bytes()))));
        answer.push(("dumpLines", Json::Int(rest.len() as i64)));
    } else {
        answer.push(("dump", dump));
    }
    with_answer(case, &["head", "dump", "dumpMd5", "dumpLines"], answer)
}

/// The document of a case: its `keys`, decoded. Lines stored as the text of a fixture are
/// split at `\n`.
fn with(store: &Store, case: &Json, keys: &[&str]) -> Json {
    let mut doc = Obj::new();
    for key in keys {
        let value = match (*key, store.decode(case.get(key), None)) {
            ("lines", Json::Str(text)) => Json::Arr(text.split('\n').map(Json::from).collect()),
            (_, value) => value,
        };
        doc.insert(*key, value);
    }
    Json::Obj(doc)
}

#[test]
fn the_number_code_channel_and_machine_readers_answer_every_recorded_call() {
    assert!(requests("misc.json", "misc-dump") > 0);
}

#[test]
fn the_geometry_and_cycle_functions_answer_every_recorded_call() {
    assert!(requests("geom-calls.json", "geom-calls") > 0);
}

#[test]
fn the_lexer_reads_every_recorded_line() {
    assert!(
        documents("lex.json", "lex-dump", |s, c| with(
            s,
            c,
            &["profile", "lines"]
        )) > 0
    );
}

#[test]
fn the_modal_interpreter_walks_every_recorded_program() {
    let doc = |s: &Store, c: &Json| with(s, c, &["profile", "codes", "lines", "prime"]);
    assert!(documents("modal.json", "modal-dump", doc) > 0);
}

#[test]
fn the_path_tracker_walks_every_recorded_program() {
    let doc = |s: &Store, c: &Json| with(s, c, &["context", "lines", "prime", "reach", "flow"]);
    assert!(documents("path.json", "path-dump", doc) > 0);
}

#[test]
fn the_drilling_cycles_answer_on_every_recorded_walk() {
    let doc = |s: &Store, c: &Json| {
        with(
            s,
            c,
            &["context", "lines", "prime", "reach", "flow", "pecks"],
        )
    };
    assert!(documents("cycles.json", "cycles-dump", doc) > 0);
}

#[test]
fn the_geometry_answers_on_every_recorded_walk() {
    let doc = |s: &Store, c: &Json| with(s, c, &["context", "lines", "prime", "ops"]);
    assert!(documents("geom.json", "geom-dump", doc) > 0);
}
