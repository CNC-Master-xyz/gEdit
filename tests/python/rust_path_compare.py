"""Compares the Rust port's path tracker with Python's, line by line.

Run from the repository root::

    python -m tests.python.rust_path_compare
    python -m tests.python.rust_path_compare --lines 20000 --only okuma --variants all

For every effective profile of ``tests/fixtures/resolved/effective`` (the profile, its code
database and its machine: the context a command gets), the fixture programs are walked as
one long program by ``_nc_path.PathTracker`` and by ``path.rs`` (``gedit-nc path-dump``), and
after **every** line the two must say the same:

* everything the ``Step`` of the line holds: its kind, the codes, the calls, the moves, the
  words and the reads (a token is its place in the line), the positions before and after,
  the pole, the arc (with ``arc_extremes`` and ``arc_radii`` of it), the polar move, the
  cycle, the units, every event with its extra members, the levels and the flow events;
* the tracker's own state: ``pos``, ``pole``, ``last_polar``, ``report_units``, the values
  the single passes share, ``cycle_levels``, what the flow holds, and what ``whole_pass``,
  ``pass_motion``, ``pass_taper``, ``word_cycle`` and ``plane_axes`` answer after the line.

Before the lines: what ``PathAxes`` and the tracker read from the profile and the database.

The lines: the profile's own fixture programs first, then programs of the other dialects,
then lines with small random changes, up to ``--lines``. Before them, every golden of the
commands that walk a path (extents, expand_cycles, statistics, translate, rotate, mirror) is
walked with the context it runs with, and their programs are among "the other dialects" of
the long walks. The first lines of a walk (a random
number of them) are priming lines (``record`` false). Each profile is walked with one of the
three ways the commands construct a tracker (``reach``/``flow``), or with all three
(``--variants all``). A line Python raises on is left out of the walk and counted apart.

Builds the Rust binary first (``GEDIT_NC_BIN`` names another one). Exit code 0 when nothing
differs. Not a test module.
"""

from __future__ import annotations

import argparse
import json
import random
import subprocess
import sys
import tempfile
from pathlib import Path

from tests.python import helpers
from tests.python.rust_lex_compare import rust_binary, usable
from tests.python.rust_modal_compare import lines_for, programs

gedit_nc = helpers.import_gedit_nc()
import _nc_path  # noqa: E402

#: How a command constructs its tracker: (reach, flow).
VARIANTS = [(True, True), (False, True), (False, False)]


def dec(value):
    return None if value is None else str(value)


def positions(table):
    return [[axis, dec(value)] for axis, value in table.items()]


def readings(found):
    return [[r.get("preset"), r.get("label"), r.get("value")] for r in found]


def pair(found):
    return [dec(found[0]), dec(found[1])]


def event(item):
    if isinstance(item, _nc_path.Reach):
        return ["reach", item.axis, dec(item.value), item.line]
    extra = None
    if item.extra is not None:
        extra = dict(item.extra)
        if "readings" in extra:
            extra["readings"] = readings(extra["readings"])
    return ["unknown", item.kind, list(item.axes), item.line, item.detail, item.key, extra]


def arc(found):
    if found is None:
        return None
    return [
        found.line,
        list(found.plane),
        found.direction,
        found.form,
        pair(found.centre),
        pair(found.start),
        pair(found.end),
        found.full,
        None if found.sweep is None else repr(found.sweep),
        [[axis, dec(a), dec(b)] for axis, (a, b) in found.helix.items()],
        [[axis, dec(value)] for axis, value in _nc_path.arc_extremes(found)],
        pair(_nc_path.arc_radii(found)),
    ]


def pass_length(found):
    if found is None:
        return None
    value, word, why, read = found
    return [dec(value), word, why, None if read is None else readings(read)]


def head_of(tracker):
    axes = tracker.axes
    flow = tracker.flow
    return {
        "turningPlane": tracker.turning_plane,
        "order": list(axes.order),
        "twins": [list(item) for item in axes.twins.items()],
        "angular": sorted(axes.angular),
        "diameterWords": sorted(axes.diameter_words),
        "latheColumn": axes.lathe_column,
        "centreWords": sorted(axes.centre_words),
        "centreIncremental": axes.centre_incremental,
        "codeHeads": sorted(tracker.code_heads),
        "allHeads": sorted(tracker.all_heads),
        "flowHeads": sorted(flow.heads),
        "labelHeads": sorted(flow.label_heads),
        "jumps": flow.jumps,
        "rotaryCodes": flow.rotary_codes,
        "rotary": list(flow.rotary),
    }


