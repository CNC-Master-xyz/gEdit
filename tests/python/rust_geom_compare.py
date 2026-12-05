"""Compares the Rust port's ``geom.rs`` with Python's ``_nc_geom``, block by block.

Run from the repository root::

    python -m tests.python.rust_geom_compare
    python -m tests.python.rust_geom_compare --lines 4000 --only fanuc-lathe

For every effective profile of ``tests/fixtures/resolved/effective`` (the profile, its code
database and its machine: the context a command gets), the fixture programs are walked as one
long program by ``_nc_path.PathTracker`` and by ``path.rs`` (``gedit-nc geom-dump``), once for
each of five operations: a Translate, a Rotate by 90 degrees, a Rotate by 30 degrees, a Mirror
and a LatheZMirror. After **every** line the two must say the same of the block, in the order a
run asks it (``_nc_run.PlaneRun.judge``):

* ``roles_of``: every word's token (its place in the line, text, start and end), role, axis,
  number class and the code of its entry;
* ``refusals_of`` and then, after ``observe``, ``notes_of``, with the operation of the walk;
* for every word: ``read_word`` (the value and the readings), ``transform`` of the value read
  (a vector role gets its axis, and beside X or Y the other one at 2.5) and ``affects``.

Before the lines of each walk: the operation's name, ``is_exact`` and
``counter_spindle_y_turns`` of the context.

The lines: before the profiles, every golden of translate, rotate and mirror is walked with the
context it runs with; then for each profile its own fixture programs, programs of the other
dialects (the goldens' programs among them), and lines with small random changes, up to
``--lines``. The first lines of a walk (a random number of them) are priming lines (``record``
false). A line Python raises on is left out of the walk and counted apart.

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
from decimal import Decimal
from pathlib import Path

from tests.python import helpers
from tests.python.rust_lex_compare import rust_binary, usable
from tests.python.rust_modal_compare import lines_for, programs
from tests.python.rust_path_compare import golden_walks

gedit_nc = helpers.import_gedit_nc()
import _nc_geom  # noqa: E402
import _nc_modal  # noqa: E402
import _nc_path  # noqa: E402


class _Sorted(frozenset):
    """A frozenset that iterates in sorted order."""

    def __iter__(self):
        return iter(sorted(frozenset.__iter__(self)))


def _sorted_turning(turning):
    def wrapped(self, linear):
        return _Sorted(turning(self, linear))

    return wrapped


# ``RotaryState.turning`` is a frozenset of axis names, so the first rotary axis ``refusals_of``
# names in a ``rotary-turned`` detail (Translate, an axis more than one rotary axis turns) is
# whichever the process's string hashing puts first: Python itself names B in one run and C in
# the next (PYTHONHASHSEED). ``path.rs`` keeps the set sorted; the oracle is made to iterate in
# that order too, which removes only the arbitrariness.
_nc_modal.RotaryState.turning = _sorted_turning(_nc_modal.RotaryState.turning)

#: How the form's X shift is read, by profile (``Translate.x_reading``).
X_READINGS = ["diameter", None, "radius"]


def op_specs(x_reading):
    """The five operations of a walk, as the document hands them to ``geom-dump``."""
    return [
        {"name": "translate", "shift": [["X", "1.5"], ["Y", "-2"], ["Z", "0.25"]], "xReading": x_reading},
        {"name": "rotate", "centre": ["10", "5"], "degrees": "90"},
        {"name": "rotate", "centre": ["0", "0"], "degrees": "30"},
        {"name": "mirror", "point": ["5", "0"], "degrees": "90"},
        {"name": "lathe-z-mirror", "z0": "12.5"},
    ]


def op_of(spec, context):
    name = spec["name"]
    if name == "translate":
        return _nc_geom.Translate({axis: Decimal(value) for axis, value in spec["shift"]}, spec["xReading"])
    if name == "rotate":
        return _nc_geom.Rotate((Decimal(spec["centre"][0]), Decimal(spec["centre"][1])), Decimal(spec["degrees"]))
    if name == "mirror":
        return _nc_geom.Mirror((Decimal(spec["point"][0]), Decimal(spec["point"][1])), Decimal(spec["degrees"]))
    return _nc_geom.LatheZMirror(Decimal(spec["z0"]), _nc_geom.counter_spindle_y_turns(context))


def dec(value):
    return None if value is None else str(value)


def readings(found):
    return [[r.get("preset"), r.get("label"), r.get("value")] for r in found]


def refusals(found):
    if found is None:
        return "error"
    return [[r.line, r.reason, r.written, r.detail] for r in found]


def transform_input(role, value):
    if role.role not in _nc_geom.VECTOR_ROLES:
        return value
    axis = role.axis or "X"
    out = {axis: value}
    other = {"X": "Y", "Y": "X"}.get(axis)
    if other is not None:
        out[other] = Decimal("2.5")
    return out


def value_view(value):
    if isinstance(value, dict):
        return [[axis, dec(number)] for axis, number in value.items()]
    return dec(value)


class Raised(Exception):
    def __init__(self, at, error):
        Exception.__init__(self, "line %d: %r" % (at + 1, error))
        self.at = at
        self.error = error


def python_dump(context, lines, prime, specs):
    """What ``gedit-nc geom-dump`` writes, from ``_nc_geom``: one JSON text per output line."""
    cp = gedit_nc.compile_profile(context["profile"])
    out = []
    for spec in specs:
        op = op_of(spec, context)
        tracker = _nc_path.PathTracker(context, cp, reach=False)
        out.append({"op": _nc_geom.op_name(op), "exact": _nc_geom.is_exact(op), "yTurns": _nc_geom.counter_spindle_y_turns(context)})
        state = None
        for at, line in enumerate(lines):
            try:
                state, step = tracker.line(line, at + 1, state, at + 1 > prime)
                place = {id(token): i for i, token in enumerate(step.tokens)}
                roles = _nc_geom.roles_of(step, tracker)
            except Exception as error:  # noqa: BLE001 - whatever Python raises is counted apart
                raise Raised(at, error)
            try:
                refused = _nc_geom.refusals_of(step, roles, tracker, op, context)
            except Exception:  # noqa: BLE001
                refused = None
            _nc_geom.observe(step, tracker)
            try:
                notes = _nc_geom.notes_of(step, roles, tracker, op, context)
            except Exception:  # noqa: BLE001
                notes = None
            words = []
            for role in roles:
                value, found = _nc_geom.read_word(role, tracker, None, context)
                moved = None
                if value is not None:
                    try:
                        result, exact = _nc_geom.transform(role.role, transform_input(role, value), op)
                        moved = [value_view(result), exact]
                    except Exception as error:  # noqa: BLE001
                        moved = "error: %s" % error
                words.append([dec(value), readings(found), moved, _nc_geom.affects(role, op)])
            out.append(
                {
                    "line": step.line,
                    "roles": [
                        [
                            place.get(id(role.token)),
                            role.token.text,
                            role.token.start,
                            role.token.end,
                            role.role,
                            role.axis,
                            role.number_class,
                            None if role.entry is None else role.entry.get("code"),
                        ]
                        for role in roles
                    ],
                    "refusals": refusals(refused),
                    "notes": refusals(notes),
                    "words": words,
                }
            )
    return [json.dumps(item, ensure_ascii=False) for item in out]


class Tally:
    def __init__(self, binary, show):
        self.binary = binary
        self.show = show
        self.differing = self.walked = self.total = self.raised = 0

    def walk(self, label, context, lines, prime, specs, quiet=False):
        """Walks ``lines`` on both sides and prints where the two differ."""
        lines = list(lines)
        python = None
        for _ in range(200):
            try:
                python = python_dump(context, lines, prime, specs)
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
                json.dumps({"context": context, "lines": lines, "prime": prime, "ops": specs}, ensure_ascii=False),
                encoding="utf-8",
            )
            run = subprocess.run([str(self.binary), "geom-dump", str(document)], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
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
                print("%s: equal (%d lines, %d priming, %d operations)" % (label, len(lines), prime, len(specs)), flush=True)
            return
        self.differing += 1
        print("%s: %d of %d lines differ" % (label, len(bad), len(python)), flush=True)
        walk = len(lines) + 1
        for i in bad[: self.show]:
            ours = json.loads(rust[i]) if i < len(rust) else {}
            theirs = json.loads(python[i]) if i < len(python) else {}
            op, at = divmod(i, walk)
            where = "%s, the head" % specs[op]["name"] if at == 0 else "%s, line %d %r" % (specs[op]["name"], at, lines[at - 1])
            print("  %s" % where)
            for key in sorted(set(ours) | set(theirs)):
                if ours.get(key) != theirs.get(key):
                    print("    %s\n      rust   %s\n      python %s" % (key, json.dumps(ours.get(key), ensure_ascii=False)[:800], json.dumps(theirs.get(key), ensure_ascii=False)[:800]))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--lines", type=int, default=1500, help="program lines each profile is walked over")
    parser.add_argument("--seed", type=int, default=20261205)
    parser.add_argument("--show", type=int, default=3, help="differences printed per walk")
    parser.add_argument("--only", default="", help="only the effective files and the goldens whose name contains this")
    args = parser.parse_args()

    tally = Tally(rust_binary(), args.show)
    walks = golden_walks()
    goldens = [walk for walk in walks if args.only in walk[0] and walk[0].split("/")[0] in ("translate", "rotate", "mirror")]
    for index, (label, context, lines, prime) in enumerate(goldens):
        tally.walk(label, context, lines, prime, op_specs(X_READINGS[index % len(X_READINGS)]), quiet=True)
    print("%d goldens of translate, rotate and mirror walked" % len(goldens), flush=True)

    all_programs = programs()
    all_programs += [("scripts/" + label, [line for line in lines if usable(line)]) for label, _, lines, _ in walks if lines]
    effective = helpers.RESOLVED_DIR / "effective"
    for index, path in enumerate(sorted(effective.glob("*/*.json"))):
        name = path.relative_to(effective).as_posix()
        if args.only not in name:
            continue
        entry = helpers.load_json(path)
        context = {"profile": entry["profile"], "codes": helpers.resolved_codes(entry["codes"])}
        if isinstance(entry.get("machine"), dict):
            context["machine"] = entry["machine"]
        rng = random.Random("%d:%s" % (args.seed, name))
        lines = lines_for(path.parent.name, all_programs, rng, args.lines)
        prime = rng.choice([0, 0, rng.randrange(40), rng.randrange(max(1, len(lines) // 4))])
        tally.walk(name, context, lines, prime, op_specs(X_READINGS[index % len(X_READINGS)]))
    print("%d walks, %d lines walked (each five ways), %d walks differ, %d lines Python raised on" % (tally.walked, tally.total, tally.differing, tally.raised))
    return 1 if tally.differing or not tally.walked else 0


if __name__ == "__main__":
    sys.exit(main())
