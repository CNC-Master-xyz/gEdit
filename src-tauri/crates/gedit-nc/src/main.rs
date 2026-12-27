//! `gedit-nc`: the command-line face of the crate.
//!
//! `gedit-nc run <command>` runs a built-in command the way the app runs it. The dump
//! commands show the inner parts of the crate as JSON lines. Three users read them:
//! `tests/recorded_inner.rs` (the recorded answers in `tests/fixtures/recorded/inner`), the
//! case generator `tests/gen/random_cases.py` (`run`), and the `gedit_nc` library of the
//! macOS harness (`tests/runtime/python/gedit_nc.py`: `lex-dump`, `misc-dump`, `modal-dump`).
//!
//! `gedit-nc lex-dump <profile.json>` reads lines from stdin (UTF-8, split at `\n`) and
//! writes one JSON object per line: the tokens, the masked line, the block number and the
//! continuation state.
//!
//! `gedit-nc misc-dump` reads one JSON request per line (`["scale", "12.5", "90"]`,
//! `["search", pattern, ignoreCase, text, pos]`, …) and writes one JSON answer per line:
//! numbers, codes and the regular expressions.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::process::ExitCode;

use gedit_nc::channels;
use gedit_nc::cycles;
use gedit_nc::decimal::{Context, Decimal, Rounding};
use gedit_nc::geom;
use gedit_nc::json::{Json, Obj};
use gedit_nc::lex;
use gedit_nc::machine;
use gedit_nc::modal::{self, FeedModeTracker, ModalInterpreter, RotaryState};
use gedit_nc::path;
use gedit_nc::re::{Flags, Regex};

fn optional(text: &Option<String>) -> Json {
    match text {
        Some(text) => Json::from(text.as_str()),
        None => Json::Null,
    }
}

fn token_json(token: &lex::Token) -> Json {
    let mut obj = Obj::new();
    obj.insert("kind", Json::from(token.kind.as_str()));
    obj.insert("start", Json::from(token.start));
    obj.insert("end", Json::from(token.end));
    obj.insert("text", Json::from(token.text.as_str()));
    obj.insert("address", optional(&token.address));
    obj.insert("valueText", optional(&token.value_text));
    obj.insert(
        "value",
        match &token.value {
            Some(value) => Json::Arr(vec![
                Json::from(value.raw.as_str()),
                Json::from(value.sign.as_str()),
                Json::from(value.int_part.as_str()),
                optional(&value.frac_part),
                Json::Bool(value.has_point),
            ]),
            None => Json::Null,
        },
    );
    obj.insert("incremental", Json::Bool(token.incremental));
    obj.insert("index", optional(&token.index));
    // D7.7: only a block number that is a marked jump target carries it.
    if token.mark.is_some() {
        obj.insert("mark", optional(&token.mark));
    }
    Json::Obj(obj)
}

fn lex_dump(profile_path: &str) -> Result<(), String> {
    let source =
        std::fs::read_to_string(profile_path).map_err(|e| format!("{}: {}", profile_path, e))?;
    let profile = Json::parse(&source).map_err(|e| format!("{}: {}", profile_path, e))?;
    let cp = lex::compile_profile(&profile)?;

    let mut input = Vec::new();
    std::io::stdin()
        .read_to_end(&mut input)
        .map_err(|e| e.to_string())?;
    let input = String::from_utf8(input).map_err(|e| e.to_string())?;

    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    let mut state: Option<lex::LineState> = None;
    for line in input.split('\n') {
        let in_comment = state.is_some_and(|state| state.comment);
        let (tokens, next) = lex::tokenize_line(line, &cp, state);
        let mut obj = Obj::new();
        obj.insert("tokens", Json::Arr(tokens.iter().map(token_json).collect()));
        obj.insert("continuation", Json::Bool(next.continuation));
        // D7.7: spelled out only where a comment over several lines goes on.
        if next.comment {
            obj.insert("comment", Json::Bool(true));
        }
        obj.insert(
            "mask",
            Json::from(lex::mask_comments_in(line, &cp, in_comment)),
        );
        obj.insert(
            "block",
            match lex::block_number_of(line, &cp) {
                Some(block) => {
                    let mut found = vec![
                        Json::from(block.text),
                        Json::from(block.start),
                        Json::from(block.end),
                    ];
                    found.extend(block.mark.map(Json::from));
                    Json::Arr(found)
                }
                None => Json::Null,
            },
        );
        obj.insert("continues", Json::Bool(lex::continues_block(line, &cp)));
        writeln!(out, "{}", Json::Obj(obj).dump()).map_err(|e| e.to_string())?;
        state = Some(next);
    }
    out.flush().map_err(|e| e.to_string())
}

