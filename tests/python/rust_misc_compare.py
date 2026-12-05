"""Compares the Rust port's numbers, codes, regular expressions and channels with Python's.

Run from the repository root::

    python -m tests.python.rust_misc_compare
    python -m tests.python.rust_misc_compare --lines 800 --seed 7

Three things the lexer comparison (``rust_lex_compare.py``) reaches only in part:

* **regular expressions**: every pattern of every built-in, variant and effective profile
  (the tool call, the outline, the detection and numbering rules, …) is run over fixture
  and random lines by Python's ``re`` (``to_py_regex``, ``re.ASCII``) and by the Rust
  matcher (``re.rs``): ``search`` from the start, ``search`` and ``match`` from a random
  position. The span of the match and of every group must be equal;
* **numbers**: ``parse_number``, ``scale_decimal`` and ``format_number`` on random text;
* **codes**: ``normalize_code`` on the words of the fixtures and on random text;
* **channels**: every function of ``_nc_channels.py`` on random contexts, broken ones included;
* **the helpers of ``gedit_nc.py``**: ``tool_label``, ``preceding_lines``, ``report`` and
  ``envelope`` (the very text they write), and ``unreadable_value`` on fixture lines with a
  character no control reads put behind an address.

Builds the Rust binary first. Exit code 0 when nothing differs. Not a test module.
"""

from __future__ import annotations

import argparse
import contextlib
import io
import json
import random
import re
import subprocess
import sys

from tests.python import helpers, lex_fuzz
from tests.python.rust_lex_compare import profiles, rust_binary, usable

gedit_nc = helpers.import_gedit_nc()

#: The keys of a profile whose strings are patterns (``Pattern`` in ``profiles/types.ts``).
PATTERN_KEYS = {
    "pattern", "trigger", "ignore", "tool", "sectionHeading", "continuation", "continuationStart",
    "variables", "assignment", "labels", "systemVariables", "header", "names", "programNames",
    "extendedAddresses", "freeText", "start", "end", "commentFilter", "vetoes",
}  # fmt: skip


def patterns_of(value, key=None, out=None):
    """Every string of ``value`` that stands under a pattern key, lists included."""
    out = set() if out is None else out
    if isinstance(value, dict):
        for name, item in value.items():
            patterns_of(item, name, out)
    elif isinstance(value, list):
        for item in value:
            patterns_of(item, key, out)
    elif isinstance(value, str) and key in PATTERN_KEYS:
        out.add(value)
    return out


def python_regex(cache, pattern, ignore_case):
    key = (pattern, ignore_case)
    if key not in cache:
        flags = re.ASCII | (re.IGNORECASE if ignore_case else 0)
        try:
            cache[key] = re.compile(gedit_nc.to_py_regex(pattern), flags)
        except re.error:
            cache[key] = None
    return cache[key]


def written(call, *args):
    """What a result function writes to stdout."""
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        call(*args)
    return out.getvalue()


