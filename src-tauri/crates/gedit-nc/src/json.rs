//! JSON as the Python scripts see it: `json.load` in, `json.dump(…, ensure_ascii=False)` out.
//!
//! Two things a general JSON crate does not promise are part of the scripts' contract here:
//! an object keeps the order of its keys (a Python `dict` does, and a report's rows and
//! columns are written in that order), and the text written is byte for byte what Python
//! writes (`", "` and `": "` as separators, an integer stays an integer, a float is written
//! the way `repr` writes it).

use std::fmt::Write as _;

/// One JSON value. `Int` and `Float` are apart because Python keeps them apart
/// (`isinstance(x, int)`), and `1` is written back as `1`, `1.0` as `1.0`.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Obj),
}

/// A JSON object that keeps its keys in the order they were first written.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Obj {
    entries: Vec<(String, Json)>,
}

static NULL: Json = Json::Null;

impl Obj {
    pub fn new() -> Obj {
        Obj {
            entries: Vec::new(),
        }
    }

    pub fn get(&self, key: &str) -> Option<&Json> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// Sets `key`; a key that is there keeps its place, as in a Python `dict`.
    pub fn insert(&mut self, key: impl Into<String>, value: Json) {
        let key = key.into();
        match self.entries.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 = value,
            None => self.entries.push((key, value)),
        }
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &Json)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v))
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl Json {
    /// `value.get(key)` of a dictionary; `Null` for a missing key and for anything that is
    /// not an object (the scripts' `_dict(value).get(key)`).
    pub fn get(&self, key: &str) -> &Json {
        match self {
            Json::Obj(obj) => obj.get(key).unwrap_or(&NULL),
            _ => &NULL,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(text) => Some(text),
            _ => None,
        }
    }

    pub fn as_obj(&self) -> Option<&Obj> {
        match self {
            Json::Obj(obj) => Some(obj),
            _ => None,
        }
    }

    /// The items of a list; nothing for anything else (`value or []` over a list field).
    pub fn items(&self) -> &[Json] {
        match self {
            Json::Arr(items) => items,
            _ => &[],
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Json::Null)
    }

    /// `value is True`.
    pub fn is_true(&self) -> bool {
        matches!(self, Json::Bool(true))
    }

    /// `value is False`.
    pub fn is_false(&self) -> bool {
        matches!(self, Json::Bool(false))
    }

    /// Python's truth value (`bool(value)`): null, `false`, `0`, `0.0`, `""`, `[]` and `{}`
    /// are false, everything else is true.
    pub fn truthy(&self) -> bool {
        match self {
            Json::Null => false,
            Json::Bool(flag) => *flag,
            Json::Int(number) => *number != 0,
            Json::Float(number) => *number != 0.0,
            Json::Str(text) => !text.is_empty(),
            Json::Arr(items) => !items.is_empty(),
            Json::Obj(obj) => !obj.is_empty(),
        }
    }

    /// An integer that is not a boolean (`isinstance(x, int) and not isinstance(x, bool)`).
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Json::Int(value) => Some(*value),
            _ => None,
        }
    }

    /// Parses JSON text.
    pub fn parse(text: &str) -> Result<Json, String> {
        let mut parser = Parser {
            src: text.as_bytes(),
            text,
            at: 0,
        };
        parser.space();
        let value = parser.value(0)?;
        parser.space();
        if parser.at != parser.src.len() {
            return Err(parser.error("Extra data"));
        }
        Ok(value)
    }

    /// The text `json.dumps(value, ensure_ascii=False)` writes.
    pub fn dump(&self) -> String {
        let mut out = String::new();
        self.write(&mut out);
        out
    }

    fn write(&self, out: &mut String) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(true) => out.push_str("true"),
            Json::Bool(false) => out.push_str("false"),
            Json::Int(value) => {
                let _ = write!(out, "{}", value);
            }
            Json::Float(value) => out.push_str(&float_repr(*value)),
            Json::Str(text) => write_string(text, out),
            Json::Arr(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    item.write(out);
                }
                out.push(']');
            }
            Json::Obj(obj) => {
                out.push('{');
                for (i, (key, value)) in obj.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    write_string(key, out);
                    out.push_str(": ");
                    value.write(out);
                }
                out.push('}');
            }
        }
    }
}

impl From<&str> for Json {
    fn from(text: &str) -> Json {
        Json::Str(text.to_string())
    }
}

