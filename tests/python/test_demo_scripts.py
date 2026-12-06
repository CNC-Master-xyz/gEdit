"""Tests for the demo scripts in src-tauri/demo-scripts (standard library only, Python 3.9+).

Each demo is run the way gEdit runs it: program text on stdin, a JSON context file named by
GEDIT_CONTEXT, PYTHONUTF8=1.

    python -m unittest tests.python.test_demo_scripts -v
"""

import datetime
import json
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

DEMO_DIR = Path(__file__).resolve().parents[2] / "src-tauri" / "demo-scripts"

DEMOS = [
    "fanuc_tool_count.py",
    "fanuc_feed_check.py",
    "fanuc_add_header_comment.py",
    "heidenhain_tool_count.py",
    "heidenhain_feed_check.py",
    "heidenhain_summary.py",
]

FANUC = """%
O1001 (BRACKET)
(T9 IS ONLY A COMMENT)
T1 M6
G0 X0 Y0
G1 Z-5. F400.
X100. F1500.
T2
T1 M6
G1 X0 F.5
M30
%"""

LATHE = """O2001 (PIN)
T0101 (OD ROUGH)
G99 G1 Z-20. F0.25
G0 X100. Z100. T0100
T0303
G1 F2000
M30"""

KLARTEXT = """0 BEGIN PGM TEST MM
1 ; A COMMENT WITH F9999 AND TOOL CALL 9
2 * - A COMMENT BLOCK F9999
3 TOOL CALL 1 Z S3000 F800
4 L Z+100 R0 FMAX M3
5 L X+10 R0 F1200
6 CYCL DEF 200 DRILLING ~
   Q206=9999 ;PLUNGE FEED
7 L X+0 R0 F AUTO
8 L X+5 FQ206
9 CYCL CALL
10 TOOL CALL "MILL_D10" Z S5000
11 TOOL CALL 1 Z S3000
12 L X+1 F300
13 END PGM TEST MM"""


def run_demo(name, text, params=None):
    """Runs one demo; returns (exit code, stdout, stderr)."""
    with tempfile.TemporaryDirectory() as folder:
        context_path = os.path.join(folder, "context.json")
        with open(context_path, "w", encoding="utf-8") as handle:
            json.dump({"contract": 2, "params": params or {}}, handle)
        env = dict(os.environ)
        env["GEDIT_CONTEXT"] = context_path
        env["PYTHONUTF8"] = "1"
        done = subprocess.run(
            [sys.executable, str(DEMO_DIR / name)],
            input=text.encode("utf-8"),
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            env=env,
            cwd=str(DEMO_DIR),
        )
        # gEdit puts a script's output into LF form itself (`toLf` in
        # `src/lib/core/scripting/apply.ts`), so a demo may simply `print` on Windows.
        out = done.stdout.decode("utf-8").replace("\r\n", "\n")
        return done.returncode, out, done.stderr.decode("utf-8")


def run_json(name, text, params=None):
    code, out, err = run_demo(name, text, params)
    assert code == 0, err
    return json.loads(out)


def table(report):
    """The rows as (tool, calls, first line)."""
    return [(r["tool"], r["calls"], r["line"]) for r in report["rows"]]


class HeaderTests(unittest.TestCase):
    def header(self, name):
        """The text of the gedit header block, comment marks removed."""
        lines = (DEMO_DIR / name).read_text(encoding="utf-8").split("\n")
        start = lines.index("# /// gedit")
        end = lines.index("# ///", start)
        return "\n".join(line[2:] if line.startswith("# ") else line[1:] for line in lines[start + 1 : end])

    def test_headers(self):
        try:
            import tomllib
        except ImportError:  # Python 3.9 / 3.10: no TOML reader in the standard library
            tomllib = None
        for name in DEMOS:
            with self.subTest(name):
                text = self.header(name)
                for key in ("name", "description", "profiles", "input", "output"):
                    self.assertRegex(text, r"(?m)^" + key + r" = ", key)
                if tomllib is not None:
                    meta = tomllib.loads(text)
                    self.assertIn(meta["output"], ("report", "replace", "new-document", "panel"))
                    self.assertTrue(meta["profiles"])

    def test_profiles_match_kind(self):
        for name in DEMOS:
            expected = "fanuc" if name.startswith("fanuc") else "heidenhain-klartext"
            text = self.header(name)
            self.assertIn(expected, re.search(r"(?m)^profiles = (.*)$", text).group(1), name)

    def test_no_gedit_nc_and_short(self):
        for name in DEMOS:
            source = (DEMO_DIR / name).read_text(encoding="utf-8")
            self.assertNotIn("import gedit_nc", source, name)
            self.assertNotIn("from gedit_nc", source, name)
            self.assertLess(len(source.split("\n")), 120, name)