/// One request of `misc-dump`: `[op, args…]` in, one JSON value out. An error is `"error"`
/// whatever its wording, because the recorded answers word it the Python way.
fn misc(request: &Json, state: &mut State) -> Json {
    let args = request.items();
    if args.first().and_then(Json::as_str) == Some("def") {
        let name = args.get(1).and_then(Json::as_str).unwrap_or("").to_string();
        state
            .defs
            .insert(name, args.get(2).cloned().unwrap_or(Json::Null));
        return Json::Null;
    }
    let State {
        patterns,
        defs,
        compiled,
    } = state;
    let null = Json::Null;
    // An argument, or the value an earlier `["def", name, value]` gave the name `{"$": name}`.
    let arg = |i: usize| -> &Json {
        let value = args.get(i).unwrap_or(&null);
        match value.get("$").as_str() {
            Some(name) => defs.get(name).unwrap_or(&null),
            None => value,
        }
    };
    let text = |i: usize| args.get(i).and_then(Json::as_str).unwrap_or("");
    let literal = |value: Option<lex::NumericLiteral>| match value {
        Some(value) => Json::Arr(vec![
            Json::from(value.raw),
            Json::from(value.sign),
            Json::from(value.int_part),
            optional(&value.frac_part),
            Json::Bool(value.has_point),
        ]),
        None => Json::Null,
    };
    let error = || Json::from("error");
    match text(0) {
        "parse" => literal(lex::parse_number(text(1))),
        "scale" => lex::scale_decimal(text(1), text(2)).map_or_else(|_| error(), Json::from),
        "code" => Json::from(lex::normalize_code(text(1))),
        "format" => {
            let original = match args.get(2).and_then(Json::as_str) {
                Some(raw) => match lex::lenient_number(raw) {
                    Some(original) => Some(original),
                    None => return error(),
                },
                None => None,
            };
            let significant = args.get(4).is_some_and(Json::is_true);
            lex::format_number(
                text(1),
                original.as_ref(),
                args.get(3).unwrap_or(&Json::Null),
                significant,
            )
            .map_or_else(|_| error(), Json::from)
        }
        "channels" => {
            let ctx = args.get(1).unwrap_or(&Json::Null);
            let lines: Vec<String> = args
                .get(2)
                .map_or(&[][..], Json::items)
                .iter()
                .filter_map(|l| l.as_str().map(str::to_string))
                .collect();
            let id = args.get(3).and_then(Json::as_str);
            let line = args.get(4).and_then(Json::as_int).unwrap_or(0);
            let numbers = |list: Vec<i64>| Json::Arr(list.into_iter().map(Json::Int).collect());
            let texts = |list: Vec<&str>| Json::Arr(list.into_iter().map(Json::from).collect());
            let mut out = Obj::new();
            out.insert("channels", channels::channels(ctx));
            out.insert(
                "of",
                channels::channel_of(ctx, line).map_or(Json::Null, Json::from),
            );
            out.insert(
                "numbers",
                numbers(channels::channel_line_numbers(
                    ctx,
                    lines.len(),
                    id.unwrap_or(""),
                )),
            );
            out.insert(
                "lines",
                texts(channels::channel_lines(ctx, &lines, id.unwrap_or(""))),
            );
            out.insert(
                "outsideNumbers",
                numbers(channels::outside_line_numbers(ctx, lines.len())),
            );
            out.insert("outside", texts(channels::outside_lines(ctx, &lines)));
            out.insert("marks", Json::Arr(channels::sync_marks(ctx, id)));
            Json::Obj(out)
        }
        "dec" => decimal_op(args),
        "path" => path_op(args),
        "label" => Json::from(gedit_nc::script::tool_label(
            text(1),
            arg(2).is_true(),
            arg(3).is_true(),
        )),
        "preceding" => texts(gedit_nc::script::preceding_lines(arg(1))),
        "report" => Json::from(gedit_nc::script::result_text(&gedit_nc::script::report(
            text(1),
            arg(2).items(),
            arg(3).items(),
            arg(4).as_str(),
            match arg(5) {
                Json::Arr(findings) => Some(findings),
                _ => None,
            },
        ))),
        "envelope" => Json::from(gedit_nc::script::result_text(&gedit_nc::script::envelope(
            text(1),
            arg(2).as_str(),
            match arg(3) {
                Json::Arr(findings) => Some(findings),
                _ => None,
            },
        ))),
        "unreadable" => {
            // `["unreadable", {"$": profile}, line]`: every word of the line that has one.
            let name = args
                .get(1)
                .map_or("", |a| a.get("$").as_str().unwrap_or(""));
            if !compiled.contains_key(name) {
                match lex::compile_profile(arg(1)) {
                    Ok(cp) => compiled.insert(name.to_string(), cp),
                    Err(_) => return error(),
                };
            }
            let cp = &compiled[name];
            let (tokens, _) = lex::tokenize_line(text(2), cp, None);
            Json::Arr(
                tokens
                    .iter()
                    .filter_map(|token| gedit_nc::script::unreadable_value(token, &tokens))
                    .map(|(written, why)| texts([written, why]))
                    .collect(),
            )
        }
        "value" | "writeback" | "readings" | "resolve" => {
            let op = text(0);
            let raw = if op == "writeback" { text(2) } else { text(1) };
            let shift = usize::from(op == "writeback");
            let literal = match lex::lenient_number(raw) {
                Some(literal) => literal,
                None => return error(),
            };
            let class = arg(2 + shift).as_str();
            let readings = |list: Vec<machine::Reading>| {
                Json::Arr(
                    list.into_iter()
                        .map(|reading| {
                            Json::Arr(vec![
                                Json::from(reading.preset),
                                Json::from(reading.label),
                                reading.value.map_or(Json::Null, Json::from),
                            ])
                        })
                        .collect(),
                )
            };
            match op {
                "value" => machine::value_of(&literal, class, arg(3), text(4))
                    .map_or(Json::Null, Json::from),
                "readings" => readings(machine::readings_of(&literal, class, arg(3), text(4))),
                "resolve" => {
                    let (value, list) =
                        machine::resolve_value(&literal, class, arg(3), arg(4), text(5));
                    Json::Arr(vec![value.map_or(Json::Null, Json::from), readings(list)])
                }
                _ => match machine::write_back(
                    text(1),
                    &literal,
                    class,
                    arg(4),
                    text(5),
                    arg(6),
                    arg(7).is_true(),
                ) {
                    Ok(answer) => Json::Arr(vec![
                        answer.text.map_or(Json::Null, Json::from),
                        Json::Bool(answer.rounded),
                        answer.error.map_or(Json::Null, Json::from),
                    ]),
                    Err(_) => error(),
                },
            }
        }
        "class" => {
            let codes: Vec<&Json> = arg(4).items().iter().collect();
            let in_force: Vec<&Json> = arg(6).items().iter().collect();
            machine::number_class_of(
                text(1),
                arg(2),
                text(3),
                &codes,
                arg(5).is_true(),
                &in_force,
                arg(7).as_int(),
            )
            .map_or(Json::Null, Json::from)
        }
        "lend" => machine::arc_centre_entry(arg(1), arg(2)).unwrap_or(Json::Null),
        "machine" => {
            // The profile of the context may be a named value too.
            let mut ctx = arg(1).as_obj().cloned().unwrap_or_default();
            if let Some(name) = arg(1).get("profile").get("$").as_str() {
                ctx.insert("profile", defs.get(name).cloned().unwrap_or(Json::Null));
            }
            machine::machine_params(&Json::Obj(ctx))
        }
        op @ ("search" | "match") => {
            let ignore_case = args.get(2).is_some_and(Json::is_true);
            let regex = patterns
                .entry((text(1).to_string(), ignore_case))
                .or_insert_with(|| {
                    Regex::new(
                        text(1),
                        Flags {
                            ignore_case,
                            ecma: true,
                        },
                    )
                    .ok()
                });
            let regex = match regex {
                Some(regex) => regex,
                None => return error(),
            };
            let line: Vec<char> = text(3).chars().collect();
            let pos = args.get(4).and_then(Json::as_int).unwrap_or(0).max(0) as usize;
            let found = if op == "search" {
                regex.search_from(&line, pos)
            } else {
                regex.match_at(&line, pos)
            };
            match found {
                Some(m) => Json::Arr(
                    (0..=regex.group_count())
                        .map(|group| match m.group(group) {
                            Some((start, end)) => {
                                Json::Arr(vec![Json::from(start), Json::from(end)])
                            }
                            None => Json::Null,
                        })
                        .collect(),
                ),
                None => Json::Null,
            }
        }
        _ => error(),
    }
}

/// `["dec", op, a, b, prec, rounding]`: one operation of the decimal type, answered as
/// Python's `str` of the result.
fn decimal_op(args: &[Json]) -> Json {
    let text = |i: usize| args.get(i).and_then(Json::as_str).unwrap_or("");
    let error = || Json::from("error");
    let a = match Decimal::parse(text(2)) {
        Some(a) => a,
        None => return error(),
    };
    let prec = args.get(4).and_then(Json::as_int).unwrap_or(28) as usize;
    let rounding = if text(5) == "half-up" {
        Rounding::HalfUp
    } else {
        Rounding::HalfEven
    };
    let ctx = Context::new(prec, rounding);
    let shown = |value: Decimal| Json::from(value.to_python_string());
    let whole = || args.get(3).and_then(Json::as_int).unwrap_or(0);
    match text(1) {
        "str" => return shown(a),
        "plain" => return Json::from(a.to_plain()),
        "normalize" => return shown(a.normalize(ctx)),
        "scaleb" => return shown(a.scaleb(whole(), ctx)),
        "quantize" => return a.quantize(whole(), rounding, ctx).map_or_else(error, shown),
        "sqrt" => return a.sqrt(ctx).map_or_else(error, shown),
        "integral" => return Json::Bool(a.is_integral()),
        "int" => return a.to_i64().map_or_else(error, Json::Int),
        "intmod" => return Json::from(a.int_mod(whole() as u32) as i64),
        "float" => return Json::from(gedit_nc::json::float_repr(a.to_f64())),
        _ => {}
    }
    let b = match Decimal::parse(text(3)) {
        Some(b) => b,
        None => return error(),
    };
    match text(1) {
        "add" => shown(a.add(&b, ctx)),
        "sub" => shown(a.sub(&b, ctx)),
        "mul" => shown(a.mul(&b, ctx)),
        "div" => a.div(&b, ctx).map_or_else(error, shown),
        "cmp" => Json::Int(a.compare(&b) as i64),
        _ => error(),
    }
}

