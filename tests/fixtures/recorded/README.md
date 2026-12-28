# Recorded runs of the built-in commands

The runs that the crate (`src-tauri/crates/gedit-nc`) is held to, byte for byte. Most of them
are what the Python oracle answered in its own behaviour tests. The oracle was the Python
version of the built-in commands. It is retired (AD-60 in `docs/planning/architecture.md`;
decisions 2 to 4 of candidate 2 in `docs/planning/deepening.md`). Its recorder wrote
`commands/`, `inner/` and the first `random/` before the deletion. The last commit that has
the oracle and the recorder is `d769a11`.

| Folder | Read by | Contents |
|---|---|---|
| `commands/<command>.json` | `tests/recorded.rs` | Every run of one of the eleven commands in the oracle's test suite: the test's own context and input, with the exit code, stdout and stderr. A run equal to a golden folder of `scripts/` or to an earlier run was left out. |
| `random/<command>.json` | `tests/recorded.rs` | 50 runs per command made by the generator `tests/gen/random_cases.py` with a fixed seed (the file's `seed`), each over 40 fixture lines and at least 50 changed ones. |
| `inner/<area>.json` | `tests/recorded_inner.rs` | The calls the oracle's tests made themselves to inner parts, as documents of the crate's dump commands, with the dump: `lex` (`lex-dump`), `misc` (`misc-dump`: numbers, codes, channels, the machine), `geom-calls` (`geom-calls`: geometry and cycle functions), `modal` (`modal-dump`), and the walks of a path tracker as `path`, `cycles` and `geom` (`path-dump`, `cycles-dump`, `geom-dump`). |
| `shared/<kind>-<hash>.json` | both | A large value (a context's code database or machine, a request's argument, the first line of a modal dump) that no fixture file holds, stored once. |

Never edit these files by hand.

## When the output of a command changes

A case that the crate answers differently is a change of behaviour. If the change is not
wanted, fix the crate. If it is wanted, update the fixture in the same commit, and read the
diff before the commit:

- `commands/` and `inner/`: `UPDATE_RECORDED=1 cargo test --test recorded` and
  `UPDATE_RECORDED=1 cargo test --test recorded_inner` (in `src-tauri/crates/gedit-nc`) write
  the crate's answer into every case that differs. Every other line of the file stays as it
  is.
- `random/`: `python tests/gen/random_cases.py` (from the repository root) writes the runs
  again with the crate's answers and the same seeds. `--only <name>` writes the commands
  whose name has `<name>` in it. With the crate unchanged, it writes the same bytes.

Add `--profile replay` to these `cargo test` commands (`UPDATE_RECORDED=1 cargo test --profile
replay --test recorded`): the replay is several times faster optimised, and the answers are
the same bytes.

To make new random cases, change the seed of a file (its `"seed"`) or the generator, and run
the generator.

## Random programs for the position commands

The recorded runs hold the answers of today; they do not say whether an answer is right. For
Translate, Mirror, Rotate and Address Arithmetic,
`src-tauri/crates/gedit-nc/tests/position_compare.rs` does: it writes short random programs in
every dialect, runs a command on them, and compares the path before and after with a small
simulator of its own. It reads and writes no file of this folder. Use it when you change one of
these commands: run it on the old and on the new code with the same settings, and compare the
two answers.

```bash
cd src-tauri/crates/gedit-nc
COMPARE_OUT=/tmp/branch.tsv cargo test --locked --profile replay --test position_compare \
    -- --ignored --nocapture
python3 ../../../tests/gen/compare_positions.py /tmp/branch.tsv
python3 ../../../tests/gen/compare_positions.py /tmp/base.tsv /tmp/branch.tsv
```

About 60,000 runs take a minute. For the old code, copy the test file into a worktree of it. The
top of the file lists the settings: the shapes to write (`COMPARE_FAMILIES=skip,inc`), the
dialects, the commands, the first seed, and `COMPARE_SHOW` to print one run, also of a program of
your own.

## When a shipped code database changes

A recorded context names its code database as a member of a resolved fixture
(`resolved/codes/<dialect>.json`), and a test that changed entries holds the change by place
(below, "Values that stand for other values"). So a new, moved or changed entry of a shipped
code database changes the recorded cases in two ways:

1. **The places are wrong.** A case then changes another entry than its test did, or reads
   past the end of the list. After the resolved fixtures are written again and before they
   are committed, run `python tests/gen/rebase_recorded.py` once (from the repository root).
   It writes the places of `commands/`, `inner/` and `shared/` again, so that a case is the
   shipped database of today with the change its test made. It checks its result a second
   way and refuses a form it does not know. The file's own text says what it does to an
   entry.
2. **Some answers are different**, because a command reads the new data: a code is no
   longer unknown, a cycle is refused for another reason, the first line of a dump lists the
   new entries. `UPDATE_RECORDED=1 cargo test --test recorded` and `--test recorded_inner`
   write those answers. This also holds for `random/`: do **not** run the generator for a
   change of the code data only. It draws its programs from the fixtures, so it writes other
   runs, not the same runs with new answers.

Read the diff of step 2 before the commit, and say in the commit what changed. Where only an
MD5 is kept, run the case under both databases to see the difference.

## The format

Each file is `{"$format": 1, …, "cases": [ … ]}`, with one case per line after the first
line. A case line is compact JSON: no blanks, the keys in their order, non-ASCII characters
as they are. A test holds that every case line is in that form
(`every_case_line_is_written_the_way_an_update_writes_it`), so a rewrite changes only the
cases that differ.

A case of `commands/` or `random/` has `id`, `test` (the test or the generator that made the
run), `context`, `input` (the text on stdin), `code` and, when it is not empty, `stderr`. The
answer is one of:

- `payload`: the stdout as a JSON object, when `json.dumps` of the object plus a line end is
  the stdout exactly. A `text` member may be stored as an edit of the input (see below);
- `stdout`: the stdout as text;
- `stdoutMd5` and `stdoutBytes`: an answer longer than 4,000 characters, kept as its MD5 and
  its length in bytes, with the `message` of the payload where there is one. The replay is
  still byte for byte, but a failure cannot show the difference: run `gedit-nc run <command>`
  on the case to see the answer.

A case of `inner/` holds a test's requests and answers (`calls`: `[request, answer]` pairs,
for `misc-dump` and `geom-calls`) or a document for a dump command with the lines of the dump
(`head`, the first line where the dump has one, and `dump`, or `dumpMd5` and `dumpLines` for a
long dump). To keep the folder small, the recorder kept at most 500 distinct requests of one
test to `misc-dump` or `geom-calls` (an even sample of them in sorted order), and the first
300 lines of one test to the lexer.

