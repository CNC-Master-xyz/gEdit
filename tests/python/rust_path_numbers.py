"""Compares the number helpers of the Rust port's path tracker with Python's.

Run from the repository root::

    python -m tests.python.rust_path_numbers
    python -m tests.python.rust_path_numbers --count 200000 --seed 3

Random numbers go to ``gedit-nc misc-dump`` and to Python, and both must answer the same
text: the square root, the whole part and the float of a ``Decimal`` (``["dec", …]``), and
``sqrt``, ``rounded``, ``distance``, ``angle_of``, ``polar_point``, ``within`` and
``centre_from_radius`` of ``_nc_path`` (``["path", …]``). Builds the Rust binary first
(``GEDIT_NC_BIN`` names another one). Exit code 0 when nothing differs. Not a test module.
"""

# A manual tool: nothing in the tests or in CI runs it; run it by hand after a change to the path tracker's number helpers.

from __future__ import annotations

import argparse
import json
import random
import subprocess
import sys
from decimal import ROUND_HALF_EVEN, Context, Decimal, InvalidOperation

from tests.python import helpers
from tests.python.rust_lex_compare import rust_binary

gedit_nc = helpers.import_gedit_nc()
import _nc_path  # noqa: E402


def number(rng, signed=True):
    """A decimal as a program or a computation may hold it."""
    kind = rng.randrange(8)
    if kind == 0:
        text = str(rng.randrange(0, 400))
    elif kind == 1:
        text = "%d.%0*d" % (rng.randrange(0, 2000), rng.randrange(1, 7), rng.randrange(0, 1000))
    elif kind == 2:
        text = "0.%0*d" % (rng.randrange(1, 12), rng.randrange(0, 100000))
    elif kind == 3:
        text = "%d" % rng.randrange(0, 10 ** rng.randrange(1, 40))
    elif kind == 4:
        text = "%dE%d" % (rng.randrange(0, 10 ** rng.randrange(1, 30)), rng.randrange(-40, 20))
    elif kind == 5:
        text = rng.choice(["0", "0.0", "0.000", "1", "4", "9", "0.25", "2.25", "100", "1E+2", "1E-2", "1E+1", "1E-3", "90", "180", "270", "360", "45", "0E+3", "0E-5"])
    elif kind == 6:
        text = "%d.%d" % (rng.randrange(0, 1000), rng.randrange(0, 10))
    else:
        text = "%d.%03d" % (rng.randrange(0, 360), rng.randrange(0, 1000))
    if signed and rng.randrange(3) == 0:
        text = "-" + text
    return text


def requests(rng, count):
    out = []
    for _ in range(count):
        kind = rng.randrange(12)
        if kind == 0:
            out.append(["dec", "sqrt", number(rng), 0, rng.choice([28, 34, 34, 5, 9])])
        elif kind == 1 and rng.randrange(4) == 0:
            # A double halfway between two shortest texts: `repr` takes the even one.
            whole = rng.randrange(1, 1 << rng.randrange(1, 45))
            bits = rng.randrange(1, 18)
            out.append(["dec", "float", str(Decimal(whole) + Decimal(rng.randrange(1, 1 << bits)) / Decimal(1 << bits))])
        elif kind == 1:
            out.append(["dec", rng.choice(["integral", "int", "float"]), number(rng)])
        elif kind == 2:
            out.append(["dec", "intmod", number(rng), 4])
        elif kind == 3:
            out.append(["path", "sqrt", number(rng, signed=False)])
        elif kind == 4:
            out.append(["path", "rounded", number(rng), rng.choice([6, 6, 0, 3])])
        elif kind == 5:
            out.append(["path", "distance", number(rng), number(rng)])
        elif kind == 6:
            out.append(["path", "angle", number(rng), number(rng)])
        elif kind in (7, 8):
            degrees = rng.choice([number(rng), str(90 * rng.randrange(-9, 9)), "%d.0" % (90 * rng.randrange(-5, 5)), "%d" % rng.randrange(-720, 720)])
            out.append(["path", "polar", number(rng), degrees])
        elif kind == 9:
            floats = [repr(rng.choice([rng.uniform(-720, 720), float(rng.randrange(-8, 8) * 90), 0.0, -0.0, 360.0])) for _ in range(3)]
            out.append(["path", "within"] + floats)
        else:
            sa, sb = number(rng), number(rng)
            if rng.randrange(3):
                ea, eb = number(rng), number(rng)
            else:
                # An end near the start, so that the radius is close to half the chord.
                ea = str(Decimal(sa) + Decimal(rng.randrange(-200, 200)) / Decimal(10))
                eb = str(Decimal(sb) + Decimal(rng.randrange(-200, 200)) / Decimal(10))
            if rng.randrange(2):
                half = (Decimal(ea) - Decimal(sa)).copy_abs() / 2
                r = str(half + Decimal(rng.randrange(-30, 30)) / Decimal(10000))
            else:
                r = number(rng)
            out.append(["path", "centre", sa, sb, ea, eb, r, rng.choice(["cw", "ccw"])])
    return out


def shown(pair):
    return None if pair is None else [str(pair[0]), str(pair[1])]


def python(request):
    try:
        op = request[1]
        if request[0] == "dec":
            a = Decimal(request[2])
            if op == "sqrt":
                return str(a.sqrt(Context(prec=request[4], rounding=ROUND_HALF_EVEN)))
            if op == "integral":
                return a == a.to_integral_value()
            if op == "int":
                value = int(a)
                return value if -(1 << 63) <= value < (1 << 63) else "error"
            if op == "intmod":
                return int(a) % request[3]
            return repr(float(a))
        numbers = [Decimal(text) for text in request[2:] if text not in ("cw", "ccw")] if op != "within" else []
        if op == "sqrt":
            return str(_nc_path.sqrt(numbers[0]))
        if op == "rounded":
            return str(_nc_path.rounded(Decimal(request[2]), request[3]))
        if op == "distance":
            return str(_nc_path.distance(*numbers))
        if op == "angle":
            return repr(_nc_path.angle_of(*numbers))
        if op == "polar":
            return shown(_nc_path.polar_point(*numbers))
        if op == "within":
            return _nc_path.within(*[float(text) for text in request[2:]])
        return shown(_nc_path.centre_from_radius(*numbers, request[7]))
    except (InvalidOperation, ArithmeticError, ValueError):
        return "error"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--count", type=int, default=60000)
    parser.add_argument("--seed", type=int, default=20261205)
    parser.add_argument("--show", type=int, default=20)
    args = parser.parse_args()

    asked = requests(random.Random(args.seed), args.count)
    feed = "".join(json.dumps(request) + "\n" for request in asked).encode("utf-8")
    run = subprocess.run([str(rust_binary()), "misc-dump"], input=feed, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    if run.returncode != 0:
        print("the Rust side failed: %s" % run.stderr.decode("utf-8", "replace").strip()[-800:])
        return 1
    rust = [json.loads(line) for line in run.stdout.decode("utf-8").split("\n")[:-1]]
    bad = 0
    for request, ours in zip(asked, rust):
        theirs = python(request)
        if ours != theirs:
            bad += 1
            if bad <= args.show:
                print("%s\n  rust   %s\n  python %s" % (json.dumps(request), json.dumps(ours), json.dumps(theirs)))
    if len(rust) != len(asked):
        print("%d answers for %d requests" % (len(rust), len(asked)))
        bad += 1
    print("%d requests, %d differ" % (len(asked), bad))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
