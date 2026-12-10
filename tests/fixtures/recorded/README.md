# Recorded answers of the Python oracle

What the Python oracle (`tests/python/oracle`) answered in its own behaviour tests, kept as
fixtures that the crate (`src-tauri/crates/gedit-nc`) replays with no Python at all: decision 2
to 4 of candidate 2 in `docs/planning/deepening.md`. When the oracle goes, these stay, and
the crate is held to them.

Written by `python -m tests.python.record_oracle` (from the repository root; the unittest
suite runs with hooks, about 25 minutes; `--part commands|inner|random` writes one part).
A second run writes the same bytes. Never edit these files by hand: the recorder and its
docstring are the authority on how a case is made.

| Folder | Read by | Contents |
|---|---|---|
| `commands/<command>.json` | `tests/recorded.rs` | Every run of one of the eleven commands in the suite (a test's own context and input, through `helpers.run_script` or the script's `main` in the test's process), with the oracle's exit code, stdout and stderr. A run equal to a golden folder of `scripts/` or to an earlier run is left out. |
| `random/<command>.json` | `tests/recorded.rs` | 50 runs per command made by the generator of `tests/python/rust_scripts_compare.py` with fixed seeds (`record_oracle.RANDOM_SEED` + the command's place), each over 40 fixture lines and at least 50 changed ones. |
| `inner/<area>.json` | `tests/recorded_inner.rs` | The calls the tests make themselves to inner parts, as documents of the crate's dump commands, with the oracle's dump: `lex` (`lex-dump`), `misc` (`misc-dump`: numbers, codes, channels, the machine), `geom-calls` (`geom-calls`: geometry and cycle functions), `modal` (`modal-dump`), and the walks of a path tracker as `path`, `cycles` and `geom` (`path-dump`, `cycles-dump`, `geom-dump`). |
| `shared/<kind>-<hash>.json` | both | A large value (a context's code database or machine, a request's argument, the first line of a modal dump) that no fixture file holds, stored once. |

Each file is `{"$format": 1, …, "cases": [ … ]}` with one case per line. A stored value can
stand for another one, so the large, repeated parts of a context are written once: a member
of a file under `tests/fixtures` (`$fixture`, mostly `resolved/`), a shared value
(`$shared`), an edit of either (`$base` + `$edit`), the case's input (`$input`, `$join`) or a
fixture's text (`$file`) or some of its lines (`$lines`); the lines of a dump are a `$chain`
of edits. The forms are described in `tests/python/recorded_store.py` and read by
`tests/store/mod.rs` in the crate.

To keep the folder small, the recorder trades some detail for size; each trade is a constant
of `record_oracle.py`:

- An answer longer than `DIGEST_FROM` characters is kept as its MD5 and length (`stdoutMd5`,
  `dumpMd5`). The replay is still byte for byte, but a failure cannot show the difference: run
  the oracle on the case to see it.
- Of the distinct requests one test makes to `misc-dump` or `geom-calls`, at most
  `REQUESTS_PER_TEST` are kept, an even sample of them in sorted order.
- Of the lines one test gives the lexer, the first `LEX_LINES_PER_TEST` are kept.

`random/` can also be written with the crate's answers instead of the oracle's
(`--part random --answers crate`): the way to make new random cases when the oracle is gone.

A case the crate answers differently from the oracle is a real difference: it goes into the
`EXPECTED_DIFFERENCES` list of the test that reads it, with the reason, and the fixture
stays as the oracle wrote it.

The programs and contexts in these files come from the fixtures of this folder tree and from
the tests' own inline text, all written for gEdit (see Provenance in `../README.md`), and
from the owner's published programs under `nc/owner-public/` where a test runs them.