/// `["path", op, numbers…]`: one of the number helpers of the path tracker, answered as
/// Python's `str` of each decimal and `repr` of each float.
fn path_op(args: &[Json]) -> Json {
    let text = |i: usize| args.get(i).and_then(Json::as_str).unwrap_or("");
    let number = |i: usize| Decimal::parse(text(i)).unwrap_or_else(Decimal::zero);
    let float = |i: usize| text(i).parse::<f64>().unwrap_or(0.0);
    let shown = |value: &Decimal| Json::from(value.to_python_string());
    let both = |pair: (Decimal, Decimal)| Json::Arr(vec![shown(&pair.0), shown(&pair.1)]);
    match text(1) {
        "sqrt" => shown(&path::sqrt(&number(2))),
        "rounded" => shown(&path::rounded(
            &number(2),
            args.get(3).and_then(Json::as_int).unwrap_or(0),
        )),
        "distance" => shown(&path::distance(&number(2), &number(3))),
        "angle" => Json::from(gedit_nc::json::float_repr(path::angle_of(
            &number(2),
            &number(3),
        ))),
        "polar" => both(path::polar_point(&number(2), &number(3))),
        "within" => Json::Bool(path::within(float(2), float(3), float(4))),
        "centre" => path::centre_from_radius(
            &number(2),
            &number(3),
            &number(4),
            &number(5),
            &number(6),
            text(7),
        )
        .map_or(Json::Null, both),
        _ => Json::from("error"),
    }
}

/// What `misc-dump` remembers between requests: compiled patterns and named values.
#[derive(Default)]
struct State {
    patterns: HashMap<(String, bool), Option<Regex>>,
    defs: HashMap<String, Json>,
    compiled: HashMap<String, lex::CompiledProfile>,
}

fn misc_dump() -> Result<(), String> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .map_err(|e| e.to_string())?;
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    let mut state = State::default();
    for line in input.lines() {
        let request = Json::parse(line)?;
        writeln!(out, "{}", misc(&request, &mut state).dump()).map_err(|e| e.to_string())?;
    }
    out.flush().map_err(|e| e.to_string())
}

fn opt(text: Option<&str>) -> Json {
    text.map_or(Json::Null, Json::from)
}

fn texts<S: AsRef<str>>(items: impl IntoIterator<Item = S>) -> Json {
    Json::Arr(items.into_iter().map(|s| Json::from(s.as_ref())).collect())
}

fn pairs(items: &[(String, String)]) -> Json {
    Json::Arr(
        items
            .iter()
            .map(|(a, b)| texts([a.as_str(), b.as_str()]))
            .collect(),
    )
}

/// What the tracker says after a line, for `modal-dump`.
fn tracker_json(tracker: &FeedModeTracker, tokens: &[lex::Token]) -> Json {
    let mut obj = Obj::new();
    obj.insert("feedMode", Json::from(tracker.feed_mode.as_str()));
    obj.insert("css", Json::Bool(tracker.css));
    obj.insert("activeCycle", opt(tracker.active_cycle.as_deref()));
    obj.insert("pitchFeed", Json::Bool(tracker.pitch_feed));
    obj.insert("ambiguous", Json::Bool(tracker.pitch_feed_ambiguous));
    obj.insert("ambiguousCode", opt(tracker.ambiguous_code.as_deref()));
    obj.insert("fNotFeed", Json::Bool(tracker.f_not_feed));
    obj.insert("fNotFeedCode", opt(tracker.f_not_feed_code.as_deref()));
    obj.insert("tapping", Json::Bool(tracker.tapping));
    obj.insert("tappingCode", opt(tracker.tapping_code.as_deref()));
    obj.insert("pitchMode", opt(tracker.pitch_mode.as_deref()));
    obj.insert("dataCode", opt(tracker.data_code.as_deref()));
    obj.insert(
        "written",
        Json::Arr(
            tracker
                .written_entries()
                .iter()
                .map(|(entry, kind)| {
                    Json::Arr(vec![entry.get("code").clone(), Json::from(kind.as_str())])
                })
                .collect(),
        ),
    );
    obj.insert(
        "own",
        Json::Arr(
            (0..tokens.len())
                .filter_map(|i| {
                    tracker
                        .own_word_of(i)
                        .map(|code| Json::Arr(vec![Json::from(i), Json::from(code)]))
                })
                .collect(),
        ),
    );
    Json::Obj(obj)
}

/// What the readers of `modal.rs` say about one entry of the database.
fn entry_json(entry: &Json) -> Json {
    let addresses =
        |params: Vec<&Json>| Json::Arr(params.iter().map(|p| p.get("address").clone()).collect());
    Json::Arr(vec![
        opt(modal::axis_words_of(entry)),
        opt(modal::frame_of(entry)),
        opt(modal::speed_limit_bound_of(entry)),
        opt(modal::tcp_of(entry)),
        opt(modal::arc_direction_of(entry)),
        opt(modal::comp_side_of(entry)),
        Json::Bool(modal::declares_blocks(entry)),
        addresses(modal::params_of_block(entry, None)),
        addresses(modal::params_of_block(entry, Some(1))),
        addresses(modal::params_of_block(entry, Some(2))),
        Json::Arr(
            entry
                .get("params")
                .items()
                .iter()
                .map(|p| opt(modal::position_of(p)))
                .collect(),
        ),
    ])
}

