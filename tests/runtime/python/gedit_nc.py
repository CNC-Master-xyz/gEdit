"""``gedit_nc`` for the scripts of the runtime harness: the answers come from the crate.

Some harness scenarios write a user script that reads the context the app hands it with
``import gedit_nc``: the machine, the channels, the tokens and the modal state. gEdit ships
no such library. Earlier, the scenarios put the Python oracle next to the script. The oracle
is retired (AD-60), so the scenario puts this file there (``m5-common.writeUserScript``).

Each function here has the name and the answer of the function the scripts called before.
The crate gives the answer, through the dump commands of its binary (``gedit-nc lex-dump``,
``misc-dump`` and ``modal-dump``). The recorded fixtures under ``tests/fixtures/recorded``
hold the crate's dumps to the answers of the retired functions. The scenario writes the path
of the binary into ``BINARY`` (the harness builds it in ``sync.mjs``). ``GEDIT_NC_BIN``
overrides it.

Only the functions that the harness scripts use are here. A script reads its whole input
with :func:`read_input` before it tokenizes it, so the tokens and the modal state of the
input come from one run of the binary each.

Standard library only. Not a test module.
"""

import json
import os
import subprocess
import sys
import tempfile

#: The ``gedit-nc`` binary. The scenario that writes this file sets it.
BINARY = __GEDIT_NC_BIN__

CONTEXT_ENV = "GEDIT_CONTEXT"

_INPUT = None


def _binary():
    return os.environ.get("GEDIT_NC_BIN") or BINARY


def _run(args, stdin_text=""):
    done = subprocess.run(
        [_binary()] + list(args),
        input=stdin_text.encode("utf-8"),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        check=False,
    )
    if done.returncode != 0:
        raise RuntimeError("gedit-nc %s: %s" % (args[0], done.stderr.decode("utf-8", "replace").strip()))
    return done.stdout.decode("utf-8")


def _misc(requests):
    """The answers of ``misc-dump`` to ``requests``, one each."""
    text = "".join(json.dumps(request, ensure_ascii=False) + "\n" for request in requests)
    return [json.loads(line) for line in _run(["misc-dump"], text).splitlines()]


def _one(request):
    return _misc([request])[0]


# ---------------------------------------------------------------------------
# The context, the input and the result
# ---------------------------------------------------------------------------


def load_context():
    """The context file ``GEDIT_CONTEXT`` names, or ``{}``."""
    path = os.environ.get(CONTEXT_ENV)
    if not path:
        return {}
    try:
        with open(path, "r", encoding="utf-8") as handle:
            data = json.load(handle)
    except (OSError, ValueError) as err:
        print("gedit_nc: cannot read %s (%s)" % (CONTEXT_ENV, err), file=sys.stderr)
        return {}
    return data if isinstance(data, dict) else {}


def read_input():
    """stdin as a list of lines, split on ``"\\n"``."""
    global _INPUT
    stream = getattr(sys.stdin, "buffer", None)
    raw = stream.read() if stream is not None else sys.stdin.read().encode("utf-8")
    _INPUT = raw.decode("utf-8").split("\n")
    return list(_INPUT)


def report(title, columns, rows, message=None, findings=None):
    """Writes a ``report`` result to stdout."""
    payload = {
        "title": title,
        "columns": [dict(column) for column in columns],
        "rows": [dict(row) for row in rows],
    }
    if message is not None:
        payload["message"] = message
    if findings is not None:
        payload["findings"] = [dict(finding) for finding in findings]
    json.dump(payload, sys.stdout, ensure_ascii=False)
    sys.stdout.write("\n")
    sys.stdout.flush()


# ---------------------------------------------------------------------------
# The machine and the numbers
# ---------------------------------------------------------------------------


def _raw(literal):
    return literal["raw"] if isinstance(literal, dict) else literal.raw


def _answer(value):
    if value == "error":
        raise ValueError("gedit-nc could not answer")
    return value


def machine_params(ctx):
    return _answer(_one(["machine", ctx]))


def value_of(literal, number_class, machine, units):
    return _answer(_one(["value", _raw(literal), number_class, machine, units]))


def resolve_value(literal, number_class, ctx_machine, profile, units):
    value, readings = _answer(_one(["resolve", _raw(literal), number_class, ctx_machine, profile, units]))
    return value, readings


def number_class_of(address, profile, feed_unit, block_codes, pitch_feed=False, in_force=None, cycle_block=None):
    return _answer(_one(["class", address, profile, feed_unit, list(block_codes), pitch_feed, list(in_force or []), cycle_block]))


# ---------------------------------------------------------------------------
# The channels
# ---------------------------------------------------------------------------


def _channels(ctx, lines=(), channel_id=None, line=0):
    return _answer(_one(["channels", ctx, list(lines), channel_id, line]))


def channels(ctx):
    return _channels(ctx)["channels"]


def channel_of(ctx, line):
    return _channels(ctx, line=line)["of"]


def channel_line_numbers(ctx, lines, channel_id):
    return _channels(ctx, lines, channel_id)["numbers"]


def channel_lines(ctx, lines, channel_id):
    return _channels(ctx, lines, channel_id)["lines"]


def outside_lines(ctx, lines):
    return _channels(ctx, lines)["outside"]


