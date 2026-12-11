//! The commands against the recorded runs (`tests/fixtures/recorded/commands`) and against
//! the frozen random runs (`tests/fixtures/recorded/random`).
//!
//! A case is the context and the input of one run of one command, with the exit code,
//! stdout and stderr of that run. The recorder of the retired Python oracle wrote the cases
//! of `commands/` from the oracle's behaviour tests (AD-60); `tests/gen/random_cases.py`
//! writes `random/`. Each case runs here at `commands::run`, and the answer must be the same
//! **byte for byte**: stdout is the stored payload written by `Json::dump` with its line end,
//! so a key in another order, an integer written as a float or another number of decimals
//! fails here, where the golden tests' order-free `same` would pass it. The one exception:
//! the stderr of a profile that does not compile is not compared.
//!
//! A case the crate answers differently is a change of behaviour. If the change is not
//! wanted, fix the crate. If it is wanted, rewrite the case in the same commit:
//! `UPDATE_RECORDED=1 cargo test --test recorded` writes the crate's answer into every case
//! that differs. Read the diff before the commit. [`EXPECTED_DIFFERENCES`] is for a
//! difference that stays for a time, with the reason.

mod md5;
mod store;

use gedit_nc::commands;
use gedit_nc::json::Json;
use md5::md5_hex;
use store::{
    cases, compact, first_difference, recorded, rewrite, updating, with_answer, Store, DIGEST_FROM,
};

/// `(folder/command, case id, why)` of every recorded case the crate answers differently
/// today. Empty: the crate answers every recorded case as it is stored.
const EXPECTED_DIFFERENCES: &[(&str, &str, &str)] = &[];

/// What differs between the crate's answer to one case and the recorded one, and the case
/// with the crate's answer.
fn problems_of(store: &Store, command: &str, case: &Json) -> (Vec<String>, Json) {
    let text = store.decode(case.get("input"), None);
    let text = text.as_str().expect("the input is text").to_string();
    let lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    let context = store.decode(case.get("context"), Some(&lines));
    let outcome = commands::run(command, &context, &lines)
        .unwrap_or_else(|| panic!("no command {}", command));
    let mut problems = Vec::new();
    let code = case.get("code").as_int().unwrap_or(0);
    if i64::from(outcome.code) != code {
        problems.push(format!("exit {} for {}", outcome.code, code));
    }
    let stderr = case.get("stderr").as_str().unwrap_or("");
    if outcome.stderr != stderr && !stderr.contains("cannot use this profile") {
        problems.push(format!(
            "stderr {}",
            first_difference(stderr, &outcome.stderr)
        ));
    }
    if let Some(digest) = case.get("stdoutMd5").as_str() {
        // A long answer is kept as its MD5 and length: still byte for byte.
        let bytes = case.get("stdoutBytes").as_int().unwrap_or(-1);
        if md5_hex(outcome.stdout.as_bytes()) != digest || outcome.stdout.len() as i64 != bytes {
            problems.push(format!(
                "stdout of {} bytes is not the recorded one of {} bytes (only its MD5 is \
                 kept: run `gedit-nc run` on this case to see the answer)",
                outcome.stdout.len(),
                bytes
            ));
        }
    } else {
        let want = match case.get("payload") {
            Json::Null => case.get("stdout").as_str().unwrap_or("").to_string(),
            payload => store.decode(payload, Some(&lines)).dump() + "\n",
        };
        if outcome.stdout != want {
            problems.push(format!(
                "stdout {}",
                first_difference(&want, &outcome.stdout)
            ));
        }
    }
    let mut answer = vec![("code", Json::Int(i64::from(outcome.code)))];
    if !outcome.stderr.is_empty() {
        answer.push(("stderr", Json::from(outcome.stderr.as_str())));
    }
    // An object that `Json::dump` writes back exactly is kept as `payload`, else stdout as text.
    let payload = Json::parse(&outcome.stdout)
        .ok()
        .filter(|p| p.as_obj().is_some() && p.dump() + "\n" == outcome.stdout);
    let stored = match &payload {
        Some(payload) => ("payload", payload.clone()),
        None => ("stdout", Json::from(outcome.stdout.as_str())),
    };
    if compact(&stored.1).len() > DIGEST_FROM {
        answer.push(("stdoutMd5", Json::from(md5_hex(outcome.stdout.as_bytes()))));
        answer.push(("stdoutBytes", Json::Int(outcome.stdout.len() as i64)));
        if let Some(message) = payload
            .as_ref()
            .map(|p| p.get("message"))
            .filter(|m| m.as_str().is_some())
        {
            answer.push(("message", message.clone()));
        }
    } else {
        answer.push(stored);
    }
    let drop = [
        "code",
        "stderr",
        "payload",
        "stdout",
        "stdoutMd5",
        "stdoutBytes",
        "message",
    ];
    (problems, with_answer(case, &drop, answer))
}

