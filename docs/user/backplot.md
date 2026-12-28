# Backplot: the toolpath of the program

The **Backplot** panel draws the toolpath of the active program as lines, so you can see the shape
a program makes before it goes to the machine, and find the block behind a line you do not
understand.

## In brief

- The panel is on the right of the editor and closed until you open it (**Backplot** on the **Backplot** tab).
- A lathe program is drawn in 2D (Z across, X up), a milling program in 3D. Click a line to go to its block.
- Only what gEdit can place with certainty is drawn. The rest is listed under **Not drawn**, with the line and the reason.
- It draws lines of the programmed path. It is not a simulation: no material removal, no stock, fixtures or tools, no machine model.
- A program of more than 20,000 lines, or one whose calls run that many, is not redrawn as you type: press **Update**.

| On this page | |
|---|---|
| [Opening it](#opening-it), [What you see](#what-you-see) | Where the panel is, 2D or 3D, how each kind of move is drawn |
| [The Backplot tab](#the-backplot-tab), [The buttons](#the-buttons) | Every control, and the mouse |
| [The link with the editor](#the-link-with-the-editor), [The caliper](#the-caliper), [Tool vectors](#tool-vectors) | Click a line to find the block; measure; tool direction |
| [Work offsets](#work-offsets), [What is not drawn](#what-is-not-drawn) | What is left out and why |
| [When the plot updates](#when-the-plot-updates), [What it does not do](#what-it-does-not-do) | Refresh, and the limits |

It reads the program the way [Extents](scripts.md#extents) does: from the top, block by block,
keeping track of the units, the plane, absolute and incremental input and what is in force. It
draws what it can place **with certainty**. What it cannot place is listed, with the line and the
reason, and never guessed.

This is not a simulation. It does not remove material, it does not know your stock, your fixtures
or your tools, and it does not know where the machine is. See [What it does not do](#what-it-does-not-do).

**Your control's manual is the authority, not this editor.**

---

## Opening it

The panel is in a region on the **right** of the editor. It is closed until
you open it:

- **Backplot** on the **Backplot** tab of the ribbon (group *Panel*), or
- `F1`, then *View: Toggle Backplot* (the command is `view.toggleBackplot`).

**Update**, next to it, computes the plot, and opens the panel first when it is hidden.

It has no default key. You can give it one in the [shortcuts](shortcuts.md).

The right region is resized by dragging its edge, like the left one, and gEdit remembers its width
and whether it is open. While the panel is closed it costs nothing.

---

## What you see

### 2D for turning, 3D for milling

The view follows the machine type of the program's profile:

| Profile | View |
|---|---|
| Lathe | **2D**: Z runs across the panel and X up. X is drawn as a **radius**, so the shape is true, and a centre line is drawn at X0. |
| Mill | **3D** |

The **2D/3D** button switches the view, for example for a program of a lathe with a Y axis.

A move needs X and Z to show in 2D, and X, Y and Z in 3D. The panel says how many moves the
view you are in leaves out for that reason. Switching the view may show them.

### How the path is drawn

- **As programmed.** With cutter or nose radius compensation on, the programmed contour is
  drawn, not the path of the tool centre.
- **Roundings and chamfers at a corner** are not drawn: the moves go to the corner, as if the word
  were not there. This is so for Klartext `RND` and `CHF`, Fanuc `,R` and `,C`, Sinumerik `RND=`,
  `RNDM=`, `CHF=` and `CHR=`, Okuma `G75` and `G76` on a lathe, and the letters a lathe writes for
  them. Each such block is listed under *Not drawn*; for `RNDM=` it is the block that switches it on.
- **Subprograms** in the same file are drawn where they are called, each time, as
  [Extents](scripts.md#extents) follows them (Fanuc, Haas, Mazak and Brother `M98 P2000`). A click
  on such a line goes to the block in the subprogram, and a block of a subprogram that is called
  twice marks both places in the plot. In a file with channels, a channel calls the programs of its
  own part of the file.
- **Rapids** are dashed. The **Rapids** button hides them.
- **Arcs and helices** are drawn as true arcs.
- **Drilling cycles** of a milling program are drawn as the moves they make: the approach, the
  feed to depth and the retract. A peck drilling cycle is drawn with every peck. The amount the
  control leaves above the last depth before it feeds again is a machine parameter that gEdit does
  not know, so the plot draws the rapid back to just above the last depth (0.001).
- **Roughing cycles of a lathe** (`G71`, `G72`, `G73` and the like): the blocks of the contour are
  drawn, where they stand in the program. The passes the control makes are not drawn, and the
  panel lists the cycle under *Not drawn*.
- **Thread cuts** written as a move (`G32`, `G33`, `G34`) are drawn as the feed moves they are.
- **Single passes of a lathe** (Fanuc `G90`, `G92`, `G94`; `G77`, `G78`, `G79` in G-code system
  B) are drawn as their four moves: in to the pass, the cut, out, and back to the start. The
  retract is drawn as a feed for a turning or facing pass and as a rapid for a threading pass, as
  the control manual describes them (*verify* for your control). The run-out at the end of a
  threading pass is a machine parameter and is not drawn. A pass whose values gEdit does not know
  is listed. The Okuma passes `G31`, `G32` and `G33` are listed, not drawn: the code file does not
  say which word is their taper.
- **Other lathe cycles** (`G70`, `G76`, drilling cycles on a lathe profile) are listed, not drawn.

### Moves while a rotary axis is turned

A move written while a rotary axis stands turned, without tool centre point control and without a
frame that resolves it, is drawn **as programmed**. The panel says so. The line is not where the
tool tip really goes on a machine that carries the table round.

---

## The Backplot tab

The **Backplot** tab of the ribbon, between **NC** and **Tools**, holds the controls of the panel:

| Group | Buttons |
|---|---|
| *Panel* | **Backplot** shows or hides the panel. **Update** computes the plot again; it works whenever an NC program is active, and opens the panel first when it is hidden. |
| *Show* | **Rapid Moves**, **Points**, **Tool Vectors** |
| *Measure* | **Caliper** |
| *View* | **2D / 3D**, **Fit**, **Top View**, **Front View**, **Side View**, **Isometric View** |

Each of these does what the button of the same name in the panel does ([below](#the-buttons)).
Apart from **Backplot** and **Update**, they work only while the panel is open and has a
plot. **Tool Vectors** is not available for a program without tool vectors (a lathe program), and
the four standard views only in 3D.

A ribbon button that is a switch shows when it is on, with a frame and a filled background:
**Backplot**, **Rapid Moves**, **Points**, **Tool Vectors**, **Caliper** and **2D / 3D** (on
means 3D). The buttons in the panel show the same, so you can use either. All of the commands are
in the palette (`F1`) under *Backplot*. None has a key.

---

## The buttons

| Button | What it does |
|---|---|
| **2D/3D** | Switches between the turning view (Z across, X up) and the 3D view. |
| **Top**, **Front**, **Side**, **Iso** | The standard 3D views. |
| **Fit** | Shows the whole path. |
| **Points** | Draws the programmed points: the end point of every block that writes a coordinate, and each hole position. |
| **Tool Vectors** | Draws the tool direction at the programmed points ([below](#tool-vectors)). |
| **Caliper** | Measures between two points ([below](#the-caliper)). |
| **Rapids** | Shows or hides the rapid moves. |
| **Refresh** | Computes the plot again (**Update** on the Backplot tab) ([below](#when-the-plot-updates)). |
| *Channel* | A list, for a program with several channels. It shows one channel, or all of them drawn over each other with *All channels*. Each channel is walked on its own. |

### The mouse

| You do | In 3D | In 2D |
|---|---|---|
| Wheel | Zooms at the pointer | Zooms at the pointer |
| Left drag | Rotates | Pans |
| Middle or right drag, or Shift and left drag | Pans | Pans |
| Double click | Fits the path | Fits the path |
| Click on a line | Selects a block in the editor ([below](#the-link-with-the-editor)) | The same |

---

## The link with the editor

**From the plot to the editor.** A click on a line of the path puts the cursor on the block whose
coordinates are the **start** of that line: the block where the line begins, not the block that
programs the move. So a click on the line from the point at `N20` to the point at `N30` selects
`N20`.

**From the editor to the plot.** As the cursor moves in the editor, the plot marks that block's
point, the line that leaves it, and the move the block makes. A block without coordinates marks the
last point before it. A block that writes the position the tool already stands at has a point and
no line of its own.

---

## The caliper

Click **Caliper**, then click two points on the plot.

- The points **snap** to a programmed point, a line end or an arc centre. Where none is near, the
  point is the nearest point on the line under the pointer.
- The panel shows the **distance** and the **difference in each axis**. On a lathe the difference
  in X is shown also as a diameter. In the 2D view the angle of the measured line to the Z axis
  is shown as well.
- Everything is in the program's **first unit**. After a `G20` or `G21` switch the values are
  converted, and a note says so.

---

## Tool vectors

**Tool Vectors** draws a short line at each programmed point, pointing along the tool. There are
three sources, and the plot tells them apart.

| Where the vector comes from | Drawn | Notes |
|---|---|---|
| The tool axis of the working plane (`G17`: +Z, `G18`: +Y, `G19`: +X; Klartext: the axis of `TOOL CALL`) | Normal | For a 3-axis program. |
| A vector written in the block: Sinumerik `A3= B3= C3=`, Klartext `TX TY TZ`, `I J K` under tool centre point control with vectors | Normal | Taken as pointing from the tool tip to the spindle. *verify* |
| Rotary angles written in the block | **Dashed, in another colour** | An **assumption**, marked *verify* in the panel. |

**The vector from angles.** For a block that positions with rotary angles, gEdit computes the vector
as `v = Rz(-C) · Ry(-B) · Rx(-A) · t`, with `t` the tool axis of the plane. That is right for a
table-table machine with A about X, B about Y and C about Z, each positive by the right-hand rule. It
is not right for a machine that tilts the head, for an axis that is mirrored, or for rotary axes
that are not A, B and C. gEdit has no machine kinematics and does not know which machine you have,
so treat these vectors as a sketch of the tool direction, not as the tool direction. *verify*

There are **no tool vectors on a lathe profile**.

---

## Work offsets

gEdit does not know the values of your work offsets. So every offset is drawn in programmed
coordinates, **over each other**. A note says so when the program uses more than one.

---

## What is not drawn

Everything gEdit cannot place is listed in the panel under **Not drawn**, by reason, with the line.
A click on a row goes to that line. Nothing is guessed. While a comparison of the program is open, a click
in the plot or on a row goes to the line in the comparison.

| Reason | What it means |
|---|---|
| An axis that moves alone (POS) | A Sinumerik positioning axis (`POS[Z]=40`, `POSA`, `POSP`). gEdit does not follow it, so the moves behind it are not drawn until the program writes that axis again. |
| A variable or an expression | The value is not a number in the program text (`#101`, `R5`, `X[#1+2]`). |
| A subprogram call that is not followed | The program is not in the file, stands in it twice, calls a program itself, can jump over its first `M99` (`IF[#1EQ0]GOTO9`), or ends with `M30` or `M2`; or the call has a repeat count (`M98 P2000 L3`), goes to a block number, or hands values to a macro (`G65`). Klartext `CALL LBL`, Sinumerik and Okuma calls are not followed either. The positions after such a call are not known until the program states them again. After 300,000 lines run in calls, further calls are listed too. |
| A frame, or a tilted or rotated plane | Moves inside `G68`, `PLANE SPATIAL`, `ROT` and the like are not drawn. |
| Machine coordinates | `G53`, `G28`, Klartext `M91` and `M92`. The position after the move is not known either. |
| The passes of a roughing cycle | The control computes them. The contour blocks are drawn. |
| An arc gEdit cannot compute | The centre, the radius or the plane is not known. |
| A straight move with a repeat count | Haas `G91 G1 X10. L3`: whether the control repeats the move is not known, so neither is its end. |
| A move whose start is not known | For example the first moves of a program, before every axis has been written. |
| A move with one axis not known | An axis is known at only one end of the move, for example the first Z move after `G28`, or `G43 Z25.` at the start of a program. |
| A move whose kind is not known | The program does not say whether it is a rapid or a feed move. |
| Data without its end code | A Fanuc `G10 L52` (or another data block) has no `G11`. Everything below it, up to the next `G11` or the next program, reads as data and is not drawn. Check whether the `G11` is missing. |
| A rounding or a chamfer at a corner | The size stands in the program, but the plot shows a sharp corner. On a Fanuc lathe a `C` in a `G1` along one axis counts as a chamfer until the program moves a C axis, and never under `G12.1`, where it is an axis. A `,R` or `,C` in a block without a feed move is not listed: the control ignores it there. |
| A cycle gEdit cannot write out | Not a drilling cycle of a milling program, or one that Expand Drilling Cycles refuses too. |

---

## When the plot updates

The plot follows the editor shortly after you stop typing, for a program of up to **20,000
lines** (the lines of a subprogram count each time it is called). A longer program is not recomputed as you type: the panel shows that it is **out of date**,
and **Refresh** computes it again. The old plot stays until then.

For a program of 300,000 lines a run takes about 10 to 20 seconds. The slow part is reading the path,
the same reader that Extents uses. Only one run goes at a time.

---

## What it does not do

- Removing material, a stock, fixtures.
- Drawing the tools to size, or automatic tool shapes.
- The moves to and from the tool change, and anything in the machine coordinate system. gEdit does not
  know where the machine is.
- Following a repeat count, a jump or a loop, or a subprogram that calls another one.
- Animation.