def python_answer(request, cache):
    op = request[0]
    if op == "label":
        return gedit_nc.tool_label(request[1], request[2], request[3])
    if op == "preceding":
        return gedit_nc.preceding_lines(request[1])
    if op == "report":
        return written(gedit_nc.report, *request[1:])
    if op == "envelope":
        return written(gedit_nc.envelope, *request[1:])
    if op == "unreadable":
        name = request[1]["$"]
        if ("cp", name) not in cache:
            cache[("cp", name)] = gedit_nc.compile_profile(helpers.resolved_profile(name))
        tokens, _ = gedit_nc.tokenize_line(request[2], cache[("cp", name)])
        found = [gedit_nc.unreadable_value(token, tokens) for token in tokens]
        return [list(item) for item in found if item is not None]
    if op == "parse":
        value = gedit_nc.parse_number(request[1])
        return None if value is None else [value.raw, value.sign, value.int_part, value.frac_part, value.has_point]
    if op == "scale":
        try:
            return gedit_nc.scale_decimal(request[1], request[2])
        except ValueError:
            return "error"
    if op == "code":
        return gedit_nc.normalize_code(request[1])
    if op == "format":
        _, decimal, raw, fmt, significant = request
        original = None
        if raw is not None:
            original = _lenient(raw)
            if original is None:
                return "error"
        try:
            return gedit_nc.format_number(decimal, original, fmt, significant)
        except (ValueError, TypeError):
            return "error"
    if op == "channels":
        _, ctx, lines, channel_id, line = request
        return {
            "channels": gedit_nc.channels(ctx),
            "of": gedit_nc.channel_of(ctx, line),
            "numbers": gedit_nc.channel_line_numbers(ctx, lines, channel_id or ""),
            "lines": gedit_nc.channel_lines(ctx, lines, channel_id or ""),
            "outsideNumbers": gedit_nc.outside_line_numbers(ctx, lines),
            "outside": gedit_nc.outside_lines(ctx, lines),
            "marks": gedit_nc.sync_marks(ctx, channel_id),
        }
    if op in ("search", "match"):
        _, pattern, ignore_case, text, pos = request
        regex = python_regex(cache, pattern, ignore_case)
        if regex is None:
            return "error"
        found = regex.search(text, pos) if op == "search" else regex.match(text, pos)
        if found is None:
            return None
        return [None if found.span(g) == (-1, -1) else list(found.span(g)) for g in range(regex.groups + 1)]
    raise ValueError(op)


def _lenient(raw):
    """``_lenient_number`` of ``_nc_lex.py``: a comma retried as the point."""
    import _nc_lex

    return _nc_lex._lenient_number(raw)


def random_ranges(rng, top):
    """Line ranges, some of them malformed (a string, a reversed pair, a missing end)."""
    out = []
    for _ in range(rng.randint(0, 3)):
        start = rng.randint(1, top)
        end = start + rng.randint(0, 6)
        kind = rng.random()
        if kind < 0.75:
            out.append({"startLine": start, "endLine": end})
        elif kind < 0.8:
            out.append({"startLine": end + 1, "endLine": start})
        elif kind < 0.85:
            out.append({"startLine": str(start), "endLine": end})
        elif kind < 0.9:
            out.append({"startLine": start})
        elif kind < 0.95:
            out.append({"startLine": True, "endLine": end})
        else:
            out.append("1-2")
    return out


def random_channels_request(rng):
    """A context with a ``channels`` member (or a broken one), input lines, an id and a line."""
    count = rng.randint(0, 14)
    lines = ["L%d" % i for i in range(count)]
    ids = ["1", "2", "upper"]
    layout = rng.choice(["single-file", "single-file", "multi-file", "none", 7])
    member = {
        "layout": layout,
        "self": rng.choice([None, "1", "2", 5]),
        "list": [
            rng.choice([{"id": channel, "name": "Channel " + channel, "ranges": random_ranges(rng, 16)}, {"id": 3}, "x"])
            for channel in rng.sample(ids, rng.randint(0, 3))
        ],
        "outside": random_ranges(rng, 16),
        "marks": [
            rng.choice(
                [
                    {
                        "id": "P%d" % rng.randint(1, 9),
                        "line": rng.choice([rng.randint(1, 20), "4", True]),
                        "channel": rng.choice(ids + [""]),
                        "partners": rng.choice([["1", "2"], [], None, "12"]),
                        "blocking": rng.choice([True, False]),
                    },
                    {"line": rng.randint(1, 20)},
                    "mark",
                ]
            )
            for _ in range(rng.randint(0, 4))
        ],
    }
    for key in rng.sample(sorted(member), rng.randint(0, 2)):
        if rng.random() < 0.3:
            del member[key]
    ctx = {"channels": member} if rng.random() < 0.95 else {}
    if rng.random() < 0.5:
        ctx["input"] = {
            "scope": rng.choice(["selection", "selection", "document"]),
            "startLine": rng.choice([rng.randint(1, 8), 0, "3", None]),
        }
    return ["channels", ctx, lines, rng.choice(ids + [None, "missing"]), rng.randint(-1, 22)]


