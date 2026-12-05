"""Compares the Rust port's modal interpreter with Python's, line by line.

Run from the repository root::

    python -m tests.python.rust_modal_compare
    python -m tests.python.rust_modal_compare --lines 20000 --only okuma

For every effective profile of ``tests/fixtures/resolved/effective`` (the profile, its code
database), the fixture programs are walked as one long program by ``_nc_modal.py`` and by
``modal.rs`` (``gedit-nc modal-dump``), and after **every** line the two must say the same:

* the whole ``ModalInterpreter.state``, its ``fingerprint``, the open frames, the diameter
  reading, the owned words, and what ``program_start_of`` and ``program_start`` answer;
* every attribute of ``FeedModeTracker``, with ``written`` and ``own_word_of``;
* ``speed_limit_of`` and ``block_cycle_of`` of the line;
* ``RotaryState`` fed with the line's words (every seventh line as a machine position).

Before the lines: what the entry readers (``axis_words_of``, ``frame_of``, ``tcp_of``,
``params_of_block``, …) say about every entry of the database, and the profile readers
(``arc_direction_words_of``, ``incremental_axes``, …). After them: ``prime_tracker`` at a
few places of the program.

The lines: the profile's own fixture programs first, then programs of the other dialects,
then lines with small random changes, up to ``--lines``. Builds the Rust binary first. Exit
code 0 when nothing differs. Not a test module.
"""

from __future__ import annotations

import argparse
import json
import random
import subprocess
import sys
import tempfile
from pathlib import Path

from tests.python import helpers, lex_fuzz
from tests.python.rust_lex_compare import rust_binary, usable

gedit_nc = helpers.import_gedit_nc()

#: The folders of ``tests/fixtures/nc`` a profile's own programs are in, by profile id.
OWN = {
    "fanuc-gcode": ["fanuc"],
    "fanuc-lathe": ["fanuc-lathe", "fanuc"],
    "heidenhain-klartext": ["heidenhain"],
    "okuma-osp": ["okuma"],
    "sinumerik": ["sinumerik"],
    "sinumerik-mill": ["sinumerik-mill", "sinumerik"],
}


def programs():
    """Every fixture program as ``(path relative to tests/fixtures, lines)``."""
    out = []
    for folder in ("nc", "modal"):
        for path in sorted((helpers.FIXTURES_DIR / folder).rglob("*")):
            if not path.is_file() or path.suffix == ".json":
                continue
            try:
                lines = helpers.read_lines(path)
            except (UnicodeDecodeError, OSError):
                continue
            lines = [line for line in lines if usable(line)]
            if lines:
                out.append((path.relative_to(helpers.FIXTURES_DIR).as_posix(), lines))
    return out


