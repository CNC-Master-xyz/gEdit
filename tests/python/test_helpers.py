"""The Python test plumbing itself, and the `gedit_nc` API surface. Owner: **P4**.

What is asserted here is the names of plan §7.10 and the shape of the helpers, not their
behaviour. ``test_gedit_nc.py`` tests the behaviour.
"""

from __future__ import annotations

import inspect
import unittest

from tests.python import helpers

#: The public API of plan §7.10. Renaming one of these breaks every bundled script.
API_NAMES = [
    "load_context",
    "read_input",
    "to_py_regex",
    "compile_profile",
    "tokenize_line",
    "parse_number",
    "format_number",
    "scale_decimal",
    "FeedModeTracker",
    "report",
    "envelope",
]

#: Beyond §7.10, and just as load-bearing for a selection run: the M5 carry-over
#: (`input.precedingLines`, plan §7.5). Renaming one of these breaks all three bundled
#: scripts at once, so it is pinned next to the §7.10 names rather than inside them.
CARRY_OVER_NAMES = ["preceding_lines", "prime_tracker"]

#: M8: whether a line belongs to the block above it by a leading marker (Okuma `$`), which
#: the three bundled scripts pass to `FeedModeTracker.update` (plan §7.16 #27).
M8_NAMES = ["continues_block"]

#: The parameter names of the functions whose call sites are spread over several scripts.
API_SIGNATURES = {
    "to_py_regex": ["pattern"],
    "compile_profile": ["profile"],
    "tokenize_line": ["line", "cp", "prev_state"],
    "parse_number": ["raw"],
    "format_number": ["decimal", "original", "fmt", "decimal_point_significant"],
    "scale_decimal": ["raw", "percent"],
    "report": ["title", "columns", "rows", "message", "findings"],
    "envelope": ["text", "message", "findings"],
    "preceding_lines": ["context"],
    # `first` (M8) is optional: the first selected line, so a selection that starts on an
    # Okuma `$` line starts inside the block above it.
    "prime_tracker": ["tracker", "lines", "cp", "first"],
    "continues_block": ["line", "cp"],
}


class TestLayout(unittest.TestCase):
    def test_the_folders_the_tests_read_from_exist(self) -> None:
        self.assertTrue(helpers.REPO_ROOT.joinpath("package.json").is_file(), helpers.REPO_ROOT)
        self.assertTrue(helpers.SCRIPTS_DIR.is_dir(), helpers.SCRIPTS_DIR)
        self.assertTrue(helpers.FIXTURES_DIR.is_dir(), helpers.FIXTURES_DIR)
        self.assertTrue(helpers.SCRIPTS_DIR.joinpath("gedit_nc.py").is_file())

    def test_a_missing_fixture_folder_is_empty_rather_than_an_error(self) -> None:
        self.assertEqual(helpers.script_cases("no-such-script"), [])


