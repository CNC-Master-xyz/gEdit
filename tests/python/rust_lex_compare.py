"""Compares the Rust lexer (``src-tauri/crates/gedit-nc``) with ``gedit_nc`` line by line.

Run from the repository root::

    python -m tests.python.rust_lex_compare            # the standard run
    python -m tests.python.rust_lex_compare --count 20000 --seed 7
    python -m tests.python.rust_lex_compare --no-effective --only sinumerik

For every profile of ``lex_fuzz.profile_variants()`` (the built-in profiles and the variants
that switch on what they do not use together) and every effective profile under
``tests/fixtures/resolved/effective``, the same lines are read by both sides: every line of
the NC fixtures and the token goldens, mutations of them, and seeded random lines. The two
dumps (every token with every field, the masked line, the block number, the continuation
state) must be equal byte for byte. The Python side reads with the character loop
(``_FAST_PATH = False``) and with the fast path; the Rust side has only the loop.

Builds the Rust binary with ``cargo build --release`` first (or uses the one the environment
variable ``GEDIT_NC_BIN`` names). Exit code 0 when nothing
differs. Not a test module: CI's Python job has no Rust toolchain.
"""

from __future__ import annotations

import argparse
import json
import os
import random
import subprocess
import sys
import tempfile
from pathlib import Path

from tests.python import helpers, lex_fuzz, rust_lex_dump

CRATE = helpers.REPO_ROOT / "src-tauri" / "crates" / "gedit-nc"


def rust_binary() -> Path:
    """The ``gedit-nc`` binary: the one ``GEDIT_NC_BIN`` names, or a fresh release build."""
    given = os.environ.get("GEDIT_NC_BIN")
    if given:
        return Path(given)
    subprocess.run(["cargo", "build", "--release", "--quiet"], cwd=str(CRATE), check=True)
    name = "gedit-nc.exe" if sys.platform == "win32" else "gedit-nc"
    return CRATE / "target" / "release" / name


def profiles():
    out = list(lex_fuzz.profile_variants())
    effective = helpers.RESOLVED_DIR / "effective"
    for path in sorted(effective.rglob("*.json")):
        data = helpers.load_json(path)
        if isinstance(data, dict) and isinstance(data.get("profile"), dict):
            out.append(("effective/" + path.relative_to(effective).as_posix(), data["profile"]))
    return out


def usable(line: str) -> bool:
    """A line both sides can be handed: one line, and text UTF-8 can carry."""
    if "\n" in line:
        return False
    try:
        line.encode("utf-8")
    except UnicodeEncodeError:
        return False
    return True


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--count", type=int, default=3000, help="random and mutated lines per profile")
    parser.add_argument("--seed", type=int, default=20261205)
    parser.add_argument("--show", type=int, default=5, help="differences to print per profile")
    parser.add_argument("--goldens", type=int, default=0, help="read only this many fixture lines (a seeded sample); 0 reads all")
    parser.add_argument("--only", default="", help="read only the profiles whose name contains this")
    parser.add_argument("--no-effective", action="store_true", help="leave the effective profiles out")
    args = parser.parse_args()

    binary = rust_binary()
    goldens = lex_fuzz.golden_lines()
    if args.goldens and args.goldens < len(goldens):
        goldens = random.Random(args.seed).sample(goldens, args.goldens)
    failed = 0
    total = 0
    with tempfile.TemporaryDirectory() as folder:
        chosen = [
            (name, profile)
            for name, profile in profiles()
            if args.only in name and not (args.no_effective and name.startswith("effective/"))
        ]
        for number, (name, profile) in enumerate(chosen):
            lines = list(goldens)
            lines += list(lex_fuzz.random_lines(args.seed + number, args.count))
            lines += list(lex_fuzz.mutated_lines(args.seed + number, goldens, args.count))
            lines = [line for line in lines if usable(line)]
            total += len(lines)

            profile_path = Path(folder) / "profile.json"
            profile_path.write_text(json.dumps(profile, ensure_ascii=False), encoding="utf-8")
            run = subprocess.run(
                [str(binary), "lex-dump", str(profile_path)],
                input="\n".join(lines).encode("utf-8"),
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
            )
            if run.returncode != 0:
                failed += 1
                print("%s: the Rust side failed: %s" % (name, run.stderr.decode("utf-8", "replace").strip()))
                continue
            rust = run.stdout.decode("utf-8").split("\n")[:-1]
            differences = 0
            for fast_path in (False, True):
                python = rust_lex_dump.dump(profile, lines, fast_path=fast_path)
                if len(rust) != len(python):
                    differences += 1
                    print("%s: %d lines from Rust, %d from Python" % (name, len(rust), len(python)))
                    continue
                for line, ours, theirs in zip(lines, rust, python):
                    if ours != theirs:
                        differences += 1
                        if differences <= args.show:
                            print("%s: %r\n  rust   %s\n  python %s" % (name, line, ours, theirs))
            if differences:
                failed += 1
                print("%s: %d differences in %d lines" % (name, differences, len(lines)), flush=True)
            else:
                print("%s: equal (%d lines)" % (name, len(lines)), flush=True)
    print("%d profiles, %d lines read, %d profiles differ" % (len(chosen), total, failed))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
