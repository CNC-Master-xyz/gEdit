"""Records what the Python oracle answers in the unittest suite, as fixtures the crate replays.

Decision 2 to 4 of candidate 2 in ``docs/planning/deepening.md``: before the oracle
(``tests/python/oracle``) can go, its behaviour tests become fixture folders under
``tests/fixtures/recorded`` that ``src-tauri/crates/gedit-nc`` replays with no Python at all
(``tests/recorded.rs``, ``tests/recorded_inner.rs``).

Run from the repository root (the suite with the hooks takes about 20 minutes)::

    python -m tests.python.record_oracle                  # the suite, then every fixture
    python -m tests.python.record_oracle --part random    # only the frozen random runs
    python -m tests.python.record_oracle --part random --answers crate   # answered by the crate
    python -m tests.python.record_oracle --keep /tmp/c.json   # also keep the raw captures
    python -m tests.python.record_oracle --captures /tmp/c.json   # write from kept captures

Three parts:

``commands``
    The suite runs as ``python -m unittest discover -s tests/python -t .`` runs it, with hooks:
    ``helpers.run_script`` (a script in a child process) and ``gedit_nc.load_context`` /
    ``read_input`` (a script's ``main`` in this process, however a test swapped them) note the
    command, the context and the input of every run of one of the eleven built-in commands.
    No test logic is copied. A run with the same command, context and input as a golden folder
    of ``tests/fixtures/scripts`` or as an earlier run is dropped. Each remaining run is run
    again here, in this process and without the test's patches, the way
    ``rust_scripts_compare.run_python`` runs it; its exit code, stdout and stderr are the
    recorded answer. ``recorded/commands/<command>.json``.
``inner``
    The calls a test makes itself (not through a command) to the lexer, the number and
    machine readers, the modal interpreter, the path tracker, the drilling cycles and the
    geometry: their inputs become documents for the crate's dump commands (``lex-dump``,
    ``misc-dump``, ``modal-dump``, ``path-dump``, ``cycles-dump``, ``geom-dump``,
    ``geom-calls``), and the oracle's dump of each (the Python half of the
    ``rust_*_compare.py`` scripts) is the recorded answer. ``recorded/inner/<area>.json``.
``random``
    50 generated runs per command from the generator of ``rust_scripts_compare.py`` with fixed
    seeds, with the oracle's answer (``--answers crate``: the answer of the crate's current
    build, which writes the same files while the two agree). ``recorded/random/<command>.json``.

The values the contexts share (the resolved profile, its code database, its machine) are
stored once, as references into ``tests/fixtures/resolved`` or into ``recorded/shared``
(``recorded_store.py``). The output is deterministic: a second run writes the same bytes
(the hash seed is fixed to 0 by re-running the interpreter when it is not).

Not a test module.
"""

from __future__ import annotations

import argparse
import collections
import functools
import hashlib
import importlib
import inspect
import json
import os
import subprocess
import sys
import tempfile
import threading
import time
import types
import unittest
from decimal import Decimal
from pathlib import Path
from typing import Any, Callable, Dict, List, Optional, Tuple

from tests.python import helpers
from tests.python import recorded_store as store

gedit_nc = helpers.import_gedit_nc()
import _nc_cycles  # noqa: E402  (the oracle folder is on sys.path from here on)
import _nc_geom  # noqa: E402
import _nc_lex  # noqa: E402
import _nc_modal  # noqa: E402
import _nc_path  # noqa: E402

#: The eleven commands, by the name of their oracle script.
COMMANDS = (
    "address_arithmetic",
    "expand_cycles",
    "extents",
    "mirror",
    "program_checks",
    "rotate",
    "scale_feed",
    "scale_speed",
    "time_estimate",
    "tool_list",
    "translate",
)

ORACLE = str(helpers.SCRIPTS_DIR.resolve())
TESTS = str((helpers.REPO_ROOT / "tests" / "python").resolve())
HERE = str(Path(__file__).resolve())
STORE = str(Path(store.__file__).resolve())
COMMAND_FILES = {str((helpers.SCRIPTS_DIR / (name + ".py")).resolve()).lower(): name for name in COMMANDS}


# ===========================================================================
# 1. The capture
# ===========================================================================


class Capture:
    """What the hooks noted while the suite ran."""

    def __init__(self) -> None:
        self.lock = threading.RLock()
        self.on = False
        self.test = ""
        #: The runs of the commands, the first of each (command, context, input), in order.
        self.runs: Dict[Tuple[str, str, str], Dict[str, Any]] = {}
        #: Per command or inner area: how many calls, and the tests that made them.
        self.calls: Dict[str, int] = collections.Counter()
        self.tests_of: Dict[str, set] = collections.defaultdict(set)
        self.inner: Dict[str, List[Dict[str, Any]]] = collections.defaultdict(list)
        self.seen: Dict[str, set] = collections.defaultdict(set)
        self.unrecordable: Dict[str, collections.Counter] = collections.defaultdict(collections.Counter)
        self.pending: Dict[int, Dict[str, Any]] = {}
        self.profiles: Dict[int, Tuple[Any, Optional[str]]] = {}
        self.tests_run = 0
        self.failures: List[str] = []

    def skip(self, area: str, why: str) -> None:
        with self.lock:
            self.unrecordable[area][why] += 1


CAPTURE = Capture()


def _file(frame: Any) -> str:
    return os.path.normcase(os.path.abspath(frame.f_code.co_filename))


_ORACLE_CASE = os.path.normcase(ORACLE)
_OWN = {os.path.normcase(HERE), os.path.normcase(STORE)}


def command_frame() -> Optional[Any]:
    """The frame of the oracle command this call happens inside, or ``None``."""
    frame = sys._getframe(1)
    while frame is not None:
        name = COMMAND_FILES.get(_file(frame).lower())
        if name is not None:
            return frame
        frame = frame.f_back
    return None


def test_call(depth: int = 2) -> bool:
    """Whether the caller ``depth`` frames up is test code (not the oracle, not a command run)."""
    if not CAPTURE.on:
        return False
    frame = sys._getframe(depth)
    while frame is not None and _file(frame) in _OWN:
        frame = frame.f_back
    if frame is None or _file(frame).startswith(_ORACLE_CASE):
        return False
    return command_frame() is None


def json_text(value: Any) -> Optional[str]:
    """``value`` as the JSON text a context file would hold, or ``None`` when it is not JSON."""
    try:
        return json.dumps(value, ensure_ascii=False, allow_nan=False)
    except (TypeError, ValueError):
        return None


def note_run(command: str, context: Any, text: str, via: str) -> None:
    context_text = json_text({} if context is None else context)
    with CAPTURE.lock:
        if context_text is None:
            CAPTURE.skip("commands", "%s: the context is not JSON (a test passed a Python object)" % command)
            return
        CAPTURE.calls[command] += 1
        CAPTURE.tests_of[command].add(CAPTURE.test)
        key = (command, context_text, text)
        if key not in CAPTURE.runs:
            CAPTURE.runs[key] = {"command": command, "context": context_text, "input": text, "test": CAPTURE.test, "via": via}


def hook_run_script() -> None:
    real = helpers.run_script

    def run_script(script_name, stdin="", context=None, interpreter=None):  # type: ignore[no-untyped-def]
        name = script_name[:-3] if script_name.endswith(".py") else script_name
        if CAPTURE.on and name in COMMANDS:
            note_run(name, context, stdin, "child")
        return real(script_name, stdin=stdin, context=context, interpreter=interpreter)

    helpers.run_script = run_script


def _wrap_input(name: str, function: Callable[[], Any]) -> Callable[[], Any]:
    """``load_context`` or ``read_input`` (the real one or a test's stand-in), noted."""
    if getattr(function, "_recorded", False):
        return function

    def wrapped():  # type: ignore[no-untyped-def]
        value = function()
        if CAPTURE.on:
            frame = command_frame()
            if frame is not None:
                command = COMMAND_FILES[_file(frame).lower()]
                with CAPTURE.lock:
                    slot = CAPTURE.pending.setdefault(id(frame), {"command": command})
                    slot[name] = value
                    if "context" in slot and "lines" in slot:
                        del CAPTURE.pending[id(frame)]
                        lines = slot["lines"]
                        if isinstance(lines, list) and all(isinstance(line, str) for line in lines):
                            note_run(command, slot["context"], "\n".join(lines), "in-process")
                        else:
                            CAPTURE.skip("commands", "%s: the input is not a list of lines" % command)
        return value

    wrapped._recorded = True  # type: ignore[attr-defined]
    return wrapped