/// Runs every case of `recorded/<folder>/<command>.json`, shared out over a few threads;
/// answers how many ran.
fn replay(folder: &str, command: &str) -> usize {
    let path = recorded().join(folder).join(format!("{}.json", command));
    let (file, cases) = cases(&path);
    assert_eq!(file.get("command").as_str(), Some(command));
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(4);
    let found = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for part in 0..threads {
            let (cases, found) = (&cases, &found);
            scope.spawn(move || {
                let store = Store::new();
                for (at, case) in cases.iter().enumerate().skip(part).step_by(threads) {
                    let (problems, answered) = problems_of(&store, command, case);
                    found.lock().expect("lock").push((at, problems, answered));
                }
            });
        }
    });
    let mut found = found.into_inner().expect("lock");
    found.sort_by_key(|(at, _, _)| *at);
    let mut failures: Vec<String> = Vec::new();
    let mut expected = 0;
    let mut new: Vec<(usize, Json)> = Vec::new();
    for (at, problems, answered) in found {
        let case = &cases[at];
        let id = case.get("id").as_str().unwrap_or("?").to_string();
        let where_ = format!(
            "{}/{} {} ({})",
            folder,
            command,
            id,
            case.get("test").as_str().unwrap_or("?")
        );
        let listed = EXPECTED_DIFFERENCES
            .iter()
            .any(|(f, i, _)| *f == format!("{}/{}", folder, command) && *i == id);
        match (problems.is_empty(), listed) {
            (true, false) => {}
            (false, true) => expected += 1,
            (true, true) => failures.push(format!(
                "{}: listed as a difference, but it passes now; take it off the list",
                where_
            )),
            (false, false) if updating() => new.push((at, answered)),
            (false, false) => failures.push(format!("{}: {}", where_, problems.join("\n  "))),
        }
    }
    rewrite(&path, &new);
    assert!(
        failures.is_empty(),
        "{} of {} cases of {}/{} fail:\n{}",
        failures.len(),
        cases.len(),
        folder,
        command,
        failures.join("\n")
    );
    println!(
        "{}/{}: {} cases replayed, {} listed differences",
        folder,
        command,
        cases.len(),
        expected
    );
    cases.len()
}

macro_rules! recorded {
    ($($name:ident, $random:ident: $command:literal;)*) => {
        $(
            #[test]
            fn $name() {
                replay("commands", $command);
            }

            #[test]
            fn $random() {
                assert_eq!(replay("random", $command), 50);
            }
        )*
    };
}

recorded! {
    address_arithmetic_answers_every_recorded_run, address_arithmetic_answers_the_frozen_random_runs: "address_arithmetic";
    expand_cycles_answers_every_recorded_run, expand_cycles_answers_the_frozen_random_runs: "expand_cycles";
    extents_answers_every_recorded_run, extents_answers_the_frozen_random_runs: "extents";
    mirror_answers_every_recorded_run, mirror_answers_the_frozen_random_runs: "mirror";
    program_checks_answers_every_recorded_run, program_checks_answers_the_frozen_random_runs: "program_checks";
    rotate_answers_every_recorded_run, rotate_answers_the_frozen_random_runs: "rotate";
    scale_feed_answers_every_recorded_run, scale_feed_answers_the_frozen_random_runs: "scale_feed";
    scale_speed_answers_every_recorded_run, scale_speed_answers_the_frozen_random_runs: "scale_speed";
    time_estimate_answers_every_recorded_run, time_estimate_answers_the_frozen_random_runs: "time_estimate";
    tool_list_answers_every_recorded_run, tool_list_answers_the_frozen_random_runs: "tool_list";
    translate_answers_every_recorded_run, translate_answers_the_frozen_random_runs: "translate";
}

/// `UPDATE_RECORDED=1` writes a case line with `compact`, so every stored line must be in that
/// form already: a rewrite then changes only the cases that differ.
#[test]
fn every_case_line_is_written_the_way_an_update_writes_it() {
    let mut lines = 0;
    for folder in ["commands", "random", "inner"] {
        let dir = recorded().join(folder);
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let text = std::fs::read_to_string(&path).unwrap();
            for line in text.split('\n').skip(1) {
                let line = line.strip_suffix(',').unwrap_or(line);
                if line.is_empty() || line == "]}" {
                    continue;
                }
                let case =
                    Json::parse(line).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
                assert!(
                    compact(&case) == line,
                    "{}: a case line is not in the compact form",
                    path.display()
                );
                lines += 1;
            }
        }
    }
    assert!(lines > 1000, "{} case lines", lines);
}