/// `gedit-nc modal-dump <document.json>`: the document is `{"profile", "codes", "lines",
/// "prime": [k, …]}`. Writes a first line about the profile and the database, one line per
/// program line (the state, the tracker, the rotary axes, …), and one per `prime` position.
fn modal_dump(path: &str) -> Result<(), String> {
    let source = std::fs::read_to_string(path).map_err(|e| format!("{}: {}", path, e))?;
    let document = Json::parse(&source).map_err(|e| format!("{}: {}", path, e))?;
    let profile = document.get("profile");
    let codes = document.get("codes").items();
    let lines: Vec<&str> = document
        .get("lines")
        .items()
        .iter()
        .filter_map(Json::as_str)
        .collect();
    // `"programStart": false` walks the lines with `update` alone, as a script does that
    // never asks for a program start (the harness library, `tests/runtime/python`).
    let program_start = document.get("programStart") != &Json::Bool(false);
    let cp = lex::compile_profile(profile)?;

    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    let mut head = Obj::new();
    head.insert("entries", Json::Arr(codes.iter().map(entry_json).collect()));
    head.insert("arcWords", pairs(&modal::arc_direction_words_of(profile)));
    head.insert("machineType", Json::from(modal::machine_type_of(profile)));
    head.insert("incremental", pairs(&modal::incremental_axes(profile)));
    head.insert("diameter", texts(modal::diameter_axes(profile)));
    writeln!(out, "{}", Json::Obj(head).dump()).map_err(|e| e.to_string())?;

    let mut interp = ModalInterpreter::new(Some(&cp), codes);
    let mut tracker = FeedModeTracker::new(codes);
    let mut rotary = RotaryState::new(profile);
    let mut state: Option<lex::LineState> = None;
    for (at, line) in lines.iter().enumerate() {
        let number = at as i64 + 1;
        let in_comment = state.is_some_and(|state| state.comment);
        let (tokens, next) = lex::tokenize_line(line, &cp, state);
        state = Some(next);
        let start = modal::program_start_of(line, &cp).filter(|_| !in_comment);
        let restarted = program_start && start.is_some() && interp.program_start(number);
        let masked = lex::mask_comments_in(line, &cp, in_comment);
        interp.update(&tokens, number, &masked, None);
        tracker.update(&tokens, lex::continues_block(line, &cp));

        let values: Vec<Option<gedit_nc::decimal::Decimal>> = tokens
            .iter()
            .map(|token| token.value.as_ref().map(lex::decimal_of))
            .collect();
        let incremental = match interp.distance() {
            "absolute" => Some(false),
            "incremental" => Some(true),
            _ => None,
        };
        let words: Vec<(&str, Option<&gedit_nc::decimal::Decimal>, Option<bool>)> = tokens
            .iter()
            .zip(&values)
            .filter(|(token, _)| token.kind == lex::Kind::Word)
            .filter_map(|(token, value)| {
                let address = token.address.as_deref()?;
                Some((
                    address,
                    value.as_ref(),
                    if token.incremental {
                        Some(true)
                    } else {
                        incremental
                    },
                ))
            })
            .collect();
        let before = rotary.state.clone();
        rotary.update(&words, number, number % 7 == 0);

        let written: Vec<&Json> = tracker
            .written_entries()
            .iter()
            .map(|(entry, _)| *entry)
            .collect();
        let mut obj = Obj::new();
        obj.insert("state", interp.state());
        obj.insert("fingerprint", interp.fingerprint());
        obj.insert("start", opt(start.as_deref()));
        obj.insert("restarted", Json::Bool(restarted));
        obj.insert(
            "frames",
            Json::Arr(
                interp
                    .open_frames()
                    .iter()
                    .map(|frame| {
                        Json::Arr(vec![Json::from(frame.code.as_str()), Json::Int(frame.line)])
                    })
                    .collect(),
            ),
        );
        obj.insert(
            "reading",
            texts([
                interp.diameter_reading(None),
                interp.diameter_reading(Some("x")),
                interp.diameter_reading(Some("Z")),
            ]),
        );
        obj.insert("pitch", Json::Bool(interp.pitch_feed()));
        obj.insert("dwell", opt(interp.f_not_feed_code()));
        obj.insert(
            "owned",
            Json::Arr(
                (0..tokens.len())
                    .filter_map(|i| {
                        interp
                            .owner_of(i)
                            .map(|code| Json::Arr(vec![Json::from(i), Json::from(code)]))
                    })
                    .collect(),
            ),
        );
        obj.insert(
            "limit",
            opt(modal::speed_limit_of(codes, &tokens).as_deref()),
        );
        obj.insert(
            "blockCycle",
            modal::block_cycle_of(&written, &tokens).map_or(Json::Null, Json::Int),
        );
        obj.insert("tracker", tracker_json(&tracker, &tokens));
        obj.insert(
            "rotary",
            Json::Arr(
                rotary
                    .state
                    .iter()
                    .map(|(axis, state)| texts([axis.as_str(), state.as_str()]))
                    .collect(),
            ),
        );
        let blocking: Vec<Json> = ["X", "Y", "Z", "W"]
            .iter()
            .map(|linear| {
                let (turned, unwritten) = rotary.blocking(linear, &[&before, &rotary.state]);
                Json::Arr(vec![texts(turned), texts(unwritten)])
            })
            .collect();
        obj.insert("blocking", Json::Arr(blocking));
        writeln!(out, "{}", Json::Obj(obj).dump()).map_err(|e| e.to_string())?;
    }
    let mut tail = Obj::new();
    tail.insert(
        "later",
        texts(rotary.known_later(rotary.rotary.iter().map(String::as_str))),
    );
    tail.insert(
        "first",
        Json::Arr(
            rotary
                .first_written
                .iter()
                .map(|(axis, line)| Json::Arr(vec![Json::from(axis.as_str()), Json::Int(*line)]))
                .collect(),
        ),
    );
    writeln!(out, "{}", Json::Obj(tail).dump()).map_err(|e| e.to_string())?;

    for at in document.get("prime").items() {
        let at = at.as_int().unwrap_or(0).clamp(0, lines.len() as i64) as usize;
        let mut primed = FeedModeTracker::new(codes);
        let state = modal::prime_tracker(&mut primed, &lines[..at], &cp, lines.get(at).copied());
        let mut obj = Obj::new();
        obj.insert(
            "continuation",
            state.map_or(Json::Null, |state| Json::Bool(state.continuation)),
        );
        obj.insert("tracker", tracker_json(&primed, &[]));
        writeln!(out, "{}", Json::Obj(obj).dump()).map_err(|e| e.to_string())?;
    }
    out.flush().map_err(|e| e.to_string())
}

/// `gedit-nc run <command>`: the command the way the app runs it, with the context out of the
/// file `GEDIT_CONTEXT` names and the input on stdin.
fn run_command(name: &str) -> ExitCode {
    let context = gedit_nc::script::load_context();
    let lines = match gedit_nc::script::read_input() {
        Ok(lines) => lines,
        Err(message) => {
            eprintln!("gedit-nc: {}", message);
            return ExitCode::FAILURE;
        }
    };
    let outcome = match gedit_nc::commands::run(name, &context, &lines) {
        Some(outcome) => outcome,
        None => {
            eprintln!("gedit-nc: no command {}", name);
            return ExitCode::from(2);
        }
    };
    let wrote = std::io::stdout()
        .write_all(outcome.stdout.as_bytes())
        .and_then(|_| std::io::stdout().flush());
    eprint!("{}", outcome.stderr);
    if wrote.is_err() {
        return ExitCode::FAILURE;
    }
    ExitCode::from(outcome.code.clamp(0, 255) as u8)
}

// ---------------------------------------------------------------------------
// path-dump: the path tracker, line by line
// ---------------------------------------------------------------------------

fn dec_json(value: &Decimal) -> Json {
    Json::from(value.to_python_string())
}

fn opt_dec(value: Option<&Decimal>) -> Json {
    value.map(dec_json).unwrap_or(Json::Null)
}

fn positions_json(positions: &path::Positions) -> Json {
    Json::Arr(
        positions
            .iter()
            .map(|(axis, value)| Json::Arr(vec![Json::from(axis), opt_dec(value.as_ref())]))
            .collect(),
    )
}

fn pole_json(pole: &path::OrdMap<Decimal>) -> Json {
    Json::Arr(
        pole.iter()
            .map(|(axis, value)| Json::Arr(vec![Json::from(axis), dec_json(value)]))
            .collect(),
    )
}

fn readings_json(readings: &[machine::Reading]) -> Json {
    Json::Arr(
        readings
            .iter()
            .map(|r| {
                Json::Arr(vec![
                    Json::from(r.preset.as_str()),
                    Json::from(r.label.as_str()),
                    optional(&r.value),
                ])
            })
            .collect(),
    )
}

fn pair_json(pair: &(Decimal, Decimal)) -> Json {
    Json::Arr(vec![dec_json(&pair.0), dec_json(&pair.1)])
}

fn plane_json(plane: &(String, String)) -> Json {
    Json::Arr(vec![
        Json::from(plane.0.as_str()),
        Json::from(plane.1.as_str()),
    ])
}

fn opt_bool(value: Option<bool>) -> Json {
    value.map(Json::Bool).unwrap_or(Json::Null)
}

