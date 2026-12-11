//! The readers of a code entry against the data goldens of `tests/fixtures/codes`, which the
//! TypeScript readers pass as well (`src/lib/core/codes/*.test.ts`,
//! `src/lib/data/codes/*.test.ts`). A disagreement between the two languages fails one of
//! the two sides.
//!
//! - `flags.json`: how each flagged entry's flags read (`axis_words_of`, `frame_of`,
//!   `speed_limit_bound_of`, `tcp_of`);
//! - `positions.json`: the role of each cycle parameter (`position_of`);
//! - `geometry-flags.json` and `arc-direction-words.json`: what a mirror swaps
//!   (`arc_direction_of`, `comp_side_of`, `arc_direction_words_of`);
//! - `blocks.json`: the block of a two-block lathe cycle (`cycle_block_of`,
//!   `params_of_block`);
//! - `scripts/program_checks/data-pins.json`: the members of the shipped data that the
//!   program checks read.
//!
//! The entries are the resolved databases of `tests/fixtures/resolved/codes`, as the app
//! hands them to a command.

use std::path::PathBuf;

use gedit_nc::json::{Json, Obj};
use gedit_nc::modal;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures")
}

fn load(rel: &str) -> Json {
    let path = fixtures().join(rel);
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    Json::parse(&text).unwrap_or_else(|e| panic!("{}: {}", path.display(), e))
}

/// The entry `code` of the resolved database `dialect`.
fn entry_of(dialect: &str, code: &str) -> Json {
    let db = load(&format!("resolved/codes/{}.json", dialect));
    db.get("codes")
        .items()
        .iter()
        .find(|entry| entry.get("code").as_str() == Some(code))
        .unwrap_or_else(|| panic!("no {} in {}", code, dialect))
        .clone()
}

fn text(value: Option<&str>) -> Json {
    value.map_or(Json::Null, Json::from)
}

fn words(pairs: Vec<(String, String)>) -> Json {
    let mut obj = Obj::new();
    for (word, direction) in pairs {
        obj.insert(word, Json::from(direction));
    }
    Json::Obj(obj)
}

