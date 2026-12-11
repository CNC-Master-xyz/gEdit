//! The commands gEdit runs itself, and the headers that describe them.
//!
//! The crate holds the one list of the built-in commands (`gedit_nc::commands::COMMANDS`):
//! the name, the header and the run of each. Every command is offered in the Scripts menu
//! like a script: a name, a description, a parameter form, an input and an output mode,
//! profiles. That description is the `# /// gedit` header the command's Python script used
//! to carry. The crate keeps it as text (`<name>.header` next to the command), and this
//! module reads it with the same [`parse_header`](super::meta::parse_header) a user script's
//! header goes through. So the form a built-in command shows is written in the same grammar
//! as any other, and nothing about it is read from the disk at run time: gEdit ships no
//! script files at all.

use super::meta::{parse_header, Header};

/// The root of a built-in command's script id: `bundled:tool_list.py`.
///
/// The name is the one the folder of bundled Python scripts had in earlier versions, kept on purpose: the webview keeps
/// the last run, the per-script settings and the favourites by id, and an id that changed
/// would lose all three for every user.
pub const ROOT: &str = "bundled";

/// The built-in command called `name` (`tool_list`), as the `'static` name the runner
/// takes, or `None` when gEdit has no such command.
pub fn command(name: &str) -> Option<&'static str> {
    gedit_nc::commands::command(name).map(|command| command.name)
}

/// The header text of the built-in command `name`, or `None` when there is no such command.
pub fn header_text(name: &str) -> Option<&'static str> {
    gedit_nc::commands::command(name).map(|command| command.header)
}

