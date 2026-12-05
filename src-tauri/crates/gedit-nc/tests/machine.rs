//! The number rules against `tests/fixtures/machines/numbers.json`, the golden set
//! `src/lib/core/machines/numbers.ts` (vitest) and `_nc_machine.py` (unittest,
//! `tests/python/test_machine.py`) pass as well. A disagreement between the three is a
//! failure, not a rounding detail.

use std::path::PathBuf;

use gedit_nc::json::{Json, Obj};
use gedit_nc::lex::{self, NumericLiteral};
use gedit_nc::machine;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures")
}

fn load(path: &PathBuf) -> Json {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    Json::parse(&text).unwrap_or_else(|e| panic!("{}: {}", path.display(), e))
}

fn resolved_profile(id: &str) -> Json {
    load(&fixtures().join(format!("resolved/profiles/{}.json", id)))
}

/// A golden literal as the tokenizer would have produced it (`literal` in
/// `test_machine.py`).
fn literal(raw: &str) -> NumericLiteral {
    lex::lenient_number(raw).unwrap_or_else(|| panic!("{:?} does not parse", raw))
}

struct Golden {
    data: Json,
}

impl Golden {
    fn load() -> Golden {
        Golden {
            data: load(&fixtures().join("machines/numbers.json")),
        }
    }

    fn section(&self, name: &str) -> &[Json] {
        let cases = self.data.get(name).items();
        assert!(!cases.is_empty(), "{}", name);
        cases
    }

    /// One `NumberInput` of the golden set, or null for a profile without one.
    fn input_of(&self, name: &Json) -> Json {
        let name = match name.as_str() {
            Some(name) => name,
            None => return Json::Null,
        };
        let entry = self.data.get("inputs").get(name);
        assert!(entry.as_obj().is_some(), "no input {}", name);
        match entry.get("preset").as_str() {
            Some(reference) => {
                let (profile_id, preset_id) = reference.split_once('/').expect("profile/preset");
                let profile = resolved_profile(profile_id);
                let found: Vec<&Json> = profile
                    .get("machineParams")
                    .get("numberInput")
                    .get("presets")
                    .items()
                    .iter()
                    .filter(|preset| preset.get("id").as_str() == Some(preset_id))
                    .collect();
                assert_eq!(
                    found.len(),
                    1,
                    "no preset {} in the shipped profiles",
                    reference
                );
                found[0].get("value").clone()
            }
            None => entry.clone(),
        }
    }

    /// The machine parameters a case describes; only `numberInput` matters here.
    fn params_of(&self, name: &Json) -> Json {
        let mut params = Obj::new();
        params.insert("numberInput", self.input_of(name));
        params.insert("units", Json::from("mm"));
        params.insert("diameter", Json::Null);
        params.insert("variants", Json::Obj(Obj::new()));
        params.insert("modalInitial", Json::Obj(Obj::new()));
        Json::Obj(params)
    }

    fn profile_of(&self, name: &Json) -> Json {
        let entry = self
            .data
            .get("profiles")
            .get(name.as_str().expect("profile"));
        match entry.get("profile").as_str() {
            Some(id) => resolved_profile(id),
            None => entry.get("inline").clone(),
        }
    }

    fn decl_profile_of(&self, name: &Json) -> Json {
        let entry = self.data.get("decls").get(name.as_str().expect("decl"));
        let id = entry
            .get("profile")
            .as_str()
            .expect("a declaration that names a shipped profile");
        resolved_profile(id)
    }
}

fn text(value: &Option<String>) -> Json {
    value.as_deref().map_or(Json::Null, Json::from)
}

#[test]
fn the_table_holds_the_cases_the_plan_asks_for() {
    let golden = Golden::load();
    let total: usize = ["class", "value", "writeBack", "readings", "resolve"]
        .iter()
        .map(|name| golden.section(name).len())
        .sum();
    assert!(total >= 80, "{}", total);
}

#[test]
fn every_word_gets_the_class_typescript_and_python_give_it() {
    let golden = Golden::load();
    for (number, case) in golden.section("class").iter().enumerate() {
        let profile = golden.profile_of(case.get("profile"));
        // FB-2: what the modes in force lend, as `arc_centre_modes` adds it.
        let lent: Vec<Json> = case
            .get("modes")
            .items()
            .iter()
            .filter_map(|mode| machine::arc_centre_entry(mode, &profile))
            .collect();
        let in_force: Vec<&Json> = case.get("inForce").items().iter().chain(&lent).collect();
        let codes: Vec<&Json> = case.get("codes").items().iter().collect();
        let class = machine::number_class_of(
            case.get("address").as_str().expect("address"),
            &profile,
            case.get("feedUnit").as_str().expect("feedUnit"),
            &codes,
            case.get("pitchFeed").is_true(),
            &in_force,
            case.get("cycleBlock").as_int(),
        );
        assert_eq!(
            &text(&class),
            case.get("expected"),
            "case {}: {}",
            number + 1,
            case.get("note").as_str().unwrap_or("")
        );
    }
}

#[test]
fn every_literal_has_the_value_typescript_and_python_read_out_of_it() {
    let golden = Golden::load();
    for (number, case) in golden.section("value").iter().enumerate() {
        let value = machine::value_of(
            &literal(case.get("literal").as_str().expect("literal")),
            case.get("class").as_str(),
            &golden.params_of(case.get("input")),
            case.get("units").as_str().expect("units"),
        );
        assert_eq!(
            &text(&value),
            case.get("expected"),
            "case {}: {}",
            number + 1,
            case.get("note").as_str().unwrap_or("")
        );
    }
}

