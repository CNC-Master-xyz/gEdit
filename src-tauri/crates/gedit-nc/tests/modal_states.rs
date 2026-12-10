//! The crate's modal states for the programs of the TS modal parity check, kept as files in
//! `tests/fixtures/modal-states` that `tests/unit/modalStates.slow.test.ts` reads, so the
//! TypeScript interpreter (`core/nc/modal.ts`) is held to the crate's states without a Rust
//! build in the JavaScript tests:
//!
//! - `goldens.json`: for the program of every modal golden (`tests/fixtures/modal/**`), with
//!   the effective profile `resolved/effective/index.json` names for it, the state after
//!   every line in the goldens' notation (`render` below, `render` of `test_modal.py`). The
//!   first state of a golden is whole; each later one holds only the keys whose value
//!   differs from the state before it.
//! - `owner-public.json`: for every owner-public program (`tests/fixtures/nc/owner-public`),
//!   with the effective profile `owner-public-profiles.json` names for it (that file is
//!   written by the TypeScript test: the profile detection picks is TypeScript's), one digest
//!   per `CHUNK` lines: the first 16 hex digits of the MD5 of the lines' states as canonical
//!   JSON (`canonical`), joined with `\n`.
//!
//! Both are written by this test: `UPDATE_MODAL_STATES=1 cargo test --test modal_states` (in
//! `src-tauri/crates/gedit-nc`). Without the variable it fails when a file differs from what
//! the crate writes now. Never edit them by hand.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use gedit_nc::json::{Json, Obj};
use gedit_nc::lex;
use gedit_nc::modal::ModalInterpreter;

const REGENERATE: &str = "UPDATE_MODAL_STATES=1 cargo test --test modal_states";

/// The lines of an owner-public program one digest stands for.
const CHUNK: usize = 100;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures")
}

fn folder() -> PathBuf {
    fixtures().join("modal-states")
}

fn load(path: &Path) -> Json {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    Json::parse(&text).unwrap_or_else(|e| panic!("{}: {}", path.display(), e))
}

/// A fixture split the way a script's stdin is: UTF-8, CRLF and CR read as LF.
fn read_lines(path: &Path) -> Vec<String> {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .split('\n')
        .map(str::to_string)
        .collect()
}

/// One value in the goldens' notation: `G95`, `=G95`, `=G95@machine`.
fn marked(value: &Json, record: &Json) -> Json {
    let value = match value.as_str() {
        Some(value) if record.as_obj().is_some() => value,
        _ => return Json::Null,
    };
    if !record.get("assumed").is_true() {
        return Json::from(value);
    }
    match record.get("from").as_str() {
        Some(source) if !source.is_empty() && source != "profile" => {
            Json::from(format!("={}@{}", value, source))
        }
        _ => Json::from(format!("={}", value)),
    }
}

/// The state as a golden writes it down (`render` of `test_modal.py`, `goldenView` of
/// `tests/unit/helpers/modalParity.ts`).
fn render(state: &Json) -> Json {
    let code_of = |key: &str| state.get(key).get("code").clone();
    let mut groups = Obj::new();
    for (name, value) in state.get("groups").as_obj().expect("groups").iter() {
        groups.insert(name, marked(value.get("code"), value));
    }
    let mut out = Obj::new();
    out.insert("groups", Json::Obj(groups));
    for key in ["feedUnit", "speedUnit", "distance", "plane"] {
        out.insert(key, state.get(key).clone());
    }
    out.insert(
        "units",
        marked(state.get("units").get("value"), state.get("units")),
    );
    out.insert(
        "diameter",
        marked(state.get("diameter").get("mode"), state.get("diameter")),
    );
    out.insert("tool", state.get("tool").get("station").clone());
    for key in ["activeCycle", "definedCycle", "modalCall", "frame", "tcp"] {
        out.insert(key, code_of(key));
    }
    for key in ["pitchFeedAmbiguous", "block", "feed", "speed", "speedLimit"] {
        out.insert(key, state.get(key).clone());
    }
    Json::Obj(out)
}

/// The rendered state after each line (`modal_dump.walk`).
fn walk(profile: &Json, codes: &[Json], lines: &[String]) -> Vec<Json> {
    let cp = lex::compile_profile(profile).expect("the profile compiles");
    let mut interp = ModalInterpreter::new(Some(&cp), codes);
    let mut state = None;
    let mut out = Vec::with_capacity(lines.len());
    for (at, line) in lines.iter().enumerate() {
        let (tokens, next) = lex::tokenize_line(line, &cp, state);
        state = Some(next);
        interp.update(&tokens, at as i64 + 1, &lex::mask_comments(line, &cp), None);
        out.push(render(&interp.state()));
    }
    out
}