class FanucTests(unittest.TestCase):
    def test_tool_count(self):
        report = run_json("fanuc_tool_count.py", FANUC)
        self.assertEqual(table(report), [("T1", 2, 4), ("T2", 1, 8)])

    def test_tool_count_lathe(self):
        report = run_json("fanuc_tool_count.py", LATHE)
        self.assertEqual(table(report), [("T0101", 1, 2), ("T0303", 1, 5)])

    def test_feed_check(self):
        report = run_json("fanuc_feed_check.py", FANUC, {"max_feed": 1000})
        self.assertEqual([f["line"] for f in report["findings"]], [7])
        self.assertIn("F1500", report["findings"][0]["message"])
        report = run_json("fanuc_feed_check.py", FANUC, {"max_feed": 300})
        self.assertEqual([f["line"] for f in report["findings"]], [6, 7])
        report = run_json("fanuc_feed_check.py", LATHE, {"max_feed": 1000})
        self.assertEqual([f["line"] for f in report["findings"]], [6])

    def test_feed_check_default(self):
        report = run_json("fanuc_feed_check.py", FANUC, {})
        self.assertEqual([f["line"] for f in report["findings"]], [7])

    def test_add_header_comment(self):
        code, out, err = run_demo("fanuc_add_header_comment.py", FANUC, {"who": "peter (cnc)"})
        self.assertEqual(code, 0, err)
        today = datetime.date.today().strftime("%Y-%m-%d")
        old = FANUC.split("\n")
        new = out.split("\n")
        self.assertEqual(new[2], "(PETER CNC " + today + ")")
        self.assertEqual(new[:2] + new[3:], old)

    def test_add_header_comment_without_percent_and_without_o(self):
        code, out, err = run_demo("fanuc_add_header_comment.py", LATHE, {"who": "X"})
        self.assertEqual(code, 0, err)
        self.assertEqual(out.split("\n")[0], "O2001 (PIN)")
        self.assertTrue(out.split("\n")[1].startswith("(X 20"))
        code, out, err = run_demo("fanuc_add_header_comment.py", "G0 X0\nM30\n", {"who": "X"})
        self.assertEqual(out, "G0 X0\nM30\n")


class HeidenhainTests(unittest.TestCase):
    def test_tool_count(self):
        report = run_json("heidenhain_tool_count.py", KLARTEXT)
        self.assertEqual(table(report), [("1", 2, 4), ('"MILL_D10"', 1, 12)])

    def test_feed_check(self):
        report = run_json("heidenhain_feed_check.py", KLARTEXT, {"max_feed": 1000})
        self.assertEqual([f["line"] for f in report["findings"]], [6])
        report = run_json("heidenhain_feed_check.py", KLARTEXT, {"max_feed": 500})
        self.assertEqual([f["line"] for f in report["findings"]], [4, 6])

    def test_summary(self):
        code, out, err = run_demo("heidenhain_summary.py", KLARTEXT)
        self.assertEqual(code, 0, err)
        values = {}
        for line in out.strip().split("\n"):
            key, value = line.split(":", 1)
            values[key.strip()] = value.strip()
        self.assertEqual(values["Program"], "TEST")
        self.assertEqual(values["Blocks"], "14")
        self.assertEqual(values["Tool calls"], "3")
        self.assertEqual(values["CYCL DEF"], "1")
        self.assertEqual(values["CYCL CALL"], "1")
        self.assertEqual(values["Highest feed"], "F1200")


if __name__ == "__main__":
    unittest.main()