/// Two objects with the same members, in any order.
fn same(a: &Json, b: &Json) -> bool {
    match (a, b) {
        (Json::Obj(a), Json::Obj(b)) => {
            a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

#[test]
fn every_flagged_entry_reads_as_the_golden_says() {
    let golden = load("codes/flags.json");
    let mut rows = 0;
    for (dialect, entries) in golden.get("databases").as_obj().unwrap().iter() {
        for row in entries.items() {
            let mut entry = row.get("declared").as_obj().cloned().unwrap_or_default();
            entry.insert("code", row.get("code").clone());
            let entry = Json::Obj(entry);
            let mut read = Obj::new();
            read.insert("axisWords", text(modal::axis_words_of(&entry)));
            read.insert("frame", text(modal::frame_of(&entry)));
            read.insert("speedLimitBound", text(modal::speed_limit_bound_of(&entry)));
            read.insert("tcp", text(modal::tcp_of(&entry)));
            let read = Json::Obj(read);
            assert!(
                same(&read, row.get("reads")),
                "{} {}: reads {}",
                dialect,
                row.get("code").dump(),
                read.dump()
            );
            rows += 1;
        }
    }
    assert!(rows >= 45, "only {} rows", rows);
}

#[test]
fn every_cycle_parameter_has_the_role_the_golden_says() {
    let golden = load("codes/positions.json");
    let mut rows = 0;
    for (dialect, entries) in golden.get("databases").as_obj().unwrap().iter() {
        for row in entries.items() {
            let code = row.get("code").as_str().unwrap();
            let entry = entry_of(dialect, code);
            let got = Json::Arr(
                entry
                    .get("params")
                    .items()
                    .iter()
                    .map(|p| Json::Arr(vec![p.get("address").clone(), text(modal::position_of(p))]))
                    .collect(),
            );
            assert_eq!(&got, row.get("params"), "{} {}", dialect, code);
            rows += 1;
        }
    }
    assert!(rows >= 35, "only {} rows", rows);
}

#[test]
fn every_entry_a_mirror_swaps_reads_as_the_golden_says() {
    let golden = load("codes/geometry-flags.json");
    let mut rows = 0;
    for (dialect, entries) in golden.get("databases").as_obj().unwrap().iter() {
        for row in entries.items() {
            let code = row.get("code").as_str().unwrap();
            let entry = entry_of(dialect, code);
            assert_eq!(
                (
                    text(modal::arc_direction_of(&entry)),
                    text(modal::comp_side_of(&entry))
                ),
                (row.get("arcDirection").clone(), row.get("compSide").clone()),
                "{} {}",
                dialect,
                code
            );
            rows += 1;
        }
    }
    assert_eq!(rows, 16);
    for (id, want) in golden.get("profiles").as_obj().unwrap().iter() {
        let profile = load(&format!("resolved/profiles/{}.json", id));
        let got = words(modal::arc_direction_words_of(&profile));
        assert!(same(&got, want), "{}: {}", id, got.dump());
    }
}

#[test]
fn the_arc_direction_words_of_a_profile_read_as_the_cases_say() {
    let cases = load("codes/arc-direction-words.json");
    assert!(cases.get("cases").items().len() > 10);
    for case in cases.get("cases").items() {
        let mut addresses = Obj::new();
        addresses.insert("arcDirectionWords", case.get("words").clone());
        let mut profile = Obj::new();
        profile.insert("addresses", Json::Obj(addresses));
        let got = words(modal::arc_direction_words_of(&Json::Obj(profile)));
        assert!(
            same(&got, case.get("read")),
            "{}: {}",
            case.get("name").dump(),
            got.dump()
        );
    }
}

#[test]
fn the_block_of_a_two_block_cycle_is_the_one_the_cases_say() {
    let cases = load("codes/blocks.json");
    let cases = cases.get("cases").items();
    assert!(!cases.is_empty());
    for case in cases {
        let dialect = case.get("dialect").as_str().unwrap();
        let code = case.get("code").as_str().unwrap();
        let entry = entry_of(dialect, code);
        let written: Vec<&str> = case
            .get("written")
            .items()
            .iter()
            .filter_map(Json::as_str)
            .collect();
        let block = modal::cycle_block_of(&entry, &written);
        let at = format!("{} {} {:?}", dialect, code, written);
        assert_eq!(
            block.map_or(Json::Null, Json::Int),
            *case.get("block"),
            "{}",
            at
        );
        let params: Vec<Json> = modal::params_of_block(&entry, block)
            .iter()
            .map(|p| p.get("address").clone())
            .collect();
        assert_eq!(Json::Arr(params), *case.get("params"), "{}", at);
    }
}

/// The entry of the resolved database `database` whose code reads as `code`.
fn pinned_entry(database: &str, code: &str) -> Option<Json> {
    let key = gedit_nc::lex::normalize_code(code);
    let db = load(&format!("resolved/codes/{}.json", database));
    db.get("codes")
        .items()
        .iter()
        .find(|entry| {
            gedit_nc::lex::normalize_code(entry.get("code").as_str().unwrap_or("")) == key
        })
        .cloned()
}

/// `scripts/program_checks/data-pins.json`: the database and profile members the program
/// checks read are in the resolved data, as the file says. A change to one of these members
/// is a change to a check.
#[test]
fn the_members_the_program_checks_read_are_in_the_resolved_data() {
    let pins = load("scripts/program_checks/data-pins.json");
    let mut checked = 0;
    for (database, members) in pins.get("codes").as_obj().unwrap().iter() {
        for (code, patch) in members.as_obj().unwrap().iter() {
            let entry = pinned_entry(database, code)
                .unwrap_or_else(|| panic!("no {} in {}", code, database));
            for (member, value) in patch.as_obj().unwrap().iter() {
                if member == "sets" {
                    for (key, item) in value.as_obj().unwrap().iter() {
                        assert_eq!(
                            entry.get("sets").get(key),
                            item,
                            "{} {} sets.{}",
                            database,
                            code,
                            key
                        );
                    }
                } else {
                    assert_eq!(entry.get(member), value, "{} {} {}", database, code, member);
                }
                checked += 1;
            }
        }
    }
    for (database, entries) in pins.get("add").as_obj().unwrap().iter() {
        for added in entries.items() {
            let code = added.get("code").as_str().unwrap();
            let entry = pinned_entry(database, code)
                .unwrap_or_else(|| panic!("no {} in {}", code, database));
            for (member, value) in added.as_obj().unwrap().iter() {
                assert_eq!(entry.get(member), value, "{} {} {}", database, code, member);
                checked += 1;
            }
        }
    }
    for (id, patch) in pins.get("profiles").as_obj().unwrap().iter() {
        let profile = load(&format!("resolved/profiles/{}.json", id));
        for (key, value) in patch.get("syntax").as_obj().unwrap().iter() {
            assert_eq!(
                profile.get("syntax").get(key),
                value,
                "{} syntax.{}",
                id,
                key
            );
            checked += 1;
        }
    }
    // The lathe reads the Fanuc limit through `extends`.
    let lathe = load("resolved/profiles/fanuc-lathe.json");
    assert_eq!(lathe.get("syntax").get("maxWordDigits"), &Json::Int(8));
    assert!(checked > 50, "only {} members checked", checked);
}