class TestGeditNcApi(unittest.TestCase):
    """The §7.10 contract: the names and their parameters, not what they do yet."""

    @classmethod
    def setUpClass(cls) -> None:
        cls.gedit_nc = helpers.import_gedit_nc()

    def test_every_name_of_the_contract_is_exported(self) -> None:
        missing = [name for name in API_NAMES if not hasattr(self.gedit_nc, name)]
        self.assertEqual(missing, [])
        self.assertEqual(sorted(set(self.gedit_nc.__all__) & set(API_NAMES)), sorted(API_NAMES))

    def test_the_signatures_are_the_ones_scripts_call(self) -> None:
        for name, expected in API_SIGNATURES.items():
            with self.subTest(name=name):
                parameters = list(inspect.signature(getattr(self.gedit_nc, name)).parameters)
                self.assertEqual(parameters, expected)

    def test_the_carry_over_names_are_exported_too(self) -> None:
        missing = [name for name in CARRY_OVER_NAMES if not hasattr(self.gedit_nc, name)]
        self.assertEqual(missing, [])
        self.assertEqual(
            sorted(set(self.gedit_nc.__all__) & set(CARRY_OVER_NAMES)), sorted(CARRY_OVER_NAMES)
        )

    def test_the_m8_names_are_exported_too(self) -> None:
        missing = [name for name in M8_NAMES if not hasattr(self.gedit_nc, name)]
        self.assertEqual(missing, [])
        self.assertEqual(sorted(set(self.gedit_nc.__all__) & set(M8_NAMES)), sorted(M8_NAMES))

    def test_feed_mode_tracker_exposes_the_four_modal_attributes(self) -> None:
        tracker = self.gedit_nc.FeedModeTracker
        self.assertTrue(inspect.isclass(tracker))
        self.assertTrue(hasattr(tracker, "update"))
        for attribute in ["feed_mode", "css", "active_cycle", "pitch_feed"]:
            with self.subTest(attribute=attribute):
                self.assertIn(attribute, tracker.__annotations__)

    def test_the_token_model_mirrors_the_typescript_one(self) -> None:
        self.assertEqual(
            list(self.gedit_nc.Token.__annotations__),
            ["kind", "start", "end", "text", "address", "value_text", "value", "incremental", "index"],
        )
        self.assertEqual(
            list(self.gedit_nc.NumericLiteral.__annotations__),
            ["raw", "sign", "int_part", "frac_part", "has_point"],
        )
        self.assertEqual(list(self.gedit_nc.LineState.__annotations__), ["continuation"])


class TestRunScript(unittest.TestCase):
    def test_an_oracle_module_runs_cleanly_in_the_old_app_environment(self) -> None:
        # gedit_nc.py is a library: importing it as a script must do nothing at all.
        result = helpers.run_script("gedit_nc.py", stdin="G0 X0\n", context=helpers.make_context())
        self.assertTrue(result.ok, result.stderr)
        self.assertEqual(result.stdout, "")
        self.assertEqual(result.stderr, "")

    def test_a_script_that_is_not_in_the_oracle_fails_loudly(self) -> None:
        with self.assertRaises(AssertionError):
            helpers.run_script("no_such_script.py")


class TestContext(unittest.TestCase):
    def test_the_default_context_is_a_contract_2_document_run(self) -> None:
        context = helpers.make_context(params={"percent": 90})
        self.assertEqual(context["contract"], 2)
        self.assertEqual(context["params"], {"percent": 90})
        self.assertEqual(context["input"]["scope"], "document")
        self.assertEqual(context["document"]["profile"], "fanuc-gcode")

    def test_overrides_replace_whole_members(self) -> None:
        context = helpers.make_context(input={"scope": "selection", "startLine": 12, "endLine": 20})
        self.assertEqual(context["input"]["startLine"], 12)


class TestPrecedingFixtureFile(unittest.TestCase):
    """A case folder's `preceding.nc` is the text above the selection (WP5.4).

    The rules are asserted here rather than in each script's own tests, because a case
    that builds a context the runner would never produce proves nothing about the script.
    """

    def cases_with_preceding(self):
        out = []
        for script in ("scale_feed", "scale_speed", "tool_list"):
            out += [case for case in helpers.script_cases(script) if case.preceding_file]
        return out

    def test_there_are_cases_that_use_it(self) -> None:
        self.assertTrue(self.cases_with_preceding(), "no primed fixture case found")

    def test_it_makes_the_case_a_selection_that_starts_right_below_it(self) -> None:
        for case in self.cases_with_preceding():
            with self.subTest(case="%s/%s" % (case.script, case.name)):
                scope = case.context()["input"]
                above = case.preceding_lines()
                self.assertEqual(scope["scope"], "selection")
                self.assertEqual(scope["startLine"], len(above) + 1)
                self.assertEqual(scope["endLine"], scope["startLine"] + len(case.input_lines()) - 1)
                self.assertEqual(scope["precedingLines"], above)

    def test_the_context_it_builds_is_one_gedit_nc_accepts(self) -> None:
        gedit_nc = helpers.import_gedit_nc()
        for case in self.cases_with_preceding():
            with self.subTest(case="%s/%s" % (case.script, case.name)):
                self.assertEqual(gedit_nc.preceding_lines(case.context()), case.preceding_lines())

    def test_the_final_line_ending_does_not_become_an_extra_line(self) -> None:
        for case in self.cases_with_preceding():
            with self.subTest(case="%s/%s" % (case.script, case.name)):
                text = helpers.read_text(case.preceding_file)
                self.assertTrue(text.endswith("\n"), "the text above a selection ends a line")
                self.assertNotEqual(case.preceding_lines()[-1], "")


