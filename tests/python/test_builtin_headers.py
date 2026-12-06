"""The headers the app embeds for its built-in commands equal the oracle's.

The commands are Rust (``src-tauri/crates/gedit-nc``); the app reads each one's header from
``src-tauri/src/scripts/builtin/<name>.header``. The Python script of the same name in
``tests/python/oracle`` is the oracle the crate is held to, and its header (the block from
``# /// gedit`` to the closing ``# ///``) is what the form, the name and the input of the
command were tested against. While the oracle exists the two have to stay the same bytes
(newlines read as LF, so a checkout with CRLF does not matter), and the two sets of names
have to be the same.

    python -m unittest tests.python.test_builtin_headers -v
"""

import unittest
from pathlib import Path
from typing import Dict

REPO_ROOT = Path(__file__).resolve().parents[2]
ORACLE_DIR = REPO_ROOT / "tests" / "python" / "oracle"
HEADER_DIR = REPO_ROOT / "src-tauri" / "src" / "scripts" / "builtin"

OPENING = "# /// gedit"
CLOSING = "# ///"


def lf(raw: bytes) -> str:
    return raw.decode("utf-8").replace("\r\n", "\n").replace("\r", "\n")


def header_of(source: str) -> str:
    """The block from the line ``# /// gedit`` through the closing ``# ///``, with its newline."""
    lines = source.split("\n")
    if OPENING not in lines:
        raise AssertionError("no `%s` line" % OPENING)
    start = lines.index(OPENING)
    for end in range(start + 1, len(lines)):
        if lines[end] == CLOSING:
            return "\n".join(lines[start : end + 1]) + "\n"
    raise AssertionError("the header is never closed with `%s`" % CLOSING)


def oracle_headers() -> Dict[str, str]:
    """Every oracle script that has a header (the commands), by name without ``.py``."""
    found = {}
    for path in sorted(ORACLE_DIR.glob("*.py")):
        source = lf(path.read_bytes())
        if OPENING in source.split("\n"):
            found[path.stem] = header_of(source)
    return found


def embedded_headers() -> Dict[str, str]:
    return {path.stem: lf(path.read_bytes()) for path in sorted(HEADER_DIR.glob("*.header"))}


class BuiltinHeaderTest(unittest.TestCase):
    def test_the_folders_are_there(self) -> None:
        self.assertTrue(ORACLE_DIR.is_dir(), ORACLE_DIR)
        self.assertTrue(HEADER_DIR.is_dir(), HEADER_DIR)

    def test_there_are_eleven_commands(self) -> None:
        self.assertEqual(len(embedded_headers()), 11)

    def test_the_two_sets_of_names_are_the_same(self) -> None:
        self.assertEqual(sorted(embedded_headers()), sorted(oracle_headers()))

    def test_every_embedded_header_is_the_header_of_its_oracle_script(self) -> None:
        oracle = oracle_headers()
        embedded = embedded_headers()
        for name in sorted(embedded):
            with self.subTest(command=name):
                self.assertIn(name, oracle)
                self.assertEqual(embedded[name], oracle[name])

    def test_an_embedded_header_is_nothing_but_the_block(self) -> None:
        for name, text in sorted(embedded_headers().items()):
            with self.subTest(command=name):
                self.assertTrue(text.startswith(OPENING + "\n"))
                self.assertTrue(text.endswith("\n" + CLOSING + "\n"))
                self.assertEqual(header_of(text), text)


if __name__ == "__main__":
    unittest.main()
