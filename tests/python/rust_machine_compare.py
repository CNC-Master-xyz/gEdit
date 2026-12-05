"""Compares the Rust port's decimal arithmetic and machine numbers with Python's.

Run from the repository root::

    python -m tests.python.rust_machine_compare
    python -m tests.python.rust_machine_compare --count 20000 --seed 7

Two things:

* **decimal arithmetic**: ``decimal.rs`` against Python's ``decimal`` on random numbers in
  random contexts (precision, rounding): ``+ - * /``, ``quantize``, ``normalize``,
  ``scaleb``, the order, ``str`` and ``format(value, "f")``. The text of every result must
  be equal, exponent included;
* **machine numbers**: every public function of ``_nc_machine.py`` against ``machine.rs``:
  ``value_of``, ``write_back``, ``readings_of``, ``resolve_value``, ``number_class_of``,
  ``arc_centre_entry`` and ``machine_params``, on the shipped profiles, presets, code
  databases and effective machines, and on broken variations of them.

Builds the Rust binary first. Exit code 0 when nothing differs. Not a test module.
"""

from __future__ import annotations

import argparse
import copy
import decimal
import json
import random
import subprocess
import sys

from tests.python import helpers
from tests.python.rust_lex_compare import rust_binary
from tests.python.rust_misc_compare import _lenient, random_number

gedit_nc = helpers.import_gedit_nc()

ROUNDINGS = {"half-even": decimal.ROUND_HALF_EVEN, "half-up": decimal.ROUND_HALF_UP}
CLASSES = [
    "length", "length", "angle", "dwell", "feedPerMin", "feedPerRev", "feedPerTooth",
    "inverseTime", "increment", "count", None, "bogus",
]  # fmt: skip
FEED_UNITS = ["per-minute", "per-rev", "per-tooth", "inverse-time", "unknown"]
UNITS = ["mm", "mm", "inch", "furlong"]
INCREMENTS = ["0.001", "0.0001", "0.01", "1", "0.003", "0.07", "25.4", "0", "0.000", "abc", "", "1,5", 5, None]


# --- decimal ------------------------------------------------------------------


def random_decimal(rng):
    """The text of a number: mostly plain, sometimes long, sometimes with an exponent."""
    kind = rng.random()
    if kind < 0.1:
        return random_number(rng)
    sign = rng.choice(["", "", "-", "+"])
    whole = "".join(rng.choice("0123456789") for _ in range(rng.choice([0, 1, 1, 2, 3, 5, 9, 30, 45])))
    frac = "".join(rng.choice("0123456789") for _ in range(rng.choice([0, 0, 1, 2, 3, 4, 6, 12, 40])))
    if rng.random() < 0.15:
        whole, frac = rng.choice(["0", "00", "", "5", "25", "999", "1000"]), rng.choice(["", "0", "000", "5", "50", "999"])
    text = sign + whole + ("." if frac or rng.random() < 0.2 else "") + frac
    if rng.random() < 0.08:
        text += rng.choice(["E", "e"]) + rng.choice(["", "+", "-"]) + str(rng.randint(0, 40))
    return text


def decimal_requests(rng, count):
    out = []
    for _ in range(count):
        a, b = random_decimal(rng), random_decimal(rng)
        prec = rng.choice([1, 2, 3, 5, 9, 28, 28, 28, 80, 80])
        rounding = rng.choice(sorted(ROUNDINGS))
        op = rng.choice(["add", "sub", "mul", "div", "div", "cmp", "str", "plain", "normalize", "scaleb", "quantize"])
        if op in ("scaleb", "quantize"):
            b = rng.randint(-30, 30)
        out.append(["dec", op, a, b, prec, rounding])
    return out


