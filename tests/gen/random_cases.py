"""Writes the random cases of the built-in commands: ``tests/fixtures/recorded/random/``.

Decision 4 of candidate 2 in ``docs/planning/deepening.md``: the generator of the random
comparison stays as a tool to make new cases. It answers through the crate binary
(``gedit-nc run <command>``), and ``tests/recorded.rs`` in ``src-tauri/crates/gedit-nc``
replays every case. Run it from the repository root::

    python tests/gen/random_cases.py                    # every command
    python tests/gen/random_cases.py --only scale_feed  # the commands whose name has this

For each command, the tool makes ``RANDOM_RUNS`` runs with a fixed seed: a program of
``RANDOM_LINES`` fixture lines and at least 50 changed lines, random parameters (most of
them values a form sends, some odd ones), and a context of an effective profile of
``tests/fixtures/resolved/effective``, as a whole document, as a selection with the lines
above it, or with the channels of a channel golden. The seed of a command is the ``seed``
of its file when the file exists, else ``RANDOM_SEED`` plus the command's place in the list.
The commands are the ``<name>.header`` files of the crate, in the order of the crate's list.

With the crate unchanged, a run writes the same bytes. A run after a wanted change of a
command's output writes the new answers: read the diff, then commit it with the change.

The store format (``$fixture``, ``$shared``, ``$base``/``$edit``, ``$file``, ``$lines``,
``$input``, ``$join``) is described in ``tests/fixtures/recorded/README.md`` and read by
``tests/store/mod.rs`` in the crate. The encoder here writes it.

Builds the release binary of the crate first (``cargo build --release``), or uses the one
``GEDIT_NC_BIN`` names. Standard library only, Python 3.9 or newer. Not a test module.
"""

from __future__ import annotations

import argparse
import difflib
import hashlib
import json
import os
import random
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any, Dict, Iterator, List, Optional, Sequence, Tuple

REPO_ROOT = Path(__file__).resolve().parents[2]
FIXTURES_DIR = REPO_ROOT / "tests" / "fixtures"
RESOLVED_DIR = FIXTURES_DIR / "resolved"
RECORDED = FIXTURES_DIR / "recorded"
SHARED = RECORDED / "shared"
CRATE = REPO_ROOT / "src-tauri" / "crates" / "gedit-nc"

#: Runs per command, the lines of a generated program before its changed lines (the
#: generator adds at least 50 of those), and the first seed.
RANDOM_RUNS = 50
RANDOM_LINES = 40
RANDOM_SEED = 20261210


# ---------------------------------------------------------------------------
# Fixtures
# ---------------------------------------------------------------------------


def read_text(path: Path) -> str:
    """A fixture as text. Always UTF-8 and always LF, like a command's stdin."""
    return path.read_bytes().decode("utf-8").replace("\r\n", "\n").replace("\r", "\n")


def read_lines(path: Path) -> List[str]:
    return read_text(path).split("\n")


def load_json(path: Path) -> Any:
    return json.loads(path.read_text(encoding="utf-8"))


def read_fixture_text(rel: str) -> str:
    return read_text(FIXTURES_DIR / rel)


def commands() -> List[str]:
    """The built-in commands: the header files of the crate, by file name (the crate's order)."""
    return sorted(path.stem for path in (CRATE / "src").glob("*.header"))


def header_ids(command: str) -> List[str]:
    """The ids of the ``[[params]]`` of a command's header, in order."""
    text = read_text(CRATE / "src" / (command + ".header"))
    return [line.split('"')[1] for line in text.split("\n") if line.startswith('# id = "')]


def resolved_codes(dialect: str) -> List[Dict[str, Any]]:
    """The entries of a resolved code database, as ``context["codes"]`` carries them."""
    codes = load_json(RESOLVED_DIR / "codes" / (dialect + ".json")).get("codes")
    return codes if isinstance(codes, list) else []


def make_context(params: Dict[str, Any], profile: Dict[str, Any], codes: Sequence[Dict[str, Any]]) -> Dict[str, Any]:
    """A ``ScriptContextV2`` (plan §7.5) of an unsaved document."""
    return {
        "contract": 2,
        "document": {
            "path": None,
            "name": "Untitled-1",
            "profile": profile.get("id", "fanuc-gcode"),
            "encoding": "utf-8",
            "hasBom": False,
            "lineEnding": "lf",
            "modified": False,
        },
        "input": {"scope": "document", "startLine": 1, "endLine": 1},
        "cursor": {"line": 1, "column": 1},
        "params": dict(params),
        "profile": profile,
        "codes": list(codes),
    }


