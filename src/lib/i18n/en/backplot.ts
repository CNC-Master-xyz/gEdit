// The Backplot panel of the right region (contrib/backplot.ts): the toolpath of the active
// program as lines, in 2D (turning) or 3D (milling).
// One namespace per feature (plan AD-14); the namespace name is this file's name.
//
// The Backplot ribbon tab (`group.*`, `command.*`) and the panel's own toolbar (`toolbar.*`) offer
// the same controls; the toolbar's texts are the tooltips of the buttons next to the picture.
//
// The reasons and notes come from Rust as ids (`notDrawn[].reason`, `notes[]`); each id has a
// text here (`reason.*`, `note.*`), and an id without one is shown as it is. The detail of a
// "not drawn" row comes from Rust as text and is shown as it is.

import type { Messages } from '../types';

export default {
  /** The panel's tab in the right region. */
  title: 'Backplot',
  /** `view.toggleBackplot`: the Backplot tab's first button and the palette entry. */
  toggle: 'Backplot',
  /** The palette category of the Backplot tab's commands. */
  category: 'Backplot',

  /** The Backplot ribbon tab's group captions. */
  group: {
    panel: 'Panel',
    show: 'Show',
    measure: 'Measure',
    view: 'View',
  },

  /** The Backplot ribbon tab's commands: the panel's own buttons, and Update. Titles are the buttons' labels. */
  command: {
    refresh: 'Update',
    rapids: 'Rapid Moves',
    points: 'Points',
    vectors: 'Tool Vectors',
    caliper: 'Caliper',
    mode: '2D / 3D',
    fit: 'Fit',
    top: 'Top View',
    front: 'Front View',
    side: 'Side View',
    iso: 'Isometric View',
  },

  noDocument: 'Open a program to see its toolpath.',
  notNc: 'This file is not an NC program, so there is no toolpath to draw.',
  noProfile: 'The profile "{profile}" of this program cannot be loaded, so its toolpath cannot be drawn.',

  status: {
    idle: 'No plot yet.',
    computing: 'Computing the toolpath…',
    computingFor: 'Computing the toolpath… {seconds} s',
    drawn_one: '{count} move drawn.',
    drawn_other: '{count} moves drawn.',
    empty: 'Nothing to draw in this view.',
    stale: 'The program has changed. Refresh to draw it again.',
    refused: 'No plot: {reason}',
  },

  toolbar: {
    label: 'Backplot tools',
    to2d: 'Show in 2D (pan and zoom)',
    to3d: 'Show in 3D (rotate, pan and zoom)',
    mode2d: '2D',
    mode3d: '3D',
    fit: 'Fit the toolpath in the view (or double-click the plot)',
    top: 'Top',
    topTitle: 'View from the top (XY)',
    front: 'Front',
    frontTitle: 'View from the front (XZ)',
    side: 'Side',
    sideTitle: 'View from the side (YZ)',
    iso: 'Iso',
    isoTitle: 'Isometric view',
    rapids: 'Show rapid moves',
    points: 'Show the programmed points',
    vectors: 'Show the tool vectors',
    vectorsNone: 'This program has no tool vectors (a lathe program has none)',
    caliper: 'Measure: click two points',
    refresh: 'Compute the toolpath again',
    refreshStale: 'The program has changed: compute the toolpath again',
    channel: 'Channel',
    channelAll: 'All channels',
  },

  canvas: 'Toolpath plot. Click a line to go to its block.',

  measure: {
    hintFirst: 'Click the first point.',
    hintSecond: 'Click the second point.',
    distance: 'Distance',
    dx: 'ΔX',
    dxRadius: 'ΔX (radius)',
    dxDiameter: 'ΔX (diameter)',
    dy: 'ΔY',
    dz: 'ΔZ',
    angle: 'Angle to Z',
    unitUnknown: 'The program does not say its unit, so the values have none.',
  },

  notDrawn: {
    title_one: 'Not drawn: {count} block',
    title_other: 'Not drawn: {count} blocks',
    more_one: '{count} more block',
    more_other: '{count} more blocks',
    line: 'Line {line}',
    rowTitle: 'Go to line {line}',
  },

  missingAxis_one: '{count} move needs {axis}, which is not known: not shown in {view}.',
  missingAxis_other: '{count} moves need {axis}, which is not known: not shown in {view}.',
  arcsAsChord_one: '{count} arc is drawn as a straight line: its centre is not known in this view.',
  arcsAsChord_other: '{count} arcs are drawn as straight lines: their centres are not known in this view.',
  radiusMismatch_one: '{count} arc has a different radius at its start and its end: drawn as a spiral.',
  radiusMismatch_other: '{count} arcs have a different radius at their start and their end: drawn as spirals.',
  arcsReduced: 'Arcs are drawn with fewer points to keep a program this large fast.',
  rotaryMoves: 'Some moves are made while rotary axes are turned: they are drawn as programmed, not where the tool goes.',
  contourMoves: 'The contour of a roughing cycle is drawn, its passes are not.',
  computedVectors:
    'The tool vectors of blocks with rotary angles are computed as v = Rz(-C) · Ry(-B) · Rx(-A) · t, t being the tool axis of the working plane: the tool direction seen from the workpiece on a table-table machine that turns A about X, B about Y and C about Z. This is an assumption: check it for your machine.',
  writtenVectors: 'A tool vector written in a block is taken as pointing from the tool tip to the spindle.',

  reason: {
    expression: 'A value is an expression or a variable',
    calledProgram: 'A subprogram call that is not followed',
    frame: 'A coordinate frame is in effect',
    multiPass: 'The passes of a multi-pass cycle',
    cycle: 'A cycle that cannot be drawn',
    cyclePosition: 'The position of a cycle is not known',
    arc: 'An arc that cannot be computed',
    polar: 'Polar coordinates',
    machineDependent: 'Depends on the machine',
    distanceUnknown: 'Absolute or incremental is not known',
    diameterUnknown: 'Diameter or radius is not known',
    incrementalStart: 'An incremental move from an unknown position',
    repeat: 'A straight move with a repeat count',
    unknownCode: 'A code this control does not know',
    data: 'A data block, not a move',
    dataEntryOpen: 'Data without its end code (G11)',
    startUnknown: 'The start of the move is not known',
    machinePosition: 'A move in machine coordinates',
    measuredPosition: 'A move to a point counted from a measured position',
    motionUnknown: 'Rapid or feed move is not known',
    axisUnknown: 'An axis is not known at one end of the move',
    corner: 'A rounding or a chamfer at a corner',
    vector: 'A tool vector that cannot be used',
  },

  note: {
    offsetsOverlaid: 'The program uses more than one work offset: their paths are drawn on top of each other.',
    vectorFromAngles: 'Some tool vectors are computed from rotary angles (dashed): an assumption about the machine.',
    unitsSwitched: 'The program switches between mm and inch: everything is drawn in one unit.',
    toolAxisUnknown: 'The working plane is not known in places, so no tool axis is drawn there.',
    passRunout: 'The run-out at the end of a threading pass is not drawn. The four moves of a single pass are drawn in the order of the control manual: check it for your control.',
  },
} as const satisfies Messages;
