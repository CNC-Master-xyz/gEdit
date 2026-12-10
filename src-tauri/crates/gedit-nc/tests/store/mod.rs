//! The reader of `tests/fixtures/recorded` (the twin of `tests/python/recorded_store.py`).
//!
//! A stored value can stand for another one, so that the large profile, code database and
//! machine of a context are written once:
//!
//! - `{"$fixture": path, "$member": key}`: the member `key` of a file under `tests/fixtures`
//!   (`null`: the whole file);
//! - `{"$shared": name}`: the value in `recorded/shared/<name>.json`;
//! - `{"$base": value, "$edit": edit}`: a value made from another one (`keys`, `patch` or
//!   `items`, see `recorded_store.py`);
//! - `{"$input": "lines"}`: the input of the case, split at `\n`;
//! - `{"$join": value}`: an array of strings joined with `\n`;
//! - `{"$file": path}`: the text of a fixture file, UTF-8, CRLF and CR read as LF;
//! - `{"$lines": [path, from, to]}`: the lines `from` to `to - 1` (from 0) of that text,
//!   joined with `\n`;
//! - `{"$chain": [first, edit, ...]}`: each item after the first is the item before it with
//!   `edit` applied.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use gedit_nc::json::{Json, Obj};

pub fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures")
}

pub fn recorded() -> PathBuf {
    fixtures().join("recorded")
}

/// A fixture as text: UTF-8, CRLF and CR read as LF.
pub fn read_text(path: &Path) -> String {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    String::from_utf8(bytes)
        .unwrap_or_else(|e| panic!("{}: {}", path.display(), e))
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

pub fn load(path: &Path) -> Json {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    Json::parse(&text).unwrap_or_else(|e| panic!("{}: {}", path.display(), e))
}

/// The cases of one file of `recorded/` (`{"$format": 1, ..., "cases": [...]}`), and the file.
pub fn cases(path: &Path) -> (Json, Vec<Json>) {
    let file = load(path);
    assert_eq!(file.get("$format").as_int(), Some(1), "{}", path.display());
    let cases = file.get("cases").items().to_vec();
    (file, cases)
}

/// Decodes stored values, with the files it read kept.
#[derive(Default)]
pub struct Store {
    files: RefCell<HashMap<String, Json>>,
    shared: RefCell<HashMap<String, Json>>,
}

fn marker<'j>(obj: &'j Obj, key: &str) -> Option<&'j Json> {
    obj.get(key)
}

impl Store {
    pub fn new() -> Store {
        Store::default()
    }

    /// The plain value `value` stands for; `input` is the case's input lines, for `$input`.
    pub fn decode(&self, value: &Json, input: Option<&[String]>) -> Json {
        match value {
            Json::Arr(items) => Json::Arr(items.iter().map(|v| self.decode(v, input)).collect()),
            Json::Obj(obj) => self.decode_obj(obj, input),
            other => other.clone(),
        }
    }

    fn decode_obj(&self, obj: &Obj, input: Option<&[String]>) -> Json {
        if let Some(path) = marker(obj, "$fixture") {
            let path = path.as_str().expect("$fixture names a file");
            let file = self
                .files
                .borrow_mut()
                .entry(path.to_string())
                .or_insert_with(|| load(&fixtures().join(path)))
                .clone();
            return match obj.get("$member").and_then(Json::as_str) {
                Some(member) => file.get(member).clone(),
                None => file,
            };
        }
        if let Some(name) = marker(obj, "$shared") {
            let name = name.as_str().expect("$shared names a value").to_string();
            if let Some(found) = self.shared.borrow().get(&name) {
                return found.clone();
            }
            let raw = load(&recorded().join("shared").join(format!("{}.json", name)));
            let value = self.decode(&raw, input);
            self.shared.borrow_mut().insert(name, value.clone());
            return value;
        }
        if let Some(base) = marker(obj, "$base") {
            let base = self.decode(base, input);
            return self.apply(&base, obj.get("$edit").expect("$edit"), input);
        }
        if marker(obj, "$input").is_some() {
            let lines = input.expect("$input outside a case");
            return Json::Arr(lines.iter().map(|l| Json::from(l.as_str())).collect());
        }
        if let Some(value) = marker(obj, "$join") {
            let lines = self.decode(value, input);
            let parts: Vec<&str> = lines
                .items()
                .iter()
                .map(|l| l.as_str().expect("$join of strings"))
                .collect();
            return Json::from(parts.join("\n").as_str());
        }
        if let Some(path) = marker(obj, "$file") {
            let path = path.as_str().expect("$file names a file");
            return Json::from(read_text(&fixtures().join(path)).as_str());
        }
        if let Some(range) = marker(obj, "$lines") {
            let (path, start, end) = match range.items() {
                [path, start, end] => (
                    path.as_str().expect("$lines names a file"),
                    start.as_int().expect("a line") as usize,
                    end.as_int().expect("a line") as usize,
                ),
                _ => panic!("$lines is [file, from, to]"),
            };
            let text = read_text(&fixtures().join(path));
            let lines: Vec<&str> = text.split('\n').collect();
            return Json::from(lines[start..end].join("\n").as_str());
        }
        if let Some(items) = marker(obj, "$chain") {
            let mut out: Vec<Json> = Vec::new();
            for (i, item) in items.items().iter().enumerate() {
                let next = if i == 0 {
                    self.decode(item, input)
                } else {
                    self.apply(&out[i - 1], item, input)
                };
                out.push(next);
            }
            return Json::Arr(out);
        }
        let mut out = Obj::new();
        for (key, value) in obj.iter() {
            out.insert(key, self.decode(value, input));
        }
        Json::Obj(out)
    }

