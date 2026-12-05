"""Compares the Rust port's drilling-cycle expansion with Python's, line by line.

Run from the repository root::

    python -m tests.python.rust_cycles_compare
    python -m tests.python.rust_cycles_compare --lines 4000 --only klartext --show 5

A program is walked by ``_nc_path.PathTracker`` and ``_nc_cycles.holes_of`` is asked after
**every** line (the priming lines above a selection too), exactly as ``extents.py``,
``expand_cycles.py`` and ``time_estimate.py`` do; ``cycles.rs`` does the same in
``gedit-nc cycles-dump``. After every line the two must say the same:

* the holes of the line (every field of ``Hole`` and of its ``HoleMove`` s, numbers as exact
  text) and its refusals (every field of ``CycleRefusal``);
* ``last_read(tracker)`` (every field of ``CycleRead``; a token of the block is its place in
  the line, a word a value was read from is the token itself);
* ``call_of``, ``straight_code`` for a rapid and a feed, and for every code of the line
  ``expand_of``, ``dwell_form_of``, ``cycle_return_of``, ``roles_of`` and
  ``needs_peck_values``;
* what the expansion keeps on the tracker from line to line (the memory of the walk).

Before the lines: ``machine_motion`` and ``machine_limits`` of the context.

The walks: every golden of ``expand_cycles``, ``extents``, ``statistics`` (``time_estimate``)
and ``translate`` with the context its unittest runs it with (the lines above a selection
first, as priming lines), with several peck values and the three ways the commands construct
a tracker; then, for every effective profile, the fixture programs (``lines_for``), the cycle
goldens and mutated copies of them (so that the refusals are reached), with the peck values
empty, set in millimetres, set in inches and those of the extents, and with and without a
``machine.motion`` / ``machine.limits`` block. A line Python raises on is left out of the
walk and counted apart.

Builds nothing: ``GEDIT_NC_BIN`` names the binary (default: the crate's release build).
Exit code 0 when nothing differs. Not a test module.
"""

from __future__ import annotations

import argparse
import collections
import json
import random
import re
import subprocess
import sys
import tempfile
from decimal import Decimal
from pathlib import Path

from tests.python import helpers
from tests.python.rust_lex_compare import rust_binary, usable
from tests.python.rust_modal_compare import lines_for, programs
from tests.python.rust_scripts_compare import golden_runs

gedit_nc = helpers.import_gedit_nc()
import _nc_cycles  # noqa: E402
import _nc_path  # noqa: E402

#: How a command constructs its tracker: (reach, flow): extents, expand_cycles, time_estimate.
VARIANTS = [(True, True), (False, True), (False, False)]
#: Peck values (retract, clearance): none, millimetres, inches, the extents' own, odd ones.
PECKS = [
    (None, None),
    ("0.5", "1"),
    ("0.02", "0.04"),
    ("0", "0.001"),
    ("0.01968503937007874015748031496", None),
    (None, "0.03937007874015748031496062992"),
]
MOTION = {"units": "mm", "rapid": {"X": 30000, "Y": 30000, "Z": 20000}, "peckRetract": 0.5, "peckClearance": 1}
LIMITS = {"axes": {"X": {"min": -10, "max": 100}, "Z": {"min": -50, "max": "5"}}, "spindle": {"maxSpeed": 3000}}
#: The scripts whose goldens are walked, and the unittest module that knows their context.
GOLDEN_SCRIPTS = ("expand_cycles", "extents", "time_estimate", "translate")


def dec(value):
    return None if value is None else str(value)


def dpairs(table):
    return [[key, str(value)] for key, value in table.items()]


def tok(token):
    if token is None:
        return None
    value = getattr(token, "value", None)
    return [token.kind, token.text, token.address, token.value_text, value.raw if value is not None else None, bool(token.incremental)]


def hole_view(hole):
    return [
        hole.line,
        hole.code,
        hole.kind,
        dpairs(hole.position),
        str(hole.start),
        dpairs(hole.levels),
        [[m.kind, dpairs(m.to), m.feed, m.feed_role, dec(m.seconds), m.dwell, m.step] for m in hole.moves],
        dpairs(hole.end),
    ]


