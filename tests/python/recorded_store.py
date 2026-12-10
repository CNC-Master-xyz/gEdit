"""The compact store of ``tests/fixtures/recorded`` (what ``record_oracle.py`` writes and
``src-tauri/crates/gedit-nc/tests/recorded.rs`` reads).

A recorded context carries the resolved profile, its code database and its machine, which are
large and repeat in almost every case. So a value can stand for another one:

``{"$fixture": "resolved/codes/fanuc.json", "$member": "codes"}``
    the member ``codes`` of a fixture file under ``tests/fixtures`` (``"$member": null`` is the
    whole file);
``{"$shared": "<name>"}``
    the value in ``tests/fixtures/recorded/shared/<name>.json``, for a large value that is in no
    fixture file and that more than one case uses;
``{"$base": <value>, "$edit": <edit>}``
    a value made from another one: ``{"keys": [...]}`` for an object, each entry ``"key"`` (the
    base's value, unchanged), ``["key", <value>]`` (a new value) or ``["key", {"$edit": <edit>}]``
    (the base's value with an edit), in the order of the result; ``{"items": [...]}`` for an
    array, each entry ``["=", a, b]`` (the base's items ``a`` to ``b - 1``), ``["+", v, ...]``
    (new items) or ``["~", i, <edit>]`` (the base's item ``i`` with an edit);
``{"$input": "lines"}``
    the input of the case, split at ``\\n``;
``{"$join": <value>}``
    an array of strings joined with ``\\n``;
``{"$file": "<path under tests/fixtures>"}``
    the text of a fixture file: UTF-8, with ``\\r\\n`` and ``\\r`` read as ``\\n``;
``{"$lines": ["<path under tests/fixtures>", <from>, <to>]}``
    the lines ``from`` to ``to - 1`` (from 0) of that text, joined with ``\\n``;
``{"$chain": [<first>, <edit>, ...]}``
    an array whose first item is ``<first>`` and every other item the item before it with
    ``<edit>`` applied (the lines of a dump, which differ little from one to the next).

An edit of an object whose keys stay the same, in the same order, may also be
``{"patch": [["key", <value>], ["key", {"$edit": <edit>}], ...]}``: only the keys that change.

The keys of these forms (``$fixture``, ``$member``, ``$shared``, ``$base``, ``$edit``,
``$input``, ``$join``, ``$file``, ``$lines``, ``$chain``) are reserved: :func:`check_plain`
refuses data that uses them. Everything else is plain JSON. An object keeps the order of its
keys, because the crate reads a context in file order.

Standard library only. Not a test module.
"""

from __future__ import annotations

import difflib
import hashlib
import json
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple

from tests.python import helpers

RESERVED = ("$fixture", "$member", "$shared", "$base", "$edit", "$input", "$join", "$file", "$lines", "$chain")

#: ``tests/fixtures/recorded``.
ROOT = helpers.FIXTURES_DIR / "recorded"
SHARED = ROOT / "shared"

#: A value larger than this (as JSON text) goes into ``shared/`` when it is in no fixture.
SHARED_FROM = 1500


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


# ---------------------------------------------------------------------------
# Edits
# ---------------------------------------------------------------------------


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


def apply_edit(base: Any, edit: Dict[str, Any], resolve: Any) -> Any:
    """``base`` with ``edit`` applied; ``resolve`` decodes a value inside the edit."""
    if "patch" in edit:
        out = dict(base)
        for key, item in edit["patch"]:
            if isinstance(item, dict) and set(item) == {"$edit"}:
                out[key] = apply_edit(base[key], item["$edit"], resolve)
            else:
                out[key] = resolve(item)
        return out
    if "keys" in edit:
        out: Dict[str, Any] = {}
        for entry in edit["keys"]:
            if isinstance(entry, str):
                out[entry] = base[entry]
                continue
            key, item = entry
            if isinstance(item, dict) and set(item) == {"$edit"}:
                out[key] = apply_edit(base[key], item["$edit"], resolve)
            else:
                out[key] = resolve(item)
        return out
    items: List[Any] = []
    for segment in edit["items"]:
        if segment[0] == "=":
            items.extend(base[segment[1] : segment[2]])
        elif segment[0] == "+":
            items.extend(resolve(item) for item in segment[1:])
        else:
            items.append(apply_edit(base[segment[1]], segment[2], resolve))
    return items


# ---------------------------------------------------------------------------
# The library of fixture values and the shared values
# ---------------------------------------------------------------------------