_NUMBER_CHARS = "0123456789" * 3 + "..+-, e5"


def random_number(rng):
    if rng.random() < 0.7:
        sign = rng.choice(["", "", "-", "+"])
        whole = "".join(rng.choice("0123456789") for _ in range(rng.randint(0, 6)))
        frac = "".join(rng.choice("0123456789") for _ in range(rng.randint(0, 6)))
        point = rng.choice([".", ".", ".", ","]) if (frac or rng.random() < 0.3) else ""
        return sign + whole + point + frac
    return "".join(rng.choice(_NUMBER_CHARS) for _ in range(rng.randint(0, 8)))


#: Characters ``unreadable_value`` may meet: dashes, minus signs, quotation marks, look-alike
#: letters. All of them are in the name table of the Rust side (``rust_unicode_names.py``).
ODD_CHARACTERS = (
    "\u2013\u2014\u2212\u2010\u2011\u2012\u2015\ufe63\uff0d\u00ad\u00b1\u00d7\u2018\u201c"
    "\u00a0\u2009\u0425\u0397\u00e9\u00b0\u2264\u207b\u208b\u2796"
)


def helper_requests(rng, lines, count):
    """``tool_label``, ``preceding_lines``, the results and ``unreadable_value``."""
    out = []
    stations = ["1", "01", "0101", "0", "000", "12", "1234", "123456", '"MILL_D10"', '"007"', '""', '"', "QS5", "", "T1", "0A", "00.5"]
    for _ in range(count * 10):
        tool = rng.choice(stations) if rng.random() < 0.6 else "".join(rng.choice('0123456789"AQ.') for _ in range(rng.randint(0, 7)))
        out.append(["label", tool, rng.random() < 0.5, rng.random() < 0.5])
        above = [rng.choice(lines) for _ in range(rng.randint(0, 4))]
        scope = {
            "scope": rng.choice(["selection", "selection", "selection", "document", "none", None]),
            "startLine": rng.choice([len(above) + 1, len(above) + 1, len(above) + 1, len(above), 0, True, "3", 2.0, None]),
            "precedingLines": rng.choice([above, above, above, above + [5], "ab", None]),
        }
        for key in rng.sample(sorted(scope), rng.randint(0, 1)):
            if rng.random() < 0.3:
                del scope[key]
        out.append(["preceding", {"input": scope} if rng.random() < 0.95 else rng.choice([{}, {"input": "x"}])])
        findings = rng.choice([None, [], [{"line": rng.randint(1, 90), "message": rng.choice(lines), "severity": "warning"}]])
        message = rng.choice([None, "", rng.choice(lines)])
        rows = [{"tool": "T%d" % i, "line": i, "feed": rng.choice([None, 1.5, "F200", True])} for i in range(rng.randint(0, 3))]
        columns = [{"key": "tool", "label": "Tool"}, {"key": "line", "label": "Line"}]
        out.append(["report", rng.choice(lines), columns, rows, message, findings])
        out.append(["envelope", "\n".join(rng.choice(lines) for _ in range(rng.randint(0, 3))), message, findings])
    for profile_id in helpers.profile_ids():
        for _ in range(count * 6):
            line = rng.choice(lines)
            for _ in range(rng.randint(1, 2)):
                # Behind a letter where there is one, else anywhere.
                places = [i + 1 for i, ch in enumerate(line) if ch.isalpha()] or [len(line)]
                at = rng.choice(places) if rng.random() < 0.8 else rng.randint(0, len(line))
                line = line[:at] + rng.choice(ODD_CHARACTERS) + line[at:]
            out.append(["unreadable", {"$": profile_id}, line])
    return out