def decimal_answer(request):
    _, op, a_text, b_arg, prec, rounding = request
    ctx = decimal.Context(prec=prec, rounding=ROUNDINGS[rounding])
    try:
        a = decimal.Decimal(a_text)
        if op == "str":
            return str(a)
        if op == "plain":
            return format(a, "f")
        if op == "normalize":
            return str(ctx.normalize(a))
        if op == "scaleb":
            return str(ctx.scaleb(a, b_arg))
        if op == "quantize":
            return str(a.quantize(decimal.Decimal(1).scaleb(b_arg), rounding=ROUNDINGS[rounding], context=ctx))
        b = decimal.Decimal(b_arg)
        if op == "add":
            return str(ctx.add(a, b))
        if op == "sub":
            return str(ctx.subtract(a, b))
        if op == "mul":
            return str(ctx.multiply(a, b))
        if op == "div":
            return str(ctx.divide(a, b))
        if op == "cmp":
            return (a > b) - (a < b)
    except decimal.DecimalException:
        return "error"
    raise ValueError(op)


# --- machine numbers ------------------------------------------------------------


class Material:
    """The shipped data the requests are drawn from, each piece under a name."""

    def __init__(self):
        self.defs = {}
        self.profiles = []
        self.inputs = []
        self.codes = {}
        self.machines = []
        for profile_id in helpers.profile_ids():
            profile = helpers.resolved_profile(profile_id)
            self.profiles.append(self.define("profile:" + profile_id, profile))
            presets = (profile.get("machineParams") or {}).get("numberInput", {}).get("presets", [])
            for preset in presets:
                self.inputs.append(preset["value"])
            self.codes[profile_id] = helpers.load_codes(profile)
        golden = helpers.load_json(helpers.FIXTURES_DIR / "machines" / "numbers.json")
        for name, entry in golden["inputs"].items():
            if "preset" not in entry:
                self.inputs.append(entry)
        for name, entry in golden["profiles"].items():
            if "inline" in entry:
                self.profiles.append(self.define("inline:" + name, entry["inline"]))
        self.all_codes = [entry for entries in self.codes.values() for entry in entries]
        self.declaring = [e for e in self.all_codes if any(p.get("unit") for p in e.get("params") or [])]
        effective = helpers.FIXTURES_DIR / "resolved" / "effective"
        for path in sorted(effective.glob("*/*.json")):
            entry = helpers.load_json(path)
            if isinstance(entry.get("machine"), dict):
                self.machines.append((self.define("eff:" + path.parent.name + "/" + path.stem, entry["profile"]), entry["machine"]))

    def define(self, name, value):
        self.defs[name] = value
        return name


def broken(rng, value):
    """A copy of a JSON value with one member dropped, replaced or of the wrong type."""
    value = copy.deepcopy(value)
    if isinstance(value, dict) and value and rng.random() < 0.8:
        key = rng.choice(sorted(value))
        kind = rng.random()
        if kind < 0.3:
            del value[key]
        elif kind < 0.5:
            value[key] = rng.choice([None, 5, "x", [], {}, True, ""])
        else:
            value[key] = broken(rng, value[key])
    elif isinstance(value, list) and value and rng.random() < 0.8:
        at = rng.randrange(len(value))
        value[at] = broken(rng, value[at]) if rng.random() < 0.7 else rng.choice([None, 5, "x", {}])
    else:
        value = rng.choice([None, 5, "x", [], {}, True, "", "mm", "0.001", "scale"])
    return value


def random_input(rng, material):
    """A ``NumberInput``: a shipped one, a made-up one, or a broken one."""
    kind = rng.random()
    if kind < 0.45:
        return rng.choice(material.inputs)
    if kind < 0.6:
        return broken(rng, rng.choice(material.inputs))
    if kind < 0.65:
        return rng.choice([None, "x", [], {}])
    made = {"mode": rng.choice(["increment", "increment", "calculator", "scale", "bogus", None, 3])}
    for key in ("incrementMm", "incrementInch", "incrementDeg", "incrementSec"):
        if rng.random() < 0.6:
            made[key] = rng.choice(INCREMENTS)
    if rng.random() < 0.6:
        classes = {}
        for name in rng.sample(["length", "angle", "dwell", "feedPerMin", "feedPerRev", "bogus"], rng.randint(0, 4)):
            entry = {}
            if rng.random() < 0.7:
                entry["mode"] = rng.choice(["increment", "calculator", "scale", "odd", None])
            if rng.random() < 0.7:
                entry["increment"] = rng.choice(INCREMENTS)
            if rng.random() < 0.4:
                entry["incrementInch"] = rng.choice(INCREMENTS)
            classes[name] = entry if rng.random() < 0.95 else "x"
        made["classes"] = classes if rng.random() < 0.95 else []
    return made