/// The profile and the code entries of a resolved effective file.
fn effective(leaf: &str) -> (Json, Json, String) {
    let resolved = fixtures().join("resolved");
    let entry = load(&resolved.join(leaf));
    let dialect = entry
        .get("codes")
        .as_str()
        .expect("the code database")
        .to_string();
    let codes = load(&resolved.join(format!("codes/{}.json", dialect)));
    (
        entry.get("profile").clone(),
        codes.get("codes").clone(),
        dialect,
    )
}

/// A JSON string as `JSON.stringify` writes it, then every character from U+007F on as
/// `\uXXXX` (`canonicalJson` of `modalParity.ts`).
fn canonical_string(text: &str, out: &mut String) {
    out.push('"');
    for unit in text.encode_utf16() {
        match unit {
            0x22 => out.push_str("\\\""),
            0x5c => out.push_str("\\\\"),
            0x08 => out.push_str("\\b"),
            0x0c => out.push_str("\\f"),
            0x0a => out.push_str("\\n"),
            0x0d => out.push_str("\\r"),
            0x09 => out.push_str("\\t"),
            0x20..=0x7e => out.push(unit as u8 as char),
            _ => {
                let _ = write!(out, "\\u{:04x}", unit);
            }
        }
    }
    out.push('"');
}

/// A rendered state as canonical JSON: keys sorted by UTF-16 code unit, no blanks.
fn canonical(value: &Json, out: &mut String) {
    match value {
        Json::Null | Json::Bool(_) | Json::Int(_) => out.push_str(&value.dump()),
        Json::Float(number) => panic!("a state with a float ({}): no canonical form", number),
        Json::Str(text) => canonical_string(text, out),
        Json::Arr(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                canonical(item, out);
            }
            out.push(']');
        }
        Json::Obj(obj) => {
            let mut keys: Vec<(&str, &Json)> = obj.iter().collect();
            keys.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
            out.push('{');
            for (i, (key, item)) in keys.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                canonical_string(key, out);
                out.push(':');
                canonical(item, out);
            }
            out.push('}');
        }
    }
}

/// MD5 (RFC 1321) of `data`.
fn md5(data: &[u8]) -> [u8; 16] {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    let k: Vec<u32> = (0..64)
        .map(|i| ((i as f64 + 1.0).sin().abs() * 4_294_967_296.0) as u32)
        .collect();
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&((data.len() as u64).wrapping_mul(8)).to_le_bytes());
    let (mut a0, mut b0, mut c0, mut d0) = (
        0x6745_2301u32,
        0xefcd_ab89u32,
        0x98ba_dcfeu32,
        0x1032_5476u32,
    );
    for block in message.chunks(64) {
        let m: Vec<u32> = block
            .chunks(4)
            .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
            .collect();
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let f = f.wrapping_add(a).wrapping_add(k[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f.rotate_left(S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    let mut out = [0u8; 16];
    for (i, word) in [a0, b0, c0, d0].iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_le_bytes());
    }
    out
}

/// The first 16 hex digits of the MD5 of the states as canonical JSON, joined with `\n`.
fn digest(states: &[Json]) -> String {
    let mut text = String::new();
    for (i, state) in states.iter().enumerate() {
        if i > 0 {
            text.push('\n');
        }
        canonical(state, &mut text);
    }
    md5(text.as_bytes())[..8]
        .iter()
        .fold(String::new(), |mut out, byte| {
            let _ = write!(out, "{:02x}", byte);
            out
        })
}

/// Every modal golden as `(name relative to tests/fixtures, path)`, sorted.
fn golden_files() -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    for folder in std::fs::read_dir(fixtures().join("modal")).expect("tests/fixtures/modal") {
        let folder = folder.expect("an entry").path();
        if !folder.is_dir() {
            continue;
        }
        for file in std::fs::read_dir(&folder).expect("a profile folder") {
            let path = file.expect("an entry").path();
            if path.extension().is_some_and(|ext| ext == "json") {
                let name = format!(
                    "modal/{}/{}",
                    folder.file_name().unwrap().to_string_lossy(),
                    path.file_name().unwrap().to_string_lossy()
                );
                out.push((name, path));
            }
        }
    }
    out.sort();
    out
}

