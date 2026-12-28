# Modal states of the crate

The modal states the crate (`src-tauri/crates/gedit-nc`, `modal.rs`) reaches, for the
TypeScript modal interpreter (`src/lib/core/nc/modal.ts`) to be held to them without a Rust
build in the JavaScript tests (TS/Rust modal parity, exit criterion X15).

- `goldens.json`: for the program of every modal golden (`tests/fixtures/modal/**`), with the
  effective profile `resolved/effective/index.json` names for it, the state after every line
  in the goldens' notation (`render` in `tests/modal_states.rs`, `goldenView` in
  `tests/unit/helpers/modalParity.ts`). Each golden is
  `{ effective, codes, lines, states }`; the first state is whole, and each later one holds
  only the keys whose value differs from the state before it (`"dataEntry": null`: the key is
  gone again). One state per line of the file.
- `owner-public.json`: for every program under `nc/owner-public/` (300,883 lines), with the
  effective profile `owner-public-profiles.json` names for it, one digest per `chunk` (100)
  lines: the first 16 hex digits of the MD5 of the lines' states as canonical JSON (keys
  sorted, no blanks, every character from U+007F on written as `\uXXXX`), joined with `\n`.
  Every line counts; a difference is located to its 100 lines, not to its line.
- `owner-public-profiles.json`: the resolved effective file (and code database) each
  owner-public program runs with: the first file, shallow ones first, whose profile equals
  the one TypeScript makes for the program (profile detection, no machine, as the app does).

Generators, in this order (never edit the files by hand):

1. `UPDATE_MODAL_STATES=1 npx vitest run --project slow tests/unit/modalStates.slow.test.ts`
   writes `owner-public-profiles.json` (detection is TypeScript's work);
2. `UPDATE_MODAL_STATES=1 cargo test --test modal_states` in `src-tauri/crates/gedit-nc`
   writes `goldens.json` and `owner-public.json`.

Without the variable, `cargo test --test modal_states` fails when a file differs from what
the crate writes now, and `tests/unit/modalStates.slow.test.ts` (`npm run test:slow`) fails
when `owner-public-profiles.json` is not current or when TypeScript reaches another state on
any line.