/// The parsed header of the built-in command `name`. A name gEdit does not have gives the
/// header of an empty file: no meta and no error.
pub fn header(name: &str) -> Header {
    parse_header(header_text(name).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scripts::meta::ParamSpec;
    use gedit_nc::commands::{COMMANDS, NAMES};
    use gedit_nc::json::{Json, Obj};
    use std::path::{Path, PathBuf};

    /// The port stands in for a script by its name, so a command without a header would be
    /// one the menu cannot offer.
    #[test]
    fn every_command_has_a_header_the_header_reader_accepts() {
        assert_eq!(COMMANDS.len(), 11);
        for name in NAMES {
            let header = header(name);
            assert_eq!(header.error, None, "{name}");
            let meta = header
                .meta
                .unwrap_or_else(|| panic!("{name} has no header"));
            assert!(!meta.name.trim().is_empty(), "{name} has no name");
            assert!(meta.warnings.is_empty(), "{name}: {:?}", meta.warnings);
            assert_eq!(command(name), Some(name));
        }
        assert_eq!(command("gedit_nc"), None);
        assert_eq!(command("tool_list.py"), None);
        assert_eq!(header("nothing").meta, None);
    }

    /// The folder of the crate's sources.
    fn crate_sources() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/gedit-nc/src")
    }

    /// Every `.header` file of the crate belongs to a command of the list, and it is the text
    /// that command embeds. A header file that no command names is a form nobody can open.
    #[test]
    fn the_header_files_are_the_headers_of_the_command_list() {
        let mut files: Vec<String> = std::fs::read_dir(crate_sources())
            .expect("the crate's sources")
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                (path.extension()? == "header")
                    .then(|| path.file_stem().unwrap().to_string_lossy().into_owned())
            })
            .collect();
        files.sort();
        assert_eq!(files, NAMES.to_vec());
        for command in &COMMANDS {
            let path = crate_sources().join(format!("{}.header", command.name));
            let text = std::fs::read_to_string(&path).expect("the header file");
            assert_eq!(text, command.header, "{}", command.name);
            assert!(
                crate_sources()
                    .join(format!("{}.rs", command.name))
                    .is_file(),
                "{} has no module next to its header",
                command.name
            );
        }
    }

    /// The header is the block alone, as `parse_header` finds it, in LF.
    #[test]
    fn a_header_is_the_block_alone_in_lf() {
        for command in &COMMANDS {
            let (name, text) = (command.name, command.header);
            assert!(text.starts_with("# /// gedit\n"), "{name}");
            assert!(text.ends_with("\n# ///\n"), "{name}");
            assert_eq!(text.matches("# ///").count(), 2, "{name}");
            assert!(!text.contains('\r'), "{name} has a CR");
        }
    }

    /// The listing shows the built-in commands in the order of the file names they had as
    /// scripts: by file name, case-insensitively.
    #[test]
    fn the_commands_are_in_the_listing_order() {
        let names: Vec<String> = NAMES
            .iter()
            .map(|name| format!("{name}.py").to_lowercase())
            .collect();
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(names, sorted);
    }

    // ----------------------------------------------------------------- the forms

    fn fixtures() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures")
    }

    fn load(path: &Path) -> Json {
        let text =
            std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        Json::parse(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    /// The folder of a command's golden cases under `tests/fixtures/scripts`.
    fn golden_folder(name: &str) -> &str {
        if name == "time_estimate" {
            "statistics"
        } else {
            name
        }
    }

    /// The cases of `name`'s goldens, sorted.
    fn golden_cases(name: &str) -> Vec<PathBuf> {
        let root = fixtures().join("scripts").join(golden_folder(name));
        let mut cases: Vec<PathBuf> = std::fs::read_dir(&root)
            .unwrap_or_else(|e| panic!("{}: {e}", root.display()))
            .filter_map(|entry| Some(entry.ok()?.path()))
            .filter(|path| path.is_dir())
            .collect();
        cases.sort();
        cases
    }

    fn params_of(name: &str) -> Vec<ParamSpec> {
        header(name).meta.expect("a header").params
    }

    /// A form value as the crate reads it: the header's TOML value as JSON.
    fn json_of(value: &serde_json::Value) -> Json {
        Json::parse(&value.to_string()).expect("JSON")
    }

    /// Every parameter a golden case fills in is a field of the command's form. A golden
    /// that sets an id the form does not have tests a run no user can start.
    #[test]
    fn every_parameter_of_a_golden_is_a_field_of_the_form() {
        let mut used = 0;
        for name in NAMES {
            let ids: Vec<String> = params_of(name).into_iter().map(|p| p.id).collect();
            for case in golden_cases(name) {
                let path = case.join("params.json");
                if !path.is_file() {
                    continue;
                }
                for (key, _) in load(&path).as_obj().expect("an object").iter() {
                    assert!(
                        ids.iter().any(|id| id == key),
                        "{}: `{key}` is no field of the form of {name} ({ids:?})",
                        path.display()
                    );
                    used += 1;
                }
            }
        }
        assert!(used >= 300, "{used}");
    }

    /// Every field of a form has an id, a known type and a choice default that is one of
    /// its choices.
    #[test]
    fn every_field_of_a_form_is_well_formed() {
        for name in NAMES {
            let params = params_of(name);
            let mut ids: Vec<&str> = params.iter().map(|p| p.id.as_str()).collect();
            ids.sort();
            ids.dedup();
            assert_eq!(ids.len(), params.len(), "{name}: an id twice");
            for param in &params {
                let at = format!("{name}.{}", param.id);
                assert!(!param.label.trim().is_empty(), "{at} has no label");
                if param.kind == "choice" {
                    let choices = param.choices.as_ref().expect("choices");
                    if let Some(default) = &param.default {
                        assert!(
                            choices.iter().any(|choice| &choice.value == default),
                            "{at}: the default {default} is no choice"
                        );
                    }
                }
            }
        }
    }

    /// The defaults of a form are the defaults of the command. For each golden case, the
    /// run with the case's own parameters and the run with the form's defaults filled in
    /// for every field the case leaves out give the same answer. A form default that the
    /// command does not take as its own default changes the answer of a case that leaves
    /// the field out.
    #[test]
    fn the_defaults_of_a_form_are_the_defaults_of_the_command() {
        let mut compared = 0;
        for name in NAMES {
            let defaults: Vec<(String, Json)> = params_of(name)
                .into_iter()
                .filter_map(|p| Some((p.id, json_of(p.default.as_ref()?))))
                .collect();
            for case in golden_cases(name) {
                let Some((context, lines)) = golden_run(&case) else {
                    continue;
                };
                let own = gedit_nc::commands::run(name, &context, &lines).expect("a command");
                let mut filled = context.as_obj().cloned().expect("an object");
                let mut params = filled
                    .get("params")
                    .and_then(Json::as_obj)
                    .cloned()
                    .unwrap_or_default();
                for (id, value) in &defaults {
                    if params.get(id).is_none() {
                        params.insert(id, value.clone());
                    }
                }
                filled.insert("params", Json::Obj(params));
                let with_defaults =
                    gedit_nc::commands::run(name, &Json::Obj(filled), &lines).expect("a command");
                assert_eq!(
                    (own.code, &own.stdout, &own.stderr),
                    (
                        with_defaults.code,
                        &with_defaults.stdout,
                        &with_defaults.stderr
                    ),
                    "{}: the form's defaults change the answer",
                    case.display()
                );
                compared += 1;
            }
        }
        assert!(compared >= 100, "{compared}");
    }

    /// The context and the input of a plain golden case: a document run with the effective
    /// profile of the case's dialect, and no machine. `None` for a case that needs more (a
    /// machine, a selection, other context members); the crate's golden test runs those.
    fn golden_run(case: &Path) -> Option<(Json, Vec<String>)> {
        let options = case.join("case.json");
        let options = if options.is_file() {
            load(&options)
        } else {
            Json::Obj(Obj::new())
        };
        let profile_id = match options.as_obj() {
            Some(obj) if obj.iter().all(|(key, _)| key == "profile") => {
                options.get("profile").as_str().unwrap_or("fanuc-gcode")
            }
            _ => return None,
        };
        if case.join("preceding.nc").is_file() {
            return None;
        }
        let text = std::fs::read_to_string(case.join("input.nc"))
            .ok()?
            .replace("\r\n", "\n");
        let lines: Vec<String> = text.split('\n').map(str::to_string).collect();
        let resolved = fixtures().join("resolved");
        let effective = load(&resolved.join(format!("effective/{profile_id}/defaults.json")));
        let codes = load(&resolved.join(format!(
            "codes/{}.json",
            effective.get("codes").as_str().expect("codes")
        )));
        let params = case.join("params.json");
        let params = if params.is_file() {
            load(&params)
        } else {
            Json::Obj(Obj::new())
        };
        let mut context = Obj::new();
        context.insert("contract", Json::Int(2));
        let mut document = Obj::new();
        document.insert("name", Json::from("input.nc"));
        document.insert("profile", Json::from(profile_id));
        context.insert("document", Json::Obj(document));
        let mut scope = Obj::new();
        scope.insert("scope", Json::from("document"));
        scope.insert("startLine", Json::Int(1));
        scope.insert("endLine", Json::Int(lines.len() as i64));
        context.insert("input", Json::Obj(scope));
        context.insert("params", params);
        context.insert("profile", effective.get("profile").clone());
        context.insert("codes", Json::Arr(codes.get("codes").items().to_vec()));
        context.insert(
            "machine",
            Json::Obj(
                effective
                    .get("machine")
                    .as_obj()
                    .cloned()
                    .unwrap_or_default(),
            ),
        );
        Some((Json::Obj(context), lines))
    }
}