def random_machine(rng, material):
    """Machine parameters, or the whole effective machine around them."""
    params = {"numberInput": random_input(rng, material), "units": "mm", "diameter": None, "variants": {}, "modalInitial": {}}
    kind = rng.random()
    if kind < 0.5:
        return params
    if kind < 0.9:
        source = {"numberInput": rng.choice(["machine", "machine", "profile", None])}
        return {"id": None, "name": None, "choice": "document", "params": params, "source": source if rng.random() < 0.9 else "x"}
    return broken(rng, params)


def random_literal(rng):
    kind = rng.random()
    if kind < 0.85:
        return random_number(rng)
    return random_decimal(rng)


def random_fmt(rng):
    fmt = {
        "decimals": rng.choice(["keep", "keep", "keep", 0, 1, 3, 4, "x"]),
        "trailingZeros": rng.choice(["keep", "drop"]),
        "keepPoint": rng.choice([True, False]),
        "plusSign": rng.choice(["keep", "always", "never"]),
    }
    return fmt if rng.random() < 0.95 else rng.choice([None, [], "x"])


def random_codes(rng, material, profile_name):
    """Entries a block might hold: of the profile's own database, mostly ones that declare a unit."""
    own = material.codes.get(profile_name.split(":", 1)[1], material.all_codes)
    out = []
    for _ in range(rng.choice([0, 0, 1, 1, 1, 2, 3])):
        pool = rng.choice([own, own, material.declaring, material.all_codes])
        if pool:
            out.append(rng.choice(pool))
    if out and rng.random() < 0.08:
        out[rng.randrange(len(out))] = broken(rng, out[rng.randrange(len(out))])
    if rng.random() < 0.03:
        out.append(rng.choice([None, "G1", 5]))
    return out


def addresses_of(profile):
    """Every address a profile names, and the letters around them."""
    found = set("ABCDEFHIJKPQRSTUVWXYZ")
    addresses = profile.get("addresses") if isinstance(profile, dict) else None
    if isinstance(addresses, dict):
        for value in addresses.values():
            if isinstance(value, str):
                found.add(value)
            elif isinstance(value, list):
                found.update(v for v in value if isinstance(v, str))
            elif isinstance(value, dict):
                found.update(value)
    return sorted(found)


def machine_requests(rng, material, count):
    out = []
    ref = lambda name: {"$": name}  # noqa: E731
    for _ in range(count):
        literal = random_literal(rng)
        cls = rng.choice(CLASSES)
        units = rng.choice(UNITS)
        machine = random_machine(rng, material)
        profile_name = rng.choice(material.profiles)
        out.append(["value", literal, cls, machine, units])
        out.append(
            ["writeback", random_literal(rng), literal, cls, machine, units, random_fmt(rng), rng.random() < 0.3]
        )
        out.append(["readings", literal, cls, ref(profile_name), units])
        out.append(["resolve", literal, cls, machine, ref(profile_name), units])

        profile = material.defs[profile_name]
        address = rng.choice(addresses_of(profile))
        if rng.random() < 0.3:
            address = address.lower()
        codes = random_codes(rng, material, profile_name)
        in_force = random_codes(rng, material, profile_name) if rng.random() < 0.5 else []
        param_addresses = [p.get("address") for e in codes + in_force if isinstance(e, dict) for p in (e.get("params") if isinstance(e.get("params"), list) else []) if isinstance(p, dict) and isinstance(p.get("address"), str)]
        if param_addresses and rng.random() < 0.6:
            address = rng.choice(param_addresses)
        out.append(
            [
                "class", address, ref(profile_name), rng.choice(FEED_UNITS), codes, rng.random() < 0.3,
                in_force, rng.choice([None, None, 1, 2, 3]),
            ]
        )  # fmt: skip
        entry = rng.choice(material.all_codes)
        out.append(["lend", entry if rng.random() < 0.9 else broken(rng, entry), ref(profile_name)])

        effective_name, effective_machine = rng.choice(material.machines)
        ctx = {"profile": ref(effective_name)}
        kind = rng.random()
        if kind < 0.5:
            ctx["machine"] = effective_machine
        elif kind < 0.8:
            ctx["machine"] = broken(rng, effective_machine)
        out.append(["machine", ctx])
    return out