/// `goldens.json`, one state per line.
fn goldens_text() -> String {
    let index = load(&fixtures().join("resolved/effective/index.json"));
    let files = golden_files();
    assert!(files.len() >= 30, "{} modal goldens", files.len());
    let mut out = String::from("{\"$format\":1,\"goldens\":{\n");
    for (at, (name, path)) in files.iter().enumerate() {
        let leaf = index
            .get(name)
            .as_str()
            .unwrap_or_else(|| panic!("no effective profile for golden {}", name));
        let (profile, codes, dialect) = effective(leaf);
        let golden = load(path);
        let program = path
            .parent()
            .unwrap()
            .join(golden.get("input").as_str().expect("input"));
        let lines = read_lines(&program);
        let states = walk(&profile, codes.items(), &lines);
        let mut head = Obj::new();
        head.insert("effective", Json::from(leaf));
        head.insert("codes", Json::from(dialect.as_str()));
        head.insert("lines", Json::Int(lines.len() as i64));
        let head = Json::Obj(head).dump();
        let _ = writeln!(
            out,
            "{}:{}, \"states\": [",
            Json::from(name.as_str()).dump(),
            &head[..head.len() - 1]
        );
        for (i, state) in states.iter().enumerate() {
            let written = if i == 0 {
                state.clone()
            } else {
                let before = &states[i - 1];
                let mut delta = Obj::new();
                for (key, value) in state.as_obj().expect("a state").iter() {
                    if before.get(key) != value {
                        delta.insert(key, value.clone());
                    }
                }
                Json::Obj(delta)
            };
            out.push_str(&written.dump());
            out.push_str(if i + 1 < states.len() { ",\n" } else { "\n" });
        }
        out.push_str(if at + 1 < files.len() {
            "]},\n"
        } else {
            "]}\n"
        });
    }
    out.push_str("}}\n");
    out
}

/// `owner-public.json`: per program its profile and one digest per `CHUNK` lines.
fn owner_public_text() -> String {
    let index = load(&folder().join("owner-public-profiles.json"));
    let programs = index.get("programs").as_obj().expect("programs").clone();
    assert_eq!(
        programs.len(),
        20,
        "owner-public-profiles.json names twenty programs"
    );
    let mut out = format!("{{\"$format\":1,\"chunk\":{},\"programs\":{{\n", CHUNK);
    for (at, (name, entry)) in programs.iter().enumerate() {
        let leaf = entry.get("effective").as_str().expect("effective");
        let (profile, codes, dialect) = effective(leaf);
        assert_eq!(
            entry.get("codes").as_str(),
            Some(dialect.as_str()),
            "{}",
            name
        );
        let lines = read_lines(&fixtures().join(name));
        let states = walk(&profile, codes.items(), &lines);
        let digests: Vec<Json> = states
            .chunks(CHUNK)
            .map(|c| Json::from(digest(c)))
            .collect();
        let mut obj = Obj::new();
        obj.insert("effective", Json::from(leaf));
        obj.insert("codes", Json::from(dialect.as_str()));
        obj.insert("lines", Json::Int(lines.len() as i64));
        obj.insert("digests", Json::Arr(digests));
        let _ = write!(out, "{}:{}", Json::from(name).dump(), Json::Obj(obj).dump());
        out.push_str(if at + 1 < programs.len() { ",\n" } else { "\n" });
    }
    out.push_str("}}\n");
    out
}

fn check_or_write(file: &str, text: &str) {
    let path = folder().join(file);
    if std::env::var_os("UPDATE_MODAL_STATES").is_some() {
        std::fs::create_dir_all(folder()).expect("the folder");
        std::fs::write(&path, text).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
        return;
    }
    let stored = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {}; run {}", path.display(), e, REGENERATE));
    assert!(
        stored == text,
        "{} differs from what the crate writes now; run {}",
        path.display(),
        REGENERATE
    );
}

#[test]
fn the_digest_is_the_md5_of_the_canonical_text() {
    assert_eq!(
        md5(b"")
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect::<String>(),
        "d41d8cd98f00b204e9800998ecf8427e"
    );
    assert_eq!(
        md5(b"The quick brown fox jumps over the lazy dog")
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect::<String>(),
        "9e107d9d372bb6826bd81d3542a419d6"
    );
    // The example of `modalParity.slow.test.ts` ("the digest of a state").
    let value =
        Json::parse(r#"{"b":1,"a":[true,null],"c":{"z":"x","y":"Ä\u007f\n\""}}"#).expect("JSON");
    let mut text = String::new();
    canonical(&value, &mut text);
    assert_eq!(
        text,
        r#"{"a":[true,null],"b":1,"c":{"y":"\u00c4\u007f\n\"","z":"x"}}"#
    );
}

#[test]
fn the_golden_states_are_current() {
    check_or_write("goldens.json", &goldens_text());
}

#[test]
fn the_owner_public_digests_are_current() {
    check_or_write("owner-public.json", &owner_public_text());
}