class _HookedModule(types.ModuleType):
    """``gedit_nc`` with every ``load_context`` / ``read_input`` a test puts there noted."""

    def __setattr__(self, name: str, value: Any) -> None:
        if name == "load_context" and callable(value):
            value = _wrap_input("context", value)
        elif name == "read_input" and callable(value):
            value = _wrap_input("lines", value)
        super().__setattr__(name, value)


def hook_in_process() -> None:
    gedit_nc.__class__ = _HookedModule
    gedit_nc.load_context = gedit_nc.load_context
    gedit_nc.read_input = gedit_nc.read_input


# --- inner parts -----------------------------------------------------------


def profile_of(cp: Any) -> Optional[str]:
    found = CAPTURE.profiles.get(id(cp))
    return found[1] if found is not None and found[0] is cp else None


def _like(wrapped: Callable[..., Any], real: Callable[..., Any]) -> Callable[..., Any]:
    """``wrapped`` with the name, the signature (``__wrapped__``) and the cache handles of
    ``real``: a test that inspects a function or clears its cache sees the real one."""
    functools.update_wrapper(wrapped, real)
    for handle in ("cache_clear", "cache_info"):
        if hasattr(real, handle):
            setattr(wrapped, handle, getattr(real, handle))
    return wrapped


def _patch(module: Any, name: str, make: Callable[[Callable[..., Any]], Callable[..., Any]]) -> None:
    real = getattr(module, name)
    setattr(module, name, _like(make(real), real))


def _note(area: str, item: Dict[str, Any], key: Optional[str] = None) -> bool:
    """Keeps ``item`` of ``area`` unless an item with the same ``key`` was kept before."""
    with CAPTURE.lock:
        CAPTURE.calls[area] += 1
        CAPTURE.tests_of[area].add(CAPTURE.test)
        if key is not None:
            if key in CAPTURE.seen[area]:
                return False
            CAPTURE.seen[area].add(key)
        item["test"] = CAPTURE.test
        CAPTURE.inner[area].append(item)
        return True


def hook_compile_profile() -> None:
    def make(real):  # type: ignore[no-untyped-def]
        def compile_profile(profile, *args, **kwargs):  # type: ignore[no-untyped-def]
            cp = real(profile, *args, **kwargs)
            if CAPTURE.on:
                with CAPTURE.lock:
                    CAPTURE.profiles[id(cp)] = (cp, json_text(profile))
            return cp

        return compile_profile

    real = gedit_nc.compile_profile
    wrapped = _like(make(real), real)
    for module in (gedit_nc, _nc_lex):
        if getattr(module, "compile_profile", None) is real:
            module.__dict__["compile_profile"] = wrapped


def hook_lex() -> None:
    """``tokenize_line`` and the line readers a test calls: chained lines and single lines."""
    chains: Dict[int, Dict[str, Any]] = {}

    def tokenize(real):  # type: ignore[no-untyped-def]
        def tokenize_line(line, cp, prev_state=None, *args, **kwargs):  # type: ignore[no-untyped-def]
            tokens, state = real(line, cp, prev_state, *args, **kwargs)
            if test_call():
                profile = profile_of(cp)
                if profile is None:
                    CAPTURE.skip("lex", "a compiled profile the test did not make itself")
                elif not isinstance(line, str):
                    CAPTURE.skip("lex", "a line that is not text")
                else:
                    with CAPTURE.lock:
                        chain = chains.get(id(prev_state)) if prev_state is not None else None
                        if chain is not None and chain["state"] is prev_state and chain["profile"] == profile:
                            chain["lines"].append(line)
                            chains.pop(id(prev_state), None)
                        elif prev_state is not None and getattr(prev_state, "continuation", False):
                            CAPTURE.skip("lex", "a continuation state the test made itself")
                            return tokens, state
                        else:
                            chain = {"profile": profile, "lines": [line]}
                            _note("lex", chain)
                        chain["state"] = state
                        chains[id(state)] = chain
            return tokens, state

        return tokenize_line

    def single(real):  # type: ignore[no-untyped-def]
        def reader(line, cp, *args, **kwargs):  # type: ignore[no-untyped-def]
            if test_call() and isinstance(line, str):
                profile = profile_of(cp)
                if profile is None:
                    CAPTURE.skip("lex", "a compiled profile the test did not make itself")
                else:
                    _note("lex", {"profile": profile, "lines": [line]}, "%d %s" % (hash(profile), line))
            return real(line, cp, *args, **kwargs)

        return reader

    for name, make in (("tokenize_line", tokenize), ("mask_comments", single), ("block_number_of", single), ("continues_block", single)):
        real = getattr(_nc_lex, name)
        wrapped = _like(make(real), real)
        for module in (gedit_nc, _nc_lex):
            if getattr(module, name, None) is real:
                module.__dict__[name] = wrapped


def _literal_raw(literal: Any) -> Optional[str]:
    raw = getattr(literal, "raw", None)
    if not isinstance(raw, str):
        return None
    again = _nc_lex._lenient_number(raw) if hasattr(_nc_lex, "_lenient_number") else gedit_nc.parse_number(raw)
    return raw if again == literal else None


def _bound(real: Callable[..., Any], args: Any, kwargs: Any) -> List[Any]:
    """The arguments of a call in the order of the signature, defaults filled in."""
    bound = inspect.signature(real).bind(*args, **kwargs)
    bound.apply_defaults()
    return list(bound.arguments.values())


def hook_requests(area: str, requests: Dict[Tuple[Any, str], Callable[..., Optional[List[Any]]]]) -> None:
    """Notes a request of ``area`` for every test call of one of ``requests`` (``(module,
    name)`` -> a function of the call's arguments, in signature order, to the request)."""

    def make(name: str, real: Callable[..., Any], request: Callable[..., Optional[List[Any]]]):  # type: ignore[no-untyped-def]
        def call(*args, **kwargs):  # type: ignore[no-untyped-def]
            if test_call():
                try:
                    found = request(*_bound(real, args, kwargs))
                except Exception:  # noqa: BLE001 - a call the dump cannot ask
                    found = None
                if found is None:
                    CAPTURE.skip(area, "%s: arguments the dump cannot carry (objects of a walk, or not JSON)" % name)
                elif json_text(found) is None:
                    CAPTURE.skip(area, "%s: arguments that are not JSON" % name)
                else:
                    _note(area, {"request": found}, json_text(found))
            return real(*args, **kwargs)

        return call

    for (module, name), request in requests.items():
        real = getattr(module, name)
        wrapped = _like(make(name, real, request), real)
        for other in (module, gedit_nc):
            if getattr(other, name, None) is real:
                other.__dict__[name] = wrapped


def _raw(literal: Any) -> str:
    raw = _literal_raw(literal)
    if raw is None:
        raise ValueError("literal")
    return raw


def _lines(value: Any) -> List[str]:
    lines = list(value)
    if not all(isinstance(line, str) for line in lines):
        raise ValueError("lines")
    return lines


