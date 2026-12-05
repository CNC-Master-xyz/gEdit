"""Compares the commands the Rust port runs itself with the Python scripts they replace.

Run from the repository root::

    python -m tests.python.rust_scripts_compare
    python -m tests.python.rust_scripts_compare --only tool_list --runs 12
    python -m tests.python.rust_scripts_compare --profile okuma --show 5

A command is the same command only if it writes the same bytes. For every script named in
``SCRIPTS`` both sides get the same context file (``GEDIT_CONTEXT``) and the same stdin, and
the exit code, stdout and stderr must be equal:

* every golden case of ``tests/fixtures/scripts/<script>/``, with the context its unittest
  runs it with;
* for every effective profile of ``tests/fixtures/resolved/effective`` (the profile, its code
  database, its machine), ``--runs`` generated runs: a program made of the fixture programs
  and of lines with small random changes, with random parameters, as a whole document, as a
  selection with the lines above it (``input.precedingLines``), and with the channels of a
  channel golden.

Python runs in this process (the script's ``main`` with stdin, stdout and the environment
swapped), the Rust side as ``gedit-nc run <script>``. A run in which Python raises is counted
apart and not compared: the Rust side has no traceback to write. Builds the Rust binary
first. Exit code 0 when nothing differs. Not a test module.
"""

from __future__ import annotations

import argparse
import importlib
import io
import json
import os
import random
import subprocess
import sys
import tempfile
import traceback
from pathlib import Path

from tests.python import helpers
from tests.python.rust_lex_compare import rust_binary
from tests.python.rust_modal_compare import lines_for, programs

helpers.import_gedit_nc()

#: The scripts the Rust port runs, and the unittest module that knows a golden's context.
SCRIPTS = {
    "tool_list": "tests.python.test_tool_list",
    "scale_feed": "tests.python.test_scale_feed",
    "scale_speed": "tests.python.test_scale_speed",
    "address_arithmetic": "tests.python.test_address_arithmetic",
    "program_checks": "tests.python.test_program_checks",
}

NUMBERS = [None, "", "0", "1", "0.05", "50", "80", "100", "120", "150.5", "1000", "2500", 90, 12.5, "abc", "1e3", "-5", " 75 ", True]
DECIMALS = [None, "", "keep", "0", "1", "2", "3", "4", 2, "11", "x", " 3 ", False]
CHOICES = [None, "auto", "yes", "no", True, False, "maybe"]
#: Limits blocks of a machine: the ones the goldens of Check Program run with, and odd ones.
LIMITS = [
    case.options["limits"]
    for case in helpers.script_cases("program_checks")
    if isinstance(case.options.get("limits"), dict)
] + [{}, {"spindle": {"maxSpeed": 3000}}, {"axes": {"X": {"min": -10, "max": 100}, "Z": {"min": -50, "max": "5"}}}, "x"]


def random_params(script, rng):
    """Parameters a form could send, and a few it could not."""
    params = {}

    def maybe(key, values, chance=0.6):
        if rng.random() < chance:
            params[key] = rng.choice(values)

    if script == "tool_list":
        maybe("description", ["profile", "auto", "above", "below", "trailing", "x", None])
        maybe("dropLeadingZeros", ["profile", "yes", "no", None])
        maybe("feedSpeed", [True, True, True, False, None])
        return params
    if script == "address_arithmetic":
        usual = rng.random() < 0.75
        maybe("operation", ["add", "subtract", "multiply", "divide"] if usual else ["add", "divide", "x", None, 3], 0.95)
        maybe("operand", [0.5, 2, "1.5", "-0.25", 10, "25.4", 1, "0.001"] if usual else NUMBERS + [0, "0", 0.0], 0.95)
        if rng.random() < 0.8:
            letters = "X Y Z U V W A B C I J K R".split()
            if usual:
                params["addresses"] = rng.sample(letters, rng.randrange(1, 6))
            else:
                params["addresses"] = rng.choice([[], "Z", None, ["Z", "z", 5], ["Q"], "X,Y", letters, ["X", "X"]])
        maybe("arcCentres", ["auto", "yes", "no"] if usual else CHOICES, 0.5)
        maybe("xOperand", ["diameter", "radius"] if usual else ["diameter", "radius", "x", None, True], 0.5)
        maybe("decimals", ["keep", "0", "1", "2", "3", "4"] if usual else DECIMALS)
        return params
    if script == "program_checks":
        ids = getattr(random_params, "check_ids", None)
        if ids is None:
            ids = random_params.check_ids = importlib.import_module("tests.python.test_program_checks").check_ids()
        kind = rng.random()
        if kind < 0.4:
            return params
        for check in ids:
            if kind < 0.8:
                if rng.random() < 0.3:
                    params[check] = False
            elif rng.random() < 0.5:
                params[check] = rng.choice([True, False, None, "yes", "false", 0, 1])
        return params
    usual = rng.random() < 0.7
    maybe("percent", ["50", "80", "110", "125.5", 90, "100"] if usual else NUMBERS, 0.9)
    maybe("decimals", ["keep", "0", "1", "2", "3"] if usual else DECIMALS)
    low, high = ("minFeed", "maxFeed") if script == "scale_feed" else ("minSpeed", "maxSpeed")
    maybe(low, ["0.05", "10", "100", "500"] if usual else NUMBERS, 0.3)
    maybe(high, ["0.3", "200", "1000", "3000"] if usual else NUMBERS, 0.3)
    maybe("onlyAbove", ["0.1", "50", "200"] if usual else NUMBERS, 0.2)
    maybe("onlyBelow", ["0.4", "500", "2000"] if usual else NUMBERS, 0.2)
    if script == "scale_feed":
        maybe("limitUnit", ["auto", "per-minute", "per-rev", "x", None], 0.5)
        maybe("perRevolution", CHOICES, 0.5)
        maybe("inverseTime", [True, False, None], 0.4)
    else:
        maybe("surfaceSpeed", CHOICES, 0.5)
        maybe("speedLimits", [True, False, None], 0.4)
        maybe("otherSpindles", [True, False, None], 0.4)
    return params