impl From<String> for Json {
    fn from(text: String) -> Json {
        Json::Str(text)
    }
}

impl From<bool> for Json {
    fn from(value: bool) -> Json {
        Json::Bool(value)
    }
}

impl From<i64> for Json {
    fn from(value: i64) -> Json {
        Json::Int(value)
    }
}

impl From<usize> for Json {
    fn from(value: usize) -> Json {
        Json::Int(value as i64)
    }
}

/// A string as `json.dumps(…, ensure_ascii=False)` writes it.
fn write_string(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// A value as Python's `repr` writes it, for a message that quotes what the user typed
/// (`'abc'`, `1.5`, `True`, `['a', 2]`). A string takes single quotes unless it holds one and
/// no double quote; control characters are escaped, every other character stands as it is.
pub fn py_repr(value: &Json) -> String {
    match value {
        Json::Null => "None".to_string(),
        Json::Bool(true) => "True".to_string(),
        Json::Bool(false) => "False".to_string(),
        Json::Int(number) => number.to_string(),
        Json::Float(number) => float_repr(*number),
        Json::Str(text) => py_repr_str(text),
        Json::Arr(items) => {
            let parts: Vec<String> = items.iter().map(py_repr).collect();
            format!("[{}]", parts.join(", "))
        }
        Json::Obj(obj) => {
            let parts: Vec<String> = obj
                .iter()
                .map(|(key, value)| format!("{}: {}", py_repr_str(key), py_repr(value)))
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
    }
}

fn py_repr_str(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::with_capacity(text.len() + 2);
    out.push(quote);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 0x20 || (0x7f..=0xa0).contains(&(c as u32)) || c == '\u{ad}' => {
                out.push_str(&format!("\\x{:02x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// Where a double lies exactly halfway between the two shortest texts that read back as it
/// (`8388608.0009765625`: `…562` and `…563`), Python's `repr` writes the one whose last
/// digit is even and `{:e}` the upper one. `digits` are the digits `{:e}` wrote.
fn tie_to_even(value: f64, digits: String, exponent: i32) -> String {
    let count = digits.len();
    // Every digit of the value: a double that ends in a 5 one digit further on has nothing
    // but zeros behind it.
    let exact: String = format!("{:.*e}", count + 40, value)
        .chars()
        .take_while(|c| *c != 'e')
        .filter(|c| *c != '.')
        .collect();
    let (lower, rest) = exact.split_at(count);
    let halfway = rest.starts_with('5') && rest[1..].bytes().all(|b| b == b'0');
    let even = lower
        .as_bytes()
        .last()
        .is_some_and(|last| (last - b'0').is_multiple_of(2));
    if !halfway || !even || lower == digits {
        return digits;
    }
    let text = format!("{}e{}", lower, exponent - (count as i32 - 1));
    match text.parse::<f64>() {
        Ok(read) if read == value => lower.to_string(),
        _ => digits,
    }
}

/// A float as Python's `repr` writes it: the shortest digits that read back as the same
/// number, in positional notation from `1e-4` up to (not including) `1e16`.
pub fn float_repr(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        };
    }
    if value == 0.0 {
        return if value.is_sign_negative() {
            "-0.0".to_string()
        } else {
            "0.0".to_string()
        };
    }
    // Rust's `{:e}` writes the same shortest digits: `d.ddde±x`.
    let scientific = format!("{:e}", value.abs());
    let (mantissa, exponent) = scientific
        .split_once('e')
        .expect("`{:e}` writes an exponent");
    let exponent: i32 = exponent.parse().expect("`{:e}` writes a whole exponent");
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let digits = tie_to_even(value.abs(), digits, exponent);
    let sign = if value < 0.0 { "-" } else { "" };
    if (-4..16).contains(&exponent) {
        let count = digits.len() as i32;
        let body = if exponent < 0 {
            format!("0.{}{}", "0".repeat((-exponent - 1) as usize), digits)
        } else if count <= exponent + 1 {
            format!(
                "{}{}.0",
                digits,
                "0".repeat((exponent + 1 - count) as usize)
            )
        } else {
            format!(
                "{}.{}",
                &digits[..(exponent + 1) as usize],
                &digits[(exponent + 1) as usize..]
            )
        };
        return format!("{}{}", sign, body);
    }
    let mantissa = if digits.len() == 1 {
        digits.clone()
    } else {
        format!("{}.{}", &digits[..1], &digits[1..])
    };
    format!(
        "{}{}e{}{:02}",
        sign,
        mantissa,
        if exponent < 0 { "-" } else { "+" },
        exponent.abs()
    )
}

/// How deep arrays and objects may nest: a guard for the parser's own stack.
const MAX_DEPTH: usize = 500;

struct Parser<'a> {
    src: &'a [u8],
    text: &'a str,
    at: usize,
}

impl<'a> Parser<'a> {
    fn error(&self, message: &str) -> String {
        format!(
            "{}: char {}",
            message,
            self.text[..self.at.min(self.text.len())].chars().count()
        )
    }

    fn space(&mut self) {
        while let Some(b) = self.src.get(self.at) {
            if matches!(b, b' ' | b'\t' | b'\n' | b'\r') {
                self.at += 1;
            } else {
                break;
            }
        }
    }

    fn literal(&mut self, word: &str, value: Json) -> Result<Json, String> {
        if self.src[self.at..].starts_with(word.as_bytes()) {
            self.at += word.len();
            Ok(value)
        } else {
            Err(self.error("Expecting value"))
        }
    }

    fn value(&mut self, depth: usize) -> Result<Json, String> {
        if depth > MAX_DEPTH {
            return Err(self.error("Nested too deeply"));
        }
        match self.src.get(self.at) {
            None => Err(self.error("Expecting value")),
            Some(b'{') => {
                self.at += 1;
                let mut obj = Obj::new();
                self.space();
                if self.src.get(self.at) == Some(&b'}') {
                    self.at += 1;
                    return Ok(Json::Obj(obj));
                }
                loop {
                    self.space();
                    if self.src.get(self.at) != Some(&b'"') {
                        return Err(self.error("Expecting property name enclosed in double quotes"));
                    }
                    let key = self.string()?;
                    self.space();
                    if self.src.get(self.at) != Some(&b':') {
                        return Err(self.error("Expecting ':' delimiter"));
                    }
                    self.at += 1;
                    self.space();
                    let value = self.value(depth + 1)?;
                    obj.insert(key, value);
                    self.space();
                    match self.src.get(self.at) {
                        Some(b',') => self.at += 1,
                        Some(b'}') => {
                            self.at += 1;
                            return Ok(Json::Obj(obj));
                        }
                        _ => return Err(self.error("Expecting ',' delimiter")),
                    }
                }
            }
            Some(b'[') => {
                self.at += 1;
                let mut items = Vec::new();
                self.space();
                if self.src.get(self.at) == Some(&b']') {
                    self.at += 1;
                    return Ok(Json::Arr(items));
                }
                loop {
                    self.space();
                    items.push(self.value(depth + 1)?);
                    self.space();
                    match self.src.get(self.at) {
                        Some(b',') => self.at += 1,
                        Some(b']') => {
                            self.at += 1;
                            return Ok(Json::Arr(items));
                        }
                        _ => return Err(self.error("Expecting ',' delimiter")),
                    }
                }
            }
            Some(b'"') => Ok(Json::Str(self.string()?)),
            Some(b't') => self.literal("true", Json::Bool(true)),
            Some(b'f') => self.literal("false", Json::Bool(false)),
            Some(b'n') => self.literal("null", Json::Null),
            Some(b'N') => self.literal("NaN", Json::Float(f64::NAN)),
            Some(b'I') => self.literal("Infinity", Json::Float(f64::INFINITY)),
            Some(b'-') if self.src[self.at..].starts_with(b"-Infinity") => {
                self.literal("-Infinity", Json::Float(f64::NEG_INFINITY))
            }
            Some(b'-') | Some(b'0'..=b'9') => self.number(),
            Some(_) => Err(self.error("Expecting value")),
        }
    }

    fn number(&mut self) -> Result<Json, String> {
        let from = self.at;
        if self.src.get(self.at) == Some(&b'-') {
            self.at += 1;
        }
        let digits = |p: &mut Parser| -> usize {
            let start = p.at;
            while p.src.get(p.at).is_some_and(|b| b.is_ascii_digit()) {
                p.at += 1;
            }
            p.at - start
        };
        let int_from = self.at;
        let count = digits(self);
        if count == 0 || (count > 1 && self.src[int_from] == b'0') {
            // Python reads `01` as `0` and then finds extra data; either way it is an error.
            self.at = from;
            return Err(self.error("Expecting value"));
        }
        let mut float = false;
        if self.src.get(self.at) == Some(&b'.')
            && self
                .src
                .get(self.at + 1)
                .is_some_and(|b| b.is_ascii_digit())
        {
            float = true;
            self.at += 1;
            digits(self);
        }
        if matches!(self.src.get(self.at), Some(b'e') | Some(b'E')) {
            let rewind = self.at;
            self.at += 1;
            if matches!(self.src.get(self.at), Some(b'+') | Some(b'-')) {
                self.at += 1;
            }
            if digits(self) == 0 {
                self.at = rewind;
            } else {
                float = true;
            }
        }
        let text = &self.text[from..self.at];
        if !float {
            if let Ok(value) = text.parse::<i64>() {
                return Ok(Json::Int(value));
            }
        }
        text.parse::<f64>()
            .map(Json::Float)
            .map_err(|_| self.error("Expecting value"))
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let digits = self
            .src
            .get(self.at..self.at + 4)
            .ok_or_else(|| self.error("Invalid \\uXXXX escape"))?;
        let text = std::str::from_utf8(digits).map_err(|_| self.error("Invalid \\uXXXX escape"))?;
        let value =
            u32::from_str_radix(text, 16).map_err(|_| self.error("Invalid \\uXXXX escape"))?;
        self.at += 4;
        Ok(value)
    }

    fn string(&mut self) -> Result<String, String> {
        self.at += 1; // the opening quote
        let mut out = String::new();
        loop {
            let from = self.at;
            while let Some(b) = self.src.get(self.at) {
                if *b == b'"' || *b == b'\\' || *b < 0x20 {
                    break;
                }
                self.at += 1;
            }
            out.push_str(&self.text[from..self.at]);
            match self.src.get(self.at) {
                None => return Err(self.error("Unterminated string starting at")),
                Some(b'"') => {
                    self.at += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    self.at += 1;
                    let escape = *self
                        .src
                        .get(self.at)
                        .ok_or_else(|| self.error("Unterminated string starting at"))?;
                    self.at += 1;
                    match escape {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\x08'),
                        b'f' => out.push('\x0c'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let mut code = self.hex4()?;
                            if (0xD800..0xDC00).contains(&code)
                                && self.src[self.at..].starts_with(b"\\u")
                            {
                                let rewind = self.at;
                                self.at += 2;
                                let low = self.hex4()?;
                                if (0xDC00..0xE000).contains(&low) {
                                    code = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                                } else {
                                    self.at = rewind;
                                }
                            }
                            // A lone surrogate is not a character a Rust string can hold.
                            out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                        }
                        _ => {
                            self.at -= 1;
                            return Err(self.error("Invalid \\escape"));
                        }
                    }
                }
                Some(_) => return Err(self.error("Invalid control character at")),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes_what_python_writes() {
        let text = "{\"title\": \"Tool list\", \"rows\": [{\"tool\": 1, \"d\": 12.5, \"ok\": true, \"none\": null}], \"t\": \"a\\\"b\\\\c\\n\\u0001é\"}";
        let value = Json::parse(text).unwrap();
        assert_eq!(value.dump(), text);
        assert_eq!(value.get("rows").items()[0].get("tool"), &Json::Int(1));
    }

    #[test]
    fn an_object_keeps_its_order_and_a_repeated_key_its_place() {
        let value = Json::parse("{\"b\":1,\"a\":2,\"b\":3}").unwrap();
        assert_eq!(value.dump(), "{\"b\": 3, \"a\": 2}");
    }

    #[test]
    fn floats_are_written_like_repr() {
        for (value, text) in [
            (1.0, "1.0"),
            (0.1, "0.1"),
            (-2.5, "-2.5"),
            (1e16, "1e+16"),
            (1.5e-5, "1.5e-05"),
            (0.0001, "0.0001"),
            (123456789.125, "123456789.125"),
            (1e15, "1000000000000000.0"),
            (1.2345e22, "1.2345e+22"),
        ] {
            assert_eq!(float_repr(value), text);
        }
        assert_eq!(Json::parse("1.0").unwrap().dump(), "1.0");
        assert_eq!(Json::parse("10").unwrap().dump(), "10");
    }

    #[test]
    fn what_is_not_json() {
        for text in ["", "{", "[1,]", "{\"a\" 1}", "01", "\"a", "1 2", "tru"] {
            assert!(Json::parse(text).is_err(), "{}", text);
        }
    }
}
