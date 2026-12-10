# Backplot contract fixtures

What the crate's Backplot (`src-tauri/crates/gedit-nc/src/backplot.rs`) writes, for the
TypeScript side (`src/lib/core/backplot`) to read.

- `turning.json`, `milling.json`, `five-axis.json`, `channels.json`: the Backplot JSON of
  four programs, exactly as the crate writes it, plus a final newline. The programs are
  `nc/fanuc-lathe/l01-turning-a.nc` (`fanuc-lathe`), `nc/sinumerik-mill/s06-milling.txt`
  (`sinumerik-mill`), `five-axis.nc` here (`fanuc-gcode`) and
  `channels/nc/fanuc-lathe/c01-twin-single.nc` (the channel view of
  `channels/resolve/c01-twin-single.json`). Together they hold every kind of move, every
  flag and every tool vector source at least once.
- `contract.json`: the name and the number of each kind, flag and vector source constant.

All of these are written by `UPDATE_BACKPLOT=1 cargo test --test backplot_contract` in
`src-tauri/crates/gedit-nc`; without the variable that test fails when a file differs from
what the crate writes now. Do not edit them by hand. `src/lib/core/backplot/contract.test.ts`
reads them: it compares the TypeScript constants with `contract.json` and parses each file
and builds its model.

`five-axis.nc` is synthetic: written for gEdit, not copied from a machine, a CAM system, a
control manual or a customer program, and not meant to run on a machine. It exists because
no other small fixture writes a tool vector (`I J K` under `G43.5`): a 3+2 part with the
rotary axes turned and no tool centre point control, then tool centre point control by
direction with written, partly written and plane vectors. It uses LF endings.
