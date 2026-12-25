"""Moves the recorded cases onto changed code databases: ``tests/fixtures/recorded/``.

A recorded context does not hold its code database in full. It names the member of a
fixture file (``{"$fixture": "resolved/codes/fanuc.json", "$member": "codes"}``), and a test
that ran with a changed database holds the change as an edit **by place**: ``["=", 0, 57]``
is the entries 0 to 56 of that file, ``["~", 57, <edit>]`` is entry 57 with a change
(``tests/fixtures/recorded/README.md``, "Values that stand for other values").

So when an entry is added to a shipped code database, or moved, the places are wrong: the
case then changes another entry than the one its test changed, or reads past the end. This
tool writes the places again. Run it from the repository root, after the resolved fixtures
are written again (``UPDATE_RESOLVED=1 npx vitest run tests/unit/resolved.test.ts``) and
before they are committed. Run it once: it refuses a file of ``recorded/`` that is no longer
as it was at the revision, because its places may be moved already::

    python tests/gen/rebase_recorded.py              # against the committed fixtures (HEAD)
    python tests/gen/rebase_recorded.py --from v1.2.0
    python tests/gen/rebase_recorded.py --check      # writes nothing, says what it would do

What a case means after the run: **the shipped database of today, with the test's change**.

- An entry the test kept is the entry of today, with what changed in it.
- An entry the test changed is the entry of today with the same change. A member the entry
  has got since is kept.
- An entry the test left out stays out. An entry the test added stays where it was.
- An entry that is new in the shipped database is in the case, after the entry it follows
  in the file.

The tool only writes the places again. It does not run a command: a case whose answer is
different with the database of today fails in ``cargo test --test recorded`` (or
``recorded_inner``) afterwards, and ``UPDATE_RECORDED=1`` writes the new answer. Read that
diff: it is what the change of the code data does to the built-in commands.

The tool checks its own result: it works out every changed database a second time from the
values (not from the places) and stops, writing nothing, when the two differ. It also stops
at a form it does not know (an edit of another member than ``codes``, a change inside a
member the entry's edit goes into), so that nothing is guessed.

``recorded/random/`` holds no edits by place; ``tests/gen/random_cases.py`` writes it again.
Standard library only, Python 3.9 or newer. Not a test module.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple

REPO_ROOT = Path(__file__).resolve().parents[2]
FIXTURES_DIR = REPO_ROOT / "tests" / "fixtures"
RECORDED = FIXTURES_DIR / "recorded"

#: The folders whose cases can hold an edit by place, and the member the edits go into.
FOLDERS = ("commands", "inner", "shared")
MEMBER = "codes"


class Refused(Exception):
    """A form the tool does not rebase. Nothing is written."""


def dumps(value: Any) -> str:
    """A case line as the store writes it: compact, the keys in their order, no escapes."""
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"))


# ---------------------------------------------------------------------------
# The code databases, before and now
# ---------------------------------------------------------------------------


class Databases:
    """The ``codes`` of each resolved code file, at the old revision and in the tree."""

    def __init__(self, revision: str) -> None:
        self.revision = revision
        self._old: Dict[str, Optional[List[Any]]] = {}
        self._new: Dict[str, List[Any]] = {}

    def new(self, rel: str) -> List[Any]:
        if rel not in self._new:
            self._new[rel] = json.loads((FIXTURES_DIR / rel).read_text(encoding="utf-8"))[MEMBER]
        return self._new[rel]

    def old(self, rel: str) -> List[Any]:
        if rel not in self._old:
            shown = subprocess.run(
                ["git", "show", f"{self.revision}:tests/fixtures/{rel}"],
                cwd=REPO_ROOT, capture_output=True,
            )
            if shown.returncode != 0:
                raise Refused(f"{rel} is not in {self.revision}: {shown.stderr.decode().strip()}")
            self._old[rel] = json.loads(shown.stdout.decode("utf-8"))[MEMBER]
        found = self._old[rel]
        assert found is not None
        return found


def keys_of(entries: List[Any], what: str) -> List[Tuple[str, int]]:
    """The name of each entry: its code, and which of the entries of that code it is."""
    seen: Dict[str, int] = {}
    out = []
    for entry in entries:
        if not isinstance(entry, dict) or not isinstance(entry.get("code"), str):
            raise Refused(f"{what}: an entry without a code")
        code = entry["code"]
        out.append((code, seen.get(code, 0)))
        seen[code] = seen.get(code, 0) + 1
    return out


# ---------------------------------------------------------------------------
# One edit, by place
# ---------------------------------------------------------------------------


def rebase_entry_edit(edit: Dict[str, Any], old: Dict[str, Any], new: Dict[str, Any], what: str) -> Dict[str, Any]:
    """The edit of one entry, for the entry of today."""
    form = next(iter(edit))
    for item in edit[form]:
        if isinstance(item, list) and isinstance(item[1], dict) and set(item[1]) == {"$edit"}:
            if old.get(item[0]) != new.get(item[0]):
                raise Refused(f"{what}: the edit goes into the member {item[0]!r}, which changed")
    if form == "patch":
        return edit
    if form != "keys":
        raise Refused(f"{what}: an entry edit that is neither keys nor patch")
    # `keys` lists every member of the result. A member the entry has got since is put after
    # the member it follows in the entry of today.
    listed = [item if isinstance(item, str) else item[0] for item in edit["keys"]]
    out = list(edit["keys"])
    names = list(listed)
    order = list(new)
    for at, key in enumerate(order):
        if key in old or key in names:
            continue
        before = [k for k in order[:at] if k in names]
        place = names.index(before[-1]) + 1 if before else 0
        out.insert(place, key)
        names.insert(place, key)
    return {"keys": out}


def rebase_items(segments: List[Any], old: List[Any], new: List[Any], what: str) -> List[Any]:
    """The segments of an edit of `old`, written for `new`."""
    old_keys = keys_of(old, what)
    new_keys = keys_of(new, what)
    place_now = {key: at for at, key in enumerate(new_keys)}
    was = set(old_keys)

    # 1. The result as the test made it, one element per entry.
    elements: List[Tuple[str, Any, Any]] = []  # (kind, place of today or None, payload)
    for segment in segments:
        kind = segment[0]
        if kind == "=":
            for at in range(segment[1], segment[2]):
                now = place_now.get(old_keys[at])
                if now is not None:  # an entry the shipped database dropped is dropped
                    elements.append(("=", now, None))
        elif kind == "~":
            at = segment[1]
            now = place_now.get(old_keys[at])
            if now is None:
                raise Refused(f"{what}: the test changes {old_keys[at][0]}, which is no longer shipped")
            elements.append(("~", now, rebase_entry_edit(segment[2], old[at], new[now], f"{what} {old_keys[at][0]}")))
        elif kind == "+":
            for value in segment[1:]:
                elements.append(("+", None, value))
        else:
            raise Refused(f"{what}: a segment {kind!r}")

    # 2. In the order of today's file: an entry the test kept or changed, with the entries the
    # test added behind it. (An entry that moved in the file moves here too.)
    groups: List[List[Tuple[str, Any, Any]]] = []
    head: List[Tuple[str, Any, Any]] = []
    for element in elements:
        if element[0] == "+":
            (groups[-1] if groups else head).append(element)
        else:
            groups.append([element])
    groups.sort(key=lambda group: group[0][1])

    # 3. The entries that are new in the shipped database, each after the entry it follows.
    by_place = {group[0][1]: group for group in groups}
    fresh: Dict[int, List[int]] = {}
    for at, key in enumerate(new_keys):
        if key in was:
            continue
        anchor = at - 1
        while anchor >= 0 and anchor not in by_place:
            anchor -= 1
        fresh.setdefault(anchor, []).append(at)
    ordered: List[Tuple[str, Any, Any]] = [("=", at, None) for at in fresh.get(-1, [])]
    ordered.extend(head)
    for group in groups:
        ordered.append(group[0])
        ordered.extend(("=", at, None) for at in fresh.get(group[0][1], []))
        ordered.extend(group[1:])
    # A new entry that follows an entry the test left out comes right after the entries before it.
    ordered = sorted_keeping_added(ordered)

    # 4. Back to segments.
    out: List[Any] = []
    for kind, now, payload in ordered:
        if kind == "=":
            if out and out[-1][0] == "=" and out[-1][2] == now:
                out[-1][2] = now + 1
            else:
                out.append(["=", now, now + 1])
        elif kind == "~":
            out.append(["~", now, payload])
        elif out and out[-1][0] == "+":
            out[-1].append(payload)
        else:
            out.append(["+", payload])
    return out


def sorted_keeping_added(ordered: List[Tuple[str, Any, Any]]) -> List[Tuple[str, Any, Any]]:
    """The elements with the shipped entries in the order of the file, added ones behind theirs."""
    groups: List[List[Tuple[str, Any, Any]]] = []
    head: List[Tuple[str, Any, Any]] = []
    for element in ordered:
        if element[0] == "+":
            (groups[-1] if groups else head).append(element)
        else:
            groups.append([element])
    groups.sort(key=lambda group: group[0][1])
    return head + [element for group in groups for element in group]


# ---------------------------------------------------------------------------
# The check: the same database, worked out from the values
# ---------------------------------------------------------------------------


def apply(base: Any, edit: Dict[str, Any]) -> Any:
    """`base` with `edit`, for the forms an edit of `codes` uses (plain values only)."""

    def entry(of: Any, value: Any) -> Any:
        if isinstance(value, dict) and set(value) == {"$edit"}:
            return apply(of, value["$edit"])
        if has_form(value):
            raise Refused("a value inside an edit of codes stands for another value")
        return value

    if "patch" in edit:
        out = dict(base)
        for key, value in edit["patch"]:
            out[key] = entry(base.get(key), value)
        return out
    if "keys" in edit:
        out = {}
        for item in edit["keys"]:
            if isinstance(item, str):
                out[item] = base[item]
            else:
                out[item[0]] = entry(base.get(item[0]), item[1])
        return out
    items: List[Any] = []
    for segment in edit["items"]:
        if segment[0] == "=":
            items.extend(base[segment[1]:segment[2]])
        elif segment[0] == "+":
            for value in segment[1:]:
                items.append(entry(None, value))
        else:
            items.append(apply(base[segment[1]], segment[2]))
    return items


def has_form(value: Any) -> bool:
    if isinstance(value, dict):
        return any(key.startswith("$") for key in value) or any(has_form(v) for v in value.values())
    if isinstance(value, list):
        return any(has_form(v) for v in value)
    return False


def expected(old: List[Any], new: List[Any], made: List[Any], what: str) -> List[Any]:
    """What the test's database is with the entries of today: from the values, by code."""
    old_keys = keys_of(old, what)
    old_by = dict(zip(old_keys, old))
    # An entry of the test's database is a shipped one (kept or changed) when it stands where
    # the shipped entries of that code stood; anything else the test added.
    shipped: Dict[Tuple[str, int], Any] = {}
    added_after: Dict[Optional[Tuple[str, int]], List[Any]] = {None: []}
    last: Optional[Tuple[str, int]] = None
    left = list(old_keys)
    for entry in made:
        code = entry.get("code") if isinstance(entry, dict) else None
        key = next((k for k in left if k[0] == code), None)
        if key is None:
            added_after[last].append(entry)
        else:
            del left[: left.index(key) + 1]
            shipped[key] = entry
            added_after[key] = []
            last = key
    out: List[Any] = []
    pending: List[Any] = added_after[None]
    for key, entry in zip(keys_of(new, what), new):
        if key in old_by:
            if key not in shipped:
                continue  # the test left it out
            out.extend(pending)
            was, test = old_by[key], shipped[key]
            if test != was:
                merged = {k: v for k, v in entry.items() if k not in was or k in test}
                for k, v in test.items():
                    if k not in was or was[k] != v:
                        merged[k] = v
                out.append(order_like(merged, test, entry))
            else:
                out.append(entry)
            pending = added_after[key]
        else:
            out.append(entry)  # new in the shipped database
    out.extend(pending)
    return out


