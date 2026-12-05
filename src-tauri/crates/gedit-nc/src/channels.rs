//! The channels of a document, as a script sees them. The Rust twin of `_nc_channels.py`.
//!
//! Channels are never resolved here: the app resolves them in TypeScript and hands the
//! result over as `context["channels"]`. This module only *reads* that member (`layout`,
//! `self`, `list`, `outside`, `marks`; see `_nc_channels.py` for each). The member is absent
//! for a document without channels, and every function answers an empty result then.
//!
//! Lines: for a whole-document run line `i` of the input is document line `i + 1`; for a
//! selection the first line is `input.startLine`.

use crate::json::{Json, Obj};

/// The layouts a context carries a `channels` member for.
const LAYOUTS: [&str; 2] = ["single-file", "multi-file"];

type Range = (i64, i64);

/// `[{"startLine", "endLine"}, …]` as `(start, end)` pairs; a malformed one is dropped.
fn ranges_of(value: &Json) -> Vec<Range> {
    let mut out = Vec::new();
    for item in value.items() {
        if item.as_obj().is_none() {
            continue;
        }
        if let (Some(start), Some(end)) =
            (item.get("startLine").as_int(), item.get("endLine").as_int())
        {
            if start >= 1 && end >= start {
                out.push((start, end));
            }
        }
    }
    out
}

fn member(ctx: &Json) -> Option<&Json> {
    let member = ctx.get("channels");
    member.as_obj()?;
    let layout = member.get("layout").as_str()?;
    if LAYOUTS.contains(&layout) {
        Some(member)
    } else {
        None
    }
}

fn layout_of(member: &Json) -> &str {
    member.get("layout").as_str().unwrap_or("")
}

/// `ctx["channels"]`, or `{"layout": "none", "self": null, "list": [], "outside": [],
/// "marks": []}`. The answer always has all five members, and is a copy.
pub fn channels(ctx: &Json) -> Json {
    let mut out = Obj::new();
    let member = match member(ctx) {
        Some(member) => member,
        None => {
            out.insert("layout", Json::from("none"));
            out.insert("self", Json::Null);
            for key in ["list", "outside", "marks"] {
                out.insert(key, Json::Arr(Vec::new()));
            }
            return Json::Obj(out);
        }
    };
    let dicts = |key: &str| {
        Json::Arr(
            member
                .get(key)
                .items()
                .iter()
                .filter(|item| item.as_obj().is_some())
                .cloned()
                .collect(),
        )
    };
    out.insert("layout", member.get("layout").clone());
    out.insert(
        "self",
        member.get("self").as_str().map_or(Json::Null, Json::from),
    );
    out.insert("list", dicts("list"));
    out.insert("outside", dicts("outside"));
    out.insert("marks", dicts("marks"));
    Json::Obj(out)
}

/// The document line of the first input line: the selection's first line, else 1.
fn base_line(ctx: &Json) -> i64 {
    let scope = ctx.get("input");
    if scope.get("scope").as_str() == Some("selection") {
        if let Some(start) = scope.get("startLine").as_int() {
            if start >= 1 {
                return start;
            }
        }
    }
    1
}

/// The ranges of a `single-file` channel, or `None` for an unknown id or another layout.
fn channel_ranges(member: &Json, channel_id: &str) -> Option<Vec<Range>> {
    if layout_of(member) != "single-file" {
        return None;
    }
    member
        .get("list")
        .items()
        .iter()
        .find(|entry| entry.get("id").as_str() == Some(channel_id))
        .map(|entry| ranges_of(entry.get("ranges")))
}

/// The channel id that holds the 1-based document `line`, or `None`.
///
/// `single-file`: the first channel (declared order) one of whose ranges holds the line.
/// `multi-file`: the whole document is one channel, so every line answers `self`.
pub fn channel_of(ctx: &Json, line: i64) -> Option<String> {
    let member = member(ctx)?;
    if line < 1 {
        return None;
    }
    if layout_of(member) == "multi-file" {
        return member.get("self").as_str().map(str::to_string);
    }
    for entry in member.get("list").items() {
        let id = match entry.get("id").as_str() {
            Some(id) => id,
            None => continue,
        };
        if ranges_of(entry.get("ranges"))
            .iter()
            .any(|(start, end)| *start <= line && line <= *end)
        {
            return Some(id.to_string());
        }
    }
    None
}

