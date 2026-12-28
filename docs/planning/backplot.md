# Backplot

The toolpath of the active program drawn as lines, in a panel in a new region to the right of the editor.

> **Status.** Built on `dev` on 2026-12-06, not released. The user guide ([Backplot](../user/backplot.md)) describes what it does; where this note and the guide differ, the guide is right. It was in [Not planned](roadmap.md#not-planned) until the owner moved it to planned work on 2026-12-06 (see [After v1.2.0](archive/roadmap-2026-12.md#after-v120)).

## The owner's specification

- The toolpath of the active program, as lines, in a panel. It is shown with View ▸ Panels ▸ Backplot (`view.toggleBackplot`, also in the command palette, no default key).
- The panel sits in a new region on the right of the editor, resizable and remembered like the left one.
- 2D for turning, 3D for milling: the view follows the machine type of the profile. A lathe is 2D with Z across and X up, X drawn as a radius, with a centre line at X0. A 2D/3D button switches, for example for a Y-axis lathe.
- Pan and zoom in 2D. In 3D rotate, pan and zoom, the views Top, Front, Side and Iso, and Fit.
- The path as programmed: with compensation the programmed contour is drawn. Rapids dashed and hideable. True arcs and helices. Drilling cycles as their moves. The contour blocks of a lathe roughing cycle, not the passes.
- Buttons for the programmed points, tool vectors, a caliper, rapids and refresh, and a channel picker.
- A click in the plot selects a block in the editor. The cursor in the editor marks its point in the plot.
- What is not drawn is listed, by reason, with its line. Nothing is guessed.
- Out of scope, and it stays so: material-removal simulation, stock and fixtures, tools drawn to size and automatic tool shapes, the moves to and from the tool change, and anything in the machine coordinate system (gEdit does not know where it is).

## Decisions

Decided by the owner on 2026-12-06:

- A click on a line selects the block where that line **starts** (the block whose coordinates are the start of the line), not the block that programs the move.
- A new region on the right of the editor for the panel.
- Tool vectors are also computed from rotary angles, and marked *verify*.
- The view follows the profile's machine type, with a switch.

Defaults taken by the builder, open to the owner's review:

- Work offsets are overlaid: gEdit does not know their values, so all are drawn in programmed coordinates, and a note says so.
- Subprogram calls are followed as Extents does (5c-22, 2026-12-28): one level, by number, no repeat count (`PathWalker::call`). The lines of the called program are drawn where the caller stands, so `line` and `fromLine` do not rise through `seg` and `pt`. The program is not drawn a second time where it stands in the file, although Extents walks it there too: the modes at that place are not those of a call. A row of a called program comes once, with the line of the first call that gives it. Each channel knows the programs of its own lines. At most 300,000 lines are run in calls (`MOST_FOLLOWED`).
- Canvas 2D, no library.
- The whole document is always drawn.
- One channel at a time.

## Where the geometry comes from

- The crate's path tracker (`PathTracker`, the one [Extents](../user/scripts.md#extents) and the transforms use), walked over the whole document in module `backplot.rs` of `gedit-nc`. A drilling cycle of a milling program is drawn as the moves `cycles::holes_of` gives for it.
- The Tauri command is `backplot_compute`. It returns one JSON text.
- There is **no Python oracle**: nothing Python ever drew a backplot, so there is no result to compare with. The crate is the only implementation.
- It is tested in the crate (`tests/backplot.rs`) with programs and expected segments, notes and not-drawn lists; in TypeScript, the camera, picking, the link with the editor, the caliper and the drawing are unit tests of `src/lib/core/backplot`.
- Reasons for not drawing are the reasons the tracker gives for a position it does not know (`expression`, `frame`, `called-program`, `multi-pass`, `cycle`, `arc`, `repeat` and others), plus `machine-position`, `motion-unknown`, `start-unknown`, `axis-unknown`, `corner` (a rounding or a chamfer, module `corner.rs`: the moves are drawn to the corner) and `vector`.
- The tool vector from angles is `v = Rz(-C) · Ry(-B) · Rx(-A) · t` (`tool_vector_from_angles`). It assumes a table-table machine with A about X, B about Y and C about Z. It is marked *verify* and drawn differently.

## The data contract, in brief

JSON text, parsed and checked once in the panel (`src/lib/core/backplot/types.ts`). Coordinates are geometric (a lathe X is a radius) and in the one unit the tracker reports in; a component is `null` when it is not known.

- `units`, `machineType`, `lines`, `channels`, `tools`.
- `seg`: parallel arrays: `line`, `fromLine`, `kind` (rapid, feed, clockwise arc, counter-clockwise arc), `flags` (cycle move, rotary axis turned, contour block), `tool`, `channel`, and `from` and `to` (three numbers each).
- `arcs`: the segment, the plane, the centre, whether it is a full circle and the extra turns of a helix.
- `pt`: the programmed points: `line`, `at`, `vec` and `vecSource` (none, plane, written, from angles).
- `notDrawn`: `line`, `reason`, `detail`.
- `notes`: `offsets-overlaid`, `vector-from-angles`, `units-switched`, `tool-axis-unknown`.

Proposed on 2026-12-28: feed, speed and time for each move, and the views that read them ([Views of the program](program-views.md)).

## Ribbon tab

2026-12-06: the Backplot got its own ribbon tab, between NC and Tools, at the owner's request. Group Panel: Backplot (it moved from the View tab) and Update; group Show: Rapid Moves, Points, Tool Vectors; group Measure: Caliper; group View: 2D / 3D, Fit and the four standard views. The commands live in `src/lib/contrib/backplot.ts` (category Backplot, no keys); future additions go to this tab. See [The Backplot tab](../user/backplot.md#the-backplot-tab).

## Updating and speed

The panel listens only while it is shown. An edit waits for a short pause and then recomputes, for a document up to 20,000 lines whose last plot has no more points than that (`AUTO_LINE_LIMIT` in `src/lib/app/backplot.ts`; a called program counts each time); a longer one is marked out of date and **Refresh** computes it. One run at a time. Measured: about 30 to 65 microseconds a line, so 10 to 20 seconds for 300,000 lines. The path tracker is the slow part.

## Open points

- Subprogram calls that Extents does not follow either: a repeat count, a second level, Klartext, Sinumerik and Okuma calls, and a program outside the channel that calls it.
- A machine setting for 5-axis kinematics, so that the assumption behind the tool vectors from angles can go.
- The speed of the path tracker on very large programs.
- A WebGL line layer, if rotating very large programs is not smooth on Canvas 2D.
- A file that is not an NC program (JSON), opened while the panel is shown, makes the panel throw: `BackplotPanel.svelte` tests `canvas` and `host` for `undefined`, and `bind:this` leaves `null` once they are gone (`observer.observe` and `getContext`, seen in Harness runs 52242319855 and 52248929758). Back on the NC program there is no drawing. The fix needs its section in `tests/runtime/scenarios/p5-backplot-states.js` (commit `cf96bb70` has it, section C).
- Single passes of a lathe (`G90`, `G92`, `G94` and the system B codes) are drawn as four moves in the order of the Fanuc manual: rapid, feed, feed, rapid, and for a threading pass rapid, feed, rapid, rapid. Neither the code files nor Statistics and Time state these moves, so this is a fact to *verify* (the owner). The Okuma passes `G31` to `G33` stay listed until the code file says which word is the taper.
- Other lathe cycles (`G70`, `G76`, drilling on a lathe profile) are listed, not drawn.
