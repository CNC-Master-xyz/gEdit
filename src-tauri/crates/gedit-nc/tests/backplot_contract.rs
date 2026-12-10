//! The backplot's data contract with the app: the JSON the crate writes for four programs and
//! the numbers of its kinds, flags and vector sources, kept as files in
//! `tests/fixtures/backplot` that the TypeScript tests read (`src/lib/core/backplot`).
//!
//! The files are written by this test: `UPDATE_BACKPLOT=1 cargo test --test backplot_contract`
//! (in `src-tauri/crates/gedit-nc`). Without the variable it fails when a file differs from
//! what the crate writes now. Never edit them by hand.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use gedit_nc::backplot;
use gedit_nc::json::{Json, Obj};

const REGENERATE: &str = "UPDATE_BACKPLOT=1 cargo test --test backplot_contract";

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures")
}

fn folder() -> PathBuf {
    fixtures().join("backplot")
}

fn load(path: &Path) -> Json {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    Json::parse(&text).unwrap_or_else(|e| panic!("{}: {}", path.display(), e))
}

fn read_text(path: &Path) -> String {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    String::from_utf8_lossy(&bytes)
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

/// The context of a document from a resolved view, as `tests/backplot.rs` builds it.
fn context_from(effective: &Json, count: usize) -> Json {
    let resolved = fixtures().join("resolved");
    let codes_name = effective.get("codes").as_str().expect("codes");
    let codes = load(&resolved.join(format!("codes/{}.json", codes_name)));
    let mut scope = Obj::new();
    scope.insert("scope", Json::from("document"));
    scope.insert("startLine", Json::Int(1));
    scope.insert("endLine", Json::Int(count as i64));
    let mut context = Obj::new();
    context.insert("contract", Json::Int(2));
    context.insert("input", Json::Obj(scope));
    context.insert("profile", effective.get("profile").clone());
    context.insert("codes", Json::Arr(codes.get("codes").items().to_vec()));
    context.insert("machine", effective.get("machine").clone());
    if !effective.get("channels").is_null() {
        context.insert("channels", effective.get("channels").clone());
    }
    Json::Obj(context)
}

/// Where a program's resolved view comes from.
enum View {
    /// `resolved/effective/<profile>/defaults.json`.
    Profile(&'static str),
    /// The view `resolved/channels/index.json` names for a channel case.
    Channels(&'static str),
}

struct Program {
    /// The file written, in `tests/fixtures/backplot`.
    name: &'static str,
    /// The program, relative to `tests/fixtures`.
    file: &'static str,
    view: View,
}

/// Turning (single passes, a roughing cycle's contour), milling (arcs, a drilling cycle),
/// five-axis (rotary axes turned, written and computed tool vectors) and two channels.
const PROGRAMS: [Program; 4] = [
    Program {
        name: "turning.json",
        file: "nc/fanuc-lathe/l01-turning-a.nc",
        view: View::Profile("fanuc-lathe"),
    },
    Program {
        name: "milling.json",
        file: "nc/sinumerik-mill/s06-milling.txt",
        view: View::Profile("sinumerik-mill"),
    },
    Program {
        name: "five-axis.json",
        file: "backplot/five-axis.nc",
        view: View::Profile("fanuc-gcode"),
    },
    Program {
        name: "channels.json",
        file: "channels/nc/fanuc-lathe/c01-twin-single.nc",
        view: View::Channels("channels/resolve/c01-twin-single.json"),
    },
];

/// The backplot of `program`, as the crate writes it, plus a final newline.
fn backplot_of(program: &Program) -> String {
    let resolved = fixtures().join("resolved");
    let effective = match program.view {
        View::Profile(profile) => load(
            &resolved
                .join("effective")
                .join(profile)
                .join("defaults.json"),
        ),
        View::Channels(case) => {
            let index = load(&resolved.join("channels/index.json"));
            let file = index.get(case).as_str().expect("indexed");
            load(&resolved.join(file))
        }
    };
    let text = read_text(&fixtures().join(program.file));
    let lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    let ctx = context_from(&effective, lines.len());
    let out = backplot::compute(&ctx, &lines).expect("a backplot");
    format!("{}\n", out)
}

/// `(group, name, number)` of every constant of the contract.
const CONSTANTS: [(&str, &str, u8); 11] = [
    ("kind", "KIND_RAPID", backplot::KIND_RAPID),
    ("kind", "KIND_FEED", backplot::KIND_FEED),
    ("kind", "KIND_CW", backplot::KIND_CW),
    ("kind", "KIND_CCW", backplot::KIND_CCW),
    ("flag", "FLAG_CYCLE", backplot::FLAG_CYCLE),
    ("flag", "FLAG_ROTARY", backplot::FLAG_ROTARY),
    ("flag", "FLAG_CONTOUR", backplot::FLAG_CONTOUR),
    ("vecSource", "VEC_NONE", backplot::VEC_NONE),
    ("vecSource", "VEC_PLANE", backplot::VEC_PLANE),
    ("vecSource", "VEC_WRITTEN", backplot::VEC_WRITTEN),
    ("vecSource", "VEC_ANGLES", backplot::VEC_ANGLES),
];

const GROUPS: [&str; 3] = ["kind", "flag", "vecSource"];

/// `contract.json`: per group, each constant's name and number.
fn contract() -> String {
    let mut s = String::from("{\n");
    for (g, group) in GROUPS.iter().enumerate() {
        s.push_str(&format!("  \"{}\": {{\n", group));
        let members: Vec<_> = CONSTANTS.iter().filter(|c| c.0 == *group).collect();
        for (i, (_, name, number)) in members.iter().enumerate() {
            let comma = if i + 1 < members.len() { "," } else { "" };
            s.push_str(&format!("    \"{}\": {}{}\n", name, number, comma));
        }
        s.push_str(if g + 1 < GROUPS.len() {
            "  },\n"
        } else {
            "  }\n"
        });
    }
    s.push_str("}\n");
    s
}

/// Writes `name` under `UPDATE_BACKPLOT`, else says whether it holds `expected`.
fn check_file(name: &str, expected: &str) -> Option<String> {
    let path = folder().join(name);
    if std::env::var_os("UPDATE_BACKPLOT").is_some() {
        std::fs::write(&path, expected).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
        return None;
    }
    match std::fs::read(&path) {
        Ok(bytes) if bytes == expected.as_bytes() => None,
        Ok(_) => Some(format!("{} differs from what the crate writes now", name)),
        Err(e) => Some(format!("{}: {}", name, e)),
    }
}

#[test]
fn the_files_are_what_the_crate_writes() {
    let mut problems: Vec<String> = PROGRAMS
        .iter()
        .filter_map(|program| check_file(program.name, &backplot_of(program)))
        .collect();
    problems.extend(check_file("contract.json", &contract()));
    assert!(
        problems.is_empty(),
        "{}\nRun `{}` in src-tauri/crates/gedit-nc, then read the difference against its criterion.",
        problems.join("\n"),
        REGENERATE
    );

    // Nothing else in the folder: no file left over from a program that was dropped.
    let mut expected: BTreeSet<String> = PROGRAMS.iter().map(|p| p.name.to_string()).collect();
    for other in ["contract.json", "five-axis.nc", "README.md"] {
        expected.insert(other.to_string());
    }
    let found: BTreeSet<String> = std::fs::read_dir(folder())
        .expect("tests/fixtures/backplot")
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(found, expected);
}

#[test]
fn the_contract_lists_every_constant_of_the_module() {
    // Each `pub const KIND_*`, `FLAG_*` and `VEC_*` of `src/backplot.rs` is in `CONSTANTS`.
    let source = include_str!("../src/backplot.rs");
    let declared: BTreeSet<&str> = source
        .lines()
        .filter_map(|line| line.strip_prefix("pub const "))
        .filter_map(|rest| rest.split_once(": u8"))
        .map(|(name, _)| name)
        .filter(|name| {
            ["KIND_", "FLAG_", "VEC_"]
                .iter()
                .any(|p| name.starts_with(p))
        })
        .collect();
    let listed: BTreeSet<&str> = CONSTANTS.iter().map(|c| c.1).collect();
    assert_eq!(declared, listed);
    // Flags are bits.
    for (group, name, number) in CONSTANTS {
        if group == "flag" {
            assert!(number.is_power_of_two(), "{}", name);
        }
    }
}

#[test]
fn every_kind_flag_and_vector_source_occurs() {
    let mut kinds = BTreeSet::new();
    let mut flags = 0u64;
    let mut sources = BTreeSet::new();
    for program in &PROGRAMS {
        let out = Json::parse(backplot_of(program).trim_end()).expect("JSON");
        for kind in out.get("seg").get("kind").items() {
            kinds.insert(kind.as_int().unwrap());
        }
        for flag in out.get("seg").get("flags").items() {
            flags |= flag.as_int().unwrap() as u64;
        }
        for source in out.get("pt").get("vecSource").items() {
            sources.insert(source.as_int().unwrap());
        }
    }
    let of = |group: &str| -> BTreeSet<i64> {
        CONSTANTS
            .iter()
            .filter(|c| c.0 == group)
            .map(|c| c.2 as i64)
            .collect()
    };
    assert_eq!(kinds, of("kind"));
    assert_eq!(sources, of("vecSource"));
    let all_flags: u64 = of("flag").iter().map(|f| *f as u64).sum();
    assert_eq!(flags, all_flags, "the flag bits that occur");
}