def view(tracker, step):
    place = {id(token): i for i, token in enumerate(step.tokens)}
    state = tracker.interp.state
    entries = [entry for entry, _, _ in step.entries]
    polar = step.polar
    motion = tracker.pass_motion(state, entries)
    return {
        "line": step.line,
        "kind": step.kind,
        "tokens": len(step.tokens),
        "masked": step.masked,
        "entries": [[entry.get("code"), code, kind] for entry, code, kind in step.entries],
        "unknownCodes": list(step.unknown_codes),
        "calls": [place[id(token)] for token in step.calls],
        "moves": [[axis, place[id(token)]] for axis, token in step.moves],
        "words": [[address, place[id(token)]] for address, token in step.words.items()],
        "reads": [
            [r.axis, place[id(r.token)], r.address, r.incremental, r.function, dec(r.value), r.reading, r.unknown]
            for r in step.reads
        ],
        "before": positions(step.before),
        "after": positions(step.after),
        "pole": positions(step.pole),
        "arc": arc(step.arc),
        "polar": None
        if polar is None
        else [polar.line, list(polar.plane), pair(polar.pole), dec(polar.radius), dec(polar.angle), polar.arc],
        "cycle": step.cycle,
        "units": step.units,
        "events": [event(item) for item in step.events],
        "poleLine": step.pole_line,
        "unsure": sorted(step.unsure),
        "unwritten": sorted(step.unwritten),
        "levels": sorted(step.levels),
        "flow": [[e.kind, e.line, list(e.axes), e.detail] for e in step.flow],
        "tracker": {
            "pos": positions(tracker.pos),
            "pole": positions(tracker.pole),
            "lastPolar": None if tracker.last_polar is None else pair(tracker.last_polar),
            "reportUnits": tracker.report_units,
            "unitsSwitched": tracker.units_switched,
            "called": tracker.called,
            "unstated": sorted(tracker.unstated),
            "poleLine": tracker.pole_line,
            "firstRecorded": tracker.first_recorded,
            "levels": sorted(tracker.levels),
            "passLengths": [[address, pass_length(found)] for address, found in tracker.pass_lengths.items()],
            "passEnd": positions(tracker.pass_end),
            "passForeign": [list(item) for item in tracker.pass_foreign.items()],
            "passUnknown": tracker.pass_unknown,
            "cycleLevels": [list(item) for item in sorted(tracker.cycle_levels.items())],
            "recording": tracker.flow.recording,
            "flowUnsure": sorted(tracker.flow.unsure),
            "flowUnwritten": sorted(tracker.flow.unwritten),
            "wholePass": tracker.whole_pass(state, entries),
            "passMotion": motion.get("code") if isinstance(motion, dict) else None,
            "passTaper": pass_length(tracker.pass_taper("r")),
            "wordCycle": tracker.word_cycle(state, step.moves),
            "planeAxes": tracker.plane_axes(state.get("plane")),
        },
    }


class Raised(Exception):
    def __init__(self, at, error):
        Exception.__init__(self, "line %d: %r" % (at + 1, error))
        self.at = at
        self.error = error


def python_dump(context, lines, prime, reach, flow):
    """What ``gedit-nc path-dump`` writes, from ``_nc_path``: one JSON text per output line."""
    cp = gedit_nc.compile_profile(context["profile"])
    tracker = _nc_path.PathTracker(context, cp, reach=reach, flow=flow)
    out = [head_of(tracker)]
    state = None
    for at, line in enumerate(lines):
        try:
            state, step = tracker.line(line, at + 1, state, at + 1 > prime)
            out.append(view(tracker, step))
        except Exception as error:  # noqa: BLE001 - whatever Python raises is counted apart
            raise Raised(at, error)
    return [json.dumps(item, ensure_ascii=False) for item in out]