# ---------------------------------------------------------------------------
# The programs
# ---------------------------------------------------------------------------

#: The folders of ``tests/fixtures/nc`` a profile's own programs are in, by profile id.
OWN = {
    "fanuc-gcode": ["fanuc"],
    "fanuc-lathe": ["fanuc-lathe", "fanuc"],
    "haas": ["haas", "fanuc"],
    "mazak": ["mazak", "fanuc"],
    "brother": ["brother", "fanuc"],
    "mazak-t": ["mazak-t", "fanuc-lathe"],
    "heidenhain-klartext": ["heidenhain"],
    "heidenhain-iso": ["heidenhain-iso"],
    "okuma-osp": ["okuma"],
    "okuma-osp-mill": ["okuma-osp-mill"],
    "sinumerik": ["sinumerik"],
    "sinumerik-mill": ["sinumerik-mill", "sinumerik"],
    "fagor-8065": ["fagor-8065"],
}


def usable(line: str) -> bool:
    """A line a command can be handed: one line, and text UTF-8 can carry."""
    if "\n" in line:
        return False
    try:
        line.encode("utf-8")
    except UnicodeEncodeError:
        return False
    return True


def programs() -> List[Tuple[str, List[str]]]:
    """Every fixture program as ``(path relative to tests/fixtures, lines)``."""
    out = []
    for folder in ("nc", "modal"):
        for path in sorted((FIXTURES_DIR / folder).rglob("*")):
            if not path.is_file() or path.suffix == ".json":
                continue
            try:
                lines = read_lines(path)
            except (UnicodeDecodeError, OSError):
                continue
            lines = [line for line in lines if usable(line)]
            if lines:
                out.append((path.relative_to(FIXTURES_DIR).as_posix(), lines))
    return out


_POOL = (
    list("GXYZABCIJKRSFMTNOLPQUVWHDE") + list("0123456789") + list("+-.,;:()[]#=*/%$<>\"~\\_ ") + ["\t", "\xa0", "é", " "]
)


def mutate(rng: random.Random, line: str) -> str:
    """The line with one to three small changes."""
    for _ in range(rng.randrange(1, 4)):
        if line == "":
            line = rng.choice(_POOL)
            continue
        i = rng.randrange(0, len(line))
        action = rng.randrange(0, 5)
        if action == 0:
            line = line[:i] + rng.choice(_POOL) + line[i:]
        elif action == 1:
            line = line[:i] + line[i + 1 :]
        elif action == 2:
            line = line[:i] + rng.choice(_POOL) + line[i + 1 :]
        elif action == 3:
            line = line[:i] + line[i] + line[i:]
        else:
            line = line[:i]
    return line


def mutated_lines(seed: int, base: List[str], count: int) -> Iterator[str]:
    rng = random.Random(seed)
    if not base:
        return
    for _ in range(count):
        yield mutate(rng, rng.choice(base))