class Library:
    """The values a recorded value can point at: the members of the resolved fixtures."""

    def __init__(self) -> None:
        self.by_text: Dict[str, Dict[str, Any]] = {}
        self.values: List[Tuple[Dict[str, Any], Any, str]] = []
        resolved = helpers.RESOLVED_DIR
        found: List[Tuple[Path, Optional[str]]] = []
        for path in sorted(resolved.glob("profiles/*.json")):
            found.append((path, None))
        for path in sorted(resolved.glob("codes/*.json")):
            found.append((path, "codes"))
        # The shallow files first, so that a value both a profile's defaults and a golden's machine
        # hold is named after the defaults.
        nested = sorted(resolved.glob("effective/**/*.json"), key=lambda p: (len(p.parts), p.as_posix()))
        for path in nested + sorted(resolved.glob("channels/**/*.json")):
            for member in ("profile", "machine", "channels"):
                found.append((path, member))
        for path, member in found:
            data = helpers.load_json(path)
            if member is not None:
                if not isinstance(data, dict) or member not in data:
                    continue
                data = data[member]
            if not isinstance(data, (dict, list)) or not data:
                continue
            text = dumps(data)
            if text in self.by_text:
                continue
            ref = {"$fixture": path.relative_to(helpers.FIXTURES_DIR).as_posix(), "$member": member}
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


class Shared:
    """The values of ``shared/``, named by the start of the SHA-256 of their text."""

    def __init__(self) -> None:
        self.files: Dict[str, str] = {}
        self.uses: Dict[str, int] = {}

    def put(self, kind: str, encoded: Any) -> Dict[str, str]:
        text = dumps(encoded)
        name = "%s-%s" % (kind, hashlib.sha256(text.encode("utf-8")).hexdigest()[:12])
        self.files[name] = text
        self.uses[name] = self.uses.get(name, 0) + 1
        return {"$shared": name}


def decode(value: Any, input_lines: Optional[List[str]] = None, cache: Optional[Dict[str, Any]] = None) -> Any:
    """The plain value a stored value stands for (the twin of ``decode`` in ``recorded.rs``)."""
    cache = {} if cache is None else cache

    def resolve(item: Any) -> Any:
        if isinstance(item, list):
            return [resolve(x) for x in item]
        if not isinstance(item, dict):
            return item
        if "$fixture" in item:
            key = "f:" + item["$fixture"]
            if key not in cache:
                cache[key] = helpers.load_json(helpers.FIXTURES_DIR / item["$fixture"])
            data = cache[key]
            return data if item["$member"] is None else data[item["$member"]]
        if "$shared" in item:
            key = "s:" + item["$shared"]
            if key not in cache:
                cache[key] = resolve(json.loads((SHARED / (item["$shared"] + ".json")).read_text(encoding="utf-8")))
            return cache[key]
        if "$base" in item:
            return apply_edit(resolve(item["$base"]), item["$edit"], resolve)
        if "$input" in item:
            if input_lines is None:
                raise ValueError("$input outside a case")
            return list(input_lines)
        if "$join" in item:
            return "\n".join(resolve(item["$join"]))
        if "$file" in item:
            return read_fixture_text(item["$file"])
        if "$lines" in item:
            rel, start, end = item["$lines"]
            return "\n".join(read_fixture_text(rel).split("\n")[start:end])
        if "$chain" in item:
            items = item["$chain"]
            out = [resolve(items[0])] if items else []
            for edit in items[1:]:
                out.append(apply_edit(out[-1], edit, resolve))
            return out
        return {key: resolve(x) for key, x in item.items()}

    return resolve(value)


def read_fixture_text(rel: str) -> str:
    """A fixture file as text: UTF-8, CRLF and CR read as LF (``helpers.read_text``)."""
    return helpers.read_text(helpers.FIXTURES_DIR / rel)


def chain(items: List[Any]) -> Any:
    """``items`` as a ``$chain`` when that is shorter, else the plain array."""
    if len(items) < 2:
        return items
    out: List[Any] = [items[0]]
    for before, after in zip(items, items[1:]):
        edit = edit_of(before, after)
        if edit is None:
            return items
        out.append(edit)
    encoded = {"$chain": out}
    return encoded if len(dumps(encoded)) < len(dumps(items)) else items


def encode_text(text: str, input_lines: List[str]) -> Any:
    """A text written by a run: itself, or an edit of the input's lines when that is shorter."""
    lines = text.split("\n")
    edit = edit_of(input_lines, lines)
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