def hook_misc() -> None:
    """The number, code, label and channel helpers and the machine readers, as ``misc-dump`` requests."""
    import _nc_channels
    import _nc_machine

    lex, machine, nc, ch = _nc_lex, _nc_machine, gedit_nc, _nc_channels
    hook_requests(
        "misc",
        {
            (lex, "parse_number"): lambda raw: ["parse", raw] if isinstance(raw, str) else None,
            (lex, "scale_decimal"): lambda raw, percent: ["scale", raw, percent],
            (lex, "normalize_code"): lambda code: ["code", code] if isinstance(code, str) else None,
            (lex, "format_number"): lambda decimal, original, fmt, significant: [
                "format", decimal, None if original is None else _raw(original), fmt, significant,
            ],
            (nc, "tool_label"): lambda tool, drop, collapse: ["label", tool, drop, collapse],
            (nc, "preceding_lines"): lambda context: ["preceding", context],
            (machine, "value_of"): lambda literal, cls, decl, units: ["value", _raw(literal), cls, decl, units],
            (machine, "readings_of"): lambda literal, cls, profile, units: ["readings", _raw(literal), cls, profile, units],
            (machine, "resolve_value"): lambda literal, cls, mach, profile, units: [
                "resolve", _raw(literal), cls, mach, profile, units,
            ],
            (machine, "write_back"): lambda value, original, cls, mach, units, fmt, refuse: [
                "writeback", value, _raw(original), cls, mach, units, fmt, refuse,
            ],
            (machine, "number_class_of"): lambda address, profile, feed_unit, codes, pitch, in_force, block: [
                "class", address, profile, feed_unit, list(codes), pitch, list(in_force or []), block,
            ],
            (machine, "arc_centre_entry"): lambda entry, profile: ["lend", entry, profile],
            (machine, "machine_params"): lambda ctx: ["machine", ctx],
            (ch, "channels"): lambda ctx: ["channels", ctx, [], None, 0],
            (ch, "channel_of"): lambda ctx, line: ["channels", ctx, [], None, line] if isinstance(line, int) else None,
            (ch, "channel_line_numbers"): lambda ctx, lines, cid: ["channels", ctx, _lines(lines), cid, 0],
            (ch, "channel_lines"): lambda ctx, lines, cid: ["channels", ctx, _lines(lines), cid, 0],
            (ch, "outside_lines"): lambda ctx, lines: ["channels", ctx, _lines(lines), None, 0],
            (ch, "outside_line_numbers"): lambda ctx, lines: ["channels", ctx, _lines(lines), None, 0],
            (ch, "sync_marks"): lambda ctx, cid: ["channels", ctx, [], cid, 0],
            (_nc_path, "sqrt"): lambda value: ["path", "sqrt", _dec(value)],
            (_nc_path, "rounded"): lambda value, places: ["path", "rounded", _dec(value), places] if isinstance(places, int) else None,
            (_nc_path, "distance"): lambda da, db: ["path", "distance", _dec(da), _dec(db)],
            (_nc_path, "angle_of"): lambda dy, dx: ["path", "angle", _dec(dy), _dec(dx)],
            (_nc_path, "polar_point"): lambda radius, degrees: ["path", "polar", _dec(radius), _dec(degrees)],
            (_nc_path, "within"): lambda t0, sweep, k: ["path", "within", repr(float(t0)), repr(float(sweep)), repr(float(k))],
            (_nc_path, "centre_from_radius"): lambda sa, sb, ea, eb, r, direction: [
                "path", "centre", _dec(sa), _dec(sb), _dec(ea), _dec(eb), _dec(r), direction,
            ],
        },
    )


def hook_modal() -> None:
    """A modal interpreter or a feed-mode tracker a test walks, and the readers of entries."""

    def remember(kind: str, cp: Any, codes: Any) -> Optional[Dict[str, Any]]:
        profile = profile_of(cp) if cp is not None else None
        codes_text = json_text(list(codes) if codes is not None else [])
        if codes_text is None:
            CAPTURE.skip("modal", "codes that are not JSON")
            return None
        item = {"kind": kind, "profile": profile, "codes": codes_text, "lines": [], "ok": True}
        _note("modal", item)
        return item

    interp_init = _nc_modal.ModalInterpreter.__init__
    interp_update = _nc_modal.ModalInterpreter.update
    tracker_init = _nc_modal.FeedModeTracker.__init__
    tracker_update = _nc_modal.FeedModeTracker.update

    def line_of(tokens: Any) -> Optional[str]:
        text = ""
        for token in tokens:
            if getattr(token, "start", None) != len(text):
                return None
            text += token.text
        return text

    def i_init(self, cp, codes, *args, **kwargs):  # type: ignore[no-untyped-def]
        interp_init(self, cp, codes, *args, **kwargs)
        self.__dict__["_recorded"] = remember("interpreter", cp, codes) if test_call() else None

    def i_update(self, tokens, line, masked="", continued=None, *args, **kwargs):  # type: ignore[no-untyped-def]
        item = self.__dict__.get("_recorded")
        if item is not None and CAPTURE.on:
            text = line_of(tokens)
            if text is None or line != len(item["lines"]) + 1:
                item["ok"] = False
            else:
                item["lines"].append(text)
        return interp_update(self, tokens, line, masked, continued, *args, **kwargs)

    def t_init(self, codes=None, *args, **kwargs):  # type: ignore[no-untyped-def]
        tracker_init(self, codes, *args, **kwargs)
        self.__dict__["_recorded"] = remember("tracker", None, codes) if test_call() else None

    def t_update(self, tokens, continued=False, *args, **kwargs):  # type: ignore[no-untyped-def]
        item = self.__dict__.get("_recorded")
        if item is not None and CAPTURE.on:
            text = line_of(tokens)
            if text is None:
                item["ok"] = False
            else:
                item["lines"].append(text)
        return tracker_update(self, tokens, continued, *args, **kwargs)

    _nc_modal.ModalInterpreter.__init__ = _like(i_init, interp_init)
    _nc_modal.ModalInterpreter.update = _like(i_update, interp_update)
    _nc_modal.FeedModeTracker.__init__ = _like(t_init, tracker_init)
    _nc_modal.FeedModeTracker.update = _like(t_update, tracker_update)

    entry_readers = ("axis_words_of", "frame_of", "speed_limit_bound_of", "tcp_of", "arc_direction_of", "comp_side_of", "declares_blocks", "params_of_block")
    profile_readers = ("arc_direction_words_of", "machine_type_of", "incremental_axes", "diameter_axes")

    def entry_hook(real):  # type: ignore[no-untyped-def]
        def call(entry, *args, **kwargs):  # type: ignore[no-untyped-def]
            if test_call():
                text = json_text(entry)
                if isinstance(entry, dict) and text is not None:
                    _note("modal", {"kind": "entry", "entry": text}, "e" + text)
                else:
                    CAPTURE.skip("modal", "an entry that is not a JSON object")
            return real(entry, *args, **kwargs)

        return call

    def position_hook(real):  # type: ignore[no-untyped-def]
        def call(param, *args, **kwargs):  # type: ignore[no-untyped-def]
            if test_call():
                text = json_text({"code": "G0", "params": [param]})
                if isinstance(param, dict) and text is not None:
                    _note("modal", {"kind": "entry", "entry": text}, "e" + text)
                else:
                    CAPTURE.skip("modal", "a parameter that is not a JSON object")
            return real(param, *args, **kwargs)

        return call

    def profile_hook(real):  # type: ignore[no-untyped-def]
        def call(profile, *args, **kwargs):  # type: ignore[no-untyped-def]
            if test_call():
                text = json_text(profile)
                if isinstance(profile, dict) and text is not None:
                    _note("modal", {"kind": "profile", "profile": text}, "p" + text)
                else:
                    CAPTURE.skip("modal", "a profile that is not a JSON object")
            return real(profile, *args, **kwargs)

        return call

    def prime_hook(real):  # type: ignore[no-untyped-def]
        def call(tracker, lines, cp, first=None, *args, **kwargs):  # type: ignore[no-untyped-def]
            if test_call():
                profile = profile_of(cp)
                codes = json_text(list(getattr(tracker, "codes", None) or []))
                if profile is None or codes is None or not all(isinstance(x, str) for x in lines):
                    CAPTURE.skip("modal", "prime_tracker on a profile or codes the test did not make itself")
                else:
                    program = list(lines) + ([first] if isinstance(first, str) else [])
                    _note("modal", {"kind": "prime", "profile": profile, "codes": codes, "lines": program, "prime": len(lines)})
            return real(tracker, lines, cp, first, *args, **kwargs)

        return call

    for name in entry_readers:
        _patch_both(name, entry_hook)
    _patch_both("position_of", position_hook)
    for name in profile_readers:
        _patch_both(name, profile_hook)
    _patch_both("prime_tracker", prime_hook)