def lines_for(profile_id, all_programs, rng, budget):
    """The program a profile is walked over: its own files, the others, then changed lines."""
    own_folders = OWN.get(profile_id, [])
    own = [p for p in all_programs if any("/%s/" % f in "/" + p[0] or p[0].startswith("modal/%s/" % profile_id) for f in own_folders)]
    others = [p for p in all_programs if p not in own]
    rng.shuffle(own)
    rng.shuffle(others)
    lines = []
    for _, program in own + others:
        if len(lines) >= budget:
            break
        lines.extend(program)
    lines = lines[:budget]
    changed = [line for line in lex_fuzz.mutated_lines(rng.randrange(1 << 30), lines, max(50, budget // 8)) if usable(line)]
    return lines + changed


def tracker_view(tracker, tokens):
    return {
        "feedMode": tracker.feed_mode,
        "css": tracker.css,
        "activeCycle": tracker.active_cycle,
        "pitchFeed": tracker.pitch_feed,
        "ambiguous": tracker.pitch_feed_ambiguous,
        "ambiguousCode": tracker.ambiguous_code,
        "fNotFeed": tracker.f_not_feed,
        "fNotFeedCode": tracker.f_not_feed_code,
        "tapping": tracker.tapping,
        "tappingCode": tracker.tapping_code,
        "pitchMode": tracker.pitch_mode,
        "dataCode": tracker.data_code,
        "written": [[entry.get("code"), kind] for entry, kind in tracker.written],
        "own": [[i, tracker.own_word_of(token)] for i, token in enumerate(tokens) if tracker.own_word_of(token) is not None],
    }


def entry_view(entry):
    addresses = lambda params: [p.get("address") for p in params]  # noqa: E731
    params = entry.get("params") if isinstance(entry.get("params"), list) else []
    return [
        gedit_nc.axis_words_of(entry),
        gedit_nc.frame_of(entry),
        gedit_nc.speed_limit_bound_of(entry),
        gedit_nc.tcp_of(entry),
        gedit_nc.arc_direction_of(entry),
        gedit_nc.comp_side_of(entry),
        gedit_nc.declares_blocks(entry),
        addresses(gedit_nc.params_of_block(entry, None)),
        addresses(gedit_nc.params_of_block(entry, 1)),
        addresses(gedit_nc.params_of_block(entry, 2)),
        [gedit_nc.position_of(p) for p in params],
    ]


def python_dump(profile, codes, lines, prime):
    """What ``gedit-nc modal-dump`` writes, from ``gedit_nc``: one JSON text per output line."""
    cp = gedit_nc.compile_profile(profile)
    out = [
        {
            "entries": [entry_view(entry) for entry in codes],
            "arcWords": [list(item) for item in gedit_nc.arc_direction_words_of(profile).items()],
            "machineType": gedit_nc.machine_type_of(profile),
            "incremental": [list(item) for item in gedit_nc.incremental_axes(profile).items()],
            "diameter": gedit_nc.diameter_axes(profile),
        }
    ]
    interp = gedit_nc.ModalInterpreter(cp, codes)
    tracker = gedit_nc.FeedModeTracker(codes)
    rotary = gedit_nc.RotaryState(profile)
    state = None
    for number, line in enumerate(lines, 1):
        tokens, state = gedit_nc.tokenize_line(line, cp, state)
        start = gedit_nc.program_start_of(line, cp)
        restarted = start is not None and interp.program_start(number)
        interp.update(tokens, number, gedit_nc.mask_comments(line, cp))
        tracker.update(tokens, continued=gedit_nc.continues_block(line, cp))

        distance = interp.state["distance"]
        incremental = {"absolute": False, "incremental": True}.get(distance)
        words = [
            (token.address, token.value, True if token.incremental else incremental)
            for token in tokens
            if token.kind == "word" and token.address is not None
        ]
        before = dict(rotary.state)
        rotary.update(words, number, machine=number % 7 == 0)
        out.append(
            {
                "state": interp.state,
                "fingerprint": interp.fingerprint(),
                "start": start,
                "restarted": restarted,
                "frames": [[f["code"], f["line"]] for f in interp.open_frames],
                "reading": [interp.diameter_reading(), interp.diameter_reading("x"), interp.diameter_reading("Z")],
                "pitch": interp.pitch_feed,
                "dwell": interp.f_not_feed_code,
                "owned": [[i, interp.owner_of(token)] for i, token in enumerate(tokens) if interp.owner_of(token) is not None],
                "limit": gedit_nc.speed_limit_of(codes, tokens),
                "blockCycle": gedit_nc.block_cycle_of([entry for entry, _ in tracker.written], tokens),
                "tracker": tracker_view(tracker, tokens),
                "rotary": [list(item) for item in sorted(rotary.state.items())],
                "blocking": [[sorted(part) for part in rotary.blocking(linear, before, rotary.state)] for linear in "XYZW"],
            }
        )
    out.append(
        {
            "later": rotary.known_later(rotary.rotary),
            "first": [list(item) for item in sorted(rotary.first_written.items())],
        }
    )
    for at in prime:
        primed = gedit_nc.FeedModeTracker(codes)
        state = gedit_nc.prime_tracker(primed, lines[:at], cp, lines[at] if at < len(lines) else None)
        out.append({"continuation": None if state is None else state.continuation, "tracker": tracker_view(primed, [])})
    return [json.dumps(item, ensure_ascii=False) for item in out]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--lines", type=int, default=6000, help="program lines each profile is walked over")
    parser.add_argument("--seed", type=int, default=20261205)
    parser.add_argument("--show", type=int, default=3, help="differences printed per profile")
    parser.add_argument("--only", default="", help="only the effective files whose name contains this")
    args = parser.parse_args()

    binary = rust_binary()
    all_programs = programs()
    effective = helpers.RESOLVED_DIR / "effective"
    differing = 0
    walked = 0
    total = 0
    for path in sorted(effective.glob("*/*.json")):
        name = path.relative_to(effective).as_posix()
        if args.only not in name:
            continue
        entry = helpers.load_json(path)
        profile = entry["profile"]
        codes = helpers.resolved_codes(entry["codes"])
        rng = random.Random("%d:%s" % (args.seed, name))
        lines = lines_for(path.parent.name, all_programs, rng, args.lines)
        prime = sorted({0, len(lines)} | {rng.randrange(len(lines) + 1) for _ in range(12)})
        with tempfile.TemporaryDirectory() as folder:
            document = Path(folder) / "document.json"
            document.write_text(
                json.dumps({"profile": profile, "codes": codes, "lines": lines, "prime": prime}, ensure_ascii=False),
                encoding="utf-8",
            )
            run = subprocess.run([str(binary), "modal-dump", str(document)], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        if run.returncode != 0:
            print("%s: the Rust side failed: %s" % (name, run.stderr.decode("utf-8", "replace").strip()))
            differing += 1
            continue
        rust = run.stdout.decode("utf-8").split("\n")[:-1]
        python = python_dump(profile, codes, lines, prime)
        walked += 1
        total += len(lines)
        bad = [i for i, (ours, theirs) in enumerate(zip(rust, python)) if ours != theirs]
        if len(rust) != len(python):
            print("%s: %d lines from Rust, %d from Python" % (name, len(rust), len(python)))
            bad = bad or [min(len(rust), len(python))]
        if not bad:
            print("%s: equal (%d lines)" % (name, len(lines)), flush=True)
            continue
        differing += 1
        print("%s: %d of %d lines differ" % (name, len(bad), len(python)), flush=True)
        for i in bad[: args.show]:
            ours = json.loads(rust[i]) if i < len(rust) else {}
            theirs = json.loads(python[i]) if i < len(python) else {}
            where = "the head" if i == 0 else "line %d %r" % (i, lines[i - 1]) if i <= len(lines) else "tail %d" % (i - len(lines))
            print("  %s" % where)
            for key in sorted(set(ours) | set(theirs)):
                if ours.get(key) != theirs.get(key):
                    a, b = ours.get(key), theirs.get(key)
                    if isinstance(a, dict) and isinstance(b, dict):
                        for inner in sorted(set(a) | set(b)):
                            if a.get(inner) != b.get(inner):
                                print("    %s.%s\n      rust   %s\n      python %s" % (key, inner, json.dumps(a.get(inner))[:600], json.dumps(b.get(inner))[:600]))
                    else:
                        print("    %s\n      rust   %s\n      python %s" % (key, json.dumps(a)[:600], json.dumps(b)[:600]))
    print("%d profiles, %d lines walked, %d profiles differ" % (walked, total, differing))
    return 1 if differing or not walked else 0


if __name__ == "__main__":
    sys.exit(main())