fn event_json(event: &path::Event) -> Json {
    match event {
        path::Event::Reach(reach) => Json::Arr(vec![
            Json::from("reach"),
            Json::from(reach.axis.as_str()),
            dec_json(&reach.value),
            Json::from(reach.line),
        ]),
        path::Event::Unknown(unknown) => {
            let mut extra = Obj::new();
            match &unknown.extra {
                Some(path::Extra::Readings {
                    readings,
                    angle,
                    units,
                }) => {
                    extra.insert("readings", readings_json(readings));
                    extra.insert("angle", Json::Bool(*angle));
                    extra.insert("units", Json::from(units.as_str()));
                }
                Some(path::Extra::Names(names)) => {
                    extra.insert("names", Json::from(names.as_str()));
                }
                None => {}
            }
            Json::Arr(vec![
                Json::from("unknown"),
                Json::from(unknown.kind),
                texts(&unknown.axes),
                Json::from(unknown.line),
                Json::from(unknown.detail.as_str()),
                Json::from(unknown.key.as_str()),
                if unknown.extra.is_some() {
                    Json::Obj(extra)
                } else {
                    Json::Null
                },
            ])
        }
    }
}

fn arc_json(arc: &path::Arc) -> Json {
    Json::Arr(vec![
        Json::from(arc.line),
        plane_json(&arc.plane),
        Json::from(arc.direction.as_str()),
        Json::from(arc.form),
        pair_json(&arc.centre),
        pair_json(&arc.start),
        pair_json(&arc.end),
        Json::Bool(arc.full),
        arc.sweep
            .map(|sweep| Json::from(gedit_nc::json::float_repr(sweep)))
            .unwrap_or(Json::Null),
        Json::Arr(
            arc.helix
                .iter()
                .map(|(axis, (from, to))| {
                    Json::Arr(vec![
                        Json::from(axis.as_str()),
                        opt_dec(from.as_ref()),
                        opt_dec(to.as_ref()),
                    ])
                })
                .collect(),
        ),
        Json::Arr(
            path::arc_extremes(arc)
                .iter()
                .map(|(axis, value)| Json::Arr(vec![Json::from(axis.as_str()), dec_json(value)]))
                .collect(),
        ),
        pair_json(&path::arc_radii(arc)),
    ])
}

fn pass_length_json(found: &path::PassLength) -> Json {
    Json::Arr(vec![
        opt_dec(found.value.as_ref()),
        Json::from(found.word.as_str()),
        opt(found.why),
        found
            .readings
            .as_deref()
            .map(readings_json)
            .unwrap_or(Json::Null),
    ])
}