def _patch_both(name: str, make: Callable[[Callable[..., Any]], Callable[..., Any]]) -> None:
    """Replaces ``name`` in ``gedit_nc`` and ``_nc_modal`` (where it is the same function)."""
    real = getattr(_nc_modal, name)
    wrapped = _like(make(real), real)
    for module in (gedit_nc, _nc_modal):
        if getattr(module, name, None) is real:
            module.__dict__[name] = wrapped


def hook_path() -> None:
    """A path tracker a test walks: its context, its lines and which of them it records."""
    init = _nc_path.PathTracker.__init__
    line = _nc_path.PathTracker.line

    def t_init(self, context, cp, *args, **kwargs):  # type: ignore[no-untyped-def]
        init(self, context, cp, *args, **kwargs)
        item = None
        if test_call():
            reach = kwargs.get("reach", args[0] if args else True)
            flow = kwargs.get("flow", args[1] if len(args) > 1 else True)
            text = json_text(context)
            if text is None:
                CAPTURE.skip("path", "a context that is not JSON")
            elif not isinstance(context.get("profile"), dict) or json_text(context.get("profile")) != profile_of(cp):
                CAPTURE.skip("path", "a compiled profile that is not the context's")
            else:
                item = {"context": text, "reach": bool(reach), "flow": bool(flow), "lines": [], "records": [], "ok": True}
                _note("path", item)
        self.__dict__["_recorded"] = item

    def t_line(self, text, number, state, record, *args, **kwargs):  # type: ignore[no-untyped-def]
        item = self.__dict__.get("_recorded")
        if item is not None and CAPTURE.on:
            if not isinstance(text, str) or number != len(item["lines"]) + 1:
                item["ok"] = False
            else:
                item["lines"].append(text)
                item["records"].append(bool(record))
        return line(self, text, number, state, record, *args, **kwargs)

    _nc_path.PathTracker.__init__ = _like(t_init, init)
    _nc_path.PathTracker.line = _like(t_line, line)


def _dec(value: Any) -> Any:
    if isinstance(value, Decimal):
        return str(value)
    if isinstance(value, (int, float)) and not isinstance(value, bool):
        return str(Decimal(str(value)))
    raise ValueError("not a number")


def _decs(values: Any) -> List[List[str]]:
    return [[str(key), _dec(value)] for key, value in values.items()]


def op_spec(op: Any) -> Dict[str, Any]:
    """An operation of ``_nc_geom`` as ``geom-calls`` reads it."""
    if isinstance(op, _nc_geom.Translate):
        return {"name": "translate", "shift": _decs(op.shift), "xReading": op.x_reading}
    if isinstance(op, _nc_geom.Rotate):
        return {"name": "rotate", "centre": [_dec(op.centre[0]), _dec(op.centre[1])], "degrees": _dec(op.degrees)}
    if isinstance(op, _nc_geom.Mirror):
        return {"name": "mirror", "point": [_dec(op.point[0]), _dec(op.point[1])], "degrees": _dec(op.degrees)}
    if isinstance(op, _nc_geom.LatheZMirror):
        return {"name": "lathe-z-mirror", "z0": _dec(op.z0), "yTurns": bool(op.y_turns)}
    raise ValueError("not an operation")


def hook_geom_calls() -> None:
    """The geometry and cycle functions a test calls with values of its own (``geom-calls``)."""

    def value_of(value: Any) -> Any:
        return _decs(value) if isinstance(value, dict) else _dec(value)

    geom, cycles = _nc_geom, _nc_cycles
    hook_requests(
        "geom-calls",
        {
            (geom, "transform"): lambda role, value, op: ["transform", role, value_of(value), op_spec(op)],
            (geom, "is_exact"): lambda op: ["exact", op_spec(op)],
            (geom, "op_name"): lambda op: ["opName", op_spec(op)],
            (geom, "lathe_mirror_axes"): lambda op: ["latheAxes", op_spec(op)],
            (geom, "check_chord"): lambda line, start, end, radius, units: [
                "chord", line, [_dec(start[0]), _dec(start[1])], [_dec(end[0]), _dec(end[1])], _dec(radius), units,
            ],
            (geom, "partner_text"): lambda written, partner: ["partner", written, partner],
            (geom, "swap_word"): lambda word, profile: ["swap", word, profile],
            (geom, "counter_spindle_y_turns"): lambda context: ["yTurns", context],
            (cycles, "levels_of"): lambda schema, values, start, incremental, return_mode: [
                "levels", schema, _decs(values), _dec(start), bool(incremental), return_mode,
            ],
            (cycles, "peck_bottoms"): lambda feed_start, depth, values, step: [
                "pecks", _dec(feed_start), _dec(depth), _decs(values), step,
            ],
            (cycles, "at_default"): lambda text, wanted: ["atDefault", text, wanted],
            (cycles, "schema_for"): lambda expand, variant: ["schema", expand, variant],
            (cycles, "expand_of"): lambda entry: ["expand", entry],
            (cycles, "needs_peck_values"): lambda schema: ["needsPeck", schema],
            (cycles, "default_values"): lambda wanted: ["defaults", wanted],
        },
    )


def hook_untouched() -> None:
    """The inner functions a test may call that no dump can ask: counted, not recorded."""
    names = {
        _nc_geom: ("roles_of", "refusals_of", "notes_of", "read_word", "write_word", "write_added", "affects", "check_arcs", "swap_partner", "_write_value", "_normal_angle"),
        _nc_cycles: ("holes_of", "call_of", "machine_motion", "machine_limits", "dwell_form_of", "cycle_return_of", "roles_of", "last_read"),
        _nc_path: ("literal_of", "arc_extremes", "arc_radii"),
    }
    covered = {
        "roles_of": "geom-dump (on the walk's tracker)", "refusals_of": "geom-dump", "notes_of": "geom-dump", "read_word": "geom-dump",
        "affects": "geom-dump", "holes_of": "cycles-dump (on the walk's tracker)", "call_of": "cycles-dump", "last_read": "cycles-dump",
        "machine_motion": "cycles-dump", "machine_limits": "cycles-dump", "dwell_form_of": "cycles-dump", "cycle_return_of": "cycles-dump",
        "within": "misc-dump path", "centre_from_radius": "misc-dump path", "polar_point": "misc-dump path", "distance": "misc-dump path",
        "angle_of": "misc-dump path", "arc_extremes": "path-dump", "arc_radii": "path-dump",
    }

    def make(module_name: str, name: str):  # type: ignore[no-untyped-def]
        def wrap(real):  # type: ignore[no-untyped-def]
            def call(*args, **kwargs):  # type: ignore[no-untyped-def]
                if test_call():
                    how = covered.get(name)
                    area = "%s.%s" % (module_name, name)
                    if how is None:
                        CAPTURE.skip("inner calls", "%s: no dump asks it with the test's own objects" % area)
                    else:
                        CAPTURE.skip("inner calls", "%s: reached through %s of the walk it belongs to" % (area, how))
                return real(*args, **kwargs)

            return call

        return wrap

    for module, items in names.items():
        for name in items:
            real = getattr(module, name)
            module.__dict__[name] = _like(make(module.__name__, name)(real), real)


class Result(unittest.TextTestResult):
    """Notes which test is running, so a capture can say where it came from."""

    def startTest(self, test: unittest.TestCase) -> None:  # noqa: N802 - unittest's name
        CAPTURE.test = test.id()
        CAPTURE.tests_run += 1
        super().startTest(test)

    def addFailure(self, test, err):  # type: ignore[no-untyped-def]  # noqa: N802
        CAPTURE.failures.append("FAIL " + test.id())
        super().addFailure(test, err)

    def addError(self, test, err):  # type: ignore[no-untyped-def]  # noqa: N802
        CAPTURE.failures.append("ERROR " + str(test))
        super().addError(test, err)

    def addSubTest(self, test, subtest, err):  # type: ignore[no-untyped-def]  # noqa: N802
        if err is not None:
            CAPTURE.failures.append("FAIL " + subtest.id())
        super().addSubTest(test, subtest, err)


