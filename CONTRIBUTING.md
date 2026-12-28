# Contributing to gEdit

Thanks for helping. gEdit is a small project run by part-time contributors, so focused pull requests with tests are the easiest to review.

Where to read before you start:

- [docs/user](docs/user/README.md) is what the app does today, from a CNC programmer's point of view.
- [docs/planning/architecture.md](docs/planning/architecture.md) is how gEdit is built and why: an overview, and an index of the architecture decisions (AD-n) and the binding contracts. [docs/planning](docs/planning/README.md) is the index of the plans themselves.
- The plans of record are [phase-1](docs/planning/phase-1-implementation.md), [phase-2](docs/planning/phase-2-implementation.md), [phase-3](docs/planning/phase-3-implementation.md) and [phase-4-implementation.md](docs/planning/phase-4-implementation.md). They hold the decisions, the binding contracts and the record of where the code deviated from them. The code cites them by id (`AD-n`, "plan §7 #n"), so the ids are never renumbered.
- [The roadmap](docs/planning/roadmap.md) lists what is still open (Phase 5, with a number for every item) and says what comes next. A change of any size starts from there, and it is merged into `dev`.

Phases 1 to 4 are built. v1.2.0 is the first public release (the earlier tags, v1.0.0 and the milestones of Phase 4, were never published, by the owner's decision of 2026-10-12 and 2026-10-17); it holds everything up to 2026-12-06, and the owner's test of the release build holds the tag. The pages that are finished and kept only for their history are in [docs/planning/archive](docs/planning/archive/README.md).

Interface text and docs use the terms of the [glossary](GLOSSARY.md) (channel, section, wait, channel view, change, ...), and not the words it lists as avoided.

## Setup

You need:

- **Node.js 22** (the version CI uses) and npm.
- **Rust**, stable toolchain, with `rustfmt` and `clippy`.
- The **Tauri prerequisites** for your platform: <https://tauri.app/start/prerequisites/>. On Debian or Ubuntu that is:
  ```sh
  sudo apt-get install libwebkit2gtk-4.1-dev libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
  ```
- **Python 3.9 or newer**, only for the tests of the demo scripts, for the case generator `tests/gen/random_cases.py` and the tool that moves the recorded cases onto changed code data (`tests/gen/rebase_recorded.py`), and to try your own scripts. You do not need Python to build or run gEdit. CI runs the demo-script tests on Linux with 3.12 and 3.9 and on Windows with 3.12, so do not use syntax in a demo script that 3.9 rejects.

Then:

```sh
npm ci                 # install exactly what package-lock.json pins
npm run tauri dev      # start the app with hot reload
```

## Commands

| Command | What it does |
|---|---|
| `npm run tauri dev` | Runs the app in development mode. |
| `npm run check` | Type check (svelte-check). Must report 0 errors and 0 warnings. |
| `npm test` | Unit tests (vitest, node environment), then the slow tests alone with two workers. `npm run test:unit` and `npm run test:slow` run one group; `npm run test:watch` reruns on change. |
| `npm run build` | Builds the frontend into `build/`. |
| `npm run tauri build` | Builds the installers. `npx tauri build --debug` gives a faster, unoptimized bundle. |
| `npm run licenses` | Regenerates `src/lib/data/licenses.json` (see [Third-party notices](#third-party-notices)). |
| `npm run licenses:check` | Fails if `licenses.json` is out of date. |
| `npm run versions:check` | Fails if the app version differs between `package.json`, `tauri.conf.json`, `Cargo.toml` and the lockfiles. |
| `npm run changelog:check` | Fails if a `feat` or `fix` commit since v1.2.0 does not change `CHANGELOG.md` (see [Commits and the changelog](#commits-and-the-changelog)). Takes a Git range, for example `origin/main..HEAD`. |
| `node scripts/check-docs-links.mjs` | Fails if a relative link or an `#anchor` in a Markdown file leads nowhere. Takes files or folders to check only those. |

Rust checks run inside `src-tauri/`. Build the frontend first, because `tauri::generate_context!` embeds the `build/` folder at compile time:

```sh
npm run build
cd src-tauri
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

The Rust commands are a crate of their own, and CI checks it separately: `cd src-tauri/crates/gedit-nc`, then `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked --profile replay`. The `replay` profile (the crate's `Cargo.toml`) is the debug build with light optimisation: debug assertions and overflow checks stay on, the build takes about three times as long, and the long tests (`recorded`, `recorded_inner`, `modal_states`, `owner_public`) run several times faster. Plain `cargo test <filter>` stays the quick way to run one module or one test file while you work.

Python tests (the demo scripts): `python3 -m unittest discover -s tests/python -t .`. They take about a second.

A unit test that asserts a wall-clock budget goes through `tests/unit/helpers/budget.ts`: the budget is measured on the development machine, and CI multiplies it by a fixed factor (see [phase-2-implementation.md](docs/planning/phase-2-implementation.md) §5.2, rule 13). One that times 100,000 lines or more, or simulates typing, lives in a `.slow.test.ts` file (see [Tests](#tests)).

### Running the tests lightly

The full test suite and the Rust and Python suites load every core for minutes, and the runtime harness drives the real mouse and keyboard, so run only as much as the change needs while you work, and the whole set once at the end:

- Put `taskpolicy -b` in front of every test or build command on macOS (`taskpolicy -b npx vitest run …`), so a long run does not make the machine unusable. On Linux `nice -n 19` does the same.
- Run the test files that belong to your change: `taskpolicy -b npx vitest run src/lib/core/transforms/renumber.test.ts --maxWorkers=2` (a path filter finds the `.slow.test.ts` file of a module as well), `cargo test files::` for one Rust module, `cargo test --test code_entry` in `src-tauri/crates/gedit-nc/` for one test file of the crate. The crate's four long tests (`recorded`, `recorded_inner`, `modal_states`, `owner_public`) always get `--profile replay` (`cargo test --profile replay --test recorded`, also with `UPDATE_RECORDED=1` or `UPDATE_MODAL_STATES=1`): unoptimised, one run of `recorded` keeps four cores busy for 25 minutes or more at background priority, and under the profile for under 5. Python needs only the newest interpreter locally.
- Run `npm test` in full once, when the work is finished (the slow group runs last, alone, so a busy machine rarely fails its budgets). `npm test -- <filter>` does not work, because the filter reaches only the second command: use `npx vitest run <filter>`. Tests that assert a wall-clock budget can still fail on a machine that is busy with something else and pass alone; run the file alone before you suspect your change, and never loosen a budget to make a busy machine pass.
- Leave the runtime harness to CI (the Harness workflow) unless a maintainer asks for a local run.
- A change to the release or harness workflows is tried on a branch, not on `main` (see [Trying a workflow on a branch](#trying-a-workflow-on-a-branch)).

### Before you open a pull request

Run `npm run hooks:install` once in your clone: it turns on the tracked `.githooks/pre-push`, which runs `npm run check` before every push and refuses the push unless it reports 0 errors and 0 warnings (`GEDIT_SKIP_PREPUSH=1 git push` skips it, for an emergency only).

Run what CI runs: `npm run check`, `npm test`, `npm run build`, `npm run licenses:check`, `npm run versions:check`, `node scripts/check-docs-links.mjs` if you touched a Markdown file, `npm run changelog:check`, and the three cargo commands above (and the same three in `src-tauri/crates/gedit-nc/` if you touched the crate). `npm run check` must report **0 errors and 0 warnings**. If you touched `src-tauri/demo-scripts/`, run the Python tests too. If your change touches the window, dialogs, file handling or keyboard handling, also run the runtime harness on a Mac (see below), or push to a branch and start the Harness workflow by hand (Actions tab), or ask a maintainer to run it. The runtime suite runs on GitHub on every push to `main`.

## Commits and the changelog

Write each commit message as a [Conventional Commit](https://www.conventionalcommits.org/), in Simplified Technical English: short sentences, active verbs, one word for one thing. This applies to commits from 2026-12-10. Older history is free prose and stays as it is.

```
type(scope): subject

Body. Say what changed and why. Keep the sentences short.
```

- **Types:** `feat` (a new function), `fix` (a repair), `refactor`, `perf`, `test`, `docs`, `build`, `ci`, `chore`, `style`, `revert`.
- **Scope** is optional: the area of the change, for example `fix(backplot): draw the arc in the right plane`.
- **Subject:** imperative mood, lower case after the colon, no full stop, about 72 characters at most.
- **A breaking change** has a `!` before the colon (`feat(config)!: remove the old profile format`) or a footer line `BREAKING CHANGE: <what breaks and what to do>`.

The changelog rule:

- A `feat` or a `fix` commit adds **one line for the user** under `## Unreleased` in `CHANGELOG.md`, **in the same commit**. Put it under `### Added`, `### Changed`, `### Fixed` or `### Removed` (make the group if it is not there). Write what the user sees, not what the code does.
- A `refactor`, `perf`, `test`, `docs`, `build`, `ci`, `chore`, `style` or `revert` commit gets no line.
- A `fix` that no user can notice, for example the repair of a test, can say so with the line `Changelog: none` in the message.
- `npm run changelog:check` and CI fail for a `feat` or `fix` commit that does neither. At a release, the maintainer renames `Unreleased` to the version (see [Releases](#releases)).

## Continuous integration

`.github/workflows/ci.yml` runs on every pull request and on every push to `dev` and `main`. A run on `dev` checks what two pull requests that are each green can break together; while merges come close together GitHub runs the newest of the waiting commits only, not each one. `gh run list --branch dev --workflow ci.yml --limit 5` shows the last runs. A pull request that changes documentation only (`docs/**` and the `.md` files in the root) leaves out the **rust** and **bundle** jobs; the job **changes** decides (`scripts/ci-docs-only.mjs`), and in any doubt everything runs. A push to `dev` or `main` and a run by hand always run the Rust jobs.

- **checks** (Linux, limit 20 minutes): type check, unit tests, slow tests, frontend build, license notices, versions, the docs link check (`scripts/check-docs-links.mjs`), the changelog check (`scripts/check-changelog.mjs`, which needs the whole history and the tags, so this job checks out with `fetch-depth: 0`), a scan of the built bundle for `eval`, `Function(…)` and the test hook, the list of licenses, a scan of the sources for NUL and control characters, the type check of the harness scripts, and `rustfmt --check` on the harness source.
- **python** (limit 10 minutes): the demo-script tests (`tests.python.test_demo_scripts`) on **Python 3.12 and 3.9 on Linux** (3.9 is the oldest interpreter gEdit supports) and on **Python 3.12 on Windows**, where `python.rs` has its own branch. No `pip install`: a dependency would keep an NC programmer from running the demo scripts. The names of the legs are kept as they are, because a branch protection rule may name them.
- **rust** (Windows and Linux on a pull request, macOS too on a push to `dev` or `main` and on a run by hand, limit 45 minutes, 105 on macOS): `cargo fmt`, `clippy` with warnings as errors and `cargo test` for the app, and the same three for the `gedit-nc` crate, its tests under the `replay` profile (its goldens, the recorded runs and the modal states). The macOS leg then builds the macOS debug bundle, also when a test step failed, and the name of the failed step (`Debug bundle: …` or a `cargo` step) says which it was: a run asks for a macOS runner once, because a runner that is not given within 15 minutes cancels the job.
- **bundle** (limit 60 minutes): an unsigned debug build of the installers, uploaded as workflow artifacts for manual smoke tests. This job builds them for Windows and Linux, on a pull request, a push to `main` and a run by hand; the macOS bundle is built by the **rust** job's macOS leg, so a push to `dev` leaves this job out, and a pull request builds none: the macOS runners are few, so it takes none. A change that breaks only on macOS, the Rust tests or the bundle, shows on `dev` after the merge: look at the run there. For code that only macOS compiles, start a run by hand on the branch before the merge (`gh workflow run ci.yml --ref <branch>`). On Linux it builds the `.deb` and the `.AppImage` only: packing the unoptimised binary as an `.rpm` took about 27 minutes, and the release workflow builds and checks the `.rpm`.

The runtime harness has a workflow of its own, `.github/workflows/harness.yml`: it builds the patched app on a GitHub-hosted macOS 15 runner (which has a live desktop session) and runs the cumulative suite of every file in `tests/runtime/suites/` (m0 to m12, rp, m13, p3a, p3b, b1, p4a to p4h, p5). The suite is 193 scenarios in 27 files, the lines of `tests/runtime/suites/*.txt` without comments. It is not part of `ci.yml` and does not run on pull requests, because it owns a macOS runner's one screen for a long time (the job's limit is 120 minutes; `p4-perf` runs five scripts at 300,000 lines and is never retried). It runs on every push to `main` and on demand (Actions tab, Harness, Run workflow), and uploads the result files and app logs as the `harness-results` artifact. Adding a scenario means adding its line to a suite file and updating the counts in `harness.yml` and here.

### Trying a workflow on a branch

`ci.yml`, `harness.yml` and `release.yml` can be started by hand (`workflow_dispatch`), and a run uses the workflow file of the branch it is started on. From the Actions tab pick the branch in *Run workflow*, or from a terminal: `gh workflow run ci.yml --ref <branch>`, `gh workflow run harness.yml --ref <branch>`, `gh workflow run release.yml --ref <branch>`. The release run is a dry run (below). The harness takes the macOS runner for about an hour, so start it only for a change that needs it. A run of part of it takes the scenarios (or suite names) as a field: `gh workflow run harness.yml --ref <branch> -f scenarios="p4-compare"`, in the Actions tab the *scenarios* box; empty runs everything. The branch has to be pushed to GitHub first.

## Releases

`.github/workflows/release.yml` builds the release installers and puts them on a **draft** GitHub release; the owner publishes it by hand after the checklist in [docs/releases/checklist.md](docs/releases/checklist.md). To cut a release, set the version everywhere (see Versions below), rename `## Unreleased` in `CHANGELOG.md` to `## vX.Y.Z (date)` and add a new empty `## Unreleased` above it (the draft takes its notes from the entry, and GitHub shows every line break of release notes, so write each paragraph and each bullet on one line), merge to `main`, and push the tag `vX.Y.Z`. The workflow then:

- fails unless the tag equals `v` plus the version `npm run versions:check` agrees on, the commit is on `main`, and the CHANGELOG has the entry;
- runs `ci.yml` on the tagged commit (by `workflow_call`, without the debug bundles), in parallel with the bundles (the runtime harness is not part of it);
- builds unsigned release bundles: one universal `.dmg` on macOS, `.msi` and NSIS `.exe` on Windows, `.deb`, `.rpm` and `.AppImage` on Linux;
- creates the draft release, or refreshes the draft already there, with the bundles and a `SHA256SUMS` file. It never publishes, and it fails if the tag already has a published release.

Run it by hand from the Actions tab (Release > Run workflow, on `main` or on a branch) for a dry run: the bundles come out as workflow artifacts and no release is read or changed; it takes about 8 minutes. A dry run is the way to try a change to the bundles or to the workflow itself. The Linux bundle job checks the `.deb` the way a user's system sees it: the program is `/usr/bin/gedit-nc` (set in `src-tauri/tauri.linux.conf.json`, because `gedit` is GNOME's text editor and must not be replaced), the desktop entry starts `gedit-nc`, and the package is not called `gedit` (it is `g-edit`, from the product name). Only the last job can write (`contents: write`), and only for a tag push.

A tag run uses the `release.yml` of the tagged commit, so the workflow's own "is on `main`" check guards against mistakes, not against someone who may push tags. What limits who can cut a release is repository settings, which the owner keeps in place: a **tag ruleset** on `refs/tags/v*` that restricts creation, update and deletion to the owner (bypass list: admin), and **branch protection** on `main`.

## Folder layout

```
src/lib/
  core/        Pure TypeScript: no Svelte, Monaco or Tauri at runtime (type imports are fine).
               Text codecs, key specs, NC tokenizer, profiles, grammar, codes, navigation,
               transforms, forms, settings, scripting, machines (number rules and the
               effective profile of a machine). Unit tested in node.
  app/         Services and wiring: contracts (types.ts), bootstrap, contribution loader,
               registries, file operations, dialogs, status, test hook.
  stores/      svelte/store modules for shared state (documents, layout, settings, ...).
  monaco/      Everything that talks to Monaco: setup, editor service, languages, themes, providers.
  platform/    commands.ts: typed wrappers for every custom Tauri command.
  contrib/     One file per feature. Features plug into the app only from here.
  components/  Svelte components (shell, editor, panels, status, menus, forms, dialogs).
  i18n/        t() and the English message files, one namespace per feature.
  data/        Profiles, code database, blocks, and the generated licenses.json.
  utils/       Small helpers: platform detection, path spelling (plainPath), the code-block lookup.
src-tauri/src/ Rust: a thin lib.rs plus one module per concern (menu, files, config, state, scripts, ...).
src-tauri/crates/gedit-nc/    The built-in commands, in Rust (no Python at run time).
src-tauri/demo-scripts/      Example scripts gEdit offers to place in a user's folder (Add Demo Scripts).
tests/         fixtures/ gen/ unit/ python/ runtime/ real/ (real/ is gitignored except its README)
docs/user/     The user guide. docs/planning/ is the design and roadmap notes.
```

## Conventions

### Svelte and state

- Components use runes (`$props`, `$state`, `$derived`) and callback props.
- Shared state lives in `svelte/store` stores inside plain `.ts` modules, not in `.svelte.ts` classes. Such modules can be imported anywhere and tested in node without the compiler.
- Monaco objects (models, editors, decorations) never go into a store.
- A service with dependencies is a factory, `createX(deps)`, plus a default instance wired to the real modules. Tests pass fakes to the factory.

### Features are contributions

- A feature is one file in `src/lib/contrib/` that default-exports a `Contribution` (commands, ribbon items, ribbon groups, panels, status items, keybinding removals, `activate()`).
- The files are loaded with `import.meta.glob`, sorted by name. Adding a feature therefore never means editing the ribbon, the status bar, `+page.svelte` or a central list.

### Commands and keys

- One command registry feeds the ribbon, the window key handler, Monaco's command palette (F1) and the harness.
- Key specs are written like `Mod+S`, `Ctrl+G`, `Shift+F7` or `Mod+Alt+S`. `Mod` is Cmd on macOS and Ctrl elsewhere; `Ctrl` is always the Control key.
- Registering a key that is already taken logs a console error. The harness fails on unexpected console errors, so conflicts are caught before they ship.
- A command that only wraps an action Monaco already lists in F1 sets `palette: false`, so the palette shows no duplicates.

### Documents and the editor

- There is one editor and one Monaco model per document. Model text is LF-normalized; saving joins the lines with the document's own line ending, so CRLF and CR-only files keep their bytes.
- **One undo step per operation.** Transforms, script results, reloads and inserts all apply their edits as `pushStackElement`, `pushEditOperations`, `pushStackElement`. `setValue` is only used when a model is created.
- Never change encoding, line endings or bytes the user did not ask to change.
- **One file is one string.** A path is put into one spelling before it is compared or stored — `paths::plain` in Rust, `plainPath` in `src/lib/utils/platform.ts` — because `canonicalize` on Windows answers with the `\\?\` form while other paths arrive in the ordinary one, and the two spellings must still be one tab, one recent entry and one backup history. Script and snapshot names are checked against the Windows device names (`CON`, `NUL`, `COM1`…), which name a device whatever the extension. CI runs the Rust tests on Windows, so gate a test to Unix only when the behaviour itself is Unix-only.

### UI strings

- New code has no user-visible string literals in components or services. Look strings up with `t('namespace.key', params)` from `$lib/i18n`.
- Parameters use `{name}` placeholders. Plurals use `key_one` and `key_other`, selected by `params.count`.
- Each feature has its own namespace file, `src/lib/i18n/en/<namespace>.ts`. The files are glob-loaded, so no central list needs editing.
- A test scans the sources for literal `t('…')` keys and fails on keys that do not exist.
- Rust returns English detail text, shown under a translated summary. Script names and profile labels are data and are not translated.

### Dependencies

- The Content Security Policy has no `unsafe-eval`. Do not add a dependency that uses `eval` or `Function(…)`, with or without `new` (this includes schema validators that generate code, and the `Function("return this")` shape of the globalThis polyfill). CI scans the bundle for both.
- `fetch()` of bundled files is blocked by the CSP. Load bundled data with a static import, `?raw`, or a dynamic `import()`.
- New runtime dependencies need a good reason; open an issue first. After any dependency change, run `npm run licenses` and commit the result.

### Upgrade watch

Four pieces of gEdit stand on the inside of a dependency and can break on a version bump. Re-check them by hand on any `tauri`, `tao`, `muda`, `rfd` or Monaco upgrade, even when the tests pass:

- the hand-built macOS menu (`src-tauri/src/menu.rs`, built against tauri 2.11.5);
- the delegate patch in `src-tauri/src/quit.rs` (built against `tao`);
- the labels of the file dialogs, which `rfd` provides;
- the editor's undo grouping (`src/lib/monaco/applyLines.ts`), which imitates Monaco's own undo groups.

The tests already fail on a breaking upgrade; this note is for the quieter changes.

### Content in your own words

Completion texts, code descriptions, templates, help and documentation are written by contributors in their own words. Control manuals are a source of facts only; do not copy their text, tables or illustrations, and do not copy text from other editors' documentation.

### Evidence stays in the plan

What was learned from real programs (counts, the labels of a review's findings, what particular programs write) is recorded in `docs/planning/` and nowhere else. Code, tests, fixtures, data files, the user guide and the changelog say what a rule does and why, in neutral words, and never name where the knowledge came from. `tests/unit/evidenceGate.test.ts` enforces it: it fails when a text file outside `docs/planning/` contains "clean-room", the phrase "real CAM output", the word "survey", "aggregate:", or a finding label (`F` and a number from 1 to 15) next to the milestone's name. Format markers such as `<PROG_BEGIN_C1>` are not evidence and are fine. The header of the test has the exact rules; only the test and this file are allowed to name them.

### Built-in commands and the demo scripts

The built-in commands are Rust (`src-tauri/crates/gedit-nc`, headers in `src-tauri/crates/gedit-nc/src/<name>.header`, next to each command), and a command there is a user-visible feature with a public contract. The crate's command interface is the test surface (AD-60): the crate's tests run every golden under `tests/fixtures/scripts/` and `tests/fixtures/exit2/expected/`, replay the recorded runs of `tests/fixtures/recorded/` byte for byte, and write the modal states the TypeScript interpreter is held to. The recorded runs are what the Python oracle answered before it was retired; the rules of [CODING_STANDARDS.md](CODING_STANDARDS.md) say how a wanted change of output updates them. A Rust test (`src-tauri/src/scripts/builtin.rs`) holds the header files against the crate's list of commands and against the goldens' parameters and the commands' defaults. The demo scripts in `src-tauri/demo-scripts/` (tested by `tests/python/test_demo_scripts.py`, which runs each one the way gEdit does: program on stdin, a JSON context file named by `GEDIT_CONTEXT`) are what gEdit hands to a user to start a script of their own, and they are written for an NC programmer who is not a software developer: plain Python 3.9, standard library only, no import from gEdit, simple loops, and comments that say what each one does and what it does not handle. The folder is pinned to LF in `.gitattributes`, because the files are embedded and handed out as they are. The crate's lexer, number formatting and number rules are held to the same goldens as `src/lib/core/nc/*.ts` and `src/lib/core/machines/numbers.ts` under `tests/fixtures/` (`tokens/`, `numberformat.cases.json`, `machines/numbers.json`), and its modal interpreter to `tests/fixtures/modal/`. When one side changes, the fixture changes with it and **both** sides are re-run.

### Line endings

Text files are LF on every platform. `.gitattributes` has `* text=auto eol=lf`, so the checkout is LF even on Windows with `core.autocrlf` on (CI turns it off for its Windows leg, too), and `.rs`, `.ts`, `.py`, the command headers and the demo scripts are pinned again by name because they are embedded or read as bytes. Do not add CRLF to a source or document, and do not change `.gitattributes` to get a quieter diff. The exceptions are the test fixtures (below), which are byte-exact on purpose.

### Documentation

Three audiences, three places. Keep them apart.

- **`docs/user/`** — the user guide, written for a CNC programmer, not for a developer. No file paths, no module names, no milestone numbers. It describes what the shipped app does, and it is honest about what it does not do: the limits section is as much a part of it as the feature list. A pull request that changes behaviour a user can see updates it in the same change.
- **`docs/planning/`** — design notes and the roadmap: what we intend, why, and what is deferred. The four phase plans also carry the binding contracts (§7 in Phases 1 and 2, §6 in Phases 3 and 4, with §8 of Phase 2 for the dialect and machine data) and the record of where the implementation deviated from them (§7.12 in Phase 1, §7.16 in Phase 2, §7 in Phases 3 and 4). [architecture.md](docs/planning/architecture.md) is the index of them. Every plan and design note starts with a dated status banner: what shipped is in the user guide, and the guide wins where they differ. A plan is a record: fix a wrong status or a broken link, but do not rewrite its body or renumber its ids.
- Links in Markdown are checked (`node scripts/check-docs-links.mjs`): a moved or renamed page or heading has to take its links with it.
- **Module headers** — why this code is shaped this way. They are the first thing to read before changing a module, and the place a decision belongs when it would otherwise be lost.

The generated surfaces are not documentation to maintain by hand: the shortcut dialog is built from the command registry, and the About dialog's notices from `licenses.json`. `docs/user/shortcuts.md` mirrors the dialog for people who want to read it before installing, and adds the editor component's own editing keys, which the dialog lists without a key (the gEdit commands that wrap them deliberately carry none). For every key gEdit assigns, the dialog wins if the two disagree.

### Test fixtures are synthetic

- Every NC program under `tests/fixtures/` is written for gEdit and says so in a comment at the top. Never commit real customer or shop programs, not even anonymized ones. The rules and a description of every file are in [tests/fixtures/README.md](tests/fixtures/README.md). The one exception is reserved: `tests/fixtures/nc/owner-public/`, for the few programs the owner hands over as safe to publish. Each one needs a permission line in that README and goes in only after the owner has gone through what `node tests/gen/check-anonymized.mjs` flags in it (a reading aid, not a filter; Phase 2 plan §9.2).
- Your own programs belong in `tests/real/` (gitignored except its README) or in a folder named by `GEDIT_REAL_FIXTURES`. `npx vitest run realFixtures` checks them on your machine and prints counts only, never a file name or program text; without such a folder they skip. By default it fails only on a crash; `GEDIT_G11=strict` fails on every failure, `GEDIT_G11_REPORT=<file>` writes the report as JSON, and `GEDIT_NC_BIN` names the crate's binary the command checks use (else the crate's release build). See [tests/real/README.md](tests/real/README.md).
- Fixtures are byte-exact: `.gitattributes` marks them `-text`, so git never rewrites their line endings (see [Line endings](#line-endings)). Encoding fixtures are produced by `tests/gen/gen-encoding.mjs`; change the generator, not the files, and run `node tests/gen/gen-encoding.mjs` to rewrite them.
- Large test programs come from `tests/gen/gen-large.mjs` and go into `.perf/`, which is not committed.

### Code style

- TypeScript is strict. Rust must be clean under `cargo fmt` and `clippy -D warnings`.
- Comments are short and explain why, not what. Everything in the repository is in English.
- A change to NC code data, marks or interpreter state follows [CODING_STANDARDS.md](CODING_STANDARDS.md) (list every reader of the same entries, a probe per reader, refuse rather than guess); review agents read it.

## Security rules

These rules are checked in review. Changing one needs a discussion first.

1. The CSP stays as it is, and capabilities are not widened. Do not add fs, shell, opener or similar permissions. (`core:window:allow-set-theme`, so the title bar follows the theme, is the only one Phase 1 added.) Paths reach the fs scope through the dialogs, drag and drop, or a Rust command that grants exactly one file.
2. Never add `src-tauri/permissions/` or an app ACL manifest. Custom commands work without one, and adding it would change how every command is authorized.
3. Every Rust command that takes a path checks `fs_scope().is_allowed(path)`, or it takes an id and resolves it against fixed roots (rejecting `..`, separators and symlink escapes).
4. No `{@html}` with content from files, scripts or profiles. Monaco hovers use `isTrusted: false` and `supportHtml: false`.
5. No dependency that uses `eval` or `Function(…)`, with or without `new`.
6. Scripts never run automatically. The webview sends a script id, never a script path or an interpreter path.

Scripts go through `src-tauri/src/scripts/`, whose module documentation states both what those rules buy (no path traversal, no script file behind a built-in command, no shell, a bounded deadline, capped output, killed on exit) and what they do not: a script is an ordinary program with the user's rights, and gEdit cannot sandbox it. Do not restate that guarantee more strongly than the module does — the user guide's "only run scripts you trust" is the actual security model, and the CSP is the primary barrier. The first script runner (`run_python_script` and `list_python_scripts`, which took a folder) predated rules 3 and 6 and was removed at the end of Phase 1 (plan D14); `m0-main` checks that neither command answers any more.

## Tests

- **Unit tests (vitest):** `*.test.ts` next to the module under `src/`, or under `tests/unit/`. They run in node; never import Monaco or the Tauri API in a unit test. Test services through their `createX(deps)` factory with fakes.
- **Slow tests (vitest):** a test that times work over 100,000 lines or more, or simulates typing, against a wall clock goes into `<name>.slow.test.ts`, next to its `<name>.test.ts`. `npm test` runs these after the unit tests, alone and with two workers, so a busy run neither fails their budgets nor waits for them. CI runs them as a step of their own. Tests of correctness stay in the unit file, however long they take.
- **Rust:** `cargo test` in `src-tauri/` and in `src-tauri/crates/gedit-nc/`. The crate's tests hold the built-in commands: the goldens of `tests/fixtures/scripts/`, the exit-criteria goldens a command makes (`tests/exit2.rs`, against `tests/fixtures/exit2/expected/`, so a change that moves one fails in CI and not a day later in the Harness run), the recorded runs (`tests/recorded.rs`, `tests/recorded_inner.rs`) and the modal states (`tests/modal_states.rs`). The effective profile of each run is recorded by `tests/unit/resolved.test.ts` (`UPDATE_RESOLVED=1 npx vitest run --project unit resolved`).
- **Python:** standard-library `unittest` under `tests/python/`: the tests of the demo scripts.
- **Runtime harness (macOS):** see the next section.

## Runtime harness (macOS)

The harness in `tests/runtime/` builds a test variant of the app and drives it like a user would: native key and mouse events, stubbed file dialogs that grant paths like the real ones, real alerts, and real quit handling. It reads the app state through `data-testid` attributes and the `window.__gedit` test hook. Prerequisites and the full reference are in `tests/runtime/README.md`. A maintainer can run the same suite on a runner with the Harness workflow (see Continuous integration).

```sh
tests/runtime/sync.sh                                # copy the repo to $GEDIT_RH_DIR/app (default $TMPDIR/gedit-rh/app), patch in the harness, build
tests/runtime/run.sh m0-main                         # run one scenario; exits 0 on pass
tests/runtime/suite.sh tests/runtime/suites/m0.txt   # run a suite; prints a PASS/FLAKY/FAIL/BLOCKED table (non-zero exit on FAIL or BLOCKED)
```

- Your working tree is not modified; the harness is patched into the copy.
- The app window is visible and receives native input, so do not use the Mac while a run is in progress. Runs and syncs are serialized with a lock; two harness folders on one Mac share one lock through `GEDIT_RH_LOCK`.
- Each run gets a fresh `HOME` and an explicit `GEDIT_PYTHON`, so your real settings and recent files are never touched and results do not depend on your shell setup. Two exceptions are deliberate: a numbered scenario (`…-2`) reads the `HOME` its predecessors wrote, and the scenarios that test the interpreter lookup itself leave `GEDIT_PYTHON` unset.
- A run fails on any failed check, on a CSP violation the scenario did not ask for, and on a console error that is neither expected nor known noise. It also fails when the app asks for a file dialog nobody queued, when a queued dialog answer is left unused, when the app exits when it should not have (or does not exit when it should), or when an alert is left open. A run that could not get the keyboard (a locked screen, another app in front) is BLOCKED rather than failed, and `suite.sh` runs a failed scenario once more (not `p4-perf`, which declares `retry: false`) and reports a pass on the retry as FLAKY.

Writing scenarios:

- Find elements by `data-testid` (the lists are §7.9 of phase-1-implementation.md, §7.12 of phase-2-implementation.md and §6.8 of phase-3-implementation.md, and `grep data-testid src` is the complete one), never by visible text. If you need a new test id, add it to the table of the latest plan in the same pull request.
- Read state through `h.app` (the test hook) rather than by parsing the DOM where the hook offers it.
- The test hook only exists in builds made with `VITE_GEDIT_TEST=1`. The production bundle must not contain `__gedit`; CI checks this.
- `tests/runtime/harness/harness.rs` is compiled only inside the patched copy, so `cargo fmt` and `clippy` in `src-tauri/` never see it. Run `rustfmt --edition 2021 tests/runtime/harness/harness.rs` after editing it; CI checks the formatting.

## Third-party notices

`src/lib/data/licenses.json` lists every third-party package that ships with gEdit, for the About dialog. It is generated by `npm run licenses`, and CI fails when it is stale. Regenerate and commit it whenever `package-lock.json` or `src-tauri/Cargo.lock` changes.

- npm packages come from the production dependency tree, plus the few dev dependencies whose code ends up in the bundle (listed in `BUNDLED_DEV_PACKAGES` in the script) together with their own runtime dependencies.
- Rust crates are all normal dependencies of the app, for every platform.
- Every package contributes its own `LICENSE`, `COPYING` and `NOTICE` files verbatim. This is what the MIT, BSD and Apache terms ask for: the original copyright line has to travel with the code. A package that ships no license file at all falls back to the standard text for its SPDX id, whose copyright line is a placeholder; where such a package offers a choice (`MIT OR Apache-2.0`), MIT is used.
- If the script stops with "no canonical text", a dependency uses a license id the script does not know yet. Add its standard SPDX text to `CANONICAL_TEXTS` in `scripts/gen-licenses.mjs`, and check that the license is compatible with MIT distribution.
- `cargo metadata` runs offline and unpacks the crate sources the license files are read from. On a fresh machine, run `cargo fetch --locked` in `src-tauri/` once.

## Versions

The app version is set in `package.json`, `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`. Change all three together, let `npm install` and a cargo build refresh the lockfiles, and run `npm run versions:check`. (`npm version X.Y.Z --no-git-tag-version` does `package.json` and its lockfile; `cargo update -p gedit --offline` in `src-tauri/` does `Cargo.lock`.) The release workflow refuses a tag that differs from this version.

## License

gEdit is MIT licensed. By contributing you agree that your contribution is released under the same license.