def read_view(read, step):
    if read is None:
        return None
    place = {id(token): i for i, token in enumerate(step.tokens)}
    return [
        read.line,
        read.code,
        read.entry.get("code"),
        read.schema,
        read.form,
        [[role, tok(token)] for role, token in read.words.items()],
        read.units,
        read.incremental,
        read.distance,
        read.call,
        sorted(place[i] for i in read.removed),
        [place[id(t)] for t in read.own],
        read.keep_block,
        [place[id(t)] for t in read.plane_words],
        read.approach,
        read.feed,
        read.spindle,
        tok(read.level_token),
        read.first_line,
    ]


def data_view(data):
    if data is None:
        return None
    return [data[0], data[1], [[address, tok(token)] for address, token in data[2].items()]]


def memory_view(tracker):
    memory = getattr(tracker, "_nc_cycles_memory", None)
    if memory is None:
        return None
    return {
        "z": dec(memory.z),
        "zToken": tok(memory.z_token),
        "shift": dpairs(memory.shift),
        "initial": dec(memory.initial),
        "initialToken": tok(memory.initial_token),
        "comp": memory.comp_on,
        "straight": list(memory.straight),
        "words": [[address, tok(token), line] for address, (token, line) in memory.words.items()],
        "mcall": None if memory.mcall is None else [data_view(memory.mcall[:3]), sorted(memory.mcall[3])],
        "defined": data_view(memory.defined),
        "defining": data_view(memory.defining),
    }


def entry_view(entry):
    expand = _nc_cycles.expand_of(entry)
    return [
        entry.get("code"),
        expand,
        _nc_cycles.dwell_form_of(entry),
        _nc_cycles.cycle_return_of(entry),
        [[address, role] for address, role in _nc_cycles.roles_of(entry).items()],
        list(_nc_cycles.needs_peck_values(expand)),
    ]


def code_of(entry):
    return entry.get("code") if isinstance(entry, dict) else None


class Raised(Exception):
    def __init__(self, at, error):
        Exception.__init__(self, "line %d: %r" % (at + 1, error))
        self.at = at
        self.error = error


def peck_values(pecks):
    return _nc_cycles.PeckValues(
        retract=Decimal(pecks[0]) if pecks[0] is not None else None,
        clearance=Decimal(pecks[1]) if pecks[1] is not None else None,
    )


def python_dump(context, lines, prime, reach, flow, pecks, reasons):
    """What ``gedit-nc cycles-dump`` writes, from ``_nc_cycles``: one JSON text per output line."""
    cp = gedit_nc.compile_profile(context["profile"])
    out = [{"motion": _nc_cycles.machine_motion(context), "limits": _nc_cycles.machine_limits(context)}]
    tracker = _nc_path.PathTracker(context, cp, reach=reach, flow=flow)
    values = peck_values(pecks)
    state = None
    found = collections.Counter()
    for at, line in enumerate(lines):
        try:
            state, step = tracker.line(line, at + 1, state, at + 1 > prime)
            holes, refusals = _nc_cycles.holes_of(step, tracker, values, context)
            for refusal in refusals:
                found[refusal.reason] += 1
            out.append(
                {
                    "line": step.line,
                    "holes": [hole_view(hole) for hole in holes],
                    "refusals": [[r.line, r.reason, r.written, r.detail] for r in refusals],
                    "read": read_view(_nc_cycles.last_read(tracker), step),
                    "call": _nc_cycles.call_of(step, tracker.interp),
                    "straight": [code_of(_nc_cycles.straight_code(tracker, motion)) for motion in ("rapid", "feed")],
                    "entries": [entry_view(entry) for entry, _, _ in step.entries],
                    "memory": memory_view(tracker),
                }
            )
        except Exception as error:  # noqa: BLE001 - whatever Python raises is counted apart
            raise Raised(at, error)
    reasons.update(found)
    return [json.dumps(item, ensure_ascii=False) for item in out]