#[test]
fn every_value_goes_back_into_the_word_the_way_typescript_and_python_write_it() {
    let golden = Golden::load();
    for (number, case) in golden.section("writeBack").iter().enumerate() {
        let at = format!(
            "case {}: {}",
            number + 1,
            case.get("note").as_str().unwrap_or("")
        );
        let answer = machine::write_back(
            case.get("value").as_str().expect("value"),
            &literal(case.get("original").as_str().expect("original")),
            case.get("class").as_str(),
            &golden.params_of(case.get("input")),
            case.get("units").as_str().expect("units"),
            golden.data.get("fmt"),
            case.get("refuseRounding").is_true(),
        )
        .unwrap_or_else(|e| panic!("{}: {}", at, e));
        let expected = case.get("expected");
        match expected.get("error").as_str() {
            Some(error) => {
                assert_eq!(answer.text, None, "{}", at);
                let wanted = match error {
                    "rounded" => machine::ERROR_ROUNDED,
                    "noReading" => machine::ERROR_NO_READING,
                    "notANumber" => machine::ERROR_NOT_A_NUMBER,
                    other => panic!("{}: an error this test does not know: {}", at, other),
                };
                assert_eq!(answer.error, Some(wanted), "{}", at);
            }
            None => {
                assert_eq!(answer.error, None, "{}", at);
                assert_eq!(&text(&answer.text), expected.get("text"), "{}", at);
                assert_eq!(
                    &Json::Bool(answer.rounded),
                    expected.get("rounded"),
                    "{}",
                    at
                );
            }
        }
    }
}

#[test]
fn every_preset_reads_a_literal_the_way_typescript_and_python_do() {
    let golden = Golden::load();
    for (number, case) in golden.section("readings").iter().enumerate() {
        let at = format!(
            "case {}: {}",
            number + 1,
            case.get("note").as_str().unwrap_or("")
        );
        let readings = machine::readings_of(
            &literal(case.get("literal").as_str().expect("literal")),
            case.get("class").as_str(),
            &golden.decl_profile_of(case.get("decl")),
            case.get("units").as_str().expect("units"),
        );
        let got: Vec<Json> = readings
            .iter()
            .map(|reading| {
                let mut obj = Obj::new();
                obj.insert("preset", Json::from(reading.preset.as_str()));
                obj.insert("value", text(&reading.value));
                Json::Obj(obj)
            })
            .collect();
        assert_eq!(&Json::Arr(got), case.get("expected"), "{}", at);
        for reading in &readings {
            assert!(!reading.label.is_empty(), "{}: {}", at, reading.preset);
        }
    }
}

#[test]
fn every_word_resolves_the_way_typescript_and_python_resolve_it() {
    let golden = Golden::load();
    for (number, case) in golden.section("resolve").iter().enumerate() {
        let at = format!(
            "case {}: {}",
            number + 1,
            case.get("note").as_str().unwrap_or("")
        );
        let source_name = case.get("source").as_str().expect("source");
        let mut source = Obj::new();
        source.insert("numberInput", Json::from(source_name));
        source.insert("units", Json::from("profile"));
        source.insert("diameter", Json::from("profile"));
        source.insert("variants", Json::Obj(Obj::new()));
        source.insert("modalInitial", Json::Obj(Obj::new()));
        let mut ctx_machine = Obj::new();
        ctx_machine.insert("id", Json::Null);
        ctx_machine.insert("name", Json::Null);
        ctx_machine.insert(
            "choice",
            Json::from(if source_name == "machine" {
                "document"
            } else {
                "none"
            }),
        );
        ctx_machine.insert("params", golden.params_of(case.get("input")));
        ctx_machine.insert("source", Json::Obj(source));
        let (value, readings) = machine::resolve_value(
            &literal(case.get("literal").as_str().expect("literal")),
            case.get("class").as_str(),
            &Json::Obj(ctx_machine),
            &golden.decl_profile_of(case.get("decl")),
            case.get("units").as_str().expect("units"),
        );
        assert_eq!(&text(&value), case.get("expected").get("value"), "{}", at);
        let presets: Vec<Json> = readings
            .iter()
            .map(|reading| Json::from(reading.preset.as_str()))
            .collect();
        assert_eq!(
            &Json::Arr(presets),
            case.get("expected").get("readings"),
            "{}",
            at
        );
    }
}

#[test]
fn a_document_without_a_machine_answers_the_profile_defaults() {
    let mut ctx = Obj::new();
    ctx.insert("profile", resolved_profile("fanuc-lathe"));
    let machine = machine::machine_params(&Json::Obj(ctx));
    assert_eq!(machine.get("choice").as_str(), Some("none"));
    assert_eq!(
        machine.get("source").get("numberInput").as_str(),
        Some("profile")
    );
    assert!(machine.get("params").get("numberInput").as_obj().is_some());
    // An empty context answers the defaults too, with nothing declared.
    let empty = machine::machine_params(&Json::Obj(Obj::new()));
    assert!(empty.get("params").get("numberInput").is_null());
    assert_eq!(empty.get("params").get("units").as_str(), Some("mm"));
}