if __name__ == "__main__":  # pragma: no cover
    unittest.main()


class TestGeometryCases(unittest.TestCase):
    """Phase 4 (P4a prelude): the geometry golden format, read by ``geometry_cases``."""

    def test_the_example_cases_of_the_prelude_read(self) -> None:
        found = {script: {case.name: case for case in helpers.geometry_cases(script)} for script in ("translate", "rotate", "mirror")}
        self.assertIn("fanuc-mill-shift", found["translate"])
        self.assertIn("fanuc-mill-90", found["rotate"])
        self.assertIn("lathe-z-counter-spindle", found["mirror"])
        self.assertIn("lathe-thread-refused", found["mirror"])
        for script, cases in found.items():
            for case in cases.values():
                with self.subTest(script=script, case=case.name):
                    envelope = case.envelope()
                    self.assertEqual(sorted(envelope), ["findings", "message"])
                    for finding in envelope["findings"]:
                        self.assertEqual(sorted(finding), ["line", "message", "reason", "severity"])
                    if case.refused:
                        # Nothing is written: the text handed back is the input.
                        self.assertEqual(case.expected_text(), case.input_text())
                        self.assertTrue(all(f["severity"] == "error" for f in envelope["findings"] if f["reason"] not in ("machine-position", "word-left", "climb-milling", "helix-hand", "tool-nose")))
                    else:
                        self.assertNotEqual(case.expected_text(), case.input_text())
                    # A selection case may carry the mark in the lines above it (`preceding.nc`):
                    # they are the same synthetic program.
                    above = "\n".join(case.preceding_lines())
                    self.assertIn("WRITTEN FOR GEDIT", case.input_text() + above)

    def test_the_reasons_are_the_vocabulary_of_the_module(self) -> None:
        helpers.import_gedit_nc()
        import _nc_geom

        import importlib

        known = set(_nc_geom.REASONS) | set(_nc_geom.INFO) | set(_nc_geom.WARNINGS)
        for script in ("translate", "rotate", "mirror"):
            # The run-level refusals a script writes itself, outside the module's table: its own
            # `RUN_REASONS` (rotate and mirror: `selection-start`), and the two every geometry
            # script writes before it walks (no code database; a selection whose lines above
            # were not sent).
            module = importlib.import_module(script)
            own = set(getattr(module, "RUN_REASONS", {})) | set(getattr(module, "OWN_INFO", {}))
            vocabulary = known | own | {"no-database", "selection-unprimed"}
            for case in helpers.geometry_cases(script):
                for finding in case.envelope()["findings"]:
                    with self.subTest(script=script, case=case.name, line=finding["line"]):
                        self.assertIn(finding["reason"], vocabulary)

    def test_a_case_with_both_or_neither_fails_loudly(self) -> None:
        import tempfile
        from pathlib import Path

        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            case = root / "translate" / "both"
            case.mkdir(parents=True)
            for name in ("input.nc", "expected.nc", "envelope.json", "refused.json"):
                (case / name).write_text("{}" if name.endswith(".json") else "G0 X0.\n", encoding="utf-8")
            saved = helpers.SCRIPT_FIXTURES_DIR
            helpers.SCRIPT_FIXTURES_DIR = root
            try:
                with self.assertRaises(AssertionError):
                    helpers.geometry_cases("translate")
            finally:
                helpers.SCRIPT_FIXTURES_DIR = saved