def hook_extents_walker() -> None:
    """The ``Extents`` walker of the command a test drives itself (``test_extents.walk`` and its
    siblings): the walk becomes a run of the ``extents`` command over the same lines, the lines
    it reads but does not record as the preceding lines of a selection, the way ``main`` walks."""
    import extents  # noqa: E402  (the oracle folder is on sys.path)

    init = extents.Extents.__init__
    line = extents.Extents.line
    settle = extents.Extents.settle_held

    def w_init(self, context, cp, *args, **kwargs):  # type: ignore[no-untyped-def]
        init(self, context, cp, *args, **kwargs)
        item = None
        if test_call():
            text = json_text(context)
            if text is None:
                CAPTURE.skip("commands", "extents: a walker over a context that is not JSON")
            else:
                item = {"context": text, "lines": []}
        self.__dict__["_recorded"] = item

    def w_line(self, text, number, state, record=True, *args, **kwargs):  # type: ignore[no-untyped-def]
        item = self.__dict__.get("_recorded")
        if item is not None and CAPTURE.on:
            item["lines"].append((text, number, bool(record)))
        return line(self, text, number, state, record, *args, **kwargs)

    def w_settle(self, *args, **kwargs):  # type: ignore[no-untyped-def]
        item = self.__dict__.pop("_recorded", None)
        if item is not None and CAPTURE.on:
            walked = item["lines"]
            above = [text for text, _, record in walked if not record]
            lines = [text for text, _, record in walked if record]
            numbers = [number for _, number, _ in walked]
            first = numbers[len(above)] if lines else 0
            in_order = (
                lines
                and all(isinstance(text, str) for text, _, _ in walked)
                and all(not record for _, _, record in walked[: len(above)])
                and numbers == list(range(first - len(above), first - len(above) + len(walked)))
                and first - len(above) >= 1
            )
            if not in_order:
                CAPTURE.skip("commands", "extents: a walker whose lines are not the lines of a run")
            else:
                context = json.loads(item["context"])
                scope = "document" if first == 1 and not above else "selection"
                context["input"] = {"scope": scope, "startLine": first, "endLine": first + len(lines) - 1}
                if above:
                    context["input"]["precedingLines"] = above
                note_run("extents", context, "\n".join(lines), "walker")
        return settle(self, *args, **kwargs)

    extents.Extents.__init__ = _like(w_init, init)
    extents.Extents.line = _like(w_line, line)
    extents.Extents.settle_held = _like(w_settle, settle)


def run_suite(pattern: str) -> None:
    """The suite as CI runs it (``discover -s tests/python -t .``), with the hooks on."""
    hook_run_script()
    hook_in_process()
    hook_compile_profile()
    hook_lex()
    hook_misc()
    hook_modal()
    hook_path()
    hook_geom_calls()
    hook_untouched()
    # Last: importing ``extents`` binds the helpers of ``_nc_path`` the hooks above replaced.
    hook_extents_walker()
    loader = unittest.TestLoader()
    suite = loader.discover(str(helpers.REPO_ROOT / "tests" / "python"), pattern=pattern, top_level_dir=str(helpers.REPO_ROOT))
    runner = unittest.TextTestRunner(stream=sys.stderr, verbosity=0, resultclass=Result)
    CAPTURE.on = True
    started = time.time()
    try:
        runner.run(suite)
    finally:
        CAPTURE.on = False
    print("the suite: %d tests in %.0f s, %d failed" % (CAPTURE.tests_run, time.time() - started, len(CAPTURE.failures)), file=sys.stderr)


#: The members of a capture that hold a long JSON text, kept once each in ``--keep``.
_TEXTS = ("context", "profile", "codes", "entry")


def captures_json() -> Dict[str, Any]:
    """The raw captures, to keep them (``--keep``) and write from them later (``--captures``)."""
    texts: Dict[str, int] = {}

    def slim(item: Dict[str, Any]) -> Dict[str, Any]:
        out = {}
        for key, value in item.items():
            if key == "state":
                continue
            if key in _TEXTS and isinstance(value, str):
                value = {"$t": texts.setdefault(value, len(texts))}
            out[key] = value
        return out

    inner = {area: [slim(item) for item in items] for area, items in CAPTURE.inner.items()}
    runs = [slim(item) for item in CAPTURE.runs.values()]
    return {
        "texts": list(texts),
        "runs": runs,
        "tests": CAPTURE.tests_run,
        "failures": CAPTURE.failures,
        "calls": dict(CAPTURE.calls),
        "testsOf": {key: sorted(value) for key, value in CAPTURE.tests_of.items()},
        "inner": inner,
        "unrecordable": {area: dict(counter) for area, counter in CAPTURE.unrecordable.items()},
    }



# ===========================================================================
# 2. The answers and the fixtures
# ===========================================================================

#: The members of a context that are stored by reference (``recorded_store.Library``).
SHARED_MEMBERS = ("profile", "codes", "machine", "channels")
#: An input at least this long is stored as a reference to the fixture file it equals.
FILE_FROM = 1000


def _sha(*parts: str) -> str:
    digest = hashlib.sha256()
    for part in parts:
        digest.update(part.encode("utf-8"))
        digest.update(b"\0")
    return digest.hexdigest()


class Writer:
    """What every part needs to write its cases: the library, the shared values, the files."""

    def __init__(self) -> None:
        self.library = store.Library()
        self.shared = store.Shared()
        self._files: Optional[Dict[str, str]] = None

    def files(self) -> Dict[str, str]:
        """Every text fixture outside ``recorded`` and ``resolved``, by its text (the first path)."""
        if self._files is None:
            self._files = {}
            for path in sorted(helpers.FIXTURES_DIR.rglob("*")):
                rel = path.relative_to(helpers.FIXTURES_DIR).as_posix()
                if not path.is_file() or rel.startswith(("recorded/", "resolved/")) or path.suffix == ".json":
                    continue
                try:
                    text = store.read_fixture_text(rel)
                except UnicodeDecodeError:
                    continue
                if len(text) >= FILE_FROM:
                    self._files.setdefault(text, rel)
        return self._files

    def value(self, kind: str, value: Any) -> Any:
        """A large value: a reference into the fixtures, an edit of one, or a shared value."""
        encoded = self.library.encode(value)
        is_ref = isinstance(encoded, dict) and "$fixture" in encoded
        if not is_ref and len(store.dumps(encoded)) > store.SHARED_FROM:
            return self.shared.put(kind, encoded)
        return encoded

    def context(self, context: Dict[str, Any]) -> Dict[str, Any]:
        store.check_plain(context)
        out: Dict[str, Any] = {}
        for key, value in context.items():
            if key in SHARED_MEMBERS and isinstance(value, (dict, list)) and len(store.dumps(value)) > 300:
                out[key] = self.value(key, value)
            else:
                out[key] = value
        return out

    def lines(self, lines: List[str]) -> Any:
        """The lines of a document: the fixture text they are (``$file``, ``$lines``, read as text
        and split at ``\\n``), or the lines themselves."""
        found = self.text("\n".join(lines))
        return found if isinstance(found, dict) else lines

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


def rerun(command: str, context_text: str, text: str) -> Tuple[int, str, str, bool]:
    """The oracle's answer to one run, in this process (``rust_scripts_compare.run_python``)."""
    from tests.python.rust_scripts_compare import run_python

    module = importlib.import_module(command)
    with tempfile.TemporaryDirectory(prefix="gedit-record-") as temp:
        path = Path(temp) / "context.json"
        path.write_text(context_text, encoding="utf-8")
        return run_python(module, text.encode("utf-8"), str(path))


#: A stored answer longer than this is kept as the MD5 of stdout and its length (with the
#: payload's ``message``): the replay stays exact, only a difference is not shown.
DIGEST_FROM = 4000