class Streams:
    """stdin, stdout, stderr and the context variable swapped for one in-process run."""

    def __init__(self, stdin: bytes, context_path: str) -> None:
        self.stdin = io.TextIOWrapper(io.BytesIO(stdin), encoding="utf-8", newline="")
        self.stdout = io.TextIOWrapper(io.BytesIO(), encoding="utf-8", newline="")
        self.stderr = io.TextIOWrapper(io.BytesIO(), encoding="utf-8", newline="")
        self.context_path = context_path

    def __enter__(self):
        self.saved = (sys.stdin, sys.stdout, sys.stderr, os.environ.get("GEDIT_CONTEXT"))
        sys.stdin, sys.stdout, sys.stderr = self.stdin, self.stdout, self.stderr
        os.environ["GEDIT_CONTEXT"] = self.context_path
        return self

    def __exit__(self, *exc):
        sys.stdin, sys.stdout, sys.stderr, context = self.saved
        if context is None:
            os.environ.pop("GEDIT_CONTEXT", None)
        else:
            os.environ["GEDIT_CONTEXT"] = context
        return False

    def text(self, stream) -> str:
        stream.flush()
        return stream.buffer.getvalue().decode("utf-8")


def run_python(module, stdin: bytes, context_path: str):
    """``(exit code, stdout, stderr, crashed)`` of the script's ``main`` in this process."""
    crashed = False
    with Streams(stdin, context_path) as streams:
        try:
            code = module.main()
        except SystemExit as stop:
            code = stop.code if isinstance(stop.code, int) else 1
        except Exception:  # noqa: BLE001 - a traceback is what the subprocess would print
            traceback.print_exc()
            code, crashed = 1, True
        out, err = streams.text(streams.stdout), streams.text(streams.stderr)
    return (code or 0), out, err, crashed


def run_rust(binary: Path, script: str, stdin: bytes, context_path: str):
    env = dict(os.environ)
    env["GEDIT_CONTEXT"] = context_path
    done = subprocess.run([str(binary), "run", script], input=stdin, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False)
    return done.returncode, done.stdout.decode("utf-8"), done.stderr.decode("utf-8")


def first_difference(a: str, b: str) -> str:
    at = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
    return "at %d\n    python: %r\n    rust:   %r" % (at, a[max(0, at - 80) : at + 160], b[max(0, at - 80) : at + 160])


class Tally:
    def __init__(self, show: int, keep: Path) -> None:
        self.runs = 0
        self.crashed = 0
        self.differ = 0
        self.show = show
        self.keep = keep

    def compare(self, binary, script, module, context, text, label) -> None:
        stdin = text.encode("utf-8")
        with tempfile.TemporaryDirectory(prefix="gedit-compare-") as temp:
            path = Path(temp) / "context.json"
            path.write_text(json.dumps(context), encoding="utf-8")
            code, out, err, crashed = run_python(module, stdin, str(path))
            self.runs += 1
            if crashed:
                self.crashed += 1
                if self.crashed <= self.show:
                    print("  python raised in %s: %s" % (label, err.strip().splitlines()[-1] if err.strip() else "?"))
                return
            r_code, r_out, r_err = run_rust(binary, script, stdin, str(path))
            # The wording of a profile that does not compile is each side's own.
            same_err = err == r_err or "cannot use this profile" in err
            if (code, out) == (r_code, r_out) and same_err:
                return
            self.differ += 1
            if self.differ <= self.show:
                print("  DIFFERENT %s (exit %s / %s)" % (label, code, r_code))
                if out != r_out:
                    print("   stdout " + first_difference(out, r_out))
                if not same_err:
                    print("   stderr " + first_difference(err, r_err))
                self.keep.mkdir(parents=True, exist_ok=True)
                name = "%s-%d" % (script, self.differ)
                (self.keep / (name + ".context.json")).write_text(json.dumps(context), encoding="utf-8")
                (self.keep / (name + ".input.nc")).write_bytes(stdin)
                print("   kept as %s" % (self.keep / name))