/// The document line numbers of `ranges` that fall inside the input (`count` lines starting
/// at document line `base`), in range order.
fn clip(ranges: &[Range], count: usize, base: i64) -> Vec<i64> {
    let (first, last) = (base, base + count as i64 - 1);
    let mut out = Vec::new();
    for (start, end) in ranges {
        let (low, high) = ((*start).max(first), (*end).min(last));
        if low <= high {
            out.extend(low..=high);
        }
    }
    out
}

/// The document line numbers [`channel_lines`] returns, one per line, same order.
/// `count` is the number of input lines.
pub fn channel_line_numbers(ctx: &Json, count: usize, channel_id: &str) -> Vec<i64> {
    let member = match member(ctx) {
        Some(member) if count > 0 => member,
        _ => return Vec::new(),
    };
    let base = base_line(ctx);
    if layout_of(member) == "multi-file" {
        if member.get("self").as_str() != Some(channel_id) {
            return Vec::new();
        }
        return (base..base + count as i64).collect();
    }
    match channel_ranges(member, channel_id) {
        Some(ranges) if !ranges.is_empty() => clip(&ranges, count, base),
        _ => Vec::new(),
    }
}

/// Every range of one channel, concatenated in document order; never a line of `outside`.
pub fn channel_lines<'l>(ctx: &Json, lines: &'l [String], channel_id: &str) -> Vec<&'l str> {
    let member = match member(ctx) {
        Some(member) => member,
        None => return Vec::new(),
    };
    if layout_of(member) == "multi-file" {
        return if member.get("self").as_str() == Some(channel_id) {
            lines.iter().map(String::as_str).collect()
        } else {
            Vec::new()
        };
    }
    let base = base_line(ctx);
    channel_line_numbers(ctx, lines.len(), channel_id)
        .into_iter()
        .map(|number| lines[(number - base) as usize].as_str())
        .collect()
}

/// The document line numbers [`outside_lines`] returns.
pub fn outside_line_numbers(ctx: &Json, count: usize) -> Vec<i64> {
    match member(ctx) {
        Some(member) if layout_of(member) == "single-file" && count > 0 => {
            clip(&ranges_of(member.get("outside")), count, base_line(ctx))
        }
        _ => Vec::new(),
    }
}

/// The lines no channel owns (header, between sections, trailing), in document order.
/// `single-file` only.
pub fn outside_lines<'l>(ctx: &Json, lines: &'l [String]) -> Vec<&'l str> {
    let base = base_line(ctx);
    outside_line_numbers(ctx, lines.len())
        .into_iter()
        .map(|number| lines[(number - base) as usize].as_str())
        .collect()
}

/// `list(value or [])` for a mark's `partners`.
fn partners_of(value: &Json) -> Json {
    Json::Arr(match value {
        Json::Arr(items) => items.clone(),
        Json::Str(text) => text.chars().map(|c| Json::Str(c.to_string())).collect(),
        Json::Obj(obj) => obj.iter().map(|(key, _)| Json::from(key)).collect(),
        _ => Vec::new(),
    })
}

/// The marks of this document, optionally of one channel only, in line order.
///
/// Each is `{"id", "line", "channel", "partners", "blocking"}` (copies). Marks found outside
/// every section have `channel == ""` and are listed only without `channel_id`.
pub fn sync_marks(ctx: &Json, channel_id: Option<&str>) -> Vec<Json> {
    let member = match member(ctx) {
        Some(member) => member,
        None => return Vec::new(),
    };
    let mut found: Vec<(i64, Json)> = Vec::new();
    for mark in member.get("marks").items() {
        let (obj, line) = match (mark.as_obj(), mark.get("line").as_int()) {
            (Some(obj), Some(line)) => (obj, line),
            _ => continue,
        };
        if channel_id.is_some_and(|id| mark.get("channel").as_str() != Some(id)) {
            continue;
        }
        let mut copy = obj.clone();
        copy.insert("partners", partners_of(mark.get("partners")));
        found.push((line, Json::Obj(copy)));
    }
    found.sort_by_key(|(line, _)| *line);
    found.into_iter().map(|(_, mark)| mark).collect()
}