def sync_marks(ctx, channel_id=None):
    return _channels(ctx, channel_id=channel_id)["marks"]


# ---------------------------------------------------------------------------
# The profile, the tokens and the modal state
# ---------------------------------------------------------------------------


class NumericLiteral(object):
    """A number exactly as it was written."""

    def __init__(self, raw, sign, int_part, frac_part, has_point):
        self.raw = raw
        self.sign = sign
        self.int_part = int_part
        self.frac_part = frac_part
        self.has_point = has_point


class Token(object):
    """One token of a block, with the fields of the lexer's tokens."""

    def __init__(self, dumped):
        self.kind = dumped["kind"]
        self.start = dumped["start"]
        self.end = dumped["end"]
        self.text = dumped["text"]
        self.address = dumped["address"]
        self.value_text = dumped["valueText"]
        self.value = NumericLiteral(*dumped["value"]) if dumped["value"] is not None else None
        self.incremental = dumped["incremental"]
        self.index = dumped["index"]


class LineState(object):
    """What one line hands to the next, and the place of the next line in the input."""

    def __init__(self, continuation, at):
        self.continuation = continuation
        self.at = at


class CompiledProfile(object):
    """A profile. The crate compiles it on each run of the binary."""

    def __init__(self, profile):
        self.profile = profile
        self._lexed = {}

    def lexed(self, lines):
        """The ``lex-dump`` of ``lines``, one entry per line."""
        key = "\n".join(lines)
        if key not in self._lexed:
            handle, path = tempfile.mkstemp(prefix="gedit-nc-", suffix=".json")
            try:
                with os.fdopen(handle, "w", encoding="utf-8") as stream:
                    json.dump(self.profile, stream, ensure_ascii=False)
                out = _run(["lex-dump", path], key)
            finally:
                os.unlink(path)
            self._lexed[key] = [json.loads(line) for line in out.splitlines()]
        return self._lexed[key]


def compile_profile(profile):
    return CompiledProfile(profile)


def _lexed_line(line, cp, at):
    """The dump of ``line``: from the run over the whole input when it is that line there."""
    if _INPUT is not None and at < len(_INPUT) and _INPUT[at] == line:
        return cp.lexed(_INPUT)[at]
    return cp.lexed([line])[0]


def tokenize_line(line, cp, state=None):
    at = state.at if state is not None else 0
    dumped = _lexed_line(line, cp, at)
    tokens = [Token(token) for token in dumped["tokens"]]
    return tokens, LineState(dumped["continuation"], at + 1)


def mask_comments(line, cp):
    if _INPUT is not None and line in _INPUT:
        return _lexed_line(line, cp, _INPUT.index(line))["mask"]
    return cp.lexed([line])[0]["mask"]


def _modal_head(profile):
    return json.loads(_modal_dump(profile, [], []).splitlines()[0])


def _modal_dump(profile, codes, lines):
    handle, path = tempfile.mkstemp(prefix="gedit-nc-", suffix=".json")
    try:
        with os.fdopen(handle, "w", encoding="utf-8") as stream:
            json.dump({"profile": profile, "codes": codes, "lines": lines, "programStart": False}, stream, ensure_ascii=False)
        return _run(["modal-dump", path])
    finally:
        os.unlink(path)


def incremental_axes(profile):
    return dict(_modal_head(profile)["incremental"])


def diameter_axes(profile):
    return list(_modal_head(profile)["diameter"])


class ModalInterpreter(object):
    """The modal state after each line of the input, from one ``modal-dump`` of it.

    :meth:`update` takes the number of the line; the state is the crate's state after that
    line of the input.
    """

    def __init__(self, cp, codes):
        self._profile = cp.profile if cp is not None else {}
        self._codes = list(codes or [])
        self._lines = None
        self._at = None
        self._index = None

    def update(self, tokens, line, masked=None):
        if self._lines is None:
            if _INPUT is None:
                raise RuntimeError("read the input with gedit_nc.read_input() first")
            out = _modal_dump(self._profile, self._codes, _INPUT).splitlines()
            self._lines = [json.loads(text) for text in out[1 : 1 + len(_INPUT)]]
        self._at = self._lines[line - 1]

    @property
    def state(self):
        return self._at["state"]

    @property
    def feed_unit(self):
        return self._at["state"]["feedUnit"]

    @property
    def pitch_feed(self):
        return self._at["pitch"]

    def diameter_reading(self, address=None):
        if address is None:
            return self._at["reading"][0]
        if address.upper() == "X":
            return self._at["reading"][1]
        if address.upper() == "Z":
            return self._at["reading"][2]
        raise ValueError("the harness library reads X and Z only")

    def entry(self, code):
        """The database entry for a written code, following aliases, or ``None``."""
        if not code:
            return None
        if self._index is None:
            keys = []
            for entry in self._codes:
                if not isinstance(entry, dict) or not isinstance(entry.get("code"), str) or entry["code"] == "":
                    continue
                keys.append((entry["code"], entry))
                for alias in entry.get("aliases") or []:
                    if isinstance(alias, str) and alias != "":
                        keys.append((alias, entry))
            normal = _misc([["code", written] for written, _ in keys])
            self._index = {}
            for key, (_, entry) in zip(normal, keys):
                self._index.setdefault(key, entry)
        return self._index.get(_one(["code", code]))