def channel_members():
    """The ``channels`` members of the channel goldens, to lay over a generated program."""
    out = []
    root = helpers.RESOLVED_DIR / "channels"
    for path in sorted(root.rglob("*.json")):
        data = helpers.load_json(path)
        if isinstance(data, dict) and isinstance(data.get("channels"), dict):
            out.append(data["channels"])
    return out


def generated_context(entry, params, lines, rng, members):
    """One context over ``lines``: a document, a selection with the lines above, or channels."""
    context = helpers.make_context(params=params, profile=entry["profile"], codes=helpers.resolved_codes(entry["codes"]))
    context["machine"] = entry["machine"]
    kind = rng.choice(["document", "document", "selection", "selection", "channels", "selection-bare"])
    if rng.random() < 0.2:
        # A machine with a limits block, as the app sends one (`context.machine.limits`).
        context["machine"] = dict(entry["machine"], limits=rng.choice(LIMITS))
    text_lines = lines
    context["input"] = {"scope": "document", "startLine": 1, "endLine": len(lines)}
    if kind.startswith("selection") and len(lines) > 4:
        cut = rng.randrange(1, len(lines) - 1)
        end = rng.randrange(cut + 1, len(lines) + 1)
        text_lines = lines[cut:end]
        context["input"] = {"scope": "selection", "startLine": cut + 1, "endLine": end}
        if kind == "selection":
            context["input"]["precedingLines"] = lines[:cut]
            if rng.random() < 0.6:
                context["input"]["followingLines"] = lines[end:]
    elif kind == "channels" and members:
        context["channels"] = rng.choice(members)
        if rng.random() < 0.4 and len(lines) > 4:
            cut = rng.randrange(1, len(lines) - 1)
            text_lines = lines[cut:]
            context["input"] = {"scope": "selection", "startLine": cut + 1, "endLine": len(lines), "precedingLines": lines[:cut]}
    return context, "\n".join(text_lines)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--only", default="", help="only the scripts whose name contains this")
    parser.add_argument("--profile", default="", help="only the effective files whose name contains this")
    parser.add_argument("--runs", type=int, default=6, help="generated runs per profile and script")
    parser.add_argument("--lines", type=int, default=400, help="lines of a generated program")
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--show", type=int, default=10, help="how many differences to print")
    parser.add_argument("--keep", default="", help="where to keep the context and input of a difference")
    args = parser.parse_args()

    binary = rust_binary()
    keep = Path(args.keep) if args.keep else Path(tempfile.gettempdir()) / "gedit-scripts-compare"
    scripts = [name for name in SCRIPTS if args.only in name]
    all_programs = programs()
    members = channel_members()
    effective = helpers.RESOLVED_DIR / "effective"
    entries = []
    for path in sorted(effective.glob("*/*.json")):
        name = path.relative_to(effective).as_posix()
        if args.profile in name:
            entries.append((name, helpers.load_json(path)))

    failed = False
    for script in scripts:
        module = importlib.import_module(script)
        tests = importlib.import_module(SCRIPTS[script])
        context_of = getattr(tests, "context_of", None) or tests.case_context
        tally = Tally(args.show, keep)
        for case in helpers.script_cases(script):
            tally.compare(binary, script, module, context_of(case), case.input_text(), "golden %s" % case.name)
        goldens = tally.runs
        rng = random.Random(args.seed)
        for name, entry in entries:
            profile_id = name.split("/")[0]
            for run in range(args.runs):
                lines = lines_for(profile_id, all_programs, rng, args.lines)
                params = random_params(script, rng)
                context, text = generated_context(entry, params, lines, rng, members)
                tally.compare(binary, script, module, context, text, "%s run %d params %s" % (name, run, json.dumps(params)))
        print(
            "%s: %d goldens and %d generated runs, %d differ, %d not compared (Python raised)"
            % (script, goldens, tally.runs - goldens, tally.differ, tally.crashed)
        )
        failed = failed or tally.differ > 0
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