class Tally:
    def __init__(self, binary, show):
        self.binary = binary
        self.show = show
        self.differing = self.walked = self.total = self.raised = 0
        self.holes = 0
        self.reasons = collections.Counter()

    def walk(self, label, context, lines, prime, reach, flow, pecks, quiet=False):
        """Walks ``lines`` on both sides and prints where the two differ."""
        lines = list(lines)
        python = None
        for _ in range(200):
            try:
                python = python_dump(context, lines, prime, reach, flow, pecks, self.reasons)
                break
            except Raised as found:
                self.raised += 1
                print("%s: Python raises, line left out: %s %r" % (label, found, lines[found.at]), flush=True)
                del lines[found.at]
                prime = min(prime, len(lines))
        if python is None:
            print("%s: Python keeps raising" % label)
            self.differing += 1
            return
        with tempfile.TemporaryDirectory() as folder:
            document = Path(folder) / "document.json"
            document.write_text(
                json.dumps(
                    {"context": context, "lines": lines, "prime": prime, "reach": reach, "flow": flow, "pecks": list(pecks)},
                    ensure_ascii=False,
                ),
                encoding="utf-8",
            )
            run = subprocess.run([str(self.binary), "cycles-dump", str(document)], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        if run.returncode != 0:
            print("%s: the Rust side failed: %s" % (label, run.stderr.decode("utf-8", "replace").strip()[-800:]))
            self.differing += 1
            return
        rust = run.stdout.decode("utf-8").split("\n")[:-1]
        self.walked += 1
        self.total += len(lines)
        self.holes += sum(len(json.loads(text).get("holes") or []) for text in python[1:])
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
                        print("    %s\n      rust   %s\n      python %s" % (key, json.dumps(a)[:800], json.dumps(b)[:800]))


# ---------------------------------------------------------------------------
# The walks
# ---------------------------------------------------------------------------


def golden_walks():
    """The goldens of the commands that use ``_nc_cycles`` (and translate), each with the context
    its unittest runs it with: ``(label, profile id, context, lines, number of priming lines)``."""
    out = []
    for script in GOLDEN_SCRIPTS:
        for name, context, text in golden_runs(script):
            scope = context.get("input") if isinstance(context.get("input"), dict) else {}
            above = list(scope.get("precedingLines") or []) if scope.get("scope") == "selection" else []
            body = text.split("\n")
            if body and body[-1] == "":
                body.pop()
            lines = above + body
            if not all(usable(line) for line in lines):
                continue
            profile = context.get("profile") if isinstance(context.get("profile"), dict) else {}
            out.append(("%s/%s" % (script, name), str(profile.get("id") or ""), context, lines, len(above)))
    return out


def with_machine(context, motion, limits):
    """The context with a ``machine.motion`` and a ``machine.limits`` block, or without them."""
    context = dict(context)
    machine = dict(context.get("machine") or {}) if isinstance(context.get("machine"), dict) else {}
    machine.pop("motion", None)
    machine.pop("limits", None)
    if motion is not None:
        machine["motion"] = motion
    if limits is not None:
        machine["limits"] = limits
    context["machine"] = machine
    return context


# -- mutated cycle lines ----------------------------------------------------------

_NUMBER = re.compile(r"[-+]?(?:\d+\.?\d*|\.\d+)")
_CYCLE_HINT = re.compile(r"G\s*0*(7[346]|8\d|9[89])\b|CYCL|CYCLE|MCALL|\bQ\d+\s*=|M99|M89|HOLES|\bK\d|\bR-?\d", re.I)
_G_CYCLE = re.compile(r"\bG0*(73|74|76|8\d|98|99)\b")
_CYCLE_NAME = re.compile(r"\bCYCLE\d+")
_CYCL_DEF = re.compile(r"(CYCL\s+DEF\s+)(\d+)")
NUMBERS = ["0", "-0", "0.", "1", "-1", "2.5", "-2.5", "100", "-100", "0.0001", "10000", "1E3", "#1", "[#1+2]", "R1", "", "5.", "-5.", "25.4", "3", "4", "0.5", "-0.", "99999", "1.5"]
INSERTS = [
    "K0", "K3", "K2", "K10001", "K1.5", "L2", "P500", "P0", "Q0", "Q-2.", "Q3.", "F0", "F-5.", "F200.", ",D1.", "I2.",
    "G43 H1", "G1", "G0", "G2", "G91", "G90", "G98", "G99", "G17", "G18", "G19", "G41 D1", "G40", "M3", "M4", "M5",
    "M8", "M19", "S1000", "M98 P100", "X#1", "Z[#2+1]", "R#3", "X10.", "Y-5.", "Z-30.", "R5.", "R-50.", "Z5.", "G80",
    "G68 X0 Y0 R30", "G69", "G20", "G21", "T1 M6", "H1", "D1", "GOTO 10", "RL", "R0", "FMAX", "F AUTO", "M99", "M89",
    "CYCL CALL", "X+10", "Y+20", "Z+5", "IX+5", "Q200=2", "Q201=-10", "Q206=0", "Q208=0", "Q211=0.5", "Q395=1",
    "MCALL", "CYCLE81(10,0,2,-5)", "CYCLE83(10,0,2,-20,,-5,,3,0,0,1,0)", "CYCLE86(10,0,2,-5,,1,3,1,1,1,0)",
    "HOLES1(20,20,0,0,10,4)", "SDIR=4", "AC(5)", "IC(2)", "DIAMON", "G64", "TRANS X5", "ROT RPL=30", "G500",
]
CYCLE_CODES = ["G73", "G74", "G76", "G81", "G82", "G83", "G84", "G85", "G86", "G87", "G88", "G89", "G98", "G99", "G80"]
CYCLE_NAMES = ["CYCLE81", "CYCLE82", "CYCLE83", "CYCLE84", "CYCLE85", "CYCLE86", "CYCLE87", "CYCLE88", "CYCLE89", "CYCLE840", "HOLES1", "CYCLE800"]
CYCL_NUMBERS = ["200", "201", "202", "203", "204", "205", "206", "207", "208", "209", "220", "221", "240", "17", "1"]


def mutate_args(line, rng):
    """One argument of a call changed, dropped, emptied or added."""
    open_at = line.find("(")
    close_at = line.rfind(")")
    if open_at < 0 or close_at < open_at:
        return line
    args = line[open_at + 1 : close_at].split(",")
    op = rng.randrange(4)
    i = rng.randrange(len(args))
    if op == 0:
        args[i] = rng.choice(NUMBERS)
    elif op == 1 and len(args) > 1:
        del args[i]
    elif op == 2:
        args[i] = ""
    else:
        args.insert(i, rng.choice(NUMBERS))
    return line[: open_at + 1] + ",".join(args) + line[close_at:]


def mutate_line(line, rng):
    op = rng.randrange(10)
    if op <= 2:
        numbers = list(_NUMBER.finditer(line))
        if numbers:
            m = rng.choice(numbers)
            return line[: m.start()] + rng.choice(NUMBERS) + line[m.end() :]
    if op == 3:
        parts = line.split(" ")
        if len(parts) > 1:
            del parts[rng.randrange(len(parts))]
            return " ".join(parts)
    if op == 4:
        parts = line.split(" ")
        parts.insert(rng.randrange(len(parts) + 1), rng.choice(INSERTS))
        return " ".join(parts)
    if op == 5:
        return rng.choice(["/", "/N5 ", "N7 "]) + line
    if op == 6 and _G_CYCLE.search(line):
        return _G_CYCLE.sub(lambda m: rng.choice(CYCLE_CODES), line, count=1)
    if op == 7 and _CYCLE_NAME.search(line):
        return _CYCLE_NAME.sub(lambda m: rng.choice(CYCLE_NAMES), line, count=1)
    if op == 7 and _CYCL_DEF.search(line):
        return _CYCL_DEF.sub(lambda m: m.group(1) + rng.choice(CYCL_NUMBERS), line, count=1)
    if op == 8 and "(" in line:
        return mutate_args(line, rng)
    return line + " " + rng.choice(INSERTS)


def mutated_program(program, rng):
    """A cycle program with one to three of its lines changed, dropped, doubled or added."""
    lines = list(program)
    if not lines:
        return lines
    for _ in range(rng.randrange(1, 4)):
        hinted = [i for i, line in enumerate(lines) if _CYCLE_HINT.search(line)]
        i = rng.choice(hinted) if hinted and rng.random() < 0.85 else rng.randrange(len(lines))
        op = rng.randrange(8)
        if op == 0 and len(lines) > 1:
            del lines[i]
        elif op == 1:
            lines.insert(i, lines[i])
        elif op == 2:
            lines.insert(i, rng.choice(INSERTS))
        else:
            lines[i] = mutate_line(lines[i], rng)
    return [line for line in lines if usable(line)]


def cycle_lines(profile_id, goldens, rng, count):
    """The cycle goldens of the profile's dialect (and some of the others), whole and mutated."""
    family = profile_id.split("-")[0]
    own = [lines for _, pid, _, lines, _ in goldens if pid == profile_id or pid.split("-")[0] == family]
    others = [lines for _, pid, _, lines, _ in goldens if lines not in own]
    out = []
    for program in own:
        out.extend(program)
    for program in rng.sample(others, min(3, len(others))):
        out.extend(program)
    pool = own or others
    for _ in range(count):
        out.extend(mutated_program(rng.choice(pool), rng))
    return out


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--lines", type=int, default=2500, help="fixture lines each profile walk takes (before the cycle programs)")
    parser.add_argument("--mutations", type=int, default=60, help="mutated cycle programs per profile walk")
    parser.add_argument("--seed", type=int, default=20261205)
    parser.add_argument("--show", type=int, default=3, help="differences printed per walk")
    parser.add_argument("--only", default="", help="only the effective files and the goldens whose name contains this")
    parser.add_argument("--no-goldens", action="store_true")
    parser.add_argument("--no-profiles", action="store_true")
    args = parser.parse_args()

    tally = Tally(rust_binary(), args.show)
    goldens = golden_walks()
    if not args.no_goldens:
        chosen = [walk for walk in goldens if args.only in walk[0]]
        for number, (label, _, context, lines, prime) in enumerate(chosen):
            runs = [(VARIANTS[(number + k) % 3], pecks, k % 2 == 1) for k, pecks in enumerate(PECKS)]
            runs += [(variant, PECKS[1], False) for variant in VARIANTS]
            for (reach, flow), pecks, machine in runs:
                walked = with_machine(context, MOTION, LIMITS) if machine else context
                tally.walk("%s reach=%d flow=%d pecks=%s machine=%d" % (label, reach, flow, pecks, machine), walked, lines, prime, reach, flow, pecks, quiet=True)
        print("%d goldens walked, %d ways each" % (len(chosen), len(PECKS) + len(VARIANTS)), flush=True)

    if not args.no_profiles:
        all_programs = programs()
        all_programs += [("scripts/" + label, [line for line in lines if usable(line)]) for label, _, _, lines, _ in goldens if lines]
        effective = helpers.RESOLVED_DIR / "effective"
        for index, path in enumerate(sorted(effective.glob("*/*.json"))):
            name = path.relative_to(effective).as_posix()
            if args.only not in name:
                continue
            entry = helpers.load_json(path)
            context = {"profile": entry["profile"], "codes": helpers.resolved_codes(entry["codes"])}
            if isinstance(entry.get("machine"), dict):
                context["machine"] = entry["machine"]
            for k, pecks in enumerate(PECKS[:4]):
                reach, flow = VARIANTS[(index + k) % 3]
                rng = random.Random("%d:%s:%d" % (args.seed, name, k))
                lines = lines_for(path.parent.name, all_programs, rng, args.lines)
                lines += cycle_lines(path.parent.name, goldens, rng, args.mutations)
                prime = rng.choice([0, 0, rng.randrange(40), rng.randrange(max(1, len(lines) // 4))])
                walked = with_machine(context, MOTION if k % 2 else None, LIMITS if k >= 2 else None)
                tally.walk("%s reach=%d flow=%d pecks=%s" % (name, reach, flow, pecks), walked, lines, prime, reach, flow, pecks)

    print("%d walks, %d lines walked, %d holes, %d walks differ, %d lines Python raised on" % (tally.walked, tally.total, tally.holes, tally.differing, tally.raised))
    reached = [key for key in _nc_cycles.REASONS if tally.reasons.get(key)]
    missing = [key for key in _nc_cycles.REASONS if not tally.reasons.get(key)]
    print("reasons reached: %s" % ", ".join("%s %d" % (key, tally.reasons[key]) for key in reached))
    print("reasons not reached: %s" % (", ".join(missing) or "none"))
    return 1 if tally.differing or not tally.walked else 0


if __name__ == "__main__":
    sys.exit(main())
