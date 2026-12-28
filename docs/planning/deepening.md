# Deepening plan

This file records the decisions from the architecture review of 10 December 2026.
The review found six candidates. Each candidate makes a shallow module deep.
Work on all candidates starts after v1.2.0 is published.

Status (2026-12-11): all six candidates and the changelog process are done. The Python oracle is retired (AD-60 in `architecture.md`); its last commit is `d769a11`.

Measurement for decision 3 of candidate 2, with `cargo llvm-cov` on the crate's sources: the crate's tests without the recorded fixtures and the ported checks reach 82.80 % of the lines (7,174 lines not reached). With them, they reach 93.94 % (2,530 lines not reached).

Left open:

- The macOS runtime harness has not run since the change (candidate 1, decision 7). Its scenario scripts that import `gedit_nc` now get a small library that asks the crate's binary (`tests/runtime/python/gedit_nc.py`). Run the Harness workflow on GitHub once.
- The changed CI jobs (the `python` job runs the demo-script tests only, the `rust` job has no comparison step) have not run on GitHub yet.
- The 300,000-line timings of the built-in commands (candidate 1, decision 7, and [the roadmap, 5e](roadmap.md#5e-speed)) are not measured.

Build order: 6, 1, 4, 3, then 2 together with 5. Candidates 1 and 3 need the comparison with the oracle. Candidate 2 removes the oracle.

## Rules for all candidates

- Discuss all six candidates first. Build after that.
- Do the work on `dev`.
- Write Conventional Commit messages in Simplified Technical English.

## Candidate 1: one run frame and one path walker

### The problem

The crate `gedit-nc` has a module for the start of a command run: `run::prepare`.
Five of the eleven built-in commands use it.
The other six commands copy its start by hand: Tool list, Scale feed, Scale speed, Address arithmetic, Program checks and Extents.
The channel grouping exists three times.
The Backplot copies the walker of Extents (`may_call`, `track_rotary`, `hole_event`, `tool_word`).

### Decisions

1. **Time.** The work starts after v1.2.0 is published. It ships in the next version.
2. **Output.** The output of each command stays byte-identical. Each command gives its machine sentence and its findings cap to the frame. A later change can make the wording the same.
3. **Python oracle.** Only the Rust code changes. The oracle stays as it is and proves the output.
4. **One frame.** One run frame does the start and the end of a run. `block.rs` keeps only the helpers for words in a block.
5. **Backplot.** The Backplot enters through the run frame (context, scope, channel groups). It does not write an envelope.
6. **Two steps.** Each step is one commit.
   - Step 1: the six commands use the run frame and one channel grouping.
   - Step 2: Extents and the Backplot use one path walker.
7. **Proof before each commit.**
   - The 420 golden folders pass.
   - The Backplot goldens pass.
   - The random comparison with the oracle passes with 20 runs for each command.
   - The 300,000-line scenarios are not slower than before.
   - The macOS harness runs one time at the end, on GitHub.
8. **Tests.** The run frame gets its own tests: empty profile, bad parameters, unprimed selection, channel cut, findings cap. All goldens stay. Candidate 2 removes the copies.
9. **Out of scope.** The copies of `sets_of` and `truthy` stay. Candidate 3 removes them.
10. **Names.** The two modules are the **run frame** and the **path walker**. Add both names to `GLOSSARY.md`.
11. **Record.** Add one decision to `architecture.md` when step 1 lands: each built-in command and the Backplot enter and leave through the run frame.
12. **Design.** The interface of the run frame grows from `run::prepare`. No design comparison is necessary.

## Candidate 2: the command interface of the crate is the test surface

### The problem

About 1,057 behaviour tests run against the Python oracle in `tests/python/oracle`. Users do not get the oracle.
The Rust commands have 11 inline tests. The 420 golden folders and a random comparison with the oracle hold them.
The per-line check of the TypeScript modal reader compares with Python, not with the crate.

### Decisions

1. **Goal.** Remove the oracle completely. Do this last, after candidates 1 and 3.
2. **Python tests.** A script records the input and the oracle output of each test as a fixture folder. The crate replays the folder at the command interface. The script drops a test that only repeats a golden, and it reports the count.
3. **Tests of inner parts.** Record them through the dump commands of the crate (`lex-dump`, `modal-dump`, `path-dump`). Add one geometry dump for the remaining tests. Before the deletion, measure which lines of the crate the new fixtures reach. Compare the result with the state before.
4. **Random comparison.** Before the deletion, run the generator one time and freeze the result: 50 programs for each command, with the oracle output, as fixtures. The generator stays as a tool.
5. **TypeScript and Rust.** The crate writes its per-line modal states into fixture files. A Rust test proves that the files are current. The TypeScript test reads only the files.
6. **Remaining Python.** Keep the demo scripts and their tests on Python 3.9 and on Windows. All other Python goes away with the oracle, or moves to Rust.

## Candidate 3: a typed code entry in the crate

### The problem

The crate gives each command the code database as raw JSON. Each command reads the data marks at the place of use.
The mark `call` is read in 14 files, `sets` in 14 files and `wordsAreData` in 11 files.
`truthy` exists 8 times. The 8 copies are identical. `sets_of` exists 7 times in 3 spellings.

### Decisions

1. **Content.** The code entry contains only the marks that the commands read: sets, call, words are data, not a feed, program number, expansion, arc direction, compensation side.
2. **Reader.** The run frame reads the JSON into code entries one time for each run. Commands and the Backplot get code entries. They do not read the raw code JSON.
3. **`sets_of`.** Compare the 3 spellings first. If the behaviour is different, keep each behaviour as a named variant. The output does not change. Record a possible bug as a separate fix.
4. **Steps.** Each step is one commit, with the proof of candidate 1.
   - Step 1: the code entry with `sets` and `call`.
   - Step 2: the remaining marks.
   - Step 3: the shared question "may this block call".
5. **Coding standard.** After the last step, change the rule in `CODING_STANDARDS.md`: read and test a new data mark in the code entry. A command must not read code JSON directly. A test searches the command files and enforces this.
6. **Name.** The name is **code entry** in Rust and in TypeScript. The member names are the names in the data files. Add the name to `GLOSSARY.md`.

## Candidate 4: one assembly of the context of a document

### The problem

TypeScript builds the context for the crate two times: in `app/scripts.ts` for script runs and in `app/backplot.ts` for the Backplot. The helpers `machineBlocksOf` and `channelSetOf` are copied.
In the app, the Tauri shell sorts the keys of the context before the crate reads it. The tests give the crate the keys in fixture order.

### The probe of 10 December 2026

A replay of the 413 command golden folders and the 20 Backplot tests with sorted keys gave the same output as the unsorted run.
In some places the crate lets the order of a data object decide a result. Examples: the arc direction words (the first entry wins) and two keys that are different only in case (the last entry wins). No shipped data hits these places. No golden tests them.

### Decisions

1. **One module.** One TypeScript module builds the context for script runs and for the Backplot. The two helpers move into it. The context assertions of the two test files move to the tests of this module.
2. **Time.** Do this directly after candidate 1 and before candidate 3.
3. **Key order.** The shell gives the context text to the crate without a change. This applies to built-in commands and to the Backplot. The crate then reads the data in file order, the same as TypeScript. A Python script of the user gets its context as before.
4. **Guard.** Add small tests to the crate for the places where the order decides: the arc direction words, and two keys that are different only in case. The tests state which entry wins.

## Candidate 5: built-in commands without the script costume

### The problem

A built-in command goes through parts of the machinery for user scripts. Its form is a script header in a text file. A check asks if the header changed, but it cannot change. The list of commands exists two times (`NAMES` in the crate, `HEADERS` in the shell), and a test holds the two lists equal.

### What stays

Built-in commands and user scripts give back the same result envelope. One path applies it to the document. The ids (`bundled:<name>.py`) stay, because favourites and keys use them.

### Decisions

1. **Scope.** Do the small version: one list of commands, and no header-changed check for built-in commands.
2. **Form.** The header text files move into the crate, adjacent to each command. The header reader that exists reads them. It stays the one grammar for forms.
3. **Time.** Do this last, together with candidate 2.

## Candidate 6: the Backplot data contract in one place

### The problem

The crate computes the Backplot and writes it as JSON. TypeScript reads the JSON and draws it.
The two sides define the same numbers for the kinds of move and for the flags. Only comments hold them equal.
The TypeScript tests use data made by hand. No test reads the real output of the crate.
`FLAG_CONTOUR` is in `components/panels/backplotView.ts`, not in the contract file.

### Decisions

1. **Fixtures.** The crate writes its Backplot JSON for four fixture programs into fixture files: turning, milling, 5-axis and multi-channel. The TypeScript parse and model tests read the files. A test proves that each kind of move and each flag occurs one time or more.
2. **Current files.** A Rust test compares the files with new output. It fails if they are different. A generator command writes the files. Do not edit the files by hand.
3. **Numbers.** The constants stay in Rust and in TypeScript. The crate writes a small contract file with the name and the number of each kind and flag. A test on each side compares its constants with this file.
4. **Flag.** `FLAG_CONTOUR` moves to `core/backplot/types.ts`.
5. **Time.** Do this first, before candidate 1. The fixtures then guard step 2 of candidate 1 from the TypeScript side.

## After the candidates: the changelog process

### Decisions

1. **Format.** Use the groups of "Keep a Changelog": Added, Changed, Fixed, Removed. The newest version is at the top. Write the entries for users. Add an `## Unreleased` section at the top of `CHANGELOG.md`. Keep the heading style `## v1.2.0 (date)`, because the release workflow reads it.
2. **Entries.** Write the entries by hand. A change that a user can see adds one line to `Unreleased` in the same commit. A check in CI fails if a `feat` commit or a `fix` commit does not change `CHANGELOG.md`. A refactor gets no entry.
3. **Release.** At a release, rename `Unreleased` to the version and the date. Add a new empty `Unreleased` section. Add this step to `docs/releases/checklist.md`.