def requests(rng, lines, count):
    out = helper_requests(rng, lines, count)
    # Regular expressions.
    by_case = {}
    for _, profile in profiles():
        ignore_case = not (isinstance(profile.get("syntax"), dict) and profile["syntax"].get("caseSensitive") is True)
        by_case.setdefault(ignore_case, set()).update(patterns_of(profile))
    for ignore_case, patterns in sorted(by_case.items()):
        for pattern in sorted(patterns):
            for line in rng.sample(lines, min(count, len(lines))):
                pos = rng.randint(0, len(line))
                out.append(["search", pattern, ignore_case, line, 0])
                out.append(["search", pattern, ignore_case, line, pos])
                out.append(["match", pattern, ignore_case, line, pos])
    # Numbers.
    decimals = ["keep", "keep", 0, 1, 2, 3, 4, 6, "3", 2.7, True, "x", None]
    for _ in range(count * 60):
        raw = random_number(rng)
        out.append(["parse", raw])
        out.append(["scale", raw, random_number(rng)])
        fmt = {
            "decimals": rng.choice(decimals),
            "trailingZeros": rng.choice(["keep", "drop"]),
            "keepPoint": rng.choice([True, False]),
            "plusSign": rng.choice(["keep", "always", "never", "signed"]),
        }
        if rng.random() < 0.1:
            del fmt[rng.choice(sorted(fmt))]
        original = rng.choice([None, random_number(rng), random_number(rng)])
        out.append(["format", rng.choice([raw, " " + raw + " "]), original, fmt, rng.choice([True, False])])
    # Codes.
    words = set()
    for line in lines:
        words.update(line.split())
    for word in sorted(words):
        out.append(["code", word])
    alphabet = "GMTgcl 0123456789.+-\t  DEFALLßé"
    for _ in range(count * 40):
        out.append(["code", "".join(rng.choice(alphabet) for _ in range(rng.randint(0, 9)))])
    # Channels.
    for _ in range(count * 40):
        out.append(random_channels_request(rng))
    return [r for r in out if all(usable(a) for a in r if isinstance(a, str))]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--lines", type=int, default=150, help="lines each pattern is run over")
    parser.add_argument("--seed", type=int, default=20261205)
    parser.add_argument("--show", type=int, default=10)
    args = parser.parse_args()

    rng = random.Random(args.seed)
    goldens = [line for line in lex_fuzz.golden_lines() if usable(line)]
    lines = rng.sample(goldens, min(4000, len(goldens))) + [
        line for line in lex_fuzz.random_lines(args.seed, 1500) if usable(line)
    ]
    asked = requests(rng, lines, args.lines)

    defs = [["def", profile_id, helpers.resolved_profile(profile_id)] for profile_id in helpers.profile_ids()]
    run = subprocess.run(
        [str(rust_binary()), "misc-dump"],
        input="\n".join(json.dumps(request, ensure_ascii=False) for request in defs + asked).encode("utf-8"),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    if run.returncode != 0:
        print("the Rust side failed: %s" % run.stderr.decode("utf-8", "replace").strip())
        return 1
    rust = run.stdout.decode("utf-8").split("\n")[:-1][len(defs) :]
    if len(rust) != len(asked):
        print("%d answers from Rust for %d requests" % (len(rust), len(asked)))
        return 1

    cache = {}
    differences = {}
    counts = {}
    for request, ours in zip(asked, rust):
        op = request[0]
        counts[op] = counts.get(op, 0) + 1
        theirs = json.dumps(python_answer(request, cache), ensure_ascii=False)
        if ours != theirs:
            differences[op] = differences.get(op, 0) + 1
            if differences[op] <= args.show:
                print("%s\n  rust   %s\n  python %s" % (json.dumps(request, ensure_ascii=False), ours, theirs))
    for op in sorted(counts):
        print("%s: %d requests, %d differences" % (op, counts[op], differences.get(op, 0)))
    return 1 if differences else 0


if __name__ == "__main__":
    sys.exit(main())