### Values that stand for other values

A recorded context carries the resolved profile, its code database and its machine, which are
large and repeat in almost every case. So a value can stand for another one. The crate reads
these forms in `tests/store/mod.rs`; the generator writes them.

- `{"$fixture": "resolved/codes/fanuc.json", "$member": "codes"}`: the member `codes` of a
  fixture file under `tests/fixtures`. `"$member": null` is the whole file.
- `{"$shared": "<name>"}`: the value in `shared/<name>.json`, for a large value that is in no
  fixture file and that more than one case uses.
- `{"$base": <value>, "$edit": <edit>}`: a value made from another one.
  - `{"keys": [...]}` for an object. Each entry is `"key"` (the base's value, unchanged),
    `["key", <value>]` (a new value) or `["key", {"$edit": <edit>}]` (the base's value with
    an edit), in the order of the result.
  - `{"patch": [["key", <value>], ["key", {"$edit": <edit>}], ...]}` for an object whose keys
    stay the same, in the same order: only the keys that change.
  - `{"items": [...]}` for an array. Each entry is `["=", a, b]` (the base's items `a` to
    `b - 1`), `["+", v, ...]` (new items) or `["~", i, <edit>]` (the base's item `i` with an
    edit).
- `{"$input": "lines"}`: the input of the case, split at `\n`.
- `{"$join": <value>}`: an array of strings joined with `\n`.
- `{"$file": "<path under tests/fixtures>"}`: the text of a fixture file: UTF-8, with `\r\n`
  and `\r` read as `\n`.
- `{"$lines": ["<path under tests/fixtures>", <from>, <to>]}`: the lines `from` to `to - 1`
  (from 0) of that text, joined with `\n`.
- `{"$chain": [<first>, <edit>, ...]}`: an array whose first item is `<first>`, and every
  other item is the item before it with `<edit>` applied (the lines of a dump, which differ
  little from one to the next).

The keys of these forms (`$fixture`, `$member`, `$shared`, `$base`, `$edit`, `$input`,
`$join`, `$file`, `$lines`, `$chain`) are reserved: plain data must not use them. Everything
else is plain JSON. An object keeps the order of its keys, because the crate reads a context
in file order.

## Provenance

The programs and contexts in these files come from the fixtures of this folder tree and from
the tests' own inline text, all written for gEdit (see Provenance in `../README.md`), and
from the owner's published programs under `nc/owner-public/` where a test runs them.
