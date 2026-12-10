//! The commands against the runs recorded from the Python oracle's behaviour tests
//! (`tests/fixtures/recorded/commands`) and against the frozen random runs
//! (`tests/fixtures/recorded/random`).
//!
//! `tests/python/record_oracle.py` wrote every case: the context and the input of one run of
//! one command in the unittest suite, and the oracle's exit code, stdout and stderr for them.
//! Each case runs here at `commands::run`, with no Python, and the answer must be the same
//! **byte for byte**, as `tests/python/rust_scripts_compare.py` demands of the goldens: stdout
//! is the stored payload written by `Json::dump` (the twin of Python's `json.dumps`) with its
//! line end, so a key in another order, an integer written as a float or another number of
//! decimals fails here, where the golden tests' order-free `same` would pass it. The one
//! exception is the compare script's own: the stderr of a profile that does not compile is
//! each side's own wording.
//!
//! A case the crate answers differently is a real difference between Rust and Python. It is
//! not fixed in a fixture: it goes into [`EXPECTED_DIFFERENCES`] with the reason, and stays
//! out of the passing set until one side is fixed and the recorder runs again.

mod md5;
mod store;

use gedit_nc::commands;
use gedit_nc::json::Json;
use md5::md5_hex;
use store::{cases, first_difference, recorded, Store};

/// `(folder/command, case id, why)` of every recorded case the crate answers differently
/// today. Empty: the crate answers every recorded case as the oracle did.
const EXPECTED_DIFFERENCES: &[(&str, &str, &str)] = &[];

/// What differs between the crate's answer to one case and the recorded one.
fn problems_of(store: &Store, command: &str, case: &Json) -> Vec<String> {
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
                 kept: run the oracle on this case to see the difference)",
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
    problems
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
                    let problems = problems_of(&store, command, case);
                    found.lock().expect("lock").push((at, problems));
                }
            });
        }
    });
    let mut found = found.into_inner().expect("lock");
    found.sort();
    let mut failures: Vec<String> = Vec::new();
    let mut expected = 0;
    for (at, problems) in found {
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
            (false, false) => failures.push(format!("{}: {}", where_, problems.join("\n  "))),
        }
    }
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
