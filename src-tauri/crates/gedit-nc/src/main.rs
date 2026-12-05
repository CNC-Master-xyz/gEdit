//! `gedit-nc`: the command-line face of the crate, for the tests that compare it with Python.
//!
//! `gedit-nc lex-dump <profile.json>` reads lines from stdin (UTF-8, split at `\n`) and
//! writes one JSON object per line: the tokens, the masked line, the block number and the
//! continuation state. `tests/python/rust_lex_dump.py` writes the same from `gedit_nc`, and
//! the two outputs are compared byte for byte.
//!
//! `gedit-nc misc-dump` reads one JSON request per line (`["scale", "12.5", "90"]`,
//! `["search", pattern, ignoreCase, text, pos]`, …) and writes one JSON answer per line, for
//! `tests/python/rust_misc_compare.py`: numbers, codes and the regular expressions.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::process::ExitCode;

use gedit_nc::channels;
use gedit_nc::decimal::{Context, Decimal, Rounding};
use gedit_nc::json::{Json, Obj};
use gedit_nc::lex;
use gedit_nc::machine;
use gedit_nc::modal::{self, FeedModeTracker, ModalInterpreter, RotaryState};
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
        let (tokens, next) = lex::tokenize_line(line, &cp, state);
        let mut obj = Obj::new();
        obj.insert("tokens", Json::Arr(tokens.iter().map(token_json).collect()));
        obj.insert("continuation", Json::Bool(next.continuation));
        obj.insert("mask", Json::from(lex::mask_comments(line, &cp)));
        obj.insert(
            "block",
            match lex::block_number_of(line, &cp) {
                Some(block) => Json::Arr(vec![
                    Json::from(block.text),
                    Json::from(block.start),
                    Json::from(block.end),
                ]),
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
/// whatever its wording, because only Python's side words it the Python way.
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
/// `tests/python/rust_modal_compare.py` writes the same from `gedit_nc`.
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
        let (tokens, next) = lex::tokenize_line(line, &cp, state);
        state = Some(next);
        let start = modal::program_start_of(line, &cp);
        let restarted = start.is_some() && interp.program_start(number);
        interp.update(&tokens, number, &lex::mask_comments(line, &cp), None);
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

/// `gedit-nc run <command>`: the command the way the app runs its Python script, with the
/// context out of the file `GEDIT_CONTEXT` names and the input on stdin.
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
        _ => Err(
            "usage: gedit-nc lex-dump <profile.json> < lines | gedit-nc misc-dump < requests | gedit-nc modal-dump <document.json> | gedit-nc run <command> < input"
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