    /// `{"$edit": edit}` inside an edit: the base's value with `edit`; anything else decoded.
    fn entry(&self, base: &Json, item: &Json, input: Option<&[String]>) -> Json {
        if let Json::Obj(obj) = item {
            if obj.len() == 1 {
                if let Some(edit) = obj.get("$edit") {
                    return self.apply(base, edit, input);
                }
            }
        }
        self.decode(item, input)
    }

    pub fn apply(&self, base: &Json, edit: &Json, input: Option<&[String]>) -> Json {
        if let Some(patch) = edit.as_obj().and_then(|e| e.get("patch")) {
            let mut out = base.as_obj().cloned().expect("a patch of an object");
            for entry in patch.items() {
                let (key, item) = match entry.items() {
                    [key, item] => (key.as_str().expect("a key"), item),
                    _ => panic!("a patch entry is [key, value]"),
                };
                let value = self.entry(base.get(key), item, input);
                out.insert(key, value);
            }
            return Json::Obj(out);
        }
        if let Some(keys) = edit.as_obj().and_then(|e| e.get("keys")) {
            let mut out = Obj::new();
            for entry in keys.items() {
                match entry {
                    Json::Str(key) => out.insert(key.as_str(), base.get(key).clone()),
                    Json::Arr(pair) => {
                        let key = pair[0].as_str().expect("a key");
                        let value = self.entry(base.get(key), &pair[1], input);
                        out.insert(key, value);
                    }
                    _ => panic!("a keys entry is a key or [key, value]"),
                }
            }
            return Json::Obj(out);
        }
        let segments = edit.get("items").items();
        let from = base.items();
        let mut out = Vec::new();
        for segment in segments {
            let parts = segment.items();
            match parts[0].as_str() {
                Some("=") => {
                    let a = parts[1].as_int().expect("a place") as usize;
                    let b = parts[2].as_int().expect("a place") as usize;
                    out.extend(from[a..b].iter().cloned());
                }
                Some("+") => out.extend(parts[1..].iter().map(|v| self.decode(v, input))),
                Some("~") => {
                    let i = parts[1].as_int().expect("a place") as usize;
                    out.push(self.apply(&from[i], &parts[2], input));
                }
                _ => panic!("an items segment is =, + or ~"),
            }
        }
        Json::Arr(out)
    }
}

/// The first place two texts differ, with some text around it on both sides.
pub fn first_difference(want: &str, got: &str) -> String {
    let want: Vec<char> = want.chars().collect();
    let got: Vec<char> = got.chars().collect();
    let at = want
        .iter()
        .zip(&got)
        .position(|(a, b)| a != b)
        .unwrap_or(want.len().min(got.len()));
    let around = |text: &[char]| -> String {
        let start = at.saturating_sub(60);
        let end = (at + 120).min(text.len());
        text[start.min(end)..end].iter().collect()
    };
    format!(
        "at {}\n    want: {:?}\n    got:  {:?}",
        at,
        around(&want),
        around(&got)
    )
}