def command_case(writer: Writer, test: str, context_text: str, text: str, answer: Tuple[int, str, str, bool]) -> Dict[str, Any]:
    """One recorded run: where it came from, the context, the input and the oracle's answer."""
    code, out, err, _ = answer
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
        store.check_plain(payload)
        if isinstance(payload.get("text"), str):
            payload["text"] = store.encode_text(payload["text"], lines)
        case["payload"] = payload
    else:
        case["stdout"] = out
    stored = case.get("payload", case.get("stdout"))
    if len(store.dumps(stored)) > DIGEST_FROM:
        del case["payload" if "payload" in case else "stdout"]
        data = out.encode("utf-8")
        case["stdoutMd5"] = hashlib.md5(data).hexdigest()
        case["stdoutBytes"] = len(data)
        if isinstance(payload, dict) and isinstance(payload.get("message"), str):
            case["message"] = payload["message"]
    return case


def golden_keys(command: str) -> set:
    """The (context, input) of every golden folder of ``command``, as its unittest runs it."""
    from tests.python.rust_scripts_compare import golden_runs

    return {(json_text(context), text) for _, context, text in golden_runs(command)}


def write_commands(writer: Writer, captured: Dict[str, Any]) -> List[str]:
    """``recorded/commands/<command>.json``; answers the lines of the report."""
    report = []
    runs: Dict[str, List[Dict[str, Any]]] = collections.defaultdict(list)
    for run in captured["runs"]:
        runs[run["command"]].append(run)
    for command in COMMANDS:
        goldens = golden_keys(command)
        cases = []
        golden_dups = raised = 0
        for run in runs.get(command, []):
            if (run["context"], run["input"]) in goldens:
                golden_dups += 1
                continue
            answer = rerun(command, run["context"], run["input"])
            if answer[3]:
                raised += 1
                continue
            key = _sha(run["context"], run["input"])
            cases.append((run["test"], key, command_case(writer, run["test"], run["context"], run["input"], answer)))
        cases.sort(key=lambda item: (item[0], item[1]))
        store.write_cases(store.ROOT / "commands" / (command + ".json"), {"command": command}, [case for _, _, case in cases])
        calls = captured["calls"].get(command, 0)
        unique = len(runs.get(command, []))
        report.append(
            "%-18s tests %4d  runs %6d  duplicates %6d (of an earlier run %d, of a golden %d)  Python raised %d  written %d"
            % (command, len(captured["testsOf"].get(command, [])), calls, calls - unique + golden_dups, calls - unique, golden_dups, raised, len(cases))
        )
    return report


# --- the frozen random runs -------------------------------------------------

#: Runs per command, and the lines of a generated program before its changed lines (the
#: generator adds at least 50 of those).
RANDOM_RUNS = 50
RANDOM_LINES = 40
RANDOM_SEED = 20261210


def crate_answer(command: str, context_text: str, text: str) -> Tuple[int, str, str, bool]:
    """The crate's answer to one run (``gedit-nc run``, the binary ``rust_lex_compare.rust_binary``
    builds or ``GEDIT_NC_BIN`` names), in the form of :func:`rerun`."""
    from tests.python.rust_lex_compare import rust_binary
    from tests.python.rust_scripts_compare import run_rust

    with tempfile.TemporaryDirectory(prefix="gedit-record-") as temp:
        path = Path(temp) / "context.json"
        path.write_text(context_text, encoding="utf-8")
        code, out, err = run_rust(rust_binary(), command, text.encode("utf-8"), str(path))
    return code, out, err, False


def write_random(writer: Writer, answers: str = "oracle") -> List[str]:
    """``recorded/random/<command>.json``: ``RANDOM_RUNS`` generated runs per command, answered
    by the oracle, or with ``answers="crate"`` by the crate's current build (what is left once
    the oracle is gone: the same seeds then give the same files as long as the crate answers
    as the oracle did)."""
    import random

    from tests.python import rust_scripts_compare as compare

    answer_of = rerun if answers == "oracle" else crate_answer

    report = []
    all_programs = compare.programs()
    members = compare.channel_members()
    effective = helpers.RESOLVED_DIR / "effective"
    entries = [(path.relative_to(effective).as_posix(), helpers.load_json(path)) for path in sorted(effective.glob("*/*.json"))]
    for index, command in enumerate(COMMANDS):
        seed = RANDOM_SEED + index
        rng = random.Random(seed)
        cases = []
        raised = 0
        while len(cases) < RANDOM_RUNS:
            name, entry = entries[rng.randrange(len(entries))]
            lines = compare.lines_for(name.split("/")[0], all_programs, rng, RANDOM_LINES)
            params = compare.random_params(command, rng)
            context, text = compare.generated_context(entry, params, lines, rng, members)
            context_text = json.dumps(context, ensure_ascii=False)
            answer = answer_of(command, context_text, text)
            if answer[3]:
                raised += 1
                continue
            cases.append(command_case(writer, "%s run %d (%s)" % (command, len(cases) + 1, name), context_text, text, answer))
        store.write_cases(store.ROOT / "random" / (command + ".json"), {"command": command, "seed": seed}, cases)
        report.append("%-18s %d runs written, %d generated runs left out (Python raised)" % (command, len(cases), raised))
    return report


# --- the inner parts ---------------------------------------------------------

def misc_answer(request: List[Any]) -> Any:
    """What ``gedit-nc misc-dump`` must answer to one request (the compare scripts' Python half)."""
    from tests.python.rust_machine_compare import machine_answer
    from tests.python.rust_misc_compare import python_answer
    from tests.python.rust_path_numbers import python as path_answer

    op = request[0]
    if op in ("value", "readings", "resolve", "writeback", "class", "lend", "machine"):
        return machine_answer(None, request)
    if op == "path":
        return path_answer(request)
    return python_answer(request, {})


def _op(spec: Dict[str, Any]) -> Any:
    name = spec["name"]
    if name == "translate":
        return _nc_geom.Translate({axis: Decimal(value) for axis, value in spec["shift"]}, spec["xReading"])
    if name == "rotate":
        return _nc_geom.Rotate((Decimal(spec["centre"][0]), Decimal(spec["centre"][1])), Decimal(spec["degrees"]))
    if name == "mirror":
        return _nc_geom.Mirror((Decimal(spec["point"][0]), Decimal(spec["point"][1])), Decimal(spec["degrees"]))
    return _nc_geom.LatheZMirror(Decimal(spec["z0"]), spec["yTurns"])


def _shown(value: Any) -> Any:
    if isinstance(value, dict):
        return [[key, str(number)] for key, number in value.items()]
    return str(value)


def _numbers(pairs: List[List[str]]) -> Dict[str, Decimal]:
    return {key: Decimal(value) for key, value in pairs}


def geom_answer(request: List[Any]) -> Any:
    """What ``gedit-nc geom-calls`` must answer to one request, from ``_nc_geom`` and ``_nc_cycles``."""
    op = request[0]
    if op == "transform":
        value = request[2]
        value = _numbers(value) if isinstance(value, list) else Decimal(value)
        try:
            result, exact = _nc_geom.transform(request[1], value, _op(request[3]))
        except ValueError as error:
            return "error: %s" % error
        return [_shown(result), exact]
    if op == "exact":
        return _nc_geom.is_exact(_op(request[1]))
    if op == "opName":
        return _nc_geom.op_name(_op(request[1]))
    if op == "latheAxes":
        return list(_nc_geom.lathe_mirror_axes(_op(request[1])))
    if op == "chord":
        _, line, start, end, radius, units = request
        found = _nc_geom.check_chord(line, (Decimal(start[0]), Decimal(start[1])), (Decimal(end[0]), Decimal(end[1])), Decimal(radius), units)
        return None if found is None else [found.line, found.reason, found.written, found.detail]
    if op == "partner":
        return _nc_geom.partner_text(request[1], request[2])
    if op == "swap":
        return _nc_geom.swap_word(request[1], request[2])
    if op == "yTurns":
        return _nc_geom.counter_spindle_y_turns(request[1])
    if op in ("levels", "pecks"):
        try:
            if op == "levels":
                _, schema, values, start, incremental, return_mode = request
                return _shown(_nc_cycles.levels_of(schema, _numbers(values), Decimal(start), incremental, return_mode))
            _, feed_start, depth, values, step = request
            return [str(x) for x in _nc_cycles.peck_bottoms(Decimal(feed_start), Decimal(depth), _numbers(values), step)]
        except _nc_cycles.CycleError as error:
            return ["error", error.reason, error.detail]
    if op == "atDefault":
        return _nc_cycles.at_default(request[1], request[2])
    if op == "schema":
        return _nc_cycles.schema_for(request[1], request[2])
    if op == "expand":
        return _nc_cycles.expand_of(request[1])
    if op == "needsPeck":
        return list(_nc_cycles.needs_peck_values(request[1]))
    if op == "defaults":
        return _nc_cycles.default_values(request[1])
    raise ValueError(op)