class Tally:
    def __init__(self, binary, show):
        self.binary = binary
        self.show = show
        self.differing = self.walked = self.total = self.raised = 0

    def walk(self, label, context, lines, prime, reach, flow, quiet=False):
        """Walks ``lines`` on both sides and prints where the two differ."""
        lines = list(lines)
        python = None
        for _ in range(200):
            try:
                python = python_dump(context, lines, prime, reach, flow)
                break
            except Raised as found:
                self.raised += 1
                print("%s: Python raises, line left out: %s %r" % (label, found, lines[found.at]), flush=True)
                del lines[found.at]
        if python is None:
            print("%s: Python keeps raising" % label)
            self.differing += 1
            return
        with tempfile.TemporaryDirectory() as folder:
            document = Path(folder) / "document.json"
            document.write_text(
                json.dumps({"context": context, "lines": lines, "prime": prime, "reach": reach, "flow": flow}, ensure_ascii=False),
                encoding="utf-8",
            )
            run = subprocess.run([str(self.binary), "path-dump", str(document)], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        if run.returncode != 0:
            print("%s: the Rust side failed: %s" % (label, run.stderr.decode("utf-8", "replace").strip()[-800:]))
            self.differing += 1
            return
        rust = run.stdout.decode("utf-8").split("\n")[:-1]
        self.walked += 1
        self.total += len(lines)
        bad = [i for i, (ours, theirs) in enumerate(zip(rust, python)) if ours != theirs]
        if len(rust) != len(python):
            print("%s: %d lines from Rust, %d from Python" % (label, len(rust), len(python)))
            bad = bad or [min(len(rust), len(python))]
        if not bad:
            if not quiet:
                print("%s: equal (%d lines, %d priming)" % (label, len(lines), prime), flush=True)
            return
        self.differing += 1
        print("%s: %d of %d lines differ" % (label, len(bad), len(python)), flush=True)
        for i in bad[: self.show]:
            ours = json.loads(rust[i]) if i < len(rust) else {}
            theirs = json.loads(python[i]) if i < len(python) else {}
            where = "the head" if i == 0 else "line %d %r" % (i, lines[i - 1])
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


def golden_walks():
    """The goldens of the commands that walk a path, each with the effective profile, codes
    and machine of its ``case.json``: ``(label, context, lines, number of priming lines)``."""
    out = []
    for script in ("extents", "expand_cycles", "statistics", "translate", "rotate", "mirror"):
        root = helpers.SCRIPT_FIXTURES_DIR / script
        for directory in sorted(p for p in root.iterdir() if p.is_dir() and (p / "input.nc").is_file()):
            options = helpers.load_json(directory / "case.json") if (directory / "case.json").is_file() else {}
            profile_id = options.get("profile") or helpers.DEFAULT_PROFILE_ID
            try:
                if isinstance(options.get("machine"), dict):
                    effective = helpers.effective_context(golden=directory / "case.json")
                else:
                    effective = helpers.effective_context(profile_id)
            except (AssertionError, SystemExit, KeyError, OSError):
                effective = helpers.effective_context(profile_id)
            context = {"profile": effective["profile"], "codes": effective["codes"], "machine": dict(effective["machine"])}
            above = []
            if (directory / "preceding.nc").is_file():
                above = helpers.read_lines(directory / "preceding.nc")
                if above and above[-1] == "":
                    above.pop()
            lines = above + helpers.read_lines(directory / "input.nc")
            if all(usable(line) for line in lines):
                out.append(("%s/%s" % (script, directory.name), context, lines, len(above)))
    return out


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--lines", type=int, default=6000, help="program lines each profile is walked over")
    parser.add_argument("--seed", type=int, default=20261205)
    parser.add_argument("--show", type=int, default=3, help="differences printed per profile")
    parser.add_argument("--only", default="", help="only the effective files and the goldens whose name contains this")
    parser.add_argument("--variants", default="one", choices=["one", "all"], help="one way to construct the tracker per profile, or all three")
    args = parser.parse_args()

    tally = Tally(rust_binary(), args.show)
    goldens = [walk for walk in golden_walks() if args.only in walk[0]]
    for label, context, lines, prime in goldens:
        for reach, flow in VARIANTS:
            tally.walk("%s reach=%d flow=%d" % (label, reach, flow), context, lines, prime, reach, flow, quiet=True)
    print("%d goldens of the commands walked, each three ways" % len(goldens), flush=True)

    all_programs = programs()
    # The programs of the goldens too: they are written for what the tracker reads.
    all_programs += [("scripts/" + label, [line for line in lines if usable(line)]) for label, _, lines, _ in golden_walks() if lines]
    effective = helpers.RESOLVED_DIR / "effective"
    for index, path in enumerate(sorted(effective.glob("*/*.json"))):
        name = path.relative_to(effective).as_posix()
        if args.only not in name:
            continue
        entry = helpers.load_json(path)
        context = {"profile": entry["profile"], "codes": helpers.resolved_codes(entry["codes"])}
        if isinstance(entry.get("machine"), dict):
            context["machine"] = entry["machine"]
        variants = VARIANTS if args.variants == "all" else [VARIANTS[index % len(VARIANTS)]]
        for reach, flow in variants:
            rng = random.Random("%d:%s:%d%d" % (args.seed, name, reach, flow))
            lines = lines_for(path.parent.name, all_programs, rng, args.lines)
            prime = rng.choice([0, 0, rng.randrange(40), rng.randrange(max(1, len(lines) // 4))])
            tally.walk("%s reach=%d flow=%d" % (name, reach, flow), context, lines, prime, reach, flow)
    print("%d walks, %d lines walked, %d walks differ, %d lines Python raised on" % (tally.walked, tally.total, tally.differing, tally.raised))
    return 1 if tally.differing or not tally.walked else 0


if __name__ == "__main__":
    sys.exit(main())