def resolve(material, value):
    return material.defs[value["$"]] if isinstance(value, dict) and set(value) == {"$"} else value


def machine_answer(material, request):
    op = request[0]
    if op == "machine":
        ctx = dict(request[1])
        ctx["profile"] = resolve(material, ctx["profile"])
        return gedit_nc.machine_params(ctx)
    if op == "lend":
        return gedit_nc.arc_centre_entry(request[1], resolve(material, request[2]))
    if op == "class":
        _, address, profile, feed_unit, codes, pitch, in_force, block = request
        return gedit_nc.number_class_of(address, resolve(material, profile), feed_unit, codes, pitch, in_force, block)
    raw = request[2] if op == "writeback" else request[1]
    literal = _lenient(raw)
    if literal is None:
        return "error"
    shown = lambda readings: [[r["preset"], r["label"], r["value"]] for r in readings]  # noqa: E731
    if op == "value":
        return gedit_nc.value_of(literal, request[2], request[3], request[4])
    if op == "readings":
        return shown(gedit_nc.readings_of(literal, request[2], resolve(material, request[3]), request[4]))
    if op == "resolve":
        value, readings = gedit_nc.resolve_value(literal, request[2], request[3], resolve(material, request[4]), request[5])
        return [value, shown(readings)]
    if op == "writeback":
        try:
            return list(gedit_nc.write_back(request[1], literal, request[3], request[4], request[5], request[6], request[7]))
        except (ValueError, TypeError):
            return "error"
    raise ValueError(op)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--count", type=int, default=6000, help="rounds of machine requests; decimals get 20 times as many")
    parser.add_argument("--seed", type=int, default=20261205)
    parser.add_argument("--show", type=int, default=10)
    args = parser.parse_args()

    rng = random.Random(args.seed)
    material = Material()
    asked = decimal_requests(rng, args.count * 20) + machine_requests(rng, material, args.count)
    sent = [["def", name, value] for name, value in material.defs.items()] + asked

    run = subprocess.run(
        [str(rust_binary()), "misc-dump"],
        input="\n".join(json.dumps(request, ensure_ascii=False) for request in sent).encode("utf-8"),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    if run.returncode != 0:
        print("the Rust side failed: %s" % run.stderr.decode("utf-8", "replace").strip())
        return 1
    rust = run.stdout.decode("utf-8").split("\n")[:-1][len(material.defs) :]
    if len(rust) != len(asked):
        print("%d answers from Rust for %d requests" % (len(rust), len(asked)))
        return 1

    differences = {}
    counts = {}
    for request, ours in zip(asked, rust):
        op = request[0] if request[0] != "dec" else "dec " + request[1]
        counts[op] = counts.get(op, 0) + 1
        try:
            answer = decimal_answer(request) if request[0] == "dec" else machine_answer(material, request)
        except Exception as error:  # the request is one Python itself cannot answer
            answer = "raised %s" % type(error).__name__
        theirs = json.dumps(answer, ensure_ascii=False)
        if ours != theirs:
            differences[op] = differences.get(op, 0) + 1
            if differences[op] <= args.show:
                print("%s\n  rust   %s\n  python %s" % (json.dumps(request, ensure_ascii=False)[:1500], ours, theirs))
    for op in sorted(counts):
        print("%s: %d requests, %d differences" % (op, counts[op], differences.get(op, 0)))
    return 1 if differences else 0


if __name__ == "__main__":
    sys.exit(main())