def order_like(merged: Dict[str, Any], test: Dict[str, Any], now: Dict[str, Any]) -> Dict[str, Any]:
    """`merged` in the order of the test's entry, a member that is new after the one it follows."""
    names = [k for k in test if k in merged]
    order = list(now)
    for at, key in enumerate(order):
        if key in merged and key not in names:
            before = [k for k in order[:at] if k in names]
            names.insert(names.index(before[-1]) + 1 if before else 0, key)
    return {k: merged[k] for k in names}


# ---------------------------------------------------------------------------
# The files
# ---------------------------------------------------------------------------


class Rebase:
    def __init__(self, databases: Databases) -> None:
        self.databases = databases
        self.sites = 0
        self.notes: List[str] = []
        self.path: Optional[Path] = None
        self._as_it_was: Dict[Path, bool] = {}

    def as_it_was(self) -> None:
        """Refuses the file in work when it is not as it was at the revision.

        The places in a file are those of the revision only while the file is unchanged since.
        A second run would move places that are moved already.
        """
        path = self.path
        assert path is not None
        if path not in self._as_it_was:
            rel = path.relative_to(REPO_ROOT).as_posix()
            done = subprocess.run(["git", "diff", "--quiet", self.databases.revision, "--", rel], cwd=REPO_ROOT)
            self._as_it_was[path] = done.returncode == 0
        if not self._as_it_was[path]:
            rel = path.relative_to(REPO_ROOT).as_posix()
            raise Refused(f"{rel} is not as it was in {self.databases.revision}: its places may be "
                          f"moved already (git diff {self.databases.revision} -- {rel})")

    def value(self, value: Any, what: str) -> Any:
        """`value` with every edit by place of a changed database written again."""
        if isinstance(value, list):
            return [self.value(item, what) for item in value]
        if not isinstance(value, dict):
            return value
        base = value.get("$base")
        if isinstance(base, dict) and "$fixture" in base and str(base["$fixture"]).startswith("resolved/codes/"):
            rel = base["$fixture"]
            if json.loads((FIXTURES_DIR / rel).read_text(encoding="utf-8")) == self._old_file(rel):
                return value
            if base.get("$member") != MEMBER or "items" not in value["$edit"]:
                raise Refused(f"{what}: an edit of {rel} that is not a list edit of its {MEMBER}")
            old, new = self.databases.old(rel), self.databases.new(rel)
            if old == new:
                return value
            self.as_it_was()
            segments = rebase_items(value["$edit"]["items"], old, new, f"{what} ({rel})")
            made = apply(old, value["$edit"])
            got = apply(new, {"items": segments})
            want = expected(old, new, made, f"{what} ({rel})")
            if dumps(got) != dumps(want):
                raise Refused(f"{what} ({rel}): the places and the values give two databases; "
                              f"first difference at entry {first_difference(got, want)}")
            self.sites += 1
            self.notes.append(f"{what} ({rel}): {len(made)} entries, now {len(got)}")
            return {"$base": base, "$edit": {"items": segments}}
        return {key: self.value(item, what) for key, item in value.items()}

    def _old_file(self, rel: str) -> Any:
        shown = subprocess.run(["git", "show", f"{self.databases.revision}:tests/fixtures/{rel}"],
                               cwd=REPO_ROOT, capture_output=True)
        return json.loads(shown.stdout.decode("utf-8")) if shown.returncode == 0 else None