def lines_for(profile_id: str, all_programs: List[Tuple[str, List[str]]], rng: random.Random, budget: int) -> List[str]:
    """The program of a run: the profile's own files, the others, then changed lines."""
    own_folders = OWN.get(profile_id, [])
    own = [p for p in all_programs if any("/%s/" % f in "/" + p[0] or p[0].startswith("modal/%s/" % profile_id) for f in own_folders)]
    others = [p for p in all_programs if p not in own]
    rng.shuffle(own)
    rng.shuffle(others)
    lines: List[str] = []
    for _, program in own + others:
        if len(lines) >= budget:
            break
        lines.extend(program)
    lines = lines[:budget]
    changed = [line for line in mutated_lines(rng.randrange(1 << 30), lines, max(50, budget // 8)) if usable(line)]
    return lines + changed


# ---------------------------------------------------------------------------
# The parameters and the context
# ---------------------------------------------------------------------------

NUMBERS = [None, "", "0", "1", "0.05", "50", "80", "100", "120", "150.5", "1000", "2500", 90, 12.5, "abc", "1e3", "-5", " 75 ", True]
DECIMALS = [None, "", "keep", "0", "1", "2", "3", "4", 2, "11", "x", " 3 ", False]
CHOICES = [None, "auto", "yes", "no", True, False, "maybe"]


def limits_blocks() -> List[Any]:
    """Limits blocks of a machine: the ones the goldens of Program checks run with, and odd ones."""
    found = []
    root = FIXTURES_DIR / "scripts" / "program_checks"
    for directory in sorted(p for p in root.iterdir() if p.is_dir()):
        options = directory / "case.json"
        if options.is_file():
            limits = load_json(options).get("limits")
            if isinstance(limits, dict):
                found.append(limits)
    return found + [{}, {"spindle": {"maxSpeed": 3000}}, {"axes": {"X": {"min": -10, "max": 100}, "Z": {"min": -50, "max": "5"}}}, "x"]


LIMITS = limits_blocks()

#: Motion blocks of a machine (`machine.motion`, plan section 6.4), whole, partial and odd.
MOTION = [
    {"units": "mm", "rapid": {"X": 30000, "Y": 30000, "Z": 20000}, "rapidKind": "straight", "maxFeed": 5000, "toolChange": 4, "peckRetract": 0.5, "peckClearance": 1},
    {"units": "inch", "rapid": {"X": 1000, "Z": 800, "C": 3600}, "rapidKind": "per-axis", "toolChange": 2.5},
    {"units": "mm", "peckRetract": 0.2, "peckClearance": 0.5},
    {"rapid": {"X": "12000", "Y": 12000}, "maxFeed": "3000"},
    {},
    "x",
]

_SHIFT = ["0", "1", "-2", "0.5", "10", "1.25", "-0.002", "0.0005", 5, 2.5, "25.4"]
_POINT = ["0", "10", "12.5", "-3.75", "2.5005", 5, 20]
_ANGLE = ["90", "180", "270", "30", "45", "-90", "360", "12.5", "0", 90, 33.3]
_RATE = ["12000", "24000", "30000", 15000, "800", "0", ""]
_PECK = ["0.5", "1", "0.2", 0.5, "", "0"]
#: The number fields of the geometry and cycle commands: (key, usual values, chance).
GEOMETRY_PARAMS = {
    "translate": [("dx", _SHIFT, 0.6), ("dy", _SHIFT, 0.5), ("dz", _SHIFT, 0.5)],
    "rotate": [("cx", _POINT, 0.6), ("cy", _POINT, 0.6), ("angle", _ANGLE, 0.95)],
    "mirror": [("px", _POINT, 0.5), ("py", _POINT, 0.5), ("angle", _ANGLE, 0.5), ("z0", _POINT, 0.5)],
    "extents": [],
    "expand_cycles": [("peckRetract", _PECK, 0.6), ("peckClearance", _PECK, 0.6)],
    "time_estimate": [
        ("peckRetract", _PECK, 0.5), ("peckClearance", _PECK, 0.5),
        ("rapidX", _RATE, 0.7), ("rapidY", _RATE, 0.7), ("rapidZ", _RATE, 0.7),
        ("rapidA", _RATE, 0.2), ("rapidB", _RATE, 0.2), ("rapidC", _RATE, 0.3),
        ("maxFeed", ["3000", "5000", 10000, ""], 0.5), ("toolChange", ["2", "4", 6, "3.5", ""], 0.6),
    ],
}


def random_params(command: str, rng: random.Random) -> Dict[str, Any]:
    """Parameters a form could send, and a few it could not."""
    params: Dict[str, Any] = {}

    def maybe(key: str, values: List[Any], chance: float = 0.6) -> None:
        if rng.random() < chance:
            params[key] = rng.choice(values)

    if command == "tool_list":
        maybe("description", ["profile", "auto", "above", "below", "trailing", "x", None])
        maybe("dropLeadingZeros", ["profile", "yes", "no", None])
        maybe("feedSpeed", [True, True, True, False, None])
        return params
    if command == "address_arithmetic":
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
    if command == "program_checks":
        # One check box per check, in the order of the form.
        ids = header_ids("program_checks")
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
    if command in GEOMETRY_PARAMS:
        usual = rng.random() < 0.8
        for key, values, chance in GEOMETRY_PARAMS[command]:
            maybe(key, values if usual else values + NUMBERS, chance)
        if command == "mirror":
            maybe("about", ["auto", "y-axis", "x-axis", "line", "z"] if usual else ["auto", "line", "x", None, 1], 0.85)
        if command in ("translate", "rotate", "mirror"):
            maybe("decimals", ["keep", "3", "4"] if usual else DECIMALS, 0.4)
        if command in ("expand_cycles", "time_estimate"):
            maybe("motionUnits", ["mm", "inch", ""] if usual else ["mm", "x", None, 1], 0.4)
        if command == "time_estimate":
            maybe("rapidKind", ["straight", "per-axis", ""] if usual else ["straight", "x", None], 0.6)
            maybe("format", ["table", "csv"] if usual else ["table", "csv", "x", None], 0.7)
        return params
    usual = rng.random() < 0.7
    maybe("percent", ["50", "80", "110", "125.5", 90, "100"] if usual else NUMBERS, 0.9)
    maybe("decimals", ["keep", "0", "1", "2", "3"] if usual else DECIMALS)
    low, high = ("minFeed", "maxFeed") if command == "scale_feed" else ("minSpeed", "maxSpeed")
    maybe(low, ["0.05", "10", "100", "500"] if usual else NUMBERS, 0.3)
    maybe(high, ["0.3", "200", "1000", "3000"] if usual else NUMBERS, 0.3)
    maybe("onlyAbove", ["0.1", "50", "200"] if usual else NUMBERS, 0.2)
    maybe("onlyBelow", ["0.4", "500", "2000"] if usual else NUMBERS, 0.2)
    if command == "scale_feed":
        maybe("limitUnit", ["auto", "per-minute", "per-rev", "x", None], 0.5)
        maybe("perRevolution", CHOICES, 0.5)
        maybe("inverseTime", [True, False, None], 0.4)
    else:
        maybe("surfaceSpeed", CHOICES, 0.5)
        maybe("speedLimits", [True, False, None], 0.4)
        maybe("otherSpindles", [True, False, None], 0.4)
    return params


def channel_members() -> List[Dict[str, Any]]:
    """The ``channels`` members of the channel goldens, to lay over a generated program."""
    out = []
    for path in sorted((RESOLVED_DIR / "channels").rglob("*.json")):
        data = load_json(path)
        if isinstance(data, dict) and isinstance(data.get("channels"), dict):
            out.append(data["channels"])
    return out


def generated_context(entry: Dict[str, Any], params: Dict[str, Any], lines: List[str], rng: random.Random, members: List[Dict[str, Any]]) -> Tuple[Dict[str, Any], str]:
    """One context over ``lines``: a document, a selection with the lines above, or channels."""
    context = make_context(params=params, profile=entry["profile"], codes=resolved_codes(entry["codes"]))
    context["machine"] = entry["machine"]
    kind = rng.choice(["document", "document", "selection", "selection", "channels", "selection-bare"])
    if rng.random() < 0.2:
        # A machine with a limits block, as the app sends one (`context.machine.limits`).
        context["machine"] = dict(entry["machine"], limits=rng.choice(LIMITS))
    if rng.random() < 0.2:
        # And one with a motion block (`context.machine.motion`).
        context["machine"] = dict(context["machine"], motion=rng.choice(MOTION))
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


# ---------------------------------------------------------------------------
# The crate
# ---------------------------------------------------------------------------


def crate_binary() -> Path:
    """The ``gedit-nc`` binary: the one ``GEDIT_NC_BIN`` names, or a fresh release build."""
    given = os.environ.get("GEDIT_NC_BIN")
    if given:
        return Path(given)
    subprocess.run(["cargo", "build", "--release", "--quiet"], cwd=str(CRATE), check=True)
    name = "gedit-nc.exe" if sys.platform == "win32" else "gedit-nc"
    return CRATE / "target" / "release" / name


def crate_answer(binary: Path, command: str, context_text: str, text: str) -> Tuple[int, str, str]:
    """``(exit code, stdout, stderr)`` of ``gedit-nc run <command>`` on one run."""
    with tempfile.TemporaryDirectory(prefix="gedit-random-") as temp:
        path = Path(temp) / "context.json"
        path.write_text(context_text, encoding="utf-8")
        env = dict(os.environ, GEDIT_CONTEXT=str(path))
        done = subprocess.run([str(binary), "run", command], input=text.encode("utf-8"), env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False)
    return done.returncode, done.stdout.decode("utf-8"), done.stderr.decode("utf-8")


# ---------------------------------------------------------------------------
# The store (the format is in tests/fixtures/recorded/README.md)
# ---------------------------------------------------------------------------

RESERVED = ("$fixture", "$member", "$shared", "$base", "$edit", "$input", "$join", "$file", "$lines", "$chain")

#: A value larger than this (as JSON text) goes into ``shared/`` when it is in no fixture.
SHARED_FROM = 1500
#: The members of a context that can be large and repeat from case to case.
SHARED_MEMBERS = ("profile", "codes", "machine", "channels")
#: An input at least this long is stored as a reference to the fixture file it equals.
FILE_FROM = 1000
#: A stored answer longer than this is kept as the MD5 of stdout and its length (with the
#: payload's ``message``): the replay stays exact, only a difference is not shown.
DIGEST_FROM = 4000


def dumps(value: Any) -> str:
    """The JSON text of ``value``: keys in their order, non-ASCII kept, no blanks."""
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"), allow_nan=False)


def check_plain(value: Any) -> None:
    """Fails when ``value`` holds an object with a reserved key."""
    stack = [value]
    while stack:
        item = stack.pop()
        if isinstance(item, dict):
            for key in item:
                if key in RESERVED:
                    raise ValueError("the data uses the reserved key %s" % key)
            stack.extend(item.values())
        elif isinstance(item, list):
            stack.extend(item)


def edit_of(base: Any, value: Any) -> Optional[Dict[str, Any]]:
    """The edit that makes ``value`` out of ``base``, or ``None`` for two different kinds."""
    if isinstance(base, dict) and isinstance(value, dict):
        if list(base) == list(value):
            patch: List[Any] = []
            for key, item in value.items():
                if dumps(base[key]) == dumps(item):
                    continue
                sub = edit_of(base[key], item)
                if sub is not None and len(dumps(sub)) < len(dumps(item)):
                    patch.append([key, {"$edit": sub}])
                else:
                    patch.append([key, item])
            return {"patch": patch}
        entries: List[Any] = []
        for key, item in value.items():
            if key in base and dumps(base[key]) == dumps(item):
                entries.append(key)
                continue
            if key in base:
                sub = edit_of(base[key], item)
                if sub is not None and len(dumps(sub)) < len(dumps(item)):
                    entries.append([key, {"$edit": sub}])
                    continue
            entries.append([key, item])
        return {"keys": entries}
    if isinstance(base, list) and isinstance(value, list):
        a = [dumps(item) for item in base]
        b = [dumps(item) for item in value]
        segments: List[Any] = []

        def add(*items: Any) -> None:
            if segments and segments[-1][0] == "+":
                segments[-1].extend(items)
            else:
                segments.append(["+", *items])

        matcher = difflib.SequenceMatcher(None, a, b, autojunk=False)
        for tag, i1, i2, j1, j2 in matcher.get_opcodes():
            if tag == "equal":
                segments.append(["=", i1, i2])
            elif tag == "replace" and i2 - i1 == j2 - j1:
                for k in range(i2 - i1):
                    sub = edit_of(base[i1 + k], value[j1 + k])
                    if sub is not None and len(dumps(sub)) < len(b[j1 + k]):
                        segments.append(["~", i1 + k, sub])
                    else:
                        add(value[j1 + k])
            elif tag in ("replace", "insert"):
                add(*value[j1:j2])
        return {"items": segments}
    return None


class Library:
    """The values a stored value can point at: the members of the resolved fixtures."""

    def __init__(self) -> None:
        self.by_text: Dict[str, Dict[str, Any]] = {}
        self.values: List[Tuple[Dict[str, Any], Any, str]] = []
        found: List[Tuple[Path, Optional[str]]] = []
        for path in sorted(RESOLVED_DIR.glob("profiles/*.json")):
            found.append((path, None))
        for path in sorted(RESOLVED_DIR.glob("codes/*.json")):
            found.append((path, "codes"))
        # The shallow files first, so that a value both a profile's defaults and a golden's machine
        # hold is named after the defaults.
        nested = sorted(RESOLVED_DIR.glob("effective/**/*.json"), key=lambda p: (len(p.parts), p.as_posix()))
        for path in nested + sorted(RESOLVED_DIR.glob("channels/**/*.json")):
            for member in ("profile", "machine", "channels"):
                found.append((path, member))
        for path, member in found:
            data = load_json(path)
            if member is not None:
                if not isinstance(data, dict) or member not in data:
                    continue
                data = data[member]
            if not isinstance(data, (dict, list)) or not data:
                continue
            text = dumps(data)
            if text in self.by_text:
                continue
            ref = {"$fixture": path.relative_to(FIXTURES_DIR).as_posix(), "$member": member}
            self.by_text[text] = ref
            self.values.append((ref, data, text))
        self._encoded: Dict[str, Any] = {}

    def encode(self, value: Any) -> Any:
        """``value`` as a reference, an edit of a fixture value, or itself (cached by its text)."""
        text = dumps(value)
        if text in self._encoded:
            return self._encoded[text]
        if text in self.by_text:
            out: Any = self.by_text[text]
        else:
            out = value
            best = len(text) // 2
            for ref, base, base_text in self.values:
                if type(base) is not type(value):
                    continue
                if isinstance(value, dict) and value.get("id") != base.get("id") and "id" in value:
                    continue
                if abs(len(base_text) - len(text)) > len(text):
                    continue
                edit = edit_of(base, value)
                size = len(dumps(edit))
                if size < best:
                    best, out = size, {"$base": ref, "$edit": edit}
        self._encoded[text] = out
        return out


def encode_text(text: str, input_lines: List[str]) -> Any:
    """A text written by a run: itself, or an edit of the input's lines when that is shorter."""
    edit = edit_of(input_lines, text.split("\n"))
    encoded = {"$join": {"$base": {"$input": "lines"}, "$edit": edit}}
    return encoded if len(dumps(encoded)) < len(dumps(text)) else text


def write_text(path: Path, text: str) -> None:
    """Writes UTF-8 with LF endings, only when the bytes differ (so the file's time stays)."""
    data = text.encode("utf-8")
    if path.is_file() and path.read_bytes() == data:
        return
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)


def write_cases(path: Path, header: Dict[str, Any], cases: List[Dict[str, Any]]) -> None:
    """``{"$format": 1, <header>, "cases": [...]}`` with one case per line."""
    head = dict({"$format": 1}, **header)
    body = ",\n".join(dumps(case) for case in cases)
    text = dumps(head)[:-1] + (',"cases":[\n' + body + "\n]}\n" if cases else ',"cases":[]}\n')
    write_text(path, text)


def _sha(*parts: str) -> str:
    digest = hashlib.sha256()
    for part in parts:
        digest.update(part.encode("utf-8"))
        digest.update(b"\0")
    return digest.hexdigest()


class Writer:
    """The library, the shared values and the fixture files the cases point at."""

    def __init__(self) -> None:
        self.library = Library()
        self.shared: Dict[str, str] = {}
        self._files: Optional[Dict[str, str]] = None

    def files(self) -> Dict[str, str]:
        """Every text fixture outside ``recorded`` and ``resolved``, by its text (the first path)."""
        if self._files is None:
            self._files = {}
            for path in sorted(FIXTURES_DIR.rglob("*")):
                rel = path.relative_to(FIXTURES_DIR).as_posix()
                if not path.is_file() or rel.startswith(("recorded/", "resolved/")) or path.suffix == ".json":
                    continue
                try:
                    text = read_fixture_text(rel)
                except UnicodeDecodeError:
                    continue
                if len(text) >= FILE_FROM:
                    self._files.setdefault(text, rel)
        return self._files

    def put_shared(self, kind: str, encoded: Any) -> Dict[str, str]:
        """A value of ``shared/``, named by the start of the SHA-256 of its text."""
        text = dumps(encoded)
        name = "%s-%s" % (kind, hashlib.sha256(text.encode("utf-8")).hexdigest()[:12])
        self.shared[name] = text
        return {"$shared": name}

    def value(self, kind: str, value: Any) -> Any:
        """A large value: a reference into the fixtures, an edit of one, or a shared value."""
        encoded = self.library.encode(value)
        is_ref = isinstance(encoded, dict) and "$fixture" in encoded
        if not is_ref and len(dumps(encoded)) > SHARED_FROM:
            return self.put_shared(kind, encoded)
        return encoded

    def context(self, context: Dict[str, Any]) -> Dict[str, Any]:
        check_plain(context)
        out: Dict[str, Any] = {}
        for key, value in context.items():
            if key in SHARED_MEMBERS and isinstance(value, (dict, list)) and len(dumps(value)) > 300:
                out[key] = self.value(key, value)
            else:
                out[key] = value
        return out

    def text(self, text: str) -> Any:
        """An input: the fixture file it is, or the lines of one it is, or itself."""
        if len(text) < FILE_FROM:
            return text
        if text in self.files():
            return {"$file": self.files()[text]}
        for whole, rel in self.files().items():
            at = whole.find(text)
            if at < 0 or (at > 0 and whole[at - 1] != "\n"):
                continue
            end = at + len(text)
            if end < len(whole) and whole[end] != "\n":
                continue
            start = whole.count("\n", 0, at)
            return {"$lines": [rel, start, start + text.count("\n") + 1]}
        return text

    def write_shared(self) -> None:
        """Writes every shared value a case points at. A value of another part stays."""
        for name, text in sorted(self.shared.items()):
            write_text(SHARED / (name + ".json"), text + "\n")


def command_case(writer: Writer, test: str, context_text: str, text: str, answer: Tuple[int, str, str]) -> Dict[str, Any]:
    """One stored run: its name, the context, the input and the answer."""
    code, out, err = answer
    context = json.loads(context_text)
    lines = text.split("\n")
    case: Dict[str, Any] = {"id": _sha(context_text, text)[:12], "test": test, "context": writer.context(context), "input": writer.text(text), "code": code}
    if err:
        case["stderr"] = err
    payload = None
    try:
        payload = json.loads(out)
    except ValueError:
        pass
    if isinstance(payload, dict) and json.dumps(payload, ensure_ascii=False) + "\n" == out:
        check_plain(payload)
        if isinstance(payload.get("text"), str):
            payload["text"] = encode_text(payload["text"], lines)
        case["payload"] = payload
    else:
        case["stdout"] = out
    stored = case.get("payload", case.get("stdout"))
    if len(dumps(stored)) > DIGEST_FROM:
        del case["payload" if "payload" in case else "stdout"]
        data = out.encode("utf-8")
        case["stdoutMd5"] = hashlib.md5(data).hexdigest()
        case["stdoutBytes"] = len(data)
        if isinstance(payload, dict) and isinstance(payload.get("message"), str):
            case["message"] = payload["message"]
    return case


# ---------------------------------------------------------------------------
# The cases
# ---------------------------------------------------------------------------


def seed_of(command: str, place: int) -> int:
    """The seed of a command: the one its file was written with, else a new one."""
    path = RECORDED / "random" / (command + ".json")
    if path.is_file():
        with path.open(encoding="utf-8") as stream:
            head = json.loads(stream.readline().split(',"cases":[')[0] + "}")
        if isinstance(head.get("seed"), int):
            return head["seed"]
    return RANDOM_SEED + place


def write_random(only: str) -> List[str]:
    """``recorded/random/<command>.json`` for every command whose name holds ``only``."""
    binary = crate_binary()
    writer = Writer()
    report = []
    all_programs = programs()
    members = channel_members()
    effective = RESOLVED_DIR / "effective"
    entries = [(path.relative_to(effective).as_posix(), load_json(path)) for path in sorted(effective.glob("*/*.json"))]
    for place, command in enumerate(commands()):
        if only not in command:
            continue
        seed = seed_of(command, place)
        rng = random.Random(seed)
        cases = []
        while len(cases) < RANDOM_RUNS:
            name, entry = entries[rng.randrange(len(entries))]
            lines = lines_for(name.split("/")[0], all_programs, rng, RANDOM_LINES)
            params = random_params(command, rng)
            context, text = generated_context(entry, params, lines, rng, members)
            context_text = json.dumps(context, ensure_ascii=False)
            answer = crate_answer(binary, command, context_text, text)
            cases.append(command_case(writer, "%s run %d (%s)" % (command, len(cases) + 1, name), context_text, text, answer))
        write_cases(RECORDED / "random" / (command + ".json"), {"command": command, "seed": seed}, cases)
        report.append("%-18s %d runs written (seed %d)" % (command, len(cases), seed))
    writer.write_shared()
    return report


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--only", default="", help="only the commands whose name contains this")
    args = parser.parse_args()
    print("\n".join(write_random(args.only)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