#: The most requests of one kind (the first word) kept from one test: a test that calls a reader
#: in a loop over whole programs (``normalize_code`` on every word of the owner's programs)
#: keeps an even, fixed sample of its distinct calls.
REQUESTS_PER_TEST = 500


def request_cases(
    writer: Writer, items: List[Dict[str, Any]], answer: Callable[[List[Any]], Any]
) -> Tuple[List[Dict[str, Any]], int, int, int]:
    """The requests of a ``misc-dump`` or ``geom-calls`` area with their answers, one case per
    test (``{"test", "calls": [[request, answer], ...]}``). A large argument or answer is stored
    by reference (a context member by member). Answers the cases, the requests Python itself
    could not answer, the requests written and the requests left out of a sample."""
    raised = written = trimmed = 0

    def compact(value: Any) -> Any:
        if isinstance(value, dict) and "profile" in value and ("codes" in value or "machine" in value):
            return writer.context(value)
        if isinstance(value, (dict, list)) and len(store.dumps(value)) > 600:
            return writer.value("value", value)
        return value

    groups: Dict[Tuple[str, str], List[List[Any]]] = collections.defaultdict(list)
    for item in items:
        groups[(item["test"], item["request"][0])].append(item["request"])
    by_test: Dict[str, List[Any]] = collections.defaultdict(list)
    for (test, _), requests in sorted(groups.items()):
        requests = sorted(requests, key=store.dumps)
        if len(requests) > REQUESTS_PER_TEST:
            trimmed += len(requests) - REQUESTS_PER_TEST
            requests = [requests[i * len(requests) // REQUESTS_PER_TEST] for i in range(REQUESTS_PER_TEST)]
        for request in requests:
            try:
                found = answer(request)
            except Exception:  # noqa: BLE001 - a request Python itself cannot answer is left out
                raised += 1
                continue
            store.check_plain(request)
            by_test[test].append([[compact(arg) for arg in request], compact(found)])
            written += 1
    cases = [{"test": test, "calls": calls} for test, calls in sorted(by_test.items())]
    return cases, raised, written, trimmed


def _profile_text(item: Dict[str, Any], codes_text: str) -> Optional[str]:
    """The profile a feed-mode tracker walk is read with: the one whose database the codes are."""
    if item.get("profile"):
        return item["profile"]
    codes = json.loads(codes_text)
    for path in sorted((helpers.RESOLVED_DIR / "profiles").glob("*.json")):
        profile = helpers.load_json(path)
        if helpers.load_codes(profile) == codes:
            return json_text(profile)
    return None


#: The most lines kept from one test's own calls to the lexer, in the order the test made them:
#: a test that tokenizes whole programs (the owner's, 300,000 lines) keeps its first lines.
LEX_LINES_PER_TEST = 300
#: The most lines of one ``lex-dump`` document.
LEX_DOCUMENT_LINES = 200


def dump_of(texts: List[str]) -> Dict[str, Any]:
    """The stored dump of a document: its lines as a chain of edits, or, when that is longer than
    ``DIGEST_FROM``, the MD5 of the dump's text (each line ended by a newline) and its count of
    lines. The replay is exact either way; only the place of a difference is lost."""
    chained = store.chain([json.loads(text) for text in texts])
    if len(store.dumps(chained)) <= DIGEST_FROM:
        return {"dump": chained}
    data = "".join(text + "\n" for text in texts).encode("utf-8")
    return {"dumpMd5": hashlib.md5(data).hexdigest(), "dumpLines": len(texts)}


def write_inner(writer: Writer, captured: Dict[str, Any]) -> List[str]:
    """``recorded/inner/<area>.json``: the documents of the dump commands, with the oracle's dump."""
    from tests.python import rust_cycles_compare, rust_geom_compare, rust_lex_dump, rust_modal_compare, rust_path_compare

    report = []
    inner = captured["inner"]
    root = store.ROOT / "inner"

    def tests_of(area: str) -> int:
        return len(captured["testsOf"].get(area, []))

    # misc-dump and geom-calls: requests.
    for area, answer in (("misc", misc_answer), ("geom-calls", geom_answer)):
        cases, raised, written, trimmed = request_cases(writer, inner.get(area, []), answer)
        store.write_cases(root / (area + ".json"), {"dump": "misc-dump" if area == "misc" else "geom-calls"}, cases)
        report.append(
            "%-10s tests %4d  calls %7d  distinct %6d  left out of a sample %d  Python raised %d  written %d"
            % (area, tests_of(area), captured["calls"].get(area, 0), len(inner.get(area, [])), trimmed, raised, written)
        )

    # lex-dump: lines per profile, packed into documents at a line that ends no continuation.
    by_profile: Dict[str, List[List[str]]] = collections.defaultdict(list)
    seen = set()
    lines_of: Dict[str, int] = collections.Counter()
    lex_trimmed = 0
    for item in inner.get("lex", []):
        key = (item["profile"], "\n".join(item["lines"]))
        if key in seen:
            continue
        seen.add(key)
        room = LEX_LINES_PER_TEST - lines_of[item["test"]]
        kept = item["lines"][: max(room, 0)]
        lex_trimmed += len(item["lines"]) - len(kept)
        if kept:
            # The first lines of a chain read as they did: it started from no state.
            lines_of[item["test"]] += len(kept)
            by_profile[item["profile"]].append(kept)
    docs = []
    for profile_text in sorted(by_profile, key=lambda text: _sha(text)):
        profile = json.loads(profile_text)
        cp = gedit_nc.compile_profile(profile)
        lines: List[str] = []
        state = None
        for sequence in by_profile[profile_text]:
            if (state is not None and state.continuation) or len(lines) >= LEX_DOCUMENT_LINES:
                docs.append((profile, lines))
                lines, state = [], None
            lines.extend(sequence)
            for line in sequence:
                _, state = gedit_nc.tokenize_line(line, cp, state)
        if lines:
            docs.append((profile, lines))
    cases = []
    for profile, lines in docs:
        case = {"profile": writer.value("profile", profile), "lines": writer.lines(lines)}
        case.update(dump_of(rust_lex_dump.dump(profile, lines)))
        cases.append(case)
    store.write_cases(root / "lex.json", {"dump": "lex-dump"}, cases)
    report.append(
        "%-10s tests %4d  calls %7d  distinct %6d  lines left out past %d a test %d  documents %d (%d lines)"
        % (
            "lex",
            tests_of("lex"),
            captured["calls"].get("lex", 0),
            len(seen),
            LEX_LINES_PER_TEST,
            lex_trimmed,
            len(cases),
            sum(len(lines) for _, lines in docs),
        )
    )

    # modal-dump: walks, entries, profiles, primed trackers.
    modal_docs: Dict[str, Dict[str, Any]] = {}
    not_walks: Dict[str, int] = collections.Counter()
    entries: List[Any] = []
    fanuc = json_text(helpers.resolved_profile("fanuc-gcode"))
    for item in inner.get("modal", []):
        kind = item["kind"]
        if kind == "entry":
            entries.append(json.loads(item["entry"]))
            continue
        if kind == "profile":
            doc = {"profile": item["profile"], "codes": "[]", "lines": [], "prime": []}
        elif kind == "prime":
            doc = {"profile": item["profile"], "codes": item["codes"], "lines": item["lines"], "prime": [item["prime"]]}
        else:
            if not item["ok"]:
                not_walks["a walk whose lines are not 1, 2, 3, ... or whose tokens do not make the line"] += 1
                continue
            profile = _profile_text(item, item["codes"])
            if profile is None:
                not_walks["a feed-mode tracker walk over codes of no built-in profile (no profile to read its lines)"] += 1
                continue
            doc = {"profile": profile, "codes": item["codes"], "lines": item["lines"], "prime": []}
        modal_docs.setdefault(_sha(doc["profile"], doc["codes"], "\n".join(doc["lines"]), str(doc["prime"])), dict(doc, test=item["test"]))
    if entries:
        unique = {store.dumps(entry): entry for entry in entries}
        doc = {"profile": fanuc, "codes": json_text(list(unique.values())), "lines": [], "prime": [], "test": "the entries the tests read"}
        modal_docs[_sha(doc["codes"])] = doc
    cases = []
    raised = 0
    for key in sorted(modal_docs, key=lambda k: (modal_docs[k]["test"], k)):
        doc = modal_docs[key]
        profile, codes = json.loads(doc["profile"]), json.loads(doc["codes"])
        try:
            texts = rust_modal_compare.python_dump(profile, codes, doc["lines"], doc["prime"])
        except Exception:  # noqa: BLE001 - Python raised: the document is left out
            raised += 1
            continue
        case = {
            "test": doc["test"],
            "profile": writer.value("profile", profile),
            "codes": writer.value("codes", codes) if codes else [],
            "lines": writer.lines(doc["lines"]),
            "prime": doc["prime"],
            # The first line (what the readers say of every entry) is the same for every
            # document over one database: it is stored once, apart.
            "head": writer.value("modal-head", json.loads(texts[0])),
        }
        case.update(dump_of(texts[1:]))
        cases.append(case)
    store.write_cases(root / "modal.json", {"dump": "modal-dump"}, cases)
    report.append(
        "%-10s tests %4d  calls %7d  documents %d  Python raised %d  not walks %s"
        % ("modal", tests_of("modal"), captured["calls"].get("modal", 0), len(cases), raised, dict(not_walks))
    )

    # path-dump, cycles-dump and geom-dump: the walks of a path tracker.
    walks: Dict[str, Dict[str, Any]] = {}
    broken = 0
    for item in inner.get("path", []):
        if not item["ok"] or not item["lines"]:
            broken += 1
            continue
        records = item["records"]
        prime = next((i for i, record in enumerate(records) if record), len(records))
        key = _sha(item["context"], "\n".join(item["lines"]), str(prime), str(item["reach"]), str(item["flow"]))
        walks.setdefault(key, dict(item, prime=prime))
    for area in ("path", "cycles", "geom"):
        cases = []
        raised = 0
        for key in sorted(walks, key=lambda k: (walks[k]["test"], k)):
            walk = walks[key]
            context = json.loads(walk["context"])
            lines, prime, reach, flow = walk["lines"], walk["prime"], walk["reach"], walk["flow"]
            doc: Dict[str, Any] = {"lines": writer.lines(lines), "prime": prime}
            try:
                if area == "path":
                    doc.update(reach=reach, flow=flow)
                    texts = rust_path_compare.python_dump(context, lines, prime, reach, flow)
                elif area == "cycles":
                    doc.update(reach=reach, flow=flow, pecks=[None, None])
                    texts = rust_cycles_compare.python_dump(context, lines, prime, reach, flow, [None, None], collections.Counter())
                else:
                    lathe = gedit_nc.machine_type_of(context["profile"]) == "lathe"
                    doc.update(ops=rust_geom_compare.op_specs("diameter" if lathe else None))
                    texts = rust_geom_compare.python_dump(context, lines, prime, doc["ops"])
            except Exception:  # noqa: BLE001 - Python raised: the walk is left out
                raised += 1
                continue
            case = {"test": walk["test"], "context": writer.context(context)}
            case.update(doc)
            case.update(dump_of(texts))
            cases.append(case)
        store.write_cases(root / (area + ".json"), {"dump": area + "-dump"}, cases)
        report.append(
            "%-10s tests %4d  trackers %5d  walks %d  Python raised %d  written %d  (not a walk from line 1: %d)"
            % (area, tests_of("path"), captured["calls"].get("path", 0), len(walks), raised, len(cases), broken)
        )
    return report


def write_shared(writer: Writer, prune: bool) -> None:
    """``recorded/shared/*.json``: every shared value a case points at (and, with ``prune``, no other)."""
    folder = store.SHARED
    folder.mkdir(parents=True, exist_ok=True)
    if prune:
        for path in folder.glob("*.json"):
            if path.stem not in writer.shared.files:
                path.unlink()
    for name, text in sorted(writer.shared.files.items()):
        store.write_text(folder / (name + ".json"), text + "\n")


#: The members of a capture that hold a long JSON text, kept once each in ``--keep``.
_TEXTS = ("context", "profile", "codes", "entry")


def load_captures(data: Dict[str, Any]) -> Dict[str, Any]:
    """What :func:`captures_json` answered (or wrote to a ``--keep`` file), with the long texts put back."""
    data = dict(data)
    texts = data.pop("texts")

    def fat(item: Dict[str, Any]) -> Dict[str, Any]:
        return {k: texts[v["$t"]] if isinstance(v, dict) and set(v) == {"$t"} else v for k, v in item.items()}

    data["runs"] = [fat(item) for item in data["runs"]]
    data["inner"] = {area: [fat(item) for item in items] for area, items in data["inner"].items()}
    return data


def _reexec_with_fixed_hash_seed() -> None:
    """Runs this command again with ``PYTHONHASHSEED=0`` when it is not set to that: a set of
    strings iterates in hash order, and a test that builds its input from one must build the
    same input every time."""
    if os.environ.get("PYTHONHASHSEED") != "0":
        env = dict(os.environ, PYTHONHASHSEED="0")
        sys.exit(subprocess.call([sys.executable, "-m", "tests.python.record_oracle", *sys.argv[1:]], env=env, cwd=str(helpers.REPO_ROOT)))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--part", default="all", choices=["all", "commands", "inner", "random"], help="what to write")
    parser.add_argument("--pattern", default="test*.py", help="the test modules to run (unittest's discover pattern)")
    parser.add_argument("--keep", default="", help="also write the raw captures to this file")
    parser.add_argument("--captures", default="", help="write from the captures kept in this file; the suite is not run")
    parser.add_argument("--answers", default="oracle", choices=["oracle", "crate"], help="who answers the random runs")
    args = parser.parse_args()
    _reexec_with_fixed_hash_seed()
    report: List[str] = []
    captured: Optional[Dict[str, Any]] = None
    if args.part != "random":
        if args.captures:
            captured = load_captures(json.loads(Path(args.captures).read_text(encoding="utf-8")))
        else:
            run_suite(args.pattern)
            raw = captures_json()
            if args.keep:
                Path(args.keep).write_text(json.dumps(raw, ensure_ascii=False), encoding="utf-8")
            captured = load_captures(raw)
        report.append("the suite: %d tests, %d failed%s" % (captured["tests"], len(captured["failures"]), "".join("\n  " + f for f in captured["failures"])))
    writer = Writer()
    if args.part in ("all", "commands"):
        report += ["", "commands (recorded/commands):"] + write_commands(writer, captured or {})
    if args.part in ("all", "inner"):
        report += ["", "inner parts (recorded/inner):"] + write_inner(writer, captured or {})
    if args.part in ("all", "random"):
        report += ["", "frozen random runs (recorded/random):"] + write_random(writer, args.answers)
    # A part alone must not remove the shared values the other parts point at.
    write_shared(writer, prune=args.part == "all")
    if captured is not None:
        report += ["", "not recorded (calls, by reason):"]
        for area, counter in sorted(captured["unrecordable"].items()):
            for why, count in sorted(counter.items()):
                report.append("  %-12s %8d  %s" % (area, count, why))
    print("\n".join(report))
    return 1 if captured is not None and captured["failures"] else 0


if __name__ == "__main__":
    sys.exit(main())