def first_difference(got: List[Any], want: List[Any]) -> str:
    for at, (a, b) in enumerate(zip(got, want)):
        if dumps(a) != dumps(b):
            return f"{at} ({a.get('code')} / {b.get('code')})"
    return f"{min(len(got), len(want))} (the lengths are {len(got)} and {len(want)})"


def rebase_file(path: Path, rebase: Rebase) -> Optional[str]:
    """The new text of one file of `recorded/`, or None when nothing in it changes."""
    text = path.read_text(encoding="utf-8")
    lines = text.split("\n")
    changed = False
    rebase.path = path
    for at, line in enumerate(lines):
        if '"$edit"' not in line or "resolved/codes/" not in line:
            continue
        comma = "," if line.endswith(",") else ""
        body = line[: len(line) - len(comma)]
        try:
            value = json.loads(body)
        except ValueError:
            raise Refused(f"{path.name} line {at + 1}: not one value on the line")
        if dumps(value) != body:
            raise Refused(f"{path.name} line {at + 1}: the line is not written the way this tool writes")
        what = f"{path.parent.name}/{path.name} {value.get('id', '') if isinstance(value, dict) else ''}".strip()
        new = dumps(rebase.value(value, what))
        if new != body:
            lines[at] = new + comma
            changed = True
    return "\n".join(lines) if changed else None


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--from", dest="revision", default="HEAD",
                        help="the revision the recorded cases were written for (default: HEAD)")
    parser.add_argument("--check", action="store_true", help="write nothing")
    args = parser.parse_args()
    rebase = Rebase(Databases(args.revision))
    texts: Dict[Path, str] = {}
    try:
        for folder in FOLDERS:
            for path in sorted((RECORDED / folder).glob("*.json")):
                text = rebase_file(path, rebase)
                if text is not None:
                    texts[path] = text
    except Refused as refused:
        print(f"refused, nothing written: {refused}", file=sys.stderr)
        return 1
    for note in rebase.notes:
        print(note)
    if not args.check:
        for path, text in texts.items():
            with open(path, "w", encoding="utf-8", newline="") as handle:
                handle.write(text)
    print(f"{rebase.sites} edit(s) by place in {len(texts)} file(s) "
          f"{'would be ' if args.check else ''}written again (against {args.revision})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