fn path_dump(path: &str) -> Result<(), String> {
    let source = std::fs::read_to_string(path).map_err(|e| format!("{}: {}", path, e))?;
    let document = Json::parse(&source).map_err(|e| format!("{}: {}", path, e))?;
    let context = document.get("context");
    let lines: Vec<&str> = document
        .get("lines")
        .items()
        .iter()
        .filter_map(Json::as_str)
        .collect();
    let prime = document.get("prime").as_int().unwrap_or(0);
    let reach = !document.get("reach").is_false();
    let flow = !document.get("flow").is_false();
    let cp = lex::compile_profile(context.get("profile"))?;

    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    let mut tracker = path::PathTracker::new(context, &cp, reach, flow);
    let mut head = Obj::new();
    head.insert("turningPlane", Json::Bool(tracker.turning_plane));
    head.insert("order", texts(&tracker.axes.order));
    head.insert("twins", pairs(&tracker.axes.twins));
    head.insert("angular", texts(&tracker.axes.angular));
    head.insert("diameterWords", texts(&tracker.axes.diameter_words));
    head.insert("latheColumn", Json::Bool(tracker.axes.lathe_column));
    head.insert("centreWords", texts(&tracker.axes.centre_words));
    head.insert(
        "centreIncremental",
        Json::Bool(tracker.axes.centre_incremental),
    );
    head.insert("codeHeads", texts(&tracker.code_heads));
    head.insert("allHeads", texts(&tracker.all_heads));
    head.insert("flowHeads", texts(&tracker.flow.heads));
    head.insert("labelHeads", texts(&tracker.flow.label_heads));
    head.insert("jumps", Json::Bool(tracker.flow.jumps));
    head.insert("rotaryCodes", Json::Bool(tracker.flow.rotary_codes));
    head.insert("rotary", texts(&tracker.flow.rotary));
    writeln!(out, "{}", Json::Obj(head).dump()).map_err(|e| e.to_string())?;

    let mut state: Option<lex::LineState> = None;
    for (at, line) in lines.iter().enumerate() {
        let number = at as i64 + 1;
        let (next, step) = tracker.line(line, number, state, number > prime);
        state = Some(next);
        let entries: Vec<&Json> = step.entries.iter().map(|(entry, _, _)| *entry).collect();
        let mut obj = Obj::new();
        obj.insert("line", Json::from(step.line));
        obj.insert("kind", Json::from(step.kind));
        obj.insert("tokens", Json::from(step.tokens.len()));
        obj.insert("masked", Json::from(step.masked.as_str()));
        obj.insert(
            "entries",
            Json::Arr(
                step.entries
                    .iter()
                    .map(|(entry, code, kind)| {
                        Json::Arr(vec![
                            entry.get("code").clone(),
                            Json::from(code.as_str()),
                            Json::from(kind.as_str()),
                        ])
                    })
                    .collect(),
            ),
        );
        obj.insert("unknownCodes", texts(&step.unknown_codes));
        obj.insert(
            "calls",
            Json::Arr(step.calls.iter().map(|at| Json::from(*at)).collect()),
        );
        obj.insert(
            "moves",
            Json::Arr(
                step.moves
                    .iter()
                    .map(|(axis, at)| Json::Arr(vec![Json::from(axis.as_str()), Json::from(*at)]))
                    .collect(),
            ),
        );
        obj.insert(
            "words",
            Json::Arr(
                step.words
                    .iter()
                    .map(|(address, at)| Json::Arr(vec![Json::from(address), Json::from(*at)]))
                    .collect(),
            ),
        );
        obj.insert(
            "reads",
            Json::Arr(
                step.reads
                    .iter()
                    .map(|read| {
                        Json::Arr(vec![
                            Json::from(read.axis.as_str()),
                            Json::from(read.token),
                            Json::from(read.address.as_str()),
                            opt_bool(read.incremental),
                            opt(read.function),
                            opt_dec(read.value.as_ref()),
                            opt(read.reading),
                            opt(read.unknown),
                        ])
                    })
                    .collect(),
            ),
        );
        obj.insert("before", positions_json(&step.before));
        obj.insert("after", positions_json(&step.after));
        obj.insert("pole", pole_json(&step.pole));
        obj.insert("arc", step.arc.as_ref().map(arc_json).unwrap_or(Json::Null));
        obj.insert(
            "polar",
            match &step.polar {
                Some(polar) => Json::Arr(vec![
                    Json::from(polar.line),
                    plane_json(&polar.plane),
                    pair_json(&polar.pole),
                    dec_json(&polar.radius),
                    dec_json(&polar.angle),
                    Json::Bool(polar.arc),
                ]),
                None => Json::Null,
            },
        );
        obj.insert("cycle", optional(&step.cycle));
        obj.insert("units", optional(&step.units));
        obj.insert(
            "events",
            Json::Arr(step.events.iter().map(event_json).collect()),
        );
        obj.insert("poleLine", Json::from(step.pole_line));
        obj.insert("unsure", texts(step.unsure.iter()));
        obj.insert("unwritten", texts(step.unwritten.iter()));
        obj.insert("levels", texts(step.levels.iter()));
        obj.insert(
            "flow",
            Json::Arr(
                step.flow
                    .iter()
                    .map(|event| {
                        Json::Arr(vec![
                            Json::from(event.kind),
                            Json::from(event.line),
                            texts(&event.axes),
                            Json::from(event.detail.as_str()),
                        ])
                    })
                    .collect(),
            ),
        );

        let mut t = Obj::new();
        t.insert("pos", positions_json(&tracker.pos));
        t.insert("pole", pole_json(&tracker.pole));
        t.insert(
            "lastPolar",
            tracker
                .last_polar
                .as_ref()
                .map(pair_json)
                .unwrap_or(Json::Null),
        );
        t.insert("reportUnits", optional(&tracker.report_units));
        t.insert("unitsSwitched", Json::Bool(tracker.units_switched));
        t.insert("called", optional(&tracker.called));
        t.insert("unstated", texts(tracker.unstated.iter()));
        t.insert("poleLine", Json::from(tracker.pole_line));
        t.insert(
            "firstRecorded",
            tracker.first_recorded.map(Json::from).unwrap_or(Json::Null),
        );
        t.insert("levels", texts(tracker.levels.iter()));
        t.insert(
            "passLengths",
            Json::Arr(
                tracker
                    .pass_lengths
                    .iter()
                    .map(|(address, found)| {
                        Json::Arr(vec![Json::from(address), pass_length_json(found)])
                    })
                    .collect(),
            ),
        );
        t.insert("passEnd", pole_json(&tracker.pass_end));
        t.insert(
            "passForeign",
            Json::Arr(
                tracker
                    .pass_foreign
                    .iter()
                    .map(|(axis, word)| {
                        Json::Arr(vec![Json::from(axis), Json::from(word.as_str())])
                    })
                    .collect(),
            ),
        );
        t.insert("passUnknown", optional(&tracker.pass_unknown));
        t.insert(
            "cycleLevels",
            Json::Arr(
                tracker
                    .cycle_levels
                    .iter()
                    .map(|(code, written)| {
                        Json::Arr(vec![Json::from(code.as_str()), Json::Bool(*written)])
                    })
                    .collect(),
            ),
        );
        t.insert("recording", Json::Bool(tracker.flow.recording));
        t.insert("flowUnsure", texts(tracker.flow.unsure.iter()));
        t.insert("flowUnwritten", texts(tracker.flow.unwritten.iter()));
        t.insert("wholePass", Json::Bool(tracker.whole_pass(&entries)));
        t.insert(
            "passMotion",
            tracker
                .pass_motion(&entries)
                .map(|entry| entry.get("code").clone())
                .unwrap_or(Json::Null),
        );
        t.insert(
            "passTaper",
            tracker
                .pass_taper("r")
                .as_ref()
                .map(pass_length_json)
                .unwrap_or(Json::Null),
        );
        t.insert(
            "wordCycle",
            Json::Bool(tracker.word_cycle(!step.moves.is_empty())),
        );
        t.insert(
            "planeAxes",
            texts(tracker.plane_axes(tracker.interp.plane())),
        );
        obj.insert("tracker", Json::Obj(t));
        writeln!(out, "{}", Json::Obj(obj).dump()).map_err(|e| e.to_string())?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// cycles-dump: the drilling cycles, line by line
// ---------------------------------------------------------------------------

fn dec_pairs(table: &path::OrdMap<Decimal>) -> Json {
    Json::Arr(
        table
            .iter()
            .map(|(key, value)| Json::Arr(vec![Json::from(key), dec_json(value)]))
            .collect(),
    )
}

fn hole_json(hole: &cycles::Hole) -> Json {
    Json::Arr(vec![
        Json::from(hole.line),
        Json::from(hole.code.as_str()),
        Json::from(hole.kind.as_str()),
        dec_pairs(&hole.position),
        dec_json(&hole.start),
        dec_pairs(&hole.levels),
        Json::Arr(
            hole.moves
                .iter()
                .map(|m| {
                    Json::Arr(vec![
                        Json::from(m.kind),
                        dec_pairs(&m.to),
                        optional(&m.feed),
                        opt(m.feed_role),
                        opt_dec(m.seconds.as_ref()),
                        optional(&m.dwell),
                        Json::from(m.step),
                    ])
                })
                .collect(),
        ),
        dec_pairs(&hole.end),
    ])
}

fn places(items: impl IntoIterator<Item = usize>) -> Json {
    Json::Arr(items.into_iter().map(Json::from).collect())
}

fn read_json(tracker: &path::PathTracker, read: &cycles::CycleRead) -> Json {
    Json::Arr(vec![
        Json::from(read.line),
        Json::from(read.code.as_str()),
        read.entry_of(tracker).get("code").clone(),
        read.schema.clone(),
        Json::from(read.form),
        Json::Arr(
            read.words
                .iter()
                .map(|(role, token)| Json::Arr(vec![Json::from(role), cycles::token_json(token)]))
                .collect(),
        ),
        Json::from(read.units.as_str()),
        Json::Bool(read.incremental),
        optional(&read.distance),
        optional(&read.call),
        places(read.removed.iter().copied()),
        places(read.own.iter().copied()),
        Json::Bool(read.keep_block),
        places(read.plane_words.iter().copied()),
        optional(&read.approach),
        optional(&read.feed),
        optional(&read.spindle),
        read.level_token
            .as_ref()
            .map_or(Json::Null, cycles::token_json),
        Json::from(read.first_line),
    ])
}

fn cycles_dump(path: &str) -> Result<(), String> {
    let source = std::fs::read_to_string(path).map_err(|e| format!("{}: {}", path, e))?;
    let document = Json::parse(&source).map_err(|e| format!("{}: {}", path, e))?;
    let context = document.get("context");
    let lines: Vec<&str> = document
        .get("lines")
        .items()
        .iter()
        .filter_map(Json::as_str)
        .collect();
    let prime = document.get("prime").as_int().unwrap_or(0);
    let reach = !document.get("reach").is_false();
    let flow = !document.get("flow").is_false();
    let peck = |at: usize| {
        document
            .get("pecks")
            .items()
            .get(at)
            .and_then(Json::as_str)
            .and_then(Decimal::parse)
    };
    let pecks = cycles::PeckValues {
        retract: peck(0),
        clearance: peck(1),
    };
    let cp = lex::compile_profile(context.get("profile"))?;

    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    let mut head = Obj::new();
    head.insert(
        "motion",
        cycles::machine_motion(context)
            .cloned()
            .unwrap_or(Json::Null),
    );
    head.insert(
        "limits",
        cycles::machine_limits(context)
            .cloned()
            .unwrap_or(Json::Null),
    );
    writeln!(out, "{}", Json::Obj(head).dump()).map_err(|e| e.to_string())?;

    let mut tracker = path::PathTracker::new(context, &cp, reach, flow);
    let mut state: Option<lex::LineState> = None;
    for (at, line) in lines.iter().enumerate() {
        let number = at as i64 + 1;
        let (next, step) = tracker.line(line, number, state, number > prime);
        state = Some(next);
        let (holes, refusals) = cycles::holes_of(&step, &mut tracker, &pecks, context);
        let mut obj = Obj::new();
        obj.insert("line", Json::from(step.line));
        obj.insert("holes", Json::Arr(holes.iter().map(hole_json).collect()));
        obj.insert(
            "refusals",
            Json::Arr(
                refusals
                    .iter()
                    .map(|r| {
                        Json::Arr(vec![
                            Json::from(r.line),
                            Json::from(r.reason.as_str()),
                            Json::from(r.written.as_str()),
                            Json::from(r.detail.as_str()),
                        ])
                    })
                    .collect(),
            ),
        );
        obj.insert(
            "read",
            cycles::last_read(&tracker).map_or(Json::Null, |read| read_json(&tracker, read)),
        );
        obj.insert(
            "call",
            cycles::call_of(&step, &tracker.interp).map_or(Json::Null, Json::from),
        );
        obj.insert(
            "straight",
            Json::Arr(
                ["rapid", "feed"]
                    .iter()
                    .map(|motion| {
                        cycles::straight_code(&tracker, motion)
                            .map_or(Json::Null, |e| e.get("code").clone())
                    })
                    .collect(),
            ),
        );
        obj.insert(
            "entries",
            Json::Arr(
                step.entries
                    .iter()
                    .map(|(entry, _, _)| {
                        let expand = cycles::expand_of(Some(entry));
                        let (retract, clearance) = cycles::needs_peck_values(expand);
                        Json::Arr(vec![
                            entry.get("code").clone(),
                            expand.cloned().unwrap_or(Json::Null),
                            cycles::dwell_form_of(Some(entry))
                                .cloned()
                                .unwrap_or(Json::Null),
                            opt(cycles::cycle_return_of(Some(entry))),
                            Json::Arr(
                                cycles::roles_of(Some(entry))
                                    .iter()
                                    .map(|(a, r)| texts([a, *r]))
                                    .collect(),
                            ),
                            Json::Arr(vec![Json::Bool(retract), Json::Bool(clearance)]),
                        ])
                    })
                    .collect(),
            ),
        );
        obj.insert("memory", cycles::memory_view(&tracker));
        writeln!(out, "{}", Json::Obj(obj).dump()).map_err(|e| e.to_string())?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// geom-dump: what the geometry says of every block
// ---------------------------------------------------------------------------

fn dec_of(value: &Json) -> Result<Decimal, String> {
    value
        .as_str()
        .and_then(Decimal::parse)
        .ok_or_else(|| format!("not a number: {}", value.dump()))
}

/// The operation a document names: `{"name": ..., ...}` as the compare script writes it.
fn op_of(spec: &Json, context: &Json) -> Result<geom::Op, String> {
    let pair = |key: &str| -> Result<(Decimal, Decimal), String> {
        let items = spec.get(key).items();
        match items {
            [a, b] => Ok((dec_of(a)?, dec_of(b)?)),
            _ => Err(format!("{}: two numbers", key)),
        }
    };
    Ok(match spec.get("name").as_str() {
        Some("translate") => {
            let mut shift = path::OrdMap::new();
            for item in spec.get("shift").items() {
                if let [axis, value] = item.items() {
                    shift.insert(axis.as_str().unwrap_or(""), dec_of(value)?);
                }
            }
            geom::Op::Translate(geom::Translate {
                shift,
                x_reading: spec.get("xReading").as_str().map(str::to_string),
            })
        }
        Some("rotate") => geom::Op::Rotate(geom::Rotate {
            centre: pair("centre")?,
            degrees: dec_of(spec.get("degrees"))?,
        }),
        Some("mirror") => geom::Op::Mirror(geom::Mirror {
            point: pair("point")?,
            degrees: dec_of(spec.get("degrees"))?,
        }),
        Some("lathe-z-mirror") => geom::Op::LatheZMirror(geom::LatheZMirror {
            z0: dec_of(spec.get("z0"))?,
            y_turns: geom::counter_spindle_y_turns(context),
        }),
        _ => return Err(format!("not an operation: {}", spec.dump())),
    })
}

fn refusals_json(found: &Result<Vec<geom::Refusal>, String>) -> Json {
    match found {
        Ok(found) => Json::Arr(
            found
                .iter()
                .map(|r| {
                    Json::Arr(vec![
                        Json::from(r.line),
                        Json::from(r.reason.as_str()),
                        Json::from(r.written.as_str()),
                        Json::from(r.detail.as_str()),
                    ])
                })
                .collect(),
        ),
        Err(_) => Json::from("error"),
    }
}

fn value_json(value: &geom::Value) -> Json {
    match value {
        geom::Value::Scalar(number) => dec_json(number),
        geom::Value::Vector(map) => pole_json(map),
    }
}

/// What the dump hands `transform` for a word read as `value`: the number of a scalar role, or
/// the word's axis (X when it has none) and, beside X or Y, the other one at 2.5.
fn transform_input(role: &geom::WordRole, value: &Decimal) -> geom::Value {
    if !geom::VECTOR_ROLES.contains(&role.role) {
        return geom::Value::Scalar(value.clone());
    }
    let axis = role.axis.clone().unwrap_or_else(|| "X".to_string());
    let mut map = path::OrdMap::new();
    map.insert(&axis, value.clone());
    let other = match axis.as_str() {
        "X" => Some("Y"),
        "Y" => Some("X"),
        _ => None,
    };
    if let Some(other) = other {
        map.insert(other, Decimal::parse("2.5").unwrap_or_else(Decimal::zero));
    }
    geom::Value::Vector(map)
}

fn geom_dump(path: &str) -> Result<(), String> {
    let source = std::fs::read_to_string(path).map_err(|e| format!("{}: {}", path, e))?;
    let document = Json::parse(&source).map_err(|e| format!("{}: {}", path, e))?;
    let context = document.get("context");
    let lines: Vec<&str> = document
        .get("lines")
        .items()
        .iter()
        .filter_map(Json::as_str)
        .collect();
    let prime = document.get("prime").as_int().unwrap_or(0);
    let cp = lex::compile_profile(context.get("profile"))?;

    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    for spec in document.get("ops").items() {
        let op = op_of(spec, context)?;
        let mut tracker = path::PathTracker::new(context, &cp, false, true);
        let mut head = Obj::new();
        head.insert("op", Json::from(geom::op_name(&op)));
        head.insert("exact", Json::Bool(geom::is_exact(&op)));
        head.insert("yTurns", Json::Bool(geom::counter_spindle_y_turns(context)));
        writeln!(out, "{}", Json::Obj(head).dump()).map_err(|e| e.to_string())?;

        let mut state: Option<lex::LineState> = None;
        for (at, line) in lines.iter().enumerate() {
            let number = at as i64 + 1;
            let (next, step) = tracker.line(line, number, state, number > prime);
            state = Some(next);
            let roles = geom::roles_of(&step, &mut tracker);
            let refusals = geom::refusals_of(&step, &roles, &mut tracker, &op, context);
            geom::observe(&step, &mut tracker);
            let notes = geom::notes_of(&step, &roles, &mut tracker, &op, context);

            let mut obj = Obj::new();
            obj.insert("line", Json::from(step.line));
            obj.insert(
                "roles",
                Json::Arr(
                    roles
                        .iter()
                        .map(|role| {
                            Json::Arr(vec![
                                role.place.map(Json::from).unwrap_or(Json::Null),
                                Json::from(role.token.text.as_str()),
                                Json::from(role.token.start),
                                Json::from(role.token.end),
                                Json::from(role.role),
                                optional(&role.axis),
                                optional(&role.number_class),
                                role.entry
                                    .as_ref()
                                    .map(|entry| entry.json().get("code").clone())
                                    .unwrap_or(Json::Null),
                            ])
                        })
                        .collect(),
                ),
            );
            obj.insert("refusals", refusals_json(&refusals));
            obj.insert("notes", refusals_json(&notes));
            let mut words = Vec::new();
            for role in &roles {
                let (value, readings) = geom::read_word(role, &mut tracker, None, context);
                let moved = match &value {
                    None => Json::Null,
                    Some(value) => {
                        match geom::transform(role.role, &transform_input(role, value), &op) {
                            Ok((moved, exact)) => {
                                Json::Arr(vec![value_json(&moved), Json::Bool(exact)])
                            }
                            Err(message) => Json::from(format!("error: {}", message)),
                        }
                    }
                };
                words.push(Json::Arr(vec![
                    opt_dec(value.as_ref()),
                    readings_json(&readings),
                    moved,
                    Json::Bool(geom::affects(role, &op)),
                ]));
            }
            obj.insert("words", Json::Arr(words));
            writeln!(out, "{}", Json::Obj(obj).dump()).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// geom-calls: the geometry and cycle functions on values of a test's own
// (tests/recorded_inner.rs)
// ---------------------------------------------------------------------------

/// The operation of a `geom-calls` request: `op_of`'s forms, and a lathe Z mirror that names
/// whether Y turns (`"yTurns"`) instead of reading it from a context.
fn call_op(spec: &Json) -> Result<geom::Op, String> {
    if spec.get("name").as_str() == Some("lathe-z-mirror") {
        return Ok(geom::Op::LatheZMirror(geom::LatheZMirror {
            z0: dec_of(spec.get("z0"))?,
            y_turns: !spec.get("yTurns").is_false(),
        }));
    }
    op_of(spec, &Json::Null)
}

/// `[[key, "number"], ...]` as an ordered map of decimals.
fn dec_map(pairs: &Json) -> Result<path::OrdMap<Decimal>, String> {
    let mut map = path::OrdMap::new();
    for pair in pairs.items() {
        match pair.items() {
            [key, value] => map.insert(key.as_str().unwrap_or(""), dec_of(value)?),
            _ => return Err(format!("not a pair: {}", pair.dump())),
        }
    }
    Ok(map)
}

fn cycle_error(error: &cycles::CycleError) -> Json {
    Json::Arr(vec![
        Json::from("error"),
        Json::from(error.reason),
        Json::from(error.detail.as_str()),
    ])
}

/// One request of `geom-calls`: `[op, args…]` in, one JSON value out.
fn geom_call(args: &[Json]) -> Result<Json, String> {
    let null = Json::Null;
    let arg = |i: usize| args.get(i).unwrap_or(&null);
    let text = |i: usize| arg(i).as_str();
    let optional_json = |value: Option<&Json>| value.cloned().unwrap_or(Json::Null);
    Ok(match text(0).unwrap_or("") {
        "transform" => {
            let value = match arg(2) {
                Json::Arr(_) => geom::Value::Vector(dec_map(arg(2))?),
                other => geom::Value::Scalar(dec_of(other)?),
            };
            match geom::transform(text(1).unwrap_or(""), &value, &call_op(arg(3))?) {
                Ok((moved, exact)) => Json::Arr(vec![value_json(&moved), Json::Bool(exact)]),
                Err(message) => Json::from(format!("error: {}", message)),
            }
        }
        "exact" => Json::Bool(geom::is_exact(&call_op(arg(1))?)),
        "opName" => Json::from(geom::op_name(&call_op(arg(1))?)),
        "latheAxes" => match call_op(arg(1))? {
            geom::Op::LatheZMirror(op) => texts(geom::lathe_mirror_axes(&op).iter()),
            _ => return Err("latheAxes of an operation that is not a lathe Z mirror".to_string()),
        },
        "chord" => {
            let pair = |value: &Json| -> Result<(Decimal, Decimal), String> {
                match value.items() {
                    [a, b] => Ok((dec_of(a)?, dec_of(b)?)),
                    _ => Err("two numbers".to_string()),
                }
            };
            let (start, end) = (pair(arg(2))?, pair(arg(3))?);
            let found = geom::check_chord(
                arg(1).as_int().unwrap_or(0),
                (&start.0, &start.1),
                (&end.0, &end.1),
                &dec_of(arg(4))?,
                text(5).unwrap_or(""),
            );
            refusals_json(&Ok(found.into_iter().collect()))
                .items()
                .first()
                .cloned()
                .unwrap_or(Json::Null)
        }
        "partner" => Json::from(geom::partner_text(
            text(1).unwrap_or(""),
            text(2).unwrap_or(""),
        )),
        "swap" => geom::swap_word(text(1).unwrap_or(""), arg(2)).map_or(Json::Null, Json::from),
        "yTurns" => Json::Bool(geom::counter_spindle_y_turns(arg(1))),
        "levels" => match cycles::levels_of(
            arg(1),
            &dec_map(arg(2))?,
            &dec_of(arg(3))?,
            arg(4).is_true(),
            text(5),
        ) {
            Ok(levels) => dec_pairs(&levels),
            Err(error) => cycle_error(&error),
        },
        "pecks" => {
            match cycles::peck_bottoms(
                &dec_of(arg(1))?,
                &dec_of(arg(2))?,
                &dec_map(arg(3))?,
                arg(4),
            ) {
                Ok(bottoms) => Json::Arr(bottoms.iter().map(dec_json).collect()),
                Err(error) => cycle_error(&error),
            }
        }
        "atDefault" => Json::Bool(cycles::at_default(text(1), arg(2))),
        "schema" => optional_json(cycles::schema_for(Some(arg(1)), text(2))),
        "expand" => optional_json(cycles::expand_of(Some(arg(1)))),
        "needsPeck" => {
            let (retract, clearance) = cycles::needs_peck_values(Some(arg(1)));
            Json::Arr(vec![Json::Bool(retract), Json::Bool(clearance)])
        }
        "defaults" => texts(cycles::default_values(arg(1))),
        other => return Err(format!("no request {}", other)),
    })
}

/// `gedit-nc geom-calls`: one JSON request per line in, one JSON answer per line out:
/// `transform`, `exact`, `opName`, `latheAxes`, `chord`, `partner`, `swap` and `yTurns` of
/// `geom.rs`, and `levels`, `pecks`, `atDefault`, `schema`, `expand`, `needsPeck` and
/// `defaults` of `cycles.rs`, on the values of the recorded cases.
fn geom_calls() -> Result<(), String> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .map_err(|e| e.to_string())?;
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    for line in input.lines() {
        let request = Json::parse(line)?;
        let answer = geom_call(request.items())
            .unwrap_or_else(|message| Json::from(format!("error: {}", message)));
        writeln!(out, "{}", answer.dump()).map_err(|e| e.to_string())?;
    }
    out.flush().map_err(|e| e.to_string())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [command, name] = args.as_slice() {
        if command == "run" {
            return run_command(name);
        }
    }
    let result = match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["lex-dump", profile] => lex_dump(profile),
        ["misc-dump"] => misc_dump(),
        ["modal-dump", document] => modal_dump(document),
        ["path-dump", document] => path_dump(document),
        ["cycles-dump", document] => cycles_dump(document),
        ["geom-dump", document] => geom_dump(document),
        ["geom-calls"] => geom_calls(),
        _ => Err(
            "usage: gedit-nc lex-dump <profile.json> < lines | gedit-nc misc-dump < requests | gedit-nc modal-dump <document.json> | gedit-nc path-dump <document.json> | gedit-nc cycles-dump <document.json> | gedit-nc geom-dump <document.json> | gedit-nc geom-calls < requests | gedit-nc run <command> < input"
                .to_string(),
        ),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("gedit-nc: {}", message);
            ExitCode::FAILURE
        }
    }
}
